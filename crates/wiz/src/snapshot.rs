//! Storing the result of a scan, and reading it again. The scan itself is in scan/: WizTree does it on Windows, and wiz
//! itself on Linux.
//!
//! We keep every folder but only files of 1 MB and up (smaller ones are still counted in their folder's totals).

use crate::human;
use crate::scan;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{MAIN_SEPARATOR as SEP, PathBuf};

pub const MIN_FILE: u64 = 1 << 20;

#[derive(Serialize)]
pub struct Row {
    /// Folders end with a backslash, as in WizTree's export, or with a slash on Linux.
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub folders: u64,
    pub modified: String,
}

impl Row {
    pub fn is_dir(&self) -> bool {
        self.path.ends_with(SEP)
    }
    pub fn is_child_of(&self, dir: &str) -> bool {
        self.path.len() > dir.len()
            && self.path.get(..dir.len()).is_some_and(|p| same(p, dir))
            && !self.path[dir.len()..].trim_end_matches(SEP).contains(SEP)
    }
}

/// Windows takes "Temp" and "temp" for the same folder, Linux does not.
pub fn same(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Meta {
    pub drive: String,
    pub scanned_at: DateTime<Local>,
    /// What made the scan: WizTree with its version, or wiz.
    pub wiztree: String,
    pub capacity: u64,
    pub free: u64,
    /// Folders that only root may read. Their size is not in any number.
    #[serde(default)]
    pub unreadable: u64,
}

impl Meta {
    pub fn json(&self) -> serde_json::Value {
        let mut v = json!(self);
        v["age_minutes"] = json!((Local::now() - self.scanned_at).num_minutes());
        v
    }
    pub fn headline(&self) -> String {
        let mins = (Local::now() - self.scanned_at).num_minutes();
        let age = match mins {
            0..=59 => format!("{mins} min ago"),
            60..=2879 => format!("{} h ago", mins / 60),
            _ => format!("{} days ago", mins / 1440),
        };
        let stale = if mins > 1440 { "  ** older than a day, rescan before relying on it **" } else { "" };
        let missing = if self.unreadable > 0 { format!("; without {} folders that only root may read", self.unreadable) } else { String::new() };
        format!("[{} scanned {} ({age}) by {}; {} free of {}{missing}]{stale}", self.drive,
            self.scanned_at.format("%Y-%m-%d %H:%M"), self.wiztree, human(self.free), human(self.capacity))
    }
}

pub struct Snapshot {
    pub meta: Meta,
    pub rows: Vec<Row>,
}

impl Snapshot {
    pub fn meta_json(&self) -> serde_json::Value {
        self.meta.json()
    }
    pub fn headline(&self) -> String {
        self.meta.headline()
    }

    pub fn for_path(path: &str) -> Result<Self, String> {
        let drive = scan::drive_of(path)?;
        load(file_of(&drive))
            .map_err(|e| format!("no usable snapshot of {drive} ({e}). Run: wiz scan {drive}"))
    }

    pub fn newest() -> Result<Self, String> {
        let m = list().into_iter().max_by_key(|m| m.scanned_at).ok_or(format!("no snapshots yet. Run: wiz scan {}", scan::DEFAULT))?;
        Self::for_path(&m.drive)
    }
}

/// %LOCALAPPDATA%\wiz, or ~/.cache/wiz.
pub fn store() -> PathBuf {
    scan::data_folder().join("wiz")
}

/// C.tsv for "C:", root.tsv for "/", mnt-data.tsv for "/mnt/data".
fn file_of(drive: &str) -> PathBuf {
    let name = drive.trim_matches([':', '/']).replace('/', "-");
    store().join(format!("{}.tsv", if name.is_empty() { "root" } else { &name }))
}

pub fn folder_key(path: &str) -> Result<String, String> {
    scan::drive_of(path)?;
    let path = if cfg!(windows) { path.replace('/', "\\") } else { path.to_string() };
    Ok(format!("{}{SEP}", path.trim_end_matches(SEP)))
}

pub fn save(meta: Meta, rows: Vec<Row>) -> Result<Snapshot, String> {
    let dest = file_of(&meta.drive);
    let tmp = dest.with_extension("tmp");
    let save = || -> std::io::Result<()> {
        let mut w = BufWriter::new(File::create(&tmp)?);
        writeln!(w, "{}", serde_json::to_string(&meta)?)?;
        for r in &rows {
            writeln!(w, "{}\t{}\t{}\t{}\t{}", r.path, r.bytes, r.files, r.folders, r.modified)?;
        }
        w.flush()?;
        drop(w);
        fs::rename(&tmp, &dest)
    };
    save().map_err(|e| format!("saving the snapshot: {e}"))?;
    Ok(Snapshot { meta, rows })
}

pub fn list() -> Vec<Meta> {
    let Ok(dir) = fs::read_dir(store()) else { return vec![] };
    dir.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "tsv"))
        .filter_map(|e| {
            let mut line = String::new();
            BufReader::new(File::open(e.path()).ok()?).read_line(&mut line).ok()?;
            serde_json::from_str(&line).ok()
        })
        .collect()
}

fn load(path: PathBuf) -> Result<Snapshot, String> {
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    let meta = serde_json::from_str(lines.next().unwrap_or("")).map_err(|e| e.to_string())?;
    let rows = lines
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some(Row {
                path: f.next()?.into(),
                bytes: f.next()?.parse().ok()?,
                files: f.next()?.parse().ok()?,
                folders: f.next()?.parse().ok()?,
                modified: f.next()?.into(),
            })
        })
        .collect();
    Ok(Snapshot { meta, rows })
}
