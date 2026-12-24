//! The two long jobs, measuring and cleaning, shared by every front end.

use crate::engine::{self, Measure, Wiped};
use crate::guard::Guard;
use crate::paths::expand_env;
use crate::store::{self, CleanRecord, Config};
use chrono::Local;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

pub enum Step<'a> {
    Start(&'a str),
    /// Bytes freed so far across all entries.
    Freed(u64),
    Done(&'a str, Wiped),
}

/// Measure every entry and save the result for the dashboard and the tray.
pub fn measure(cfg: &Config, mut on: impl FnMut(&str, &Measure)) -> Result<(), String> {
    let guard = Guard::system();
    let mut all = BTreeMap::new();
    for e in &cfg.entries {
        let m = engine::measure(e, &guard);
        on(&e.id, &m);
        all.insert(e.id.clone(), m);
    }
    store::update_state(|s| {
        s.measures = all;
        s.measured_at = Some(Local::now());
    })
}

/// Wipe every enabled entry, log it, then measure again so all displays are truthful.
pub fn clean(cfg: &Config, cancel: &AtomicBool, mut on: impl FnMut(Step)) -> Result<CleanRecord, String> {
    let _lock = store::wipe_lock()?.ok_or("another clean is already running")?;
    let guard = Guard::system();
    let mut rec = CleanRecord { at: Local::now(), freed_bytes: 0, by_entry: BTreeMap::new() };
    for e in cfg.entries.iter().filter(|e| e.enabled) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        on(Step::Start(&e.id));
        let before = rec.freed_bytes;
        let w = engine::wipe(e, &guard, cancel, |b| on(Step::Freed(before + b)));
        rec.freed_bytes += w.freed_bytes;
        rec.by_entry.insert(e.id.clone(), w.freed_bytes);
        on(Step::Done(&e.id, w));
    }
    store::record_clean(rec.clone())?;
    measure(cfg, |_, _| {})?;
    Ok(rec)
}

/// Drives the listed paths live on, such as ["C:"].
pub fn drives(cfg: &Config) -> Vec<String> {
    let set: BTreeSet<String> = cfg.entries.iter()
        .filter_map(|e| expand_env(&e.path).ok()?.get(..2).map(str::to_uppercase))
        .filter(|d| d.ends_with(':'))
        .collect();
    if set.is_empty() { vec!["C:".into()] } else { set.into_iter().collect() }
}
