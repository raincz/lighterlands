//! Saved games on disk (design.md, Front ends: saving; engine.md, lighterlands): any number
//! of named saves per game, as retail DOS has them (Amiga retail keeps one `saved.dat`;
//! deviations.md D-C28), plus the AUTOSAVE the game writes whenever the view's level
//! changes. The bytes are `ll_sim::save`'s (`World::save_game`, `World::load_game`); this
//! module only names, lists, writes and deletes the files.
//!
//! - **Where:** `saves/<game>/` in the platform's data directory: `$XDG_DATA_HOME/lighterlands/`
//!   (else `~/.local/share/lighterlands/`) on Linux and other Unixes, `~/Library/Application
//!   Support/lighterlands/` on macOS, `%APPDATA%\lighterlands\` on Windows (as `settings.rs`
//!   finds its config directory).
//! - **Names:** typed in the game menu: letters (upper-cased), digits, space and a few safe
//!   punctuation marks, all in retail's small font (`name_char`), at most `NAME_MAX`. The
//!   file is `<stem>.sav`, the stem made from the name (`file_stem`): A–Z, 0–9 and `-` kept,
//!   any other character as `_` and its two hex digits, so no separator or `..` gets through
//!   and two names never share a file; the name itself is kept in the save
//!   (`SaveMeta::name`).
//! - **Writing:** to a temporary file beside it, then renamed over it, so a crash never
//!   leaves half a save.
//! - **Listing:** every `.sav` of the directory, only its first line read
//!   (`ll_sim::save::read_save_meta`), newest first (`sort`). A file that isn't a save, or a
//!   save this build or bake can't load (`SaveMeta::check`), is still listed, with the reason,
//!   so the menu can grey it.

use anyhow::{Context, Result};
use ll_sim::data::GameData;
use ll_sim::save::{SAVE_FORMAT, SaveMeta, read_save_meta};
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::path::{Path, PathBuf};

/// The longest name a save can be given, in characters.
pub const NAME_MAX: usize = 20;

/// The automatic save's name (overwritten on every level change).
pub const AUTOSAVE: &str = "AUTOSAVE";

/// The file extension of a save.
const EXT: &str = "sav";

/// A save's first line is read up to this many bytes (it is about 512).
const META_MAX: u64 = 16 * 1024;

/// The saves directory of game `game` (`Game::id`), or None without a home directory.
pub fn dir(game: &str) -> Option<PathBuf> {
    let env = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?
    };
    Some(base.join("lighterlands").join("saves").join(game))
}

/// Character `c` as it goes into a typed save name (upper case), if it may: letters,
/// digits, space and `- . , ! ? ' ( ) & + #` (all in retail's small font, none special in a
/// file name once `file_stem` has made it safe).
pub fn name_char(c: char) -> Option<char> {
    let c = c.to_ascii_uppercase();
    (c.is_ascii_uppercase() || c.is_ascii_digit() || " -.,!?'()&+#".contains(c)).then_some(c)
}

/// `name` as a save name: the characters `name_char` takes, upper-cased, spaces at the ends
/// and runs of them folded, at most `NAME_MAX` long. Empty: nothing usable.
pub fn clean_name(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().filter_map(name_char) {
        if c == ' ' && (s.is_empty() || s.ends_with(' ')) {
            continue;
        }
        s.push(c);
    }
    let s: String = s.trim_end().chars().take(NAME_MAX).collect();
    s.trim_end().to_string()
}

/// The file stem for save name `name` (upper-cased first): A–Z, 0–9 and `-` as they are,
/// every other character `_` and its UTF-8 bytes in hex (a space `_20`), so the stem has no
/// separator, dot or other special character, and two names never share one; a name that
/// would be one of Windows' device names (CON, NUL, COM1, ...) gets a leading `_` (which an
/// escape never makes: its two characters after `_` are hex digits).
pub fn file_stem(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().map(|c| c.to_ascii_uppercase()) {
        if c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' {
            s.push(c);
        } else {
            let mut b = [0; 4];
            for x in c.encode_utf8(&mut b).bytes() {
                let _ = write!(s, "_{x:02X}");
            }
        }
    }
    let device = matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (s.len() == 4
            && (s.starts_with("COM") || s.starts_with("LPT"))
            && s.as_bytes()[3].is_ascii_digit());
    if s.is_empty() || device {
        s.insert(0, '_');
    }
    s
}

/// The path save name `name` is written to in `dir`.
pub fn path_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.{EXT}", file_stem(name)))
}

/// A file of the saves directory, as the menu lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: PathBuf,
    /// Its first line; None: not a saved game.
    pub meta: Option<SaveMeta>,
    /// Why it can't be loaded here, in the menu's words (None: it can).
    pub problem: Option<String>,
    /// When it was saved, as the menu shows it (`when`).
    pub when: String,
}

impl Listed {
    /// Can it be loaded on this bake?
    pub fn loadable(&self) -> bool {
        self.meta.is_some() && self.problem.is_none()
    }

    /// Its name: the one saved in it, else the file's.
    pub fn name(&self) -> String {
        match &self.meta {
            Some(m) => m.name.clone(),
            None => self
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_uppercase())
                .unwrap_or_default(),
        }
    }

    /// Is it the file save name `name` would be written to?
    pub fn is_named(&self, name: &str) -> bool {
        self.path.file_stem().and_then(|s| s.to_str()) == Some(file_stem(name).as_str())
    }

    /// Its line in a list, the name padded to `name_w`: name, level and date.
    pub fn line(&self, name_w: usize) -> String {
        match &self.meta {
            Some(m) => format!(
                "{:<name_w$}  LEVEL {:>2}  {}",
                self.name(),
                m.level,
                self.when
            ),
            None => format!("{:<name_w$}", self.name()),
        }
    }

    /// What the menu's help line says of it: why it can't be loaded, else its party.
    pub fn help(&self) -> String {
        if let Some(p) = &self.problem {
            return p.clone();
        }
        let Some(m) = &self.meta else {
            return String::new();
        };
        if m.party.is_empty() {
            return "NO PARTY".into();
        }
        let mut s = String::from(if m.wizard { "WIZARD: " } else { "PARTY: " });
        s.push_str(&m.party.join(" ").to_uppercase());
        s.chars().take(44).collect()
    }
}

/// Why `meta` can't be loaded on `data`, in the menu's words (None: it can; the reasons
/// `SaveMeta::check` refuses).
fn problem(meta: &SaveMeta, data: &GameData) -> Option<String> {
    meta.check(data).err()?;
    Some(if meta.format != SAVE_FORMAT {
        format!("MADE BY ANOTHER VERSION (SAVE FORMAT {})", meta.format)
    } else if ll_sim::Game::parse(&meta.game) != Some(data.game) {
        format!("NOT A {} GAME", data.game.title().to_uppercase())
    } else {
        format!("MADE ON ANOTHER BAKE (FORMAT {})", meta.bake_format)
    })
}

/// The first line of file `path` (at most `META_MAX` bytes).
fn first_line(path: &Path) -> Result<Vec<u8>> {
    let f = std::fs::File::open(path)?;
    let mut r = std::io::BufReader::new(std::io::Read::take(f, META_MAX));
    let mut line = Vec::new();
    r.read_until(b'\n', &mut line)?;
    Ok(line)
}

/// The saves in `dir` (none if it doesn't exist), newest first (`sort`); `local`: dates in
/// local time, else UTC (shots, so goldens don't depend on the time zone).
pub fn list(dir: &Path, data: &GameData, local: bool) -> Vec<Listed> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some(EXT) || !path.is_file() {
            continue;
        }
        let meta = first_line(&path).ok().and_then(|l| read_save_meta(&l).ok());
        let problem = match &meta {
            Some(m) => problem(m, data),
            None => Some("NOT A SAVED GAME".into()),
        };
        let when = meta
            .as_ref()
            .map_or(String::new(), |m| when(m.saved_at, local));
        v.push(Listed {
            path,
            meta,
            problem,
            when,
        });
    }
    sort(&mut v);
    v
}

/// Newest first; saves of equal time by name; files that aren't saves last, by name.
pub fn sort(v: &mut [Listed]) {
    v.sort_by(|a, b| {
        let t = |l: &Listed| l.meta.as_ref().map(|m| m.saved_at);
        // None (not a save) sorts below every time
        t(b).cmp(&t(a)).then_with(|| a.name().cmp(&b.name()))
    });
}

/// The newest party game save that can be loaded (`list`'s order): the game over's offer,
/// so never a wizard game.
pub fn latest(v: &[Listed]) -> Option<usize> {
    v.iter()
        .position(|l| l.loadable() && l.meta.as_ref().is_some_and(|m| !m.wizard))
}

/// Write save `bytes` under name `name` into `dir` (made if missing): to a temporary file,
/// then renamed over the save, so it is never left half written.
pub fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = path_of(dir, name);
    let tmp = dir.join(format!(".{}.{EXT}.tmp", file_stem(name)));
    {
        let mut f =
            std::fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &path).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// Seconds since the Unix epoch now.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Unix seconds `secs` as the menu shows them: `YYYY-MM-DD HH:MM`, in local time with
/// `local` where the platform tells it (Unix), else UTC.
pub fn when(secs: u64, local: bool) -> String {
    let (y, mo, d, h, mi) = local
        .then(|| local_time(secs))
        .flatten()
        .unwrap_or_else(|| utc(secs));
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

/// Unix seconds as UTC: year, month, day, hour, minute (the civil calendar, Howard
/// Hinnant's `civil_from_days`).
fn utc(secs: u64) -> (i64, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let s = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (s / 3600) as u32, (s / 60 % 60) as u32)
}

/// Unix seconds in the local time zone (`localtime_r`).
#[cfg(unix)]
fn local_time(secs: u64) -> Option<(i64, u32, u32, u32, u32)> {
    let t = libc::time_t::try_from(secs).ok()?;
    // SAFETY: `tm` is plain data that `localtime_r` fills; both pointers are valid for the
    // call and it keeps neither.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some((
        i64::from(tm.tm_year) + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    ))
}

#[cfg(not(unix))]
fn local_time(_secs: u64) -> Option<(i64, u32, u32, u32, u32)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Typed names: upper case, the allowed characters only, spaces folded, capped.
    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  my   game "), "MY GAME");
        assert_eq!(clean_name("a/b\\c:d*e?f"), "ABCDE?F");
        assert_eq!(clean_name("../../etc"), "....ETC");
        assert_eq!(clean_name("x".repeat(40).as_str()).len(), NAME_MAX);
        assert_eq!(clean_name("\t\n"), "");
        assert_eq!(name_char('q'), Some('Q'));
        assert_eq!(name_char('_'), None, "not in the small font");
        assert_eq!(name_char('/'), None);
        assert_eq!(name_char('é'), None);
    }

    /// File stems: no separator, dot or special character, distinct for distinct names,
    /// never a Windows device name.
    #[test]
    fn stems_are_safe_and_distinct() {
        assert_eq!(file_stem("AUTOSAVE"), "AUTOSAVE");
        assert_eq!(file_stem("my game"), "MY_20GAME");
        assert_eq!(file_stem(".."), "_2E_2E");
        assert_eq!(file_stem("a/b"), "A_2FB");
        assert_eq!(file_stem("CON"), "_CON");
        assert_eq!(file_stem("com1"), "_COM1");
        assert_eq!(file_stem("COM"), "COM");
        assert_eq!(file_stem(""), "_");
        for n in ["A B", "A-B", "A.B", "A_20B", "AB", "A__B"] {
            let s = file_stem(n);
            assert!(
                s.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "-_".contains(c)),
                "{s}"
            );
        }
        let names = ["A B", "A-B", "A.B", "A_20B", "AB", "A  B", "CON", "_CON"];
        let stems: std::collections::HashSet<_> = names.iter().map(|n| file_stem(n)).collect();
        assert_eq!(stems.len(), names.len(), "{stems:?}");
        assert_eq!(
            path_of(Path::new("/s"), "../x"),
            Path::new("/s/_2E_2E_2FX.sav")
        );
    }

    fn listed(name: &str, at: Option<u64>) -> Listed {
        Listed {
            path: PathBuf::from(format!("{}.sav", file_stem(name))),
            meta: at.map(|t| SaveMeta {
                format: SAVE_FORMAT,
                game: "shadowlands".into(),
                bake_format: 0,
                name: name.into(),
                level: 1,
                tick: 0,
                party: Vec::new(),
                wizard: false,
                saved_at: t,
            }),
            problem: None,
            when: String::new(),
        }
    }

    /// Newest first, equal times by name, files that aren't saves last.
    #[test]
    fn listing_order() {
        let mut v = vec![
            listed("OLD", Some(100)),
            listed("JUNK", None),
            listed("NEW", Some(300)),
            listed("B", Some(200)),
            listed("A", Some(200)),
            listed("AJUNK", None),
        ];
        sort(&mut v);
        let names: Vec<String> = v.iter().map(Listed::name).collect();
        assert_eq!(
            names,
            ["NEW", "A", "B", "OLD", "AJUNK.SAV", "JUNK.SAV"],
            "{names:?}"
        );
        assert_eq!(latest(&v), Some(0));
        v[0].problem = Some("X".into());
        assert_eq!(latest(&v), Some(1), "the newest loadable");
        v[1].meta.as_mut().unwrap().wizard = true;
        assert_eq!(latest(&v), Some(2), "never a wizard game");
        assert!(v[1].is_named("a"));
    }

    /// Dates: UTC from the civil calendar.
    #[test]
    fn dates() {
        assert_eq!(when(0, false), "1970-01-01 00:00");
        // 2026-12-16 14:05:59 UTC
        assert_eq!(when(1_797_429_959, false), "2026-12-16 14:05");
        // a leap day
        assert_eq!(when(951_782_400, false), "2000-02-29 00:00");
    }

    /// A party game and a wizard game through the files: written, listed (newest first,
    /// loadable, the wizard flag), loaded back to the same save; a save of another bake
    /// format listed greyed with its reason. Skips without a bake.
    #[test]
    fn games_round_trip_through_files() {
        let Some(data) = crate::common::shadowlands() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("ll-saves-games-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let party = ll_sim::World::new_game(data.clone()).unwrap();
        let wizard = crate::common::wizard_on(2, 22.5, 49.5).unwrap();
        write(&dir, "PARTY", &party.save_game("PARTY", 100).unwrap()).unwrap();
        write(&dir, "MAGE", &wizard.save_game("MAGE", 200).unwrap()).unwrap();
        let mut old = wizard.save_meta("OLD", 50);
        old.bake_format = data.format + 1;
        let mut b = serde_json::to_vec(&old).unwrap();
        b.push(b'\n');
        write(&dir, "OLD", &b).unwrap();
        let v = list(&dir, &data, false);
        let names: Vec<String> = v.iter().map(Listed::name).collect();
        assert_eq!(names, ["MAGE", "PARTY", "OLD"]);
        assert!(v[0].loadable() && v[1].loadable() && !v[2].loadable());
        assert_eq!(
            v[2].problem.as_deref(),
            Some(format!("MADE ON ANOTHER BAKE (FORMAT {})", data.format + 1).as_str())
        );
        assert!(v[0].meta.as_ref().unwrap().wizard && !v[1].meta.as_ref().unwrap().wizard);
        assert_eq!(v[0].when, "1970-01-01 00:03");
        for (l, w) in [(&v[0], &wizard), (&v[1], &party)] {
            let name = l.name();
            let loaded =
                ll_sim::World::load_game(data.clone(), &std::fs::read(&l.path).unwrap()).unwrap();
            assert_eq!(
                loaded.save_game(&name, 1).unwrap(),
                w.save_game(&name, 1).unwrap()
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Write, list (the first line only), overwrite, a file that isn't a save.
    #[test]
    fn write_and_list() {
        let dir = std::env::temp_dir().join(format!("ll-saves-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let meta = |name: &str, t: u64| {
            let mut m = listed(name, Some(t)).meta.unwrap();
            m.bake_format = 7;
            let mut b = serde_json::to_vec(&m).unwrap();
            b.extend_from_slice(b"\n{}\n");
            b
        };
        write(&dir, "FIRST", &meta("FIRST", 10)).unwrap();
        write(&dir, "SECOND", &meta("SECOND", 20)).unwrap();
        write(&dir, "FIRST", &meta("FIRST", 30)).unwrap();
        std::fs::write(dir.join("JUNK.sav"), b"garbage").unwrap();
        std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();
        let mut v = Vec::new();
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some(EXT) {
                let meta = first_line(&p).ok().and_then(|l| read_save_meta(&l).ok());
                v.push(Listed {
                    path: p,
                    meta,
                    problem: None,
                    when: String::new(),
                });
            }
        }
        sort(&mut v);
        let names: Vec<String> = v.iter().map(Listed::name).collect();
        assert_eq!(names, ["FIRST", "SECOND", "JUNK.SAV"]);
        assert!(
            !std::fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".tmp")),
            "no temporary file left"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
