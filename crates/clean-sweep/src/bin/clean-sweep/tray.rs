//! The tray icon: measures now and then, and shows a red light when the junk passes the limit.

use crate::{clean_request, start_self};
use clean_sweep::store::{self, Config, State};
use clean_sweep::{human, icon, job, system};
use chrono::Local;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, GetSystemMetrics, MSG, SM_CXSMICON, SetTimer, TranslateMessage,
};

pub fn run() {
    if !system::only_instance("tray") {
        return;
    }
    let menu = Menu::new();
    let open = MenuItem::new("Open Clean Sweep", true, None);
    let clean = MenuItem::new("Clean now", false, None);
    let check = MenuItem::new("Check again", true, None);
    let quit = MenuItem::new("Quit", true, None);
    menu.append_items(&[&open, &clean, &check, &PredefinedMenuItem::separator(), &quit]).expect("tray menu");

    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
    let draw = |light: bool, alert: bool| {
        let i = icon::tray(size, light, alert);
        Icon::from_rgba(i.rgba, size, size).expect("tray image")
    };
    let mut look = (system::taskbar_is_light(), false);
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Clean Sweep")
        .with_icon(draw(look.0, look.1))
        .build()
        .expect("tray icon");

    let busy = Arc::new(AtomicBool::new(false));
    let mut seen: Option<(SystemTime, SystemTime)> = None;
    let mut cfg = Config::default();
    let mut state = State::default();
    let mut measured_for: Option<Config> = None;

    unsafe { SetTimer(std::ptr::null_mut(), 0, 1500, None) };
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let mut force = false;
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == open.id() {
                start_self(&[]);
            } else if e.id == clean.id() {
                let _ = std::fs::write(clean_request(), "");
                start_self(&[]);
            } else if e.id == check.id() {
                force = true;
            } else if e.id == quit.id() {
                return;
            }
        }
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                start_self(&[]);
            }
        }

        // Files changed on disk: an agent edited the list, or someone cleaned or measured.
        let stamp = |p| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let now = (stamp(store::config_file()), stamp(store::state_file()));
        if seen != Some(now) {
            seen = Some(now);
            // A half-edited or damaged file: keep showing the last good one.
            if let Ok(c) = store::load_config() { cfg = c }
            state = store::load_state();
        }

        let due = state.measured_at.is_none_or(|t| (Local::now() - t).num_minutes() >= cfg.check_every_minutes.max(5) as i64);
        // On start, trust a recent measurement; after that, re-measure when the paths themselves change.
        let paths_changed = measured_for.as_ref().is_some_and(|m| !same_paths(m, &cfg));
        if (force || due || paths_changed) && !busy.swap(true, Ordering::SeqCst) {
            measured_for = Some(cfg.clone());
            let (cfg, busy) = (cfg.clone(), busy.clone());
            std::thread::spawn(move || {
                // Low CPU and disk priority: nobody should notice this on an old machine.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
                let _ = job::measure(&cfg, |_, _| {});
                busy.store(false, Ordering::SeqCst);
            });
        }
        measured_for.get_or_insert_with(|| cfg.clone());

        let ready = cfg.ready(&state);
        let new_look = (system::taskbar_is_light(), ready >= cfg.alert_bytes());
        if new_look != look {
            look = new_look;
            let _ = tray.set_icon(Some(draw(look.0, look.1)));
        }
        let tip = if look.1 {
            format!("Clean Sweep: {} to clean, over your {} GB limit", human(ready), cfg.alert_gb)
        } else {
            format!("Clean Sweep: {} to clean (light turns red at {} GB)", human(ready), cfg.alert_gb)
        };
        let label = if ready > 0 { format!("Clean now ({})", human(ready)) } else { "Nothing to clean".into() };
        if clean.text() != label {
            clean.set_text(label);
            clean.set_enabled(ready > 0);
        }
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn same_paths(a: &Config, b: &Config) -> bool {
    a.entries.len() == b.entries.len()
        && a.entries.iter().zip(&b.entries).all(|(x, y)| x.id == y.id && x.path == y.path && x.min_age_days == y.min_age_days)
}
