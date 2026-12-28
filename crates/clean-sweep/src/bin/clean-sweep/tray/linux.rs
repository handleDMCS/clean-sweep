//! The icon in the tray of a Linux desktop, which asks for it over D-Bus.

use super::{Look, Watch, clean_now};
use crate::start_self;
use clean_sweep::icon;
use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

enum Event {
    Check,
    Quit,
}

pub fn run() {
    let (send, events) = channel();
    let mut watch = Watch::default();
    let mut look = watch.look(false);
    // At sign-in the panel can come later than this program.
    let tray = match (Icon { send, look: look.clone() }).assume_sni_available(true).spawn() {
        Ok(tray) => tray,
        Err(e) => return eprintln!("Clean Sweep: no tray icon: {e}"),
    };
    loop {
        let force = match events.recv_timeout(Duration::from_secs(2)) {
            Ok(Event::Check) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Ok(Event::Quit) | Err(RecvTimeoutError::Disconnected) => break,
        };
        let new = watch.look(force);
        if new != look {
            look = new.clone();
            tray.update(|icon| icon.look = new);
        }
    }
    tray.shutdown().wait();
}

struct Icon {
    send: Sender<Event>,
    look: Look,
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "clean-sweep".into()
    }

    fn title(&self) -> String {
        "Clean Sweep".into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.look.tip.clone(), ..Default::default() }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let picture = |size: u32| {
            let data = icon::tray(size, self.look.light, self.look.alert).rgba.chunks(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
            ksni::Icon { width: size as i32, height: size as i32, data }
        };
        [16, 22, 32, 48].map(picture).into()
    }

    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        start_self(&[]);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let item = |label: &str, enabled: bool, act: fn(&mut Self)| -> ksni::MenuItem<Self> {
            StandardItem { label: label.into(), enabled, activate: Box::new(move |icon: &mut Self, _| act(icon)), ..Default::default() }.into()
        };
        vec![
            item("Open Clean Sweep", true, |_| start_self(&[])),
            item(&self.look.clean, self.look.can_clean, |_| clean_now()),
            item("Check again", true, |icon| drop(icon.send.send(Event::Check))),
            ksni::MenuItem::Separator,
            item("Quit", true, |icon| drop(icon.send.send(Event::Quit))),
        ]
    }
}
