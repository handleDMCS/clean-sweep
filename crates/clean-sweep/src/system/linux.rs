//! What Linux is asked: free space, the colour of the panel, the start at sign-in, running once, and which files are in
//! use. windows.rs has the same functions.

mod mounts;

use std::collections::{BTreeSet, HashSet};
use std::env;
use std::ffi::CString;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const FILE_MANAGER: &str = "the file manager";
pub const START_LABEL: &str = "Start tray icon when I sign in";
pub const EXAMPLE_PATH: &str = "~/.cache/some-program";
pub const DEFAULT_DRIVE: &str = "/";

/// The disk that an expanded path is on, named by the place where it is mounted.
pub fn drive_of(path: &str) -> Option<String> {
    let fixed: PathBuf = Path::new(path).components().take_while(|c| !c.as_os_str().as_bytes().contains(&b'*')).collect();
    let real = fs::canonicalize(&fixed).unwrap_or(fixed);
    let all = mounts::all();
    Some(mounts::disk(&all, mounts::of(&all, &real)?).display().to_string())
}

pub fn drive_label(drive: &str) -> String {
    format!("Disk {drive}")
}

/// (free, total) bytes of the disk that is mounted here.
pub fn drive_space(drive: &str) -> Option<(u64, u64)> {
    let path = CString::new(drive).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::statvfs(path.as_ptr(), &mut s) } == 0;
    ok.then(|| (s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
}

/// The contents of a link live somewhere else.
pub fn is_link(meta: &Metadata) -> bool {
    meta.is_symlink()
}

/// Which file this is and how many names it has, when it has several. Its space is free only when the last one is gone.
pub fn hard_links(meta: &Metadata) -> Option<((u64, u64), u64)> {
    (meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

/// Clean Sweep has no more rights than the user. Say so now, not after a clean that did nothing.
pub fn may_empty(folder: &Path) -> Result<(), String> {
    let mine = fs::metadata(folder).is_ok_and(|m| m.uid() == unsafe { libc::geteuid() });
    let open = CString::new(folder.as_os_str().as_bytes())
        .is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK | libc::X_OK) } == 0);
    if mine || open {
        return Ok(());
    }
    Err(format!("{} belongs to the system, and Clean Sweep has only your own rights", folder.display()))
}

/// Some programs, such as Go, take the right to write away from the folders of their cache. Nothing can be deleted
/// from such a folder.
pub fn unlock_folder(folder: &Path) {
    if let Ok(meta) = fs::metadata(folder) {
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(meta.mode() | 0o700));
    }
}

/// In a sandbox or a container, the programs outside of it cannot be seen, and everything would look unused.
pub fn sees_open_files() -> Result<(), String> {
    // The numbers that the kernel gives to the first of these namespaces, which every program outside of a sandbox is in.
    let outside = [("user", 0xEFFF_FFFD_u32), ("pid", 0xEFFF_FFFC)]
        .iter()
        .all(|(kind, number)| fs::read_link(format!("/proc/self/ns/{kind}")).is_ok_and(|l| l.as_os_str() == format!("{kind}:[{number}]").as_str()));
    if outside {
        return Ok(());
    }
    Err("Clean Sweep runs in a sandbox and cannot see which files are in use, so it does not clean. Start it from the menu".into())
}

/// How long a look at the open files counts. One takes some 20 ms, and a list can have thousands of items.
const FRESH: Duration = Duration::from_secs(1);

/// What programs have open. Linux lets go of a file that is in use without a word, so this has to be looked up.
/// The programs of other users cannot be seen, but they have no business in the caches of this one. Nor can a few of this
/// user with special rights, such as the window manager. A file that is deleted while they use it stays until they close it.
#[derive(Default)]
pub struct InUse {
    seen: Option<Instant>,
    /// Open files, programs and libraries that run, working folders, and places where something is mounted.
    paths: BTreeSet<PathBuf>,
    /// Device and number of the files that programs in a sandbox have open: these see them under another path.
    sandboxed: HashSet<(u64, u64)>,
}

impl InUse {
    pub fn holds(&mut self, item: &Path) -> bool {
        if self.seen.is_none_or(|at| at.elapsed() > FRESH) {
            self.look();
        }
        let Ok(real) = fs::canonicalize(item) else { return false };
        // In this order, everything inside a folder comes right after it.
        self.paths.range(real.clone()..).next().is_some_and(|path| path.starts_with(&real))
            || !self.sandboxed.is_empty() && self.sandbox_holds(&real)
    }

    fn sandbox_holds(&self, path: &Path) -> bool {
        let Ok(meta) = fs::symlink_metadata(path) else { return false };
        self.sandboxed.contains(&(meta.dev(), meta.ino()))
            || meta.is_dir() && fs::read_dir(path).into_iter().flatten().flatten().any(|e| self.sandbox_holds(&e.path()))
    }

    fn look(&mut self) {
        *self = InUse { seen: Some(Instant::now()), ..Default::default() };
        // A disk or a folder that is mounted inside an item must never be emptied with it.
        self.paths.extend(mounts::all().into_iter().map(|m| m.at));
        let here = fs::read_link("/proc/self/ns/mnt").ok();
        for process in fs::read_dir("/proc").into_iter().flatten().flatten().map(|e| e.path()) {
            let Ok(view) = fs::read_link(process.join("ns/mnt")) else { continue };
            let files = fs::read_dir(process.join("fd")).into_iter().flatten().flatten().map(|e| e.path());
            let open = files.chain(["cwd", "exe"].map(|name| process.join(name)));
            if Some(view) != here {
                let of_disk = |m: &Metadata| m.is_file() || m.is_dir();
                self.sandboxed.extend(open.filter_map(|f| fs::metadata(f).ok()).filter(of_disk).map(|m| (m.dev(), m.ino())));
                continue;
            }
            self.paths.extend(open.filter_map(|f| fs::read_link(f).ok()).filter(|p| p.is_absolute()));
            let maps = fs::read(process.join("maps")).unwrap_or_default();
            let mapped = String::from_utf8_lossy(&maps);
            let mapped = mapped.lines().filter_map(|line| line.find('/').map(|at| &line[at..]));
            self.paths.extend(mapped.filter(|p| !p.starts_with("/usr/")).map(PathBuf::from));
        }
    }
}

/// Low CPU and disk priority for this thread: nobody should notice it on an old machine.
pub fn stay_in_background() {
    const THIS_THREAD: i32 = 0;
    const PROCESS: i32 = 1;
    const WHEN_IDLE: i32 = 3 << 13;
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, THIS_THREAD as _, 19);
        libc::syscall(libc::SYS_ioprio_set, PROCESS, THIS_THREAD, WHEN_IDLE);
    }
}

/// Starts it, and waits for its end on a thread: until somebody does, a dead process stays in the list.
pub fn start(command: &mut Command) {
    if let Ok(mut child) = command.stdin(Stdio::null()).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

pub fn open_folder(path: &Path) {
    start(Command::new("xdg-open").arg(path));
}

/// The fonts of the system, regular and semibold.
pub fn fonts() -> [Option<Vec<u8>>; 2] {
    ["sans-serif", "sans-serif:semibold"].map(|name| {
        let found = Command::new("fc-match").args(["-f", "%{file}", name]).output().ok()?;
        // The library for text takes one font per file.
        let file = String::from_utf8(found.stdout).ok().filter(|f| f.ends_with(".ttf") || f.ends_with(".otf"))?;
        fs::read(file).ok()
    })
}

fn config(file: &str) -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| ".".into()).join(file)
}

/// KDE writes its colours down, but not while they are the ones it comes with, and those are light.
pub fn taskbar_is_light() -> bool {
    is_light(&fs::read_to_string(config("kdeglobals")).unwrap_or_default())
}

fn is_light(settings: &str) -> bool {
    let window = settings.lines().skip_while(|line| line.trim() != "[Colors:Window]").skip(1);
    let color = window.take_while(|line| !line.starts_with('[')).find_map(|line| line.strip_prefix("BackgroundNormal="));
    let sum = color.map(|c| c.split(',').filter_map(|part| part.trim().parse::<u32>().ok()).sum::<u32>());
    sum.is_none_or(|sum| sum > 3 * 128)
}

/// What the desktop starts at sign-in, as System Settings shows it under "Autostart".
pub fn starts_by_itself() -> bool {
    // System Settings does not delete an entry that is switched off there, but hides it.
    fs::read_to_string(config("autostart/clean-sweep.desktop")).is_ok_and(|text| !text.lines().any(|l| l.trim() == "Hidden=true"))
}

pub fn set_starts_by_itself(on: bool) -> io::Result<()> {
    let file = config("autostart/clean-sweep.desktop");
    if !on {
        return fs::remove_file(file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    }
    let exe = env::current_exe()?;
    fs::create_dir_all(config("autostart"))?;
    fs::write(file, format!("[Desktop Entry]\nType=Application\nName=Clean Sweep\nIcon=clean-sweep\nExec=\"{}\" --tray\n", exe.display()))
}

/// True for the first process to ask under this name; it stays the holder until it exits.
pub fn only_instance(name: &str) -> bool {
    let folder = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
    let Ok(file) = fs::File::create(folder.join(format!("clean-sweep-{name}.lock"))) else { return true };
    let first = file.try_lock().is_ok();
    std::mem::forget(file); // The lock goes with the process.
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert!(is_light("") && is_light("[Colors:Window]\nBackgroundNormal=239,240,241\n"));
        assert!(!is_light("[Colors:View]\nBackgroundNormal=255,255,255\n[Colors:Window]\nBackgroundNormal=32,35,38\n"));
    }

    #[test]
    fn disks() {
        assert_eq!(drive_of("/usr/*/x").as_deref(), Some("/"));
        let (free, total) = drive_space("/").unwrap();
        assert!(free < total && total > 1 << 30);
    }
}
