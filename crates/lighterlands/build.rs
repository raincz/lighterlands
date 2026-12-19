//! The engine's version for its identification line (`menu::ENGINE_ID`): the release
//! workflow's tag (`LIGHTERLANDS_VERSION`), else the git tag the source is checked out at,
//! else DEV.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=LIGHTERLANDS_VERSION");
    // a new checkout, commit or tag may change the answer
    for p in [
        "../../.git/HEAD",
        "../../.git/refs/tags",
        "../../.git/packed-refs",
    ] {
        if Path::new(p).exists() {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    let from_env = std::env::var("LIGHTERLANDS_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let from_git = || {
        let out = Command::new("git")
            .args(["describe", "--tags", "--exact-match", "HEAD"])
            .output()
            .ok()?;
        let tag = String::from_utf8(out.stdout).ok()?;
        (out.status.success() && !tag.trim().is_empty()).then(|| tag.trim().to_string())
    };
    let version = from_env
        .or_else(from_git)
        .unwrap_or_else(|| "DEV".to_string());
    println!("cargo:rustc-env=LIGHTERLANDS_VERSION={version}");
}
