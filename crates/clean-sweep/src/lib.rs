//! Shared by the dashboard, the tray icon and the `sweep` CLI.

pub mod edit;
pub mod engine;
pub mod guard;
pub mod icon;
pub mod job;
pub mod paths;
pub mod store;
#[cfg_attr(windows, path = "system/windows.rs")]
#[cfg_attr(not(windows), path = "system/linux.rs")]
pub mod system;

/// 1 GB = 1024 MB, matching what Explorer shows.
pub fn human(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    match i {
        0 => format!("{b} B"),
        1 | 2 => format!("{v:.0} {}", U[i]),
        _ => format!("{v:.1} {}", U[i]),
    }
}
