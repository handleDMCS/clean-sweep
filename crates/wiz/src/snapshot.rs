//! Running WizTree and storing its result.
//!
//! WizTree's own CSV is ~200 MB for a full C: drive. We keep every folder but only files of 1 MB and up
//! (smaller ones are still counted in their folder's totals), then delete the CSV.

use crate::human;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::Command;

const MIN_FILE: u64 = 1 << 20;

#[derive(Serialize)]
pub struct Row {
    /// Folders end with a backslash, as in WizTree's export.
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub folders: u64,
    pub modified: String,
}

impl Row {
    pub fn is_dir(&self) -> bool {
        self.path.ends_with('\\')
    }
    pub fn is_child_of(&self, dir: &str) -> bool {
        self.path.len() > dir.len()
            && self.path.get(..dir.len()).is_some_and(|p| p.eq_ignore_ascii_case(dir))
            && !self.path[dir.len()..].trim_end_matches('\\').contains('\\')
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Meta {
    pub drive: String,
    pub scanned_at: DateTime<Local>,
    pub wiztree: String,
    pub capacity: u64,
    pub free: u64,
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
        format!("[{} scanned {} ({age}) by {}; {} free of {}]{stale}", self.drive,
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
        let drive = drive_of(path)?;
        load(store().join(format!("{}.tsv", &drive[..1])))
            .map_err(|e| format!("no usable snapshot of {drive} ({e}). Run: wiz scan {drive}"))
    }

    pub fn newest() -> Result<Self, String> {
        let m = list().into_iter().max_by_key(|m| m.scanned_at).ok_or("no snapshots yet. Run: wiz scan C:")?;
        Self::for_path(&m.drive)
    }
}

fn store() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("wiz")
}

fn drive_of(path: &str) -> Result<String, String> {
    let b = path.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        Ok(path[..2].to_uppercase())
    } else {
        Err(format!("{path} does not start with a drive letter such as C:"))
    }
}

pub fn folder_key(path: &str) -> Result<String, String> {
    drive_of(path)?;
    Ok(format!("{}\\", path.replace('/', "\\").trim_end_matches('\\')))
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

fn wiztree_exe() -> Result<PathBuf, String> {
    let mut tried = vec![];
    if let Some(p) = std::env::var_os("WIZTREE_EXE") {
        tried.push(PathBuf::from(p));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(p) = std::env::var_os(var) {
            tried.push(PathBuf::from(p).join("WizTree").join("WizTree64.exe"));
        }
    }
    tried.iter().find(|p| p.is_file()).cloned()
        .ok_or_else(|| format!("WizTree64.exe not found. Run install.ps1 -InstallWizTree, or set WIZTREE_EXE to the path of your copy. Tried: {tried:?}"))
}

pub fn scan(drive: &str) -> Result<Snapshot, String> {
    let bare = drive.trim_end_matches(['\\', '/']);
    if bare.len() != 2 {
        return Err(format!("{drive} is not a drive. Scan the whole drive, then use: wiz top <folder>"));
    }
    let drive = drive_of(bare)?;
    let exe = wiztree_exe()?;
    fs::create_dir_all(store()).map_err(|e| e.to_string())?;
    let csv = store().join(format!("raw-{}.csv", std::process::id()));
    let result = scan_into(&drive, &exe, &csv);
    let _ = fs::remove_file(&csv);
    result
}

fn scan_into(drive: &str, exe: &PathBuf, csv: &PathBuf) -> Result<Snapshot, String> {
    // /admin=1 turns on the fast MFT scan; without elevation Windows shows a UAC prompt.
    let status = Command::new(exe)
        .arg(drive)
        .arg(format!("/export={}", csv.display()))
        .args(["/admin=1", "/exportfolders=1", "/exportfiles=1", "/exportUTCTime=1", "/exportdrivecapacity=1"])
        .status()
        .map_err(|e| format!("could not start WizTree: {e}"))?;
    // A non-elevated WizTree relaunches itself and returns early, so wait for a complete file.
    let file = open_when_complete(csv).ok_or_else(|| {
        format!("WizTree ({status}) produced no export. Is {drive} a real drive, and was the admin prompt accepted?")
    })?;

    let mut lines = BufReader::with_capacity(1 << 20, file).lines();
    let mut line = || lines.next().transpose().map_err(|e| format!("reading the export: {e}"));
    let banner = line()?.unwrap_or_default();
    let wiztree = banner.split("Generated by ").nth(1)
        .map(|s| s.split(' ').take(2).collect::<Vec<_>>().join(" ")).unwrap_or_else(|| "WizTree".into());
    let header = line()?.unwrap_or_default();
    if !header.starts_with("File Name,Size,Allocated,Modified,Attributes,Files,Folders") {
        return Err(format!("{wiztree} exports columns wiz does not know, so nothing was saved. Run install.ps1 -InstallWizTree for the tested version. Columns: {header}"));
    }

    let (mut rows, mut capacity, mut free) = (vec![], 0, 0);
    while let Some(l) = line()? {
        // "path",size,allocated,modified,attributes,files,folders[,capacity,free,...on the first row]
        let Some((path, rest)) = l.strip_prefix('"').and_then(|l| l.split_once("\",")) else { continue };
        let f: Vec<&str> = rest.split(',').collect();
        if f.len() < 6 {
            continue;
        }
        let num = |i: usize| f.get(i).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        if rows.is_empty() {
            (capacity, free) = (num(6), num(7));
        }
        if path.ends_with('\\') || num(1) >= MIN_FILE {
            rows.push(Row { path: path.into(), bytes: num(1), files: num(4), folders: num(5), modified: f[2].into() });
        }
    }
    if rows.is_empty() {
        return Err("WizTree's export was empty".into());
    }

    let meta = Meta { drive: drive.into(), scanned_at: Local::now(), wiztree, capacity, free };
    let dest = store().join(format!("{}.tsv", &drive[..1]));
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

/// The export is complete once its size is non-zero and has stopped changing. Gives up after two minutes.
fn open_when_complete(csv: &PathBuf) -> Option<File> {
    let (mut last, mut steady) = (0, 0);
    for _ in 0..240 {
        let len = fs::metadata(csv).map(|m| m.len()).unwrap_or(0);
        steady = if len > 0 && len == last { steady + 1 } else { 0 };
        if steady >= 2 {
            return File::open(csv).ok();
        }
        last = len;
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    None
}
