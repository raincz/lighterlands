//! The per-game launchers: `shadowlands` and `shadoworlds`, tiny programs next to the
//! `lighterlands` binary in a release, so a player can start a game by name (a double click
//! on Windows). Each starts `lighterlands --game <game>` from its own folder, passing on its
//! other arguments, and exits with the game's status. On Windows, release builds are GUI
//! programs (no console window) and show a message box when the game can't be started.

use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// Start the game `game` (`shadowlands` or `shadoworlds`): `lighterlands` beside this
/// executable, else on the PATH.
pub fn launch(game: &str) -> ExitCode {
    let name = format!("lighterlands{}", std::env::consts::EXE_SUFFIX);
    let beside: Option<PathBuf> = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(&name)))
        .filter(|p| p.is_file());
    let exe = beside.unwrap_or_else(|| PathBuf::from(&name));
    match Command::new(&exe)
        .arg("--game")
        .arg(game)
        .args(std::env::args_os().skip(1))
        .status()
    {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(e) => {
            fatal(&format!("Couldn't start {}: {e}", exe.display()));
            ExitCode::FAILURE
        }
    }
}

/// A fatal error: stderr, and on Windows a message box (a GUI program has no console).
fn fatal(text: &str) {
    eprintln!("{text}");
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut c_void,
                text: *const u16,
                caption: *const u16,
                kind: u32,
            ) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (t, c) = (wide(text), wide("Lighterlands"));
        // MB_OK | MB_ICONERROR
        unsafe {
            MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
        }
    }
}
