//! The dashboard window.

use crate::editor::{Editor, Outcome};
use crate::{clean_request, start_self};
use chrono::Local;
use clean_sweep::engine::{Measure, Wiped};
use clean_sweep::job::{self, Step};
use clean_sweep::store::{self, CleanRecord, Config, Entry, State};
use clean_sweep::{edit, human, icon, paths, system};
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Layout, Margin, RichText, Sense, Stroke, Vec2,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

const TITLE: &str = "Clean Sweep";

pub fn run() {
    if !system::only_instance("dashboard") && !take_over() {
        return;
    }
    // Exits at once if the tray icon is already there.
    start_self(&["--tray"]);

    let i = icon::app(64);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 660.0])
            .with_min_inner_size([620.0, 420.0])
            .with_app_id("clean-sweep") // On Linux, the name of the menu entry with the icon.
            .with_icon(egui::IconData { rgba: i.rgba, width: i.size, height: i.size }),
        centered: true,
        ..Default::default()
    };
    let _ = eframe::run_native(TITLE, options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))));
}

/// The window is open already: bring it to the front.
#[cfg(windows)]
fn take_over() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow};
    unsafe {
        let w = FindWindowW(std::ptr::null(), system::wide(TITLE).as_ptr());
        if !w.is_null() {
            ShowWindow(w, SW_RESTORE);
            SetForegroundWindow(w);
        }
    }
    false
}

/// The window is open already, but Wayland lets no program raise the window of another one. So the open one closes when it
/// has nothing to do, and this one comes in its place. True when that has happened.
#[cfg(not(windows))]
fn take_over() -> bool {
    let _ = std::fs::write(show_request(), "");
    let gave_way = (0..30).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        system::only_instance("dashboard")
    });
    let _ = std::fs::remove_file(show_request());
    gave_way
}

/// Written by a second window, and read by the first.
fn show_request() -> std::path::PathBuf {
    store::home().join("show.request")
}

enum Msg {
    Measured(String, Measure),
    Started(String),
    Freed(u64),
    Wiped(String, Wiped),
    Finished(Result<Option<CleanRecord>, String>),
}

struct Job {
    rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    cleaning: bool,
    current: String,
    freed: u64,
    goal: u64,
}

struct App {
    cfg: Config,
    state: State,
    stamps: (SystemTime, SystemTime),
    job: Option<Job>,
    /// Outcome per entry of the clean done in this window.
    results: BTreeMap<String, Wiped>,
    order: Vec<String>,
    drives: Vec<(String, u64, u64)>,
    /// Which of them an entry is on.
    drive_of: BTreeMap<String, String>,
    autostart: bool,
    alert_gb: f64,
    check_every: u32,
    error: Option<String>,
    editor: Option<Editor>,
    closing: bool,
    /// Said once after an edit, until the next action.
    notice: Option<String>,
    /// The last entry taken off the list and where it was, for Undo.
    removed: Option<(usize, Entry)>,
}

pub struct Theme {
    pub ink: Color32,
    pub muted: Color32,
    line: Color32,
    track: Color32,
    used: Color32,
    pub accent: Color32,
    link: Color32,
    pub critical: Color32,
}

pub fn theme(ui: &egui::Ui) -> Theme {
    let c = Color32::from_rgb;
    if ui.visuals().dark_mode {
        Theme {
            ink: c(0xef, 0xef, 0xef), muted: c(0xa6, 0xa6, 0xa6), line: c(0x33, 0x33, 0x33), track: c(0x2c, 0x2c, 0x2c), used: c(0x70, 0x70, 0x70),
            accent: c(0x23, 0x70, 0xcd), link: c(0x6a, 0xab, 0xf1), critical: c(0xf0, 0x6a, 0x6a),
        }
    } else {
        Theme {
            ink: c(0x19, 0x19, 0x19), muted: c(0x5e, 0x5e, 0x5e), line: c(0xe6, 0xe6, 0xe6), track: c(0xec, 0xec, 0xec), used: c(0x9a, 0x9a, 0x9a),
            accent: c(0x23, 0x70, 0xcd), link: c(0x1b, 0x64, 0xbe), critical: c(0xc4, 0x2b, 0x2c),
        }
    }
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut names = vec![];
    for (name, bytes) in ["ui", "semi"].into_iter().zip(system::fonts()) {
        if let Some(b) = bytes {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
            names.push(name);
        }
    }
    let base = fonts.families[&FontFamily::Proportional].clone();
    let with = |n: &str| if names.contains(&n) { [vec![n.to_string()], base.clone()].concat() } else { base.clone() };
    let (ui, semi) = (with("ui"), with("semi"));
    fonts.families.insert(FontFamily::Proportional, ui);
    fonts.families.insert(FontFamily::Name("bold".into()), semi);
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(14.0));
        s.text_styles.insert(Button, FontId::proportional(14.0));
        s.text_styles.insert(Small, FontId::proportional(12.5));
        s.spacing.item_spacing = Vec2::new(8.0, 4.0);
        s.interaction.selectable_labels = false;
        let bg = if s.visuals.dark_mode { Color32::from_rgb(0x19, 0x19, 0x19) } else { Color32::WHITE };
        s.visuals.panel_fill = bg;
        // Outline tick boxes and number fields so they read as controls.
        let edge = if s.visuals.dark_mode { Color32::from_gray(0x80) } else { Color32::from_gray(0x8a) };
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, edge);
        s.visuals.widgets.inactive.bg_fill = bg;
    });
}

fn stamps() -> (SystemTime, SystemTime) {
    let t = |p| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    (t(store::config_file()), t(store::state_file()))
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        style(ctx);
        let (cfg, error) = match store::load_config() {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        };
        let mut app = App {
            alert_gb: cfg.alert_gb, check_every: cfg.check_every_minutes, cfg, state: store::load_state(), stamps: stamps(), job: None,
            results: BTreeMap::new(), order: vec![], drives: vec![], drive_of: BTreeMap::new(), autostart: system::starts_by_itself(), error,
            editor: None, closing: false, notice: None, removed: None,
        };
        app.refresh();
        app.measure(ctx);
        app
    }

    /// Re-sort rows by size and re-read free space. Not done mid-job, so rows never jump under the mouse.
    fn refresh(&mut self) {
        let mut ids: Vec<(u64, String)> = self.cfg.entries.iter().map(|e| (self.measured(&e.id).ready_bytes, e.id.clone())).collect();
        ids.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
        self.order = ids.into_iter().map(|(_, id)| id).collect();
        self.read_drives();
    }

    fn read_drives(&mut self) {
        self.drive_of = job::drives(&self.cfg);
        let mut names: Vec<String> = self.drive_of.values().cloned().collect();
        if names.is_empty() { names.push(system::DEFAULT_DRIVE.into()) }
        names.sort();
        names.dedup();
        self.drives = names.into_iter().filter_map(|d| system::drive_space(&d).map(|(f, t)| (d, f, t))).collect();
    }

    fn measured(&self, id: &str) -> Measure {
        self.state.measures.get(id).cloned().unwrap_or_default()
    }

    fn spawn(&mut self, ctx: &egui::Context, cleaning: bool, work: impl FnOnce(&Config, &AtomicBool, Sender<Msg>, egui::Context) -> Msg + Send + 'static) {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (cfg, stop, ctx) = (self.cfg.clone(), cancel.clone(), ctx.clone());
        self.job = Some(Job { rx, cancel, cleaning, current: String::new(), freed: 0, goal: self.cfg.ready(&self.state) });
        std::thread::spawn(move || {
            let last = work(&cfg, &stop, tx.clone(), ctx.clone());
            let _ = tx.send(last);
            ctx.request_repaint();
        });
    }

    fn measure(&mut self, ctx: &egui::Context) {
        self.spawn(ctx, false, |cfg, _, tx, ctx| {
            Msg::Finished(job::measure(cfg, |id, m| {
                let _ = tx.send(Msg::Measured(id.into(), m.clone()));
                ctx.request_repaint();
            }).map(|_| None))
        });
    }

    fn clean(&mut self, ctx: &egui::Context) {
        self.results.clear();
        self.error = None;
        self.notice = None;
        self.removed = None;
        self.spawn(ctx, true, |cfg, cancel, tx, ctx| {
            Msg::Finished(job::clean(cfg, cancel, |s| {
                let _ = tx.send(match s {
                    Step::Start(id) => Msg::Started(id.into()),
                    Step::Freed(b) => Msg::Freed(b),
                    Step::Done(id, w) => Msg::Wiped(id.into(), w),
                });
                ctx.request_repaint();
            }).map(Some))
        });
    }

    fn change(&mut self, f: impl FnOnce(&mut Config)) {
        match store::update_config(|c| { f(c); Ok(c.clone()) }) {
            Ok(c) => self.cfg = c,
            Err(e) => self.error = Some(e),
        }
        self.stamps.0 = stamps().0;
    }

    fn pump(&mut self, ctx: &egui::Context) {
        let mut finished = None;
        if let Some(job) = &mut self.job {
            while let Ok(m) = job.rx.try_recv() {
                match m {
                    Msg::Measured(id, m) => { self.state.measures.insert(id, m); }
                    Msg::Started(id) => job.current = id,
                    Msg::Freed(b) => job.freed = b,
                    Msg::Wiped(id, w) => { self.results.insert(id, w); }
                    Msg::Finished(r) => finished = Some((job.cleaning, r)),
                }
            }
        }
        if let Some((cleaning, r)) = finished {
            self.job = None;
            if let Err(e) = r { self.error = Some(e) }
            self.state = store::load_state();
            self.stamps.1 = stamps().1;
            // After a clean every size is near zero; keep the rows where the user left them.
            if cleaning { self.read_drives() } else { self.refresh() }
        }
        // A request to clean is for the window that comes in place of this one.
        self.closing |= self.gives_way(ctx);
        if self.closing || self.job.is_some() {
            return;
        }
        let now = stamps();
        if now != self.stamps {
            let config_changed = now.0 != self.stamps.0;
            self.stamps = now;
            self.state = store::load_state();
            if config_changed {
                match store::load_config() {
                    Ok(c) => {
                        let relist = c.entries != self.cfg.entries;
                        (self.alert_gb, self.check_every) = (c.alert_gb, c.check_every_minutes);
                        self.cfg = c;
                        self.error = None;
                        if relist { self.refresh(); self.measure(ctx) }
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        let req = clean_request();
        if let Ok(m) = std::fs::metadata(&req) {
            let fresh = m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(30));
            let _ = std::fs::remove_file(&req);
            if fresh && self.job.is_none() && self.error.is_none() && self.editor.is_none() { self.clean(ctx) }
        }
    }

    /// Somebody has opened Clean Sweep again, see `take_over`. Nothing asks for this on Windows.
    fn gives_way(&self, ctx: &egui::Context) -> bool {
        let request = show_request();
        let Ok(asked) = std::fs::metadata(&request).and_then(|m| m.modified()) else { return false };
        let _ = std::fs::remove_file(&request);
        let fresh = asked.elapsed().is_ok_and(|d| d < Duration::from_secs(3));
        let busy = self.editor.is_some() || self.job.as_ref().is_some_and(|j| j.cleaning);
        match (fresh, busy) {
            (false, _) => {}
            (true, false) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            (true, true) => ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational)),
        }
        fresh && !busy
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let t = theme(ui);
        let ready = self.cfg.ready(&self.state);
        let cleaning = self.job.as_ref().is_some_and(|j| j.cleaning);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (label, amount) = match &self.job {
                    Some(j) if j.cleaning => ("Freed so far", j.freed),
                    _ => ("Ready to clean", ready),
                };
                ui.label(RichText::new(label).color(t.muted));
                ui.label(RichText::new(human(amount)).font(bold(40.0)).color(t.ink));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let size = Vec2::new(190.0, 46.0);
                if cleaning {
                    let b = egui::Button::new(RichText::new("Stop").font(bold(16.0))).min_size(size);
                    if ui.add(b).clicked() && let Some(j) = &self.job {
                        j.cancel.store(true, Ordering::Relaxed);
                    }
                } else if ready > 0 {
                    let text = RichText::new(format!("Clean {}", human(ready))).font(bold(16.0)).color(Color32::WHITE);
                    let b = egui::Button::new(text).fill(t.accent).stroke(Stroke::NONE).min_size(size).corner_radius(6);
                    let tip = "Permanently deletes what is ready in the ticked folders. Files in use are left alone.";
                    if ui.add(b).on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.clean(ui.ctx());
                    }
                } else {
                    ui.add_enabled(false, egui::Button::new(RichText::new("Nothing to clean").font(bold(16.0))).min_size(size).corner_radius(6));
                }
            });
        });
        self.status_line(ui, &t);
        ui.add_space(10.0);
        for (name, free, total) in &self.drives {
            // Only the part of "ready" that sits on this drive belongs in its bar.
            let here: u64 = self.cfg.entries.iter().filter(|e| e.enabled)
                .filter(|e| self.drive_of.get(&e.id) == Some(name))
                .map(|e| self.measured(&e.id).ready_bytes).sum();
            drive_bar(ui, &t, name, *free, *total, here);
        }
    }

    fn status_line(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if let Some(e) = &self.error {
                ui.label(RichText::new(format!("Problem: {e}")).color(t.critical));
                if link(ui, t, "Dismiss").clicked() { self.error = None }
                return;
            }
            if let Some(n) = &self.notice {
                ui.label(RichText::new(n).color(t.ink));
                if self.removed.is_some() && link(ui, t, "Undo").clicked() && let Some((at, e)) = self.removed.take() {
                    self.notice = Some(format!("{} is back on the list.", e.name));
                    if let Err(e) = edit::restore(at, e) { self.error = Some(e) }
                }
                return;
            }
            if let Some(j) = &self.job {
                if j.cleaning {
                    let name = self.cfg.entries.iter().find(|e| e.id == j.current).map_or("", |e| &e.name);
                    let text = if name.is_empty() { "Starting...".into() } else { format!("Cleaning {name}, {} expected in total", human(j.goal)) };
                    ui.label(RichText::new(text).color(t.muted));
                } else {
                    ui.label(RichText::new("Checking sizes...").color(t.muted));
                }
                return;
            }
            if !self.results.is_empty() {
                let sum = |f: fn(&Wiped) -> u64| self.results.values().map(f).sum::<u64>();
                let mut s = format!("Freed {}.", human(sum(|w| w.freed_bytes)));
                if self.results.values().any(|w| w.cancelled) { s = format!("Stopped. {s}") }
                let busy = sum(|w| w.in_use_bytes);
                if busy > 0 { s += &format!(" {} is in use by open programs and was left alone.", human(busy)) }
                ui.label(RichText::new(s).color(t.ink));
            } else {
                let on = self.cfg.entries.iter().filter(|e| e.enabled).count();
                let mut s = format!("{on} of {} folders ticked.", self.cfg.entries.len());
                if let Some(at) = self.state.measured_at { s += &format!(" Checked {}.", ago(at)) }
                if let Some(c) = &self.state.last_clean { s += &format!(" Last clean freed {}, {}.", human(c.freed_bytes), ago(c.at)) }
                ui.label(RichText::new(s).color(t.muted));
            }
            if link(ui, t, "Check again").clicked() {
                self.results.clear();
                self.measure(ui.ctx());
            }
        });
    }

    fn edit_window(&mut self, ctx: &egui::Context) {
        let Some(ed) = &mut self.editor else { return };
        match ed.show(ctx, &self.cfg) {
            Outcome::Open => return,
            Outcome::Cancelled => {}
            Outcome::Saved(name) => {
                self.notice = Some(format!("Saved {name}."));
                self.removed = None;
            }
        }
        self.editor = None;
    }

    fn rows(&mut self, ui: &mut egui::Ui) {
        let t = theme(ui);
        if self.cfg.entries.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No folders listed yet").font(bold(18.0)).color(t.ink));
                ui.label(RichText::new("Use Add folder above, or ask an agent to follow AGENTS.md.").color(t.muted));
            });
            return;
        }
        let locked = self.job.as_ref().is_some_and(|j| j.cleaning);
        let current = self.job.as_ref().filter(|j| j.cleaning).map(|j| j.current.clone());
        let entries: Vec<Entry> = self.order.iter().filter_map(|id| self.cfg.entries.iter().find(|e| e.id == *id).cloned()).collect();
        for (n, e) in entries.iter().enumerate() {
            if n > 0 {
                let r = ui.available_rect_before_wrap();
                ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0_f32, t.line));
            }
            ui.add_space(10.0);
            let m = self.measured(&e.id);
            ui.horizontal_top(|ui| {
                let mut on = e.enabled;
                let tip = if on { "Included when you clean" } else { "Skipped when you clean" };
                let tick = ui.add_enabled(!locked, egui::Checkbox::without_text(&mut on)).on_hover_text(tip);
                // Name the box for screen readers.
                tick.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, !locked, on, &e.name));
                if tick.changed() {
                    self.notice = None;
                    let id = e.id.clone();
                    self.change(|c| if let Some(x) = c.entries.iter_mut().find(|x| x.id == id) { x.enabled = on });
                }
                let right = 190.0;
                let width = ui.available_width() - right - 16.0;
                ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    ui.label(RichText::new(&e.name).font(bold(15.0)).color(if e.enabled { t.ink } else { t.muted }));
                    ui.add(egui::Label::new(RichText::new(&e.tldr).color(if e.enabled { t.ink } else { t.muted })).wrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let hint = format!("Open in {}\nAdded by {} on {}", system::FILE_MANAGER, e.added_by, e.added);
                        if link(ui, &t, &e.path).on_hover_text(hint).clicked() { open_folder(&e.path) }
                        if m.locations > 1 {
                            ui.label(RichText::new(format!("({} folders)", m.locations)).small().color(t.muted));
                        }
                    });
                });
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let note = |ui: &mut egui::Ui, s: String, c: Color32| { ui.add(egui::Label::new(RichText::new(s).small().color(c)).wrap()); };
                    if let Some(b) = &m.blocked {
                        ui.label(RichText::new("Blocked").font(bold(15.0)).color(t.critical));
                        note(ui, b.clone(), t.muted);
                    } else if current.as_deref() == Some(e.id.as_str()) {
                        ui.label(RichText::new("Cleaning...").font(bold(15.0)).color(t.ink));
                    } else if let Some(w) = self.results.get(&e.id) {
                        ui.label(RichText::new(format!("Freed {}", human(w.freed_bytes))).font(bold(15.0)).color(t.ink));
                        if let Some(b) = &w.blocked { note(ui, b.clone(), t.critical) }
                        if w.in_use_items > 0 { note(ui, format!("{} left, in use", human(w.in_use_bytes)), t.muted) }
                    } else {
                        ui.label(RichText::new(human(m.ready_bytes)).font(bold(15.0)).color(if e.enabled { t.ink } else { t.muted }));
                        if m.locations == 0 && self.job.is_none() { note(ui, "Not on this machine now".into(), t.muted) }
                    }
                    if m.recent_bytes > 0 && m.blocked.is_none() {
                        note(ui, format!("{} kept, newer than {} days", human(m.recent_bytes), e.min_age_days), t.muted);
                    }
                    if !locked {
                        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 18.0), Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            if link(ui, &t, "Remove").on_hover_text("Takes it off this list. Nothing on disk is deleted.").clicked() {
                                match edit::remove(&e.id) {
                                    Ok(r) => {
                                        self.removed = Some(r);
                                        self.notice = Some(format!("{} is off the list. Its files were not touched.", e.name));
                                    }
                                    Err(e) => self.error = Some(e),
                                }
                            }
                            if link(ui, &t, "Edit").clicked() { self.editor = Some(Editor::change(e)) }
                        });
                    }
                });
            });
            ui.add_space(10.0);
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Tray light turns red at");
            let r = ui.add(egui::DragValue::new(&mut self.alert_gb).range(0.1..=500.0).speed(0.1).max_decimals(1).suffix(" GB"));
            if (r.drag_stopped() || r.lost_focus()) && self.alert_gb != self.cfg.alert_gb {
                let v = self.alert_gb;
                self.change(|c| c.alert_gb = v);
            }
            ui.add_space(14.0);
            ui.label("Check every");
            let r = ui.add(egui::DragValue::new(&mut self.check_every).range(5..=1440).suffix(" min"));
            if (r.drag_stopped() || r.lost_focus()) && self.check_every != self.cfg.check_every_minutes {
                let v = self.check_every;
                self.change(|c| c.check_every_minutes = v);
            }
            ui.add_space(14.0);
            if ui.checkbox(&mut self.autostart, system::START_LABEL).changed() && let Err(e) = system::set_starts_by_itself(self.autostart) {
                self.error = Some(format!("could not change the startup setting: {e}"));
                self.autostart = system::starts_by_itself();
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.draw(ctx);
    }
}

impl App {
    fn draw(&mut self, ctx: &egui::Context) {
        self.pump(ctx);
        ctx.request_repaint_after(Duration::from_secs(1));
        let fill = ctx.style().visuals.panel_fill;
        let frame = |y: i8| egui::Frame::new().fill(fill).inner_margin(Margin::symmetric(24, y));
        egui::TopBottomPanel::top("header").frame(frame(16)).show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("settings").frame(frame(12)).show(ctx, |ui| self.settings(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fill).inner_margin(Margin { left: 24, right: 10, top: 0, bottom: 0 })).show(ctx, |ui| {
            let t = theme(ui);
            ui.add_space(8.0);
            egui::Frame::new().inner_margin(Margin { right: 14, ..Margin::ZERO }).show(ui, |ui| ui.horizontal(|ui| {
                ui.label(RichText::new("Folders to clean").font(bold(15.0)).color(t.ink));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cleaning = self.job.as_ref().is_some_and(|j| j.cleaning);
                    if ui.add_enabled(!cleaning, egui::Button::new("Add folder").min_size(Vec2::new(104.0, 30.0)).corner_radius(6)).clicked() {
                        self.editor = Some(Editor::add());
                    }
                });
            }));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin { right: 14, ..Margin::ZERO }).show(ui, |ui| self.rows(ui));
            });
        });
        self.edit_window(ctx);
    }
}

fn link(ui: &mut egui::Ui, t: &Theme, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(RichText::new(text).small().color(t.link)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter().hline(r.rect.x_range(), r.rect.bottom() - 1.0, Stroke::new(1.0_f32, t.link));
    }
    r
}

/// Used space, with the part a clean would give back highlighted at its end.
fn drive_bar(ui: &mut egui::Ui, t: &Theme, name: &str, free: u64, total: u64, ready: u64) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(system::drive_label(name)).color(t.ink));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{} free of {}", human(free), human(total))).color(t.muted));
        });
    });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
    let p = ui.painter();
    let (w, round) = (rect.width(), CornerRadius::same(3));
    let x = |b: u64| rect.left() + w * (b as f64 / total.max(1) as f64) as f32;
    p.rect_filled(rect, round, t.track);
    let used = total - free;
    let split = x(used.saturating_sub(ready));
    let end = x(used);
    p.rect_filled(egui::Rect::from_x_y_ranges(rect.left()..=split, rect.y_range()), round, t.used);
    if ready > 0 && end - split > 1.0 {
        p.rect_filled(egui::Rect::from_x_y_ranges((split + 2.0)..=end.max(split + 5.0), rect.y_range()), CornerRadius::same(2), t.accent);
    }
    resp.on_hover_text(format!("{} used, of which {} is ready to clean (blue)\n{} free", human(used), human(ready), human(free)));
    ui.add_space(4.0);
}

fn ago(at: chrono::DateTime<Local>) -> String {
    match (Local::now() - at).num_minutes() {
        ..=0 => "just now".into(),
        1 => "1 minute ago".into(),
        m @ 2..=59 => format!("{m} minutes ago"),
        m @ 60..=1439 => if m < 120 { "1 hour ago".into() } else { format!("{} hours ago", m / 60) },
        _ => format!("on {}", at.format("%d %b %Y")),
    }
}

fn open_folder(listed: &str) {
    // With wildcards there are several; the first one is a fair start.
    if let Some(p) = paths::resolve(listed).ok().and_then(|v| v.into_iter().next()) {
        system::open_folder(&p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::{NodeT, Queryable}};

    fn open() -> Harness<'static> {
        let mut app: Option<App> = None;
        Harness::builder().with_size([860.0, 700.0]).build(move |ctx| match &mut app {
            Some(a) => a.draw(ctx),
            // Fonts set here only exist from the next frame on.
            None => app = Some(App::new(ctx)),
        })
    }

    /// Steps the window until the text shows up; the work behind it runs on other threads.
    fn wait(h: &mut Harness, text: &str) {
        for _ in 0..200 {
            h.step();
            if h.query_by_label_contains(text).is_some() { return }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("never saw: {text}");
    }

    fn fill(h: &mut Harness, role: Role, label: &str, text: &str) {
        h.get_by_role_and_label(role, label).focus();
        h.step();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.step();
        h.get_by_role_and_label(role, label).type_text(text);
        h.step();
    }

    /// The user can manage the list by hand and it survives a restart. Never presses Clean.
    #[test]
    fn the_list_can_be_edited_by_hand() {
        let root = std::env::temp_dir().join(format!("clean-sweep-ui-{}", std::process::id()));
        let junk = root.join("junk");
        std::fs::create_dir_all(&junk).unwrap();
        std::fs::write(junk.join("a.tmp"), "x").unwrap();
        unsafe { std::env::set_var("CLEAN_SWEEP_HOME", root.join("home")) };

        let mut h = open();
        wait(&mut h, "No folders listed yet");
        h.get_by_label("Add folder").click();
        wait(&mut h, "Pick a folder");

        fill(&mut h, Role::TextInput, "Folder to empty", if cfg!(windows) { r"C:\Windows\System32" } else { "/usr/lib" });
        wait(&mut h, "Cannot use this folder");
        fill(&mut h, Role::TextInput, "Folder to empty", &format!("\"{}\"", junk.display()));
        wait(&mut h, "Allowed.");
        fill(&mut h, Role::TextInput, "Name", "Thư mục tạm");
        assert!(h.get_by_role_and_label(Role::Button, "Add").accesskit_node().is_disabled(), "a reason is required");
        fill(&mut h, Role::MultilineTextInput, "Why it is safe to wipe", "Made by a test.");
        h.get_by_role_and_label(Role::Button, "Add").click();
        wait(&mut h, "Saved Thư mục tạm");
        let e = store::load_config().unwrap().entries.remove(0);
        assert_eq!((e.path.as_str(), e.tldr.as_str(), e.min_age_days, e.added_by.as_str()), (junk.to_str().unwrap(), "Made by a test.", 7, "you"));

        // A new window, as after a reboot.
        drop(h);
        let mut h = open();
        wait(&mut h, "Made by a test.");
        h.get_by_label("Edit").click();
        wait(&mut h, "Allowed.");
        fill(&mut h, Role::TextInput, "Name", "Renamed");
        h.get_by_role_and_label(Role::Button, "Save").click();
        wait(&mut h, "Saved Renamed");
        assert_eq!(store::load_config().unwrap().entries[0].name, "Renamed");

        h.get_by_label("Remove").click();
        wait(&mut h, "is off the list");
        assert!(store::load_config().unwrap().entries.is_empty());
        assert!(junk.join("a.tmp").exists());
        h.get_by_label("Undo").click();
        wait(&mut h, "is back on the list");
        assert_eq!(store::load_config().unwrap().entries, [Entry { name: "Renamed".into(), ..e }]);
        drop(h);
        let _ = std::fs::remove_dir_all(root);
    }
}
