//! The icon next to the clock of Windows.

use super::{Watch, clean_now};
use crate::start_self;
use clean_sweep::icon;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, GetSystemMetrics, MSG, SM_CXSMICON, SetTimer, TranslateMessage,
};

pub fn run() {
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
    let mut watch = Watch::default();
    let mut look = watch.look(false);
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Clean Sweep")
        .with_icon(draw(look.light, look.alert))
        .build()
        .expect("tray icon");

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
                clean_now();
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

        let new = watch.look(force);
        if (new.light, new.alert) != (look.light, look.alert) {
            let _ = tray.set_icon(Some(draw(new.light, new.alert)));
        }
        if clean.text() != new.clean {
            clean.set_text(&new.clean);
            clean.set_enabled(new.can_clean);
        }
        let _ = tray.set_tooltip(Some(&new.tip));
        look = new;
    }
}
