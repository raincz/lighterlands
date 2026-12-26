//! Hashes the importer's and the format crate's source code and the models into
//! `LL_IMPORTER_HASH`, so a bake can tell it was made by other code (`pipeline::fingerprint`),
//! and embeds the models (`models.rs`).
use std::hash::{DefaultHasher, Hasher};
use std::path::Path;

fn walk(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, files);
        } else {
            files.push(p);
        }
    }
}

fn main() {
    let mut files = Vec::new();
    for d in ["src", "../ll-formats/src"] {
        println!("cargo:rerun-if-changed={d}");
        walk(Path::new(d), &mut files);
    }
    // the models, without the retail art a debug bake extracts beside them (models.rs)
    println!("cargo:rerun-if-changed=models");
    let mut models = Vec::new();
    walk(Path::new("models"), &mut models);
    files.extend(
        models
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "toml")),
    );
    files.sort();
    let mut h = DefaultHasher::new();
    for f in files {
        h.write(f.to_string_lossy().as_bytes());
        h.write(&std::fs::read(&f).unwrap_or_default());
    }
    println!("cargo:rustc-env=LL_IMPORTER_HASH={:016x}", h.finish());
    embed_models();
}

/// The committed models (`models/<game>/*.toml`), embedded for builds that don't read them from
/// the source tree (models.rs): `EMBEDDED`, (game, file name, text).
fn embed_models() {
    let mut rows = Vec::new();
    let mut games: Vec<_> = std::fs::read_dir("models")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|g| g.path().is_dir())
        .collect();
    games.sort_by_key(|e| e.file_name());
    for g in games {
        let game = g.file_name().to_string_lossy().into_owned();
        let mut files: Vec<_> = std::fs::read_dir(g.path())
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        files.sort_by_key(|e| e.file_name());
        for f in files {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".toml") {
                continue;
            }
            let path = std::fs::canonicalize(f.path()).unwrap();
            rows.push(format!(
                "    ({game:?}, {name:?}, include_str!({:?})),",
                path.to_string_lossy()
            ));
        }
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("models.rs");
    let text = format!(
        "const EMBEDDED: &[(&str, &str, &str)] = &[\n{}\n];\n",
        rows.join("\n")
    );
    std::fs::write(out, text).unwrap();
}
