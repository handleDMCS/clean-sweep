//! The path list, settings, last measurements and wipe history, all in %APPDATA%\CleanSweep, on Linux in
//! ~/.config/clean-sweep.

use crate::engine::Measure;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// May contain %VARS%, on Linux $VARS and ~, and wildcards. A folder is emptied, never removed itself.
    pub path: String,
    /// Why this is safe to wipe.
    pub tldr: String,
    /// Leave an item alone if anything inside it changed within this many days.
    pub min_age_days: u32,
    pub enabled: bool,
    pub added_by: String,
    pub added: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// The tray light turns red at this many GB ready to clean.
    pub alert_gb: f64,
    pub check_every_minutes: u32,
    pub entries: Vec<Entry>,
}

impl Default for Config {
    fn default() -> Self {
        Config { alert_gb: 5.0, check_every_minutes: 60, entries: vec![] }
    }
}

impl Config {
    pub fn alert_bytes(&self) -> u64 {
        (self.alert_gb * (1u64 << 30) as f64) as u64
    }
    /// Total the Clean button would free, from the last measurement.
    pub fn ready(&self, state: &State) -> u64 {
        self.entries.iter().filter(|e| e.enabled).filter_map(|e| state.measures.get(&e.id)).map(|m| m.ready_bytes).sum()
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct State {
    pub measured_at: Option<DateTime<Local>>,
    pub measures: BTreeMap<String, Measure>,
    pub last_clean: Option<CleanRecord>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CleanRecord {
    pub at: DateTime<Local>,
    pub freed_bytes: u64,
    pub by_entry: BTreeMap<String, u64>,
}

pub fn home() -> PathBuf {
    match std::env::var_os("CLEAN_SWEEP_HOME") {
        Some(p) => p.into(),
        None => dirs::config_dir().unwrap_or_else(|| ".".into()).join(if cfg!(windows) { "CleanSweep" } else { "clean-sweep" }),
    }
}

pub fn config_file() -> PathBuf {
    home().join("config.json")
}
pub fn state_file() -> PathBuf {
    home().join("state.json")
}

fn read<T: DeserializeOwned + Default>(path: PathBuf) -> Result<T, String> {
    match fs::read_to_string(&path) {
        // Tolerate the byte-order mark some Windows editors add.
        Ok(t) => serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{} is damaged: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write<T: Serialize>(path: PathBuf, value: &T) -> Result<(), String> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, &path)).map_err(|e| format!("saving {}: {e}", path.display()))
}

fn lock_file(name: &str) -> Result<File, String> {
    fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    OpenOptions::new().create(true).write(true).truncate(false).open(home().join(name)).map_err(|e| e.to_string())
}

pub fn load_config() -> Result<Config, String> {
    read(config_file())
}
pub fn load_state() -> State {
    read(state_file()).unwrap_or_default()
}

/// Read, change and save under a lock, so the CLI and the dashboard cannot overwrite each other's edits.
pub fn update_config<R>(change: impl FnOnce(&mut Config) -> Result<R, String>) -> Result<R, String> {
    let lock = lock_file("edit.lock")?;
    lock.lock().map_err(|e| e.to_string())?;
    let mut cfg = load_config()?;
    let r = change(&mut cfg)?;
    write(config_file(), &cfg)?;
    Ok(r)
}

pub fn update_state(change: impl FnOnce(&mut State)) -> Result<(), String> {
    let lock = lock_file("edit.lock")?;
    lock.lock().map_err(|e| e.to_string())?;
    let mut st = load_state();
    change(&mut st);
    write(state_file(), &st)
}

/// Held for the length of a wipe. None when another wipe is running.
pub fn wipe_lock() -> Result<Option<File>, String> {
    let f = lock_file("wipe.lock")?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.to_string()),
    }
}

pub fn record_clean(rec: CleanRecord) -> Result<(), String> {
    let line = serde_json::to_string(&rec).map_err(|e| e.to_string())?;
    fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new().create(true).append(true).open(home().join("history.jsonl")).map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())?;
    update_state(|s| s.last_clean = Some(rec))
}
