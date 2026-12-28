//! Reading the whole disk, folder by folder, on several threads. Linux has no table of all files to read instead.

use crate::snapshot::{self, MIN_FILE, Meta, Row, Snapshot, store};
use chrono::{DateTime, Local, Utc};
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

#[path = "../../../clean-sweep/src/system/mounts.rs"]
mod mounts;

pub const DEFAULT: &str = "/";
pub const DEFAULT_FOLDER: &str = "/";
pub const HELP: &str = "Typical use:\n  wiz scan /\n  wiz top ~/.cache --limit 15\n  wiz find '*/Cache' --min 200MB\n  wiz info /var/tmp\n\nSizes are space on disk; 1 GB = 1024 MB. Btrfs may need less than that, because it compresses and shares.";

/// More than there are cores: they mostly wait for the disk.
const THREADS: usize = 8;

pub fn data_folder() -> PathBuf {
    let set = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    set.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache"))).unwrap_or_else(|| ".".into())
}

/// The disk that holds a path, named by the place where it is mounted.
pub fn drive_of(path: &str) -> Result<String, String> {
    if !path.starts_with('/') {
        return Err(format!("{path} is not a full path: it has to start with /"));
    }
    let all = mounts::all();
    let mount = mounts::of(&all, Path::new(path)).ok_or("the list of mounted disks cannot be read")?;
    Ok(mounts::disk(&all, mount).display().to_string())
}

pub fn scan(drive: &str) -> Result<Snapshot, String> {
    let real = fs::canonicalize(drive).map_err(|e| format!("{drive}: {e}"))?;
    let name = drive_of(&real.to_string_lossy())?;
    if Path::new(&name) != real {
        return Err(format!("{drive} is not a disk, but a folder on {name}. Run: wiz scan {name}, then: wiz top {}", real.display()));
    }
    fs::create_dir_all(store()).map_err(|e| e.to_string())?;
    let (rows, unreadable) = read(&real, &mounts::all());
    let (free, capacity) = space(&real);
    let wiz = concat!("wiz ", env!("CARGO_PKG_VERSION")).into();
    snapshot::save(Meta { drive: name, scanned_at: Local::now(), wiztree: wiz, capacity, free, unreadable }, rows)
}

fn space(at: &Path) -> (u64, u64) {
    let path = CString::new(at.as_os_str().as_bytes()).unwrap_or_default();
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statvfs(path.as_ptr(), &mut s) };
    (s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize)
}

/// A folder with what lies directly in it, until `add_up` has added what is further down.
struct Folder {
    path: PathBuf,
    bytes: u64,
    files: u64,
    folders: u64,
    newest: i64,
}

#[derive(Default)]
struct Work {
    waiting: Vec<PathBuf>,
    /// Threads that are reading a folder, and so may find more.
    reading: usize,
    folders: Vec<Folder>,
    big: Vec<Row>,
    unreadable: u64,
}

fn read(start: &Path, all: &[mounts::Mount]) -> (Vec<Row>, u64) {
    // Other disks, /proc and the like, and folders of this disk that are shown a second time.
    let source = mounts::of(all, start).map(|m| &m.source);
    let foreign = |m: &&mounts::Mount| m.at != start && (Some(&m.source) != source || mounts::is_copy(all, m));
    let skip: HashSet<&Path> = all.iter().filter(foreign).map(|m| m.at.as_path()).collect();
    let work = Mutex::new(Work { waiting: vec![start.into()], ..Default::default() });
    let more = Condvar::new();
    // A file with several names takes its space once.
    let linked = Mutex::new(HashSet::new());

    let reader = || {
        let mut now = work.lock().unwrap();
        loop {
            let Some(path) = now.waiting.pop() else {
                if now.reading == 0 {
                    more.notify_all();
                    return;
                }
                now = more.wait(now).unwrap();
                continue;
            };
            now.reading += 1;
            drop(now);
            let mut folder = Folder { path, bytes: 0, files: 0, folders: 0, newest: 0 };
            let (mut inside, mut big) = (vec![], vec![]);
            let entries = fs::read_dir(&folder.path);
            let failed = entries.is_err();
            for entry in entries.into_iter().flatten().flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    if !skip.contains(entry.path().as_path()) {
                        folder.folders += 1;
                        inside.push(entry.path());
                    }
                    continue;
                }
                let again = meta.nlink() > 1 && !linked.lock().unwrap().insert((meta.dev(), meta.ino()));
                let bytes = if again { 0 } else { meta.blocks() * 512 };
                folder.bytes += bytes;
                folder.files += 1;
                folder.newest = folder.newest.max(meta.mtime());
                if bytes >= MIN_FILE {
                    big.push(Row { path: text(&entry.path()), bytes, files: 1, folders: 0, modified: date(meta.mtime()) });
                }
            }
            now = work.lock().unwrap();
            now.reading -= 1;
            now.unreadable += failed as u64;
            now.waiting.append(&mut inside);
            now.big.append(&mut big);
            now.folders.push(folder);
            more.notify_all();
        }
    };
    std::thread::scope(|scope| (0..THREADS).for_each(|_| drop(scope.spawn(reader))));
    let Work { folders, big, unreadable, .. } = work.into_inner().unwrap();
    let mut rows = add_up(folders);
    rows.extend(big);
    (rows, unreadable)
}

/// From the deepest folders up, so that each one is complete before it is added to its parent.
fn add_up(mut folders: Vec<Folder>) -> Vec<Row> {
    folders.sort_by_cached_key(|f| f.path.components().count());
    let places: HashMap<PathBuf, usize> = folders.iter().enumerate().map(|(i, f)| (f.path.clone(), i)).collect();
    for i in (0..folders.len()).rev() {
        let Some(&parent) = folders[i].path.parent().and_then(|p| places.get(p)) else { continue };
        let (bytes, files, inside, newest) = (folders[i].bytes, folders[i].files, folders[i].folders, folders[i].newest);
        let parent = &mut folders[parent];
        parent.bytes += bytes;
        parent.files += files;
        parent.folders += inside;
        parent.newest = parent.newest.max(newest);
    }
    let row = |f: Folder| {
        let path = format!("{}/", text(&f.path).trim_end_matches('/'));
        Row { path, bytes: f.bytes, files: f.files, folders: f.folders, modified: date(f.newest) }
    };
    folders.into_iter().map(row).collect()
}

/// The snapshot has one row per line, with tabs between the columns.
fn text(path: &Path) -> String {
    path.to_string_lossy().replace(['\t', '\n', '\r'], "?")
}

/// As WizTree writes it. Empty for a folder without files.
fn date(seconds: i64) -> String {
    let time = DateTime::<Utc>::from_timestamp(seconds, 0).filter(|_| seconds > 0);
    time.map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_every_file_once() {
        let d = std::env::temp_dir().join(format!("wiz-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::create_dir_all(d.join("empty")).unwrap();
        fs::write(d.join("a/b/big"), vec![1; 3 << 20]).unwrap();
        fs::write(d.join("a/small"), vec![1; 5000]).unwrap();
        fs::hard_link(d.join("a/b/big"), d.join("a/b/again")).unwrap();
        std::os::unix::fs::symlink("/usr", d.join("a/link")).unwrap();
        fs::File::open(d.join("a/b/big")).unwrap().sync_all().unwrap();
        fs::File::open(d.join("a/small")).unwrap().sync_all().unwrap();
        let (rows, unreadable) = read(&d, &mounts::all());
        let row = |name: &str| rows.iter().find(|r| r.path == format!("{}{name}", d.display())).unwrap();
        let top = row("/");
        assert_eq!((top.files, top.folders, unreadable), (4, 3, 0));
        assert!(top.bytes >= 3 << 20 && top.bytes < 4 << 20, "{}", top.bytes);
        assert_eq!((row("/a/").bytes, row("/empty/").bytes), (top.bytes, 0));
        assert_eq!(rows.iter().filter(|r| !r.is_dir()).count(), 1);
        fs::remove_dir_all(d).unwrap();
    }
}
