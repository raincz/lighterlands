//! GOG offline installers (Inno Setup), read in process.
//!
//! GOG's installers store every game file under an MD5-hash name in `{tmp}`, split into parts
//! (10 MiB each), each part zlib-compressed. The real name rides the first part's Inno script
//! hook, `before_install('<file md5>', '<path>', <parts>)`, and every part's own
//! `after_install('<part md5>', <stored>, <real size>)`. The remaining parts follow the first as
//! entries with no `before_install`. (`before_install_dependency` files are GOG's bundled DOSBox
//! and helpers, never game data.)

use anyhow::{Context, Result, bail};
use std::io::Read;

/// One game file of the installer.
struct GogFile {
    /// Install-relative, forward slashes.
    path: String,
    md5: String,
    /// (installer file index, part md5, real size), in order.
    parts: Vec<(usize, String, u64)>,
}

/// Reads a GOG installer's game files.
pub struct Installer<'a> {
    data: &'a [u8],
    inst: innospect::InnoInstaller<'a>,
    files: Vec<GogFile>,
}

impl<'a> Installer<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let inst = innospect::InnoInstaller::from_bytes(data)
            .map_err(|e| anyhow::anyhow!("not an Inno Setup installer this version reads ({e})"))?;
        let files = gog_files(&inst)?;
        Ok(Installer { data, inst, files })
    }

    /// Install-relative paths of the game files.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|f| f.path.as_str())
    }

    /// One game file (case-insensitive path), unpacked, with every part's and the whole file's
    /// MD5 checked.
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        use md5::{Digest, Md5};
        let f = self
            .files
            .iter()
            .find(|f| f.path.eq_ignore_ascii_case(path))
            .with_context(|| format!("no {path} in the installer"))?;
        let mut out = Vec::new();
        for (n, (index, part_md5, size)) in f.parts.iter().enumerate() {
            let what = || format!("{} part {} of {}", f.path, n + 1, f.parts.len());
            let raw = self.part(*index).with_context(what)?;
            let mut part = Vec::new();
            flate2::read::ZlibDecoder::new(raw)
                .read_to_end(&mut part)
                .with_context(|| format!("{} does not unpack", what()))?;
            if part.len() as u64 != *size {
                bail!(
                    "{} has the wrong size: the installer may be damaged",
                    what()
                );
            }
            if !hex(&Md5::digest(&part)).eq_ignore_ascii_case(part_md5) {
                bail!(
                    "{} fails its checksum: the installer may be damaged",
                    what()
                );
            }
            out.extend_from_slice(&part);
        }
        if !hex(&Md5::digest(&out)).eq_ignore_ascii_case(&f.md5) {
            bail!(
                "{} fails its checksum: the installer may be damaged",
                f.path
            );
        }
        Ok(out)
    }

    /// The bytes of installer file `index` as Inno stores them. GOG's chunks are stored
    /// uncompressed (the parts are zlib already) and `innospect` 0.2.0 would decompress them
    /// with the installer's method anyway, so a plain single-slice chunk is sliced here
    /// directly: setup-1 + the entry's offset, the `zlb\x1a` magic, then the file at its offset
    /// within the chunk. Anything else goes through `innospect`'s extractor.
    fn part(&self, index: usize) -> Result<Box<dyn Read + '_>> {
        use innospect::DataFlag;
        let file = &self.inst.files()[index];
        let loc = self
            .inst
            .file_location_for(file)
            .context("a part has no data")?;
        let plain = !loc.flags.contains(&DataFlag::ChunkCompressed)
            && !loc.flags.contains(&DataFlag::ChunkEncrypted)
            && !loc.flags.contains(&DataFlag::CallInstructionOptimized)
            && loc.first_slice == loc.last_slice;
        if !plain {
            let r = self
                .inst
                .extract(file)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            return Ok(Box::new(r));
        }
        let at = |n: u64| usize::try_from(n).context("the installer is too large");
        let chunk = at(self.inst.offset_table().offset_setup1 + u64::from(loc.start_offset))?;
        if self.data.get(chunk..chunk + 4) != Some(b"zlb\x1a") {
            bail!("a data chunk is damaged");
        }
        let body = chunk + 4;
        let end = body + at(loc.chunk_compressed_size)?;
        let start = body + at(loc.chunk_sub_offset)?;
        let stop = start + at(loc.original_size)?;
        if stop > end {
            bail!("a data chunk is damaged");
        }
        let bytes = self
            .data
            .get(start..stop)
            .context("the installer is truncated")?;
        Ok(Box::new(bytes))
    }
}

fn gog_files(inst: &innospect::InnoInstaller) -> Result<Vec<GogFile>> {
    let files = inst.files();
    let mut out = Vec::new();
    let mut i = 0;
    while i < files.len() {
        let c = &files[i].item.conditions;
        let Some(args) = hook_args(&c.before_install, "before_install") else {
            i += 1;
            continue;
        };
        let (Some(md5), Some(path), Some(count)) = (args.first(), args.get(1), args.get(2)) else {
            bail!("unreadable install hook {:?}", c.before_install);
        };
        let count: usize = count
            .parse()
            .with_context(|| format!("unreadable part count in {:?}", c.before_install))?;
        let path = safe_rel(path).with_context(|| format!("unsafe install path {path:?}"))?;
        let mut parts = Vec::with_capacity(count);
        for k in 0..count {
            let entry = files
                .get(i + k)
                .with_context(|| format!("{path}: part {} of {count} is missing", k + 1))?;
            if k > 0 && !entry.item.conditions.before_install.is_empty() {
                bail!("{path}: part {} of {count} is missing", k + 1);
            }
            let after = hook_args(&entry.item.conditions.after_install, "after_install")
                .filter(|a| a.len() >= 3)
                .with_context(|| format!("{path}: part {} has no size record", k + 1))?;
            let size: u64 = after[2]
                .parse()
                .with_context(|| format!("{path}: unreadable part size"))?;
            parts.push((i + k, after[0].clone(), size));
        }
        out.push(GogFile {
            path,
            md5: md5.clone(),
            parts,
        });
        i += count;
    }
    Ok(out)
}

/// The arguments of one script hook call: `name('a', 'b', 3)` → the quoted strings (`''` is a
/// quote) and bare tokens, in order.
fn hook_args(hook: &str, name: &str) -> Option<Vec<String>> {
    let rest = hook
        .trim()
        .strip_prefix(name)?
        .trim_start()
        .strip_prefix('(')?;
    let body = rest.trim_end().strip_suffix(')')?;
    let mut out = Vec::new();
    let mut chars = body.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace() || *c == ',') {
            chars.next();
        }
        let Some(&c) = chars.peek() else { break };
        let mut arg = String::new();
        if c == '\'' {
            chars.next();
            loop {
                match chars.next()? {
                    '\'' if chars.peek() == Some(&'\'') => {
                        chars.next();
                        arg.push('\'');
                    }
                    '\'' => break,
                    ch => arg.push(ch),
                }
            }
        } else {
            while let Some(&ch) = chars.peek() {
                if ch == ',' {
                    break;
                }
                arg.push(ch);
                chars.next();
            }
            arg = arg.trim().to_owned();
        }
        out.push(arg);
    }
    Some(out)
}

/// An install-relative path made safe: forward slashes, no root, no drive, no `.`/`..`.
fn safe_rel(path: &str) -> Option<String> {
    let rel = path.replace('\\', "/");
    let rel = rel.trim_start_matches('/').to_owned();
    let ok = !rel.is_empty()
        && !rel.contains(':')
        && rel
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..");
    ok.then_some(rel)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
