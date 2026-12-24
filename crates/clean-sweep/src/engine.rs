//! Measuring and wiping. Both use the same `plan`, so what is shown is what gets deleted.
//!
//! Work happens per *item*: a direct child of a listed folder. An item is either wiped whole or left
//! whole, never half-deleted under a running program:
//!   * too recent - something inside it changed within the entry's min_age_days
//!   * in use - Windows will not rename a folder while a program has a file open inside it,
//!     so each folder is renamed first and skipped if that fails

use crate::guard::Guard;
use crate::paths::{norm_path, resolve};
use crate::store::Entry;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

const REPARSE_POINT: u32 = 0x400;

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub is_dir: bool,
    pub tree: Tree,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub bytes: u64,
    pub files: u64,
    pub newest: SystemTime,
    /// Documents, photos, archives of mail or passwords: a hint that this may not be junk.
    pub personal: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Measure {
    /// What a clean would remove now, if nothing is in use.
    pub ready_bytes: u64,
    pub ready_files: u64,
    /// Held back by the age rule.
    pub recent_bytes: u64,
    /// Real locations the listed path matches today.
    pub locations: usize,
    pub personal_files: u64,
    /// Set when a guardrail or an unreadable path stops this entry.
    pub blocked: Option<String>,
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct Wiped {
    pub freed_bytes: u64,
    pub freed_files: u64,
    pub in_use_bytes: u64,
    pub in_use_items: u64,
    pub recent_bytes: u64,
    pub cancelled: bool,
    pub blocked: Option<String>,
}

pub struct Plan {
    pub locations: Vec<PathBuf>,
    pub ready: Vec<Item>,
    pub recent: Vec<Item>,
}

/// Resolve the entry, apply the guard to every real location, and sort its items by the age rule.
pub fn plan(entry: &Entry, guard: &Guard) -> Result<Plan, String> {
    let locations = resolve(&entry.path)?;
    let cutoff = SystemTime::now() - Duration::from_secs(entry.min_age_days as u64 * 86_400);
    let mut plan = Plan { locations: vec![], ready: vec![], recent: vec![] };
    for loc in locations {
        guard.check(&loc)?;
        let items = if loc.is_dir() {
            let rd = fs::read_dir(&loc).map_err(|e| format!("cannot read {}: {e}", loc.display()))?;
            rd.flatten().filter_map(|e| item(e.path(), e.metadata().ok()?)).collect()
        } else {
            let meta = fs::symlink_metadata(&loc).map_err(|e| format!("cannot read {}: {e}", loc.display()))?;
            Vec::from_iter(item(loc.clone(), meta))
        };
        for i in items {
            if entry.min_age_days > 0 && i.tree.newest > cutoff { plan.recent.push(i) } else { plan.ready.push(i) }
        }
        plan.locations.push(loc);
    }
    Ok(plan)
}

/// None for links and junctions: their contents live somewhere else and are not ours to count or touch.
fn item(path: PathBuf, meta: fs::Metadata) -> Option<Item> {
    if meta.file_attributes() & REPARSE_POINT != 0 {
        return None;
    }
    let is_dir = meta.is_dir();
    let mut tree = Tree { bytes: 0, files: 0, newest: newest(&meta), personal: 0 };
    if is_dir {
        walk(&path, &mut tree);
    } else {
        add_file(&path, &meta, &mut tree);
    }
    Some(Item { path, is_dir, tree })
}

fn newest(m: &fs::Metadata) -> SystemTime {
    // Unpacked files keep an old "modified" date, so the creation date counts too.
    let t = |r: io::Result<SystemTime>| r.unwrap_or_else(|_| SystemTime::now());
    t(m.modified()).max(t(m.created()))
}

fn add_file(path: &Path, meta: &fs::Metadata, t: &mut Tree) {
    const PERSONAL: &[&str] = &[
        "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "pdf", "jpg", "jpeg", "heic", "raw", "mp4", "mov", "psd", "pst", "kdbx", "vhdx", "vmdk",
    ];
    t.bytes += meta.len();
    t.files += 1;
    t.newest = t.newest.max(newest(meta));
    if path.extension().is_some_and(|e| PERSONAL.contains(&e.to_string_lossy().to_lowercase().as_str())) {
        t.personal += 1;
    }
}

fn walk(dir: &Path, t: &mut Tree) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & REPARSE_POINT != 0 {
            continue;
        }
        if m.is_dir() {
            t.newest = t.newest.max(newest(&m));
            walk(&e.path(), t);
        } else {
            add_file(&e.path(), &m, t);
        }
    }
}

pub fn measure(entry: &Entry, guard: &Guard) -> Measure {
    match plan(entry, guard) {
        Err(e) => Measure { blocked: Some(e), ..Default::default() },
        Ok(p) => Measure {
            ready_bytes: p.ready.iter().map(|i| i.tree.bytes).sum(),
            ready_files: p.ready.iter().map(|i| i.tree.files).sum(),
            recent_bytes: p.recent.iter().map(|i| i.tree.bytes).sum(),
            personal_files: p.ready.iter().chain(&p.recent).map(|i| i.tree.personal).sum(),
            locations: p.locations.len(),
            blocked: None,
        },
    }
}

/// Permanently delete what `plan` marks ready. `progress` receives the bytes freed so far for this entry.
pub fn wipe(entry: &Entry, guard: &Guard, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Wiped {
    let mut out = Wiped::default();
    if entry.tldr.trim().is_empty() {
        out.blocked = Some("this entry has no tl;dr saying why it is safe".into());
        return out;
    }
    let plan = match plan(entry, guard) {
        Ok(p) => p,
        Err(e) => {
            out.blocked = Some(e);
            return out;
        }
    };
    out.recent_bytes = plan.recent.iter().map(|i| i.tree.bytes).sum();
    for (n, it) in plan.ready.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            break;
        }
        let left = if it.is_dir { remove_folder(&it.path, n) } else { remove_file(&it.path).err().map(|_| it.tree) };
        let (left_bytes, left_files) = left.map_or((0, 0), |t| (t.bytes, t.files));
        out.freed_bytes += it.tree.bytes.saturating_sub(left_bytes);
        out.freed_files += it.tree.files.saturating_sub(left_files);
        out.in_use_bytes += left_bytes;
        out.in_use_items += left.is_some() as u64;
        progress(out.freed_bytes);
    }
    out
}

/// Returns what could not be removed, or None when the folder is gone.
fn remove_folder(path: &Path, n: usize) -> Option<Tree> {
    let remaining = |p: &Path| {
        let mut t = Tree { bytes: 0, files: 0, newest: SystemTime::UNIX_EPOCH, personal: 0 };
        walk(p, &mut t);
        t
    };
    let parked = path.with_file_name(format!("~sweep-{}-{n}", std::process::id()));
    if fs::rename(path, &parked).is_err() {
        return path.exists().then(|| remaining(path));
    }
    // std's remove_dir_all removes links without following them.
    if fs::remove_dir_all(&parked).is_ok() {
        return None;
    }
    remove_tree(&parked);
    if !parked.exists() {
        return None;
    }
    // Some files resisted (permissions, for example). Put the folder back under its own name.
    let back = if fs::rename(&parked, path).is_ok() { path } else { &parked };
    Some(remaining(back))
}

/// Removes whatever it can, carrying on past failures.
fn remove_tree(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & REPARSE_POINT != 0 {
            continue;
        }
        if m.is_dir() { remove_tree(&e.path()) } else { let _ = remove_file(&e.path()); }
    }
    let _ = fs::remove_dir(dir);
}

fn remove_file(p: &Path) -> io::Result<()> {
    fs::remove_file(p).or_else(|e| {
        let mut perm = fs::metadata(p)?.permissions();
        if !perm.readonly() {
            return Err(e);
        }
        #[allow(clippy::permissions_set_readonly_false)] // Windows only: clears the read-only flag
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
        fs::remove_file(p)
    })
}

/// An existing entry that covers the same ground, so nothing is counted or listed twice.
pub fn overlap<'a>(path: &str, others: impl Iterator<Item = &'a Entry>) -> Option<&'a Entry> {
    use crate::paths::{expand_env, norm, within};
    let mine: Vec<String> = resolve(path).unwrap_or_default().iter().map(|p| norm_path(p)).collect();
    let literal = norm(&expand_env(path).unwrap_or_default());
    let mut others = others;
    others.find(|e| {
        let theirs: Vec<String> = resolve(&e.path).unwrap_or_default().iter().map(|p| norm_path(p)).collect();
        let their_literal = norm(&expand_env(&e.path).unwrap_or_default());
        within(&literal, &their_literal) || within(&their_literal, &literal)
            || mine.iter().any(|a| theirs.iter().any(|b| within(a, b) || within(b, a)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;
    use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};

    fn sandbox(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("clean-sweep-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(p: &Path, bytes: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![1; bytes]).unwrap();
    }
    fn age(p: &Path, days: u64) {
        let t = SystemTime::now() - Duration::from_secs(days * 86_400);
        // FILE_FLAG_BACKUP_SEMANTICS lets a folder be opened too.
        let f = fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(p).unwrap();
        f.set_times(FileTimes::new().set_modified(t).set_created(t)).unwrap();
    }
    fn entry(p: &Path, days: u32) -> Entry {
        Entry {
            id: "t".into(), name: "t".into(), path: p.display().to_string(), tldr: "test data".into(), min_age_days: days,
            enabled: true, added_by: "test".into(), added: String::new(),
        }
    }
    fn run(e: &Entry) -> Wiped {
        wipe(e, &Guard::system(), &AtomicBool::new(false), |_| {})
    }

    #[test]
    fn empties_the_folder_but_keeps_it() {
        let d = sandbox("empty");
        put(&d.join("a.tmp"), 100);
        put(&d.join(r"sub\deep\b.tmp"), 200);
        let ro = d.join(r"sub\readonly.tmp");
        put(&ro, 50);
        let mut perm = fs::metadata(&ro).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&ro, perm).unwrap();
        let m = measure(&entry(&d, 0), &Guard::system());
        assert_eq!((m.ready_bytes, m.ready_files), (350, 3));
        let w = run(&entry(&d, 0));
        assert_eq!((w.freed_bytes, w.freed_files, w.in_use_items), (350, 3, 0));
        assert!(d.exists() && fs::read_dir(&d).unwrap().next().is_none());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_recent_file_protects_its_whole_item() {
        let d = sandbox("age");
        for f in [r"old\x", r"mixed\old", r"mixed\new"] { put(&d.join(f), 10) }
        for f in [r"old\x", "old", r"mixed\old", "mixed"] { age(&d.join(f), 10) }
        let w = run(&entry(&d, 7));
        assert_eq!((w.freed_bytes, w.recent_bytes), (10, 20));
        assert!(!d.join("old").exists() && d.join(r"mixed\old").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_folder_in_use_is_left_whole() {
        // Both the strict sharing mode and the most permissive one (read|write|delete).
        for share in [0, 7] {
            let d = sandbox(&format!("busy{share}"));
            put(&d.join(r"app\open.db"), 10);
            put(&d.join(r"app\sub\other"), 10);
            put(&d.join("free"), 5);
            let held = fs::OpenOptions::new().read(true).share_mode(share).open(d.join(r"app\open.db")).unwrap();
            let w = run(&entry(&d, 0));
            assert_eq!((w.freed_bytes, w.in_use_bytes, w.in_use_items), (5, 20, 1), "share {share}");
            assert!(d.join(r"app\open.db").exists() && d.join(r"app\sub\other").exists());
            drop(held);
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn junctions_are_never_followed() {
        let (d, precious) = (sandbox("link"), sandbox("precious"));
        put(&precious.join("thesis"), 10);
        put(&d.join(r"item\junk"), 10);
        for link in [d.join("top"), d.join(r"item\inner")] {
            let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&precious).output().unwrap();
            assert!(ok.status.success());
        }
        let w = run(&entry(&d, 0));
        assert_eq!(w.freed_bytes, 10);
        assert!(precious.join("thesis").exists());
        fs::remove_dir(d.join("top")).unwrap();
        fs::remove_dir_all(d).unwrap();
        fs::remove_dir_all(precious).unwrap();
    }

    #[test]
    fn a_junction_to_a_protected_place_is_refused() {
        // The protected place is a throwaway folder: tests must never aim the wiper at real data.
        let (d, sealed) = (sandbox("trap"), sandbox("sealed"));
        put(&sealed.join("keep"), 10);
        let link = d.join("cache");
        std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&sealed).output().unwrap();
        assert!(link.exists());
        let guard = Guard::system().sealing(&sealed);
        assert!(plan(&entry(&link, 0), &guard).is_err());
        assert!(sealed.join("keep").exists());
        fs::remove_dir(&link).unwrap();
        fs::remove_dir_all(d).unwrap();
        fs::remove_dir_all(sealed).unwrap();
    }

    #[test]
    fn browser_profiles_are_refused() {
        let d = sandbox("profile");
        put(&d.join("Login Data"), 10);
        assert!(run(&entry(&d, 0)).blocked.unwrap().contains("live profile"));
        assert!(d.join("Login Data").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn overlapping_entries_are_found() {
        let a = entry(Path::new(r"C:\Windows\Temp"), 0);
        assert!(overlap(r"C:\Windows\Temp\sub", [&a].into_iter()).is_some());
        assert!(overlap(r"%SystemRoot%\Temp", [&a].into_iter()).is_some());
        assert!(overlap(r"C:\Windows\Tempest", [&a].into_iter()).is_none());
    }
}
