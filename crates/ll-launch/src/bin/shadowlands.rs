//! Starts Lighterlands on Shadowlands (`ll_launch::launch`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    ll_launch::launch("shadowlands")
}
