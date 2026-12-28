//! Small Windows facts: free space, taskbar theme, start-with-Windows, running once. linux.rs has the same functions.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub const FILE_MANAGER: &str = "Explorer";
pub const START_LABEL: &str = "Start tray icon with Windows";
pub const EXAMPLE_PATH: &str = r"C:\path\to\folder";
pub const DEFAULT_DRIVE: &str = "C:";

const REPARSE_POINT: u32 = 0x400;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "CleanSweep";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The drive that an expanded path is on, such as "C:".
pub fn drive_of(path: &str) -> Option<String> {
    path.get(..2).map(str::to_uppercase).filter(|d| d.ends_with(':'))
}

pub fn drive_label(drive: &str) -> String {
    format!("Drive {drive}")
}

/// (free, total) bytes of the drive, such as "C:".
pub fn drive_space(drive: &str) -> Option<(u64, u64)> {
    let (mut free, mut total) = (0, 0);
    let ok = unsafe { GetDiskFreeSpaceExW(wide(&format!("{drive}\\")).as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

pub fn taskbar_is_light() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|v| v != 0)
}

/// Links and junctions: their contents live somewhere else.
pub fn is_link(meta: &Metadata) -> bool {
    meta.file_attributes() & REPARSE_POINT != 0
}

/// Which file this is and how many names it has, when it has several. Not looked at on Windows.
pub fn hard_links(_: &Metadata) -> Option<((u64, u64), u64)> {
    None
}

/// Windows answers this at the attempt.
pub fn may_empty(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn unlock_folder(_: &Path) {}

pub fn sees_open_files() -> Result<(), String> {
    Ok(())
}

/// Windows does not rename a folder while a program has a file open inside it, so there is nothing to look up before.
#[derive(Default)]
pub struct InUse(());

impl InUse {
    pub fn holds(&mut self, _: &Path) -> bool {
        false
    }
}

/// Low CPU and disk priority for this thread: nobody should notice it on an old machine.
pub fn stay_in_background() {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

pub fn start(command: &mut std::process::Command) {
    let _ = command.spawn();
}

pub fn open_folder(path: &Path) {
    start(std::process::Command::new("explorer").arg(path));
}

/// The fonts of the system, regular and semibold.
pub fn fonts() -> [Option<Vec<u8>>; 2] {
    let dir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    ["segoeui.ttf", "seguisb.ttf"].map(|file| std::fs::read(format!(r"{dir}\Fonts\{file}")).ok())
}

pub fn starts_by_itself() -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_VALUE)).is_ok()
}

pub fn set_starts_by_itself(on: bool) -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if on {
        let exe = std::env::current_exe()?;
        key.set_value(RUN_VALUE, &format!("\"{}\" --tray", exe.display()))
    } else {
        match key.delete_value(RUN_VALUE) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// True for the first process to ask under this name; it stays the holder until it exits.
pub fn only_instance(name: &str) -> bool {
    unsafe {
        let h = CreateMutexW(null(), 0, wide(&format!("Local\\CleanSweep.{name}")).as_ptr());
        !h.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}
