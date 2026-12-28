//! The mounted file systems. wiz includes this file too, so it must not use the rest of the crate.
#![allow(dead_code)] // Each of the two uses a part of it.

use std::path::{Path, PathBuf};

pub struct Mount {
    /// Where it is in the tree of folders.
    pub at: PathBuf,
    /// Which folder of the disk is shown there: a subvolume, or one that is mounted a second time.
    pub root: PathBuf,
    /// The disk, such as /dev/sda2, or a word such as "tmpfs".
    pub source: String,
}

pub fn all() -> Vec<Mount> {
    parse(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}

fn parse(text: &str) -> Vec<Mount> {
    let mount = |line: &str| {
        let (left, right) = line.split_once(" - ")?;
        let mut left = left.split(' ').skip(3);
        let (root, at) = (plain(left.next()?), plain(left.next()?));
        Some(Mount { at, root, source: right.split(' ').nth(1)?.to_string() })
    };
    text.lines().filter_map(mount).collect()
}

/// Blanks and the like are written as \040.
fn plain(field: &str) -> PathBuf {
    let mut parts = field.split('\\');
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        match part.get(..3).and_then(|code| u8::from_str_radix(code, 8).ok()) {
            Some(byte) => out = out + &char::from(byte).to_string() + &part[3..],
            None => out = out + "\\" + part,
        }
    }
    out.into()
}

/// The one that shows this path. What was mounted later covers what was there before.
pub fn of<'a>(all: &'a [Mount], path: &Path) -> Option<&'a Mount> {
    all.iter().filter(|m| path.starts_with(&m.at)).max_by_key(|m| m.at.components().count())
}

/// One disk can be at several places, as / and /home often are. The shortest one names it.
pub fn disk<'a>(all: &'a [Mount], mount: &'a Mount) -> &'a Path {
    let same = all.iter().filter(|m| mount.source.starts_with('/') && m.source == mount.source);
    same.map(|m| m.at.as_path()).min_by_key(|at| at.components().count()).unwrap_or(&mount.at)
}

/// True for a folder that is mounted a second time: what is in it has been seen elsewhere.
pub fn is_copy(all: &[Mount], mount: &Mount) -> bool {
    let others = all.iter().filter(|m| m.source == mount.source && m.at != mount.at);
    others.into_iter().any(|m| mount.root.starts_with(&m.root) && (mount.root != m.root || m.at < mount.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_disk_of_a_path() {
        let all = parse(
            "40 1 0:35 /@ / rw,noatime shared:1 - btrfs /dev/sdb4 rw,subvol=/@\n\
             63 40 0:35 /@home /home rw shared:158 - btrfs /dev/sdb4 rw,subvol=/@home\n\
             70 40 0:35 /@home/me/work /srv/work rw - btrfs /dev/sdb4 rw\n\
             90 40 0:60 / /tmp rw - tmpfs tmpfs rw\n\
             300 52 8:17 / /run/media/me/My\\040Disk rw - ntfs3 /dev/sdb1 rw\n",
        );
        let disk = |path: &str| disk(&all, of(&all, Path::new(path)).unwrap()).to_str().unwrap().to_string();
        assert_eq!(disk("/home/me/.cache"), "/");
        assert_eq!(disk("/tmp/x"), "/tmp");
        assert_eq!(disk("/tmpfile"), "/");
        assert_eq!(disk("/run/media/me/My Disk/x"), "/run/media/me/My Disk");
        let copies: Vec<bool> = all.iter().map(|m| is_copy(&all, m)).collect();
        assert_eq!(copies, [false, false, true, false, false]);
    }
}
