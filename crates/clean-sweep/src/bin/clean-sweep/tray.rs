//! The tray icon: measures now and then, and shows a red light when the junk passes the limit.
//! What it says is decided here. How an icon gets into the tray is in tray/.

use crate::{clean_request, start_self};
use chrono::Local;
use clean_sweep::store::{self, Config, State};
use clean_sweep::{human, job, system};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

#[cfg_attr(windows, path = "tray/windows.rs")]
#[cfg_attr(not(windows), path = "tray/linux.rs")]
mod icon;

pub fn run() {
    if system::only_instance("tray") {
        icon::run();
    }
}

fn clean_now() {
    let _ = std::fs::write(clean_request(), "");
    start_self(&[]);
}

/// What the icon shows.
#[derive(Clone, PartialEq)]
struct Look {
    light: bool,
    alert: bool,
    tip: String,
    /// The menu item that cleans.
    clean: String,
    can_clean: bool,
}

#[derive(Default)]
struct Watch {
    busy: Arc<AtomicBool>,
    seen: Option<(SystemTime, SystemTime)>,
    cfg: Config,
    state: State,
    measured_for: Option<Config>,
}

impl Watch {
    /// To be called every second or so. Measures on a thread of its own, when it is time or `force` is set.
    fn look(&mut self, force: bool) -> Look {
        // Files changed on disk: an agent edited the list, or someone cleaned or measured.
        let stamp = |p| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let now = (stamp(store::config_file()), stamp(store::state_file()));
        if self.seen != Some(now) {
            self.seen = Some(now);
            // A half-edited or damaged file: keep showing the last good one.
            if let Ok(c) = store::load_config() { self.cfg = c }
            self.state = store::load_state();
        }

        let cfg = &self.cfg;
        let due = self.state.measured_at.is_none_or(|t| (Local::now() - t).num_minutes() >= cfg.check_every_minutes.max(5) as i64);
        // On start, trust a recent measurement; after that, re-measure when the paths themselves change.
        let paths_changed = self.measured_for.as_ref().is_some_and(|m| !same_paths(m, cfg));
        if (force || due || paths_changed) && !self.busy.swap(true, Ordering::SeqCst) {
            self.measured_for = Some(cfg.clone());
            let (cfg, busy) = (cfg.clone(), self.busy.clone());
            std::thread::spawn(move || {
                system::stay_in_background();
                let _ = job::measure(&cfg, |_, _| {});
                busy.store(false, Ordering::SeqCst);
            });
        }
        self.measured_for.get_or_insert_with(|| cfg.clone());

        let ready = cfg.ready(&self.state);
        let alert = ready >= cfg.alert_bytes();
        Look {
            light: system::taskbar_is_light(),
            alert,
            tip: if alert {
                format!("Clean Sweep: {} to clean, over your {} GB limit", human(ready), cfg.alert_gb)
            } else {
                format!("Clean Sweep: {} to clean (light turns red at {} GB)", human(ready), cfg.alert_gb)
            },
            clean: if ready > 0 { format!("Clean now ({})", human(ready)) } else { "Nothing to clean".into() },
            can_clean: ready > 0,
        }
    }
}

fn same_paths(a: &Config, b: &Config) -> bool {
    a.entries.len() == b.entries.len()
        && a.entries.iter().zip(&b.entries).all(|(x, y)| x.id == y.id && x.path == y.path && x.min_age_days == y.min_age_days)
}
