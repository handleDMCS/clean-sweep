//! Clean Sweep. Without arguments: the dashboard. With --tray: the tray icon.
//!
//! They are separate processes so that only the tiny tray part stays in memory all day.
#![windows_subsystem = "windows"]

mod dashboard;
mod editor;
mod tray;

use std::path::PathBuf;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--tray") => tray::run(),
        _ => dashboard::run(),
    }
}

/// Written by the tray's "Clean now"; the dashboard picks it up, whether it was already open or not.
fn clean_request() -> PathBuf {
    clean_sweep::store::home().join("clean.request")
}

fn start_self(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        clean_sweep::system::start(std::process::Command::new(exe).args(args));
    }
}
