//! The window for adding or changing one folder.

use crate::dashboard::{Theme, bold, theme};
use clean_sweep::engine::Measure;
use clean_sweep::store::{Config, Entry};
use clean_sweep::{edit, human, system};
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, TextEdit, Vec2};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

type Checked = Result<Measure, String>;

pub struct Editor {
    /// None when adding.
    id: Option<String>,
    path: String,
    name: String,
    tldr: String,
    keep_days: u32,
    /// The (path, days) that `verdict` belongs to, and when they last changed.
    asked: (String, u32),
    changed: Instant,
    checking: Option<Receiver<Checked>>,
    verdict: Option<Checked>,
    browsing: Option<Receiver<Option<String>>>,
    saving: Option<Receiver<Result<String, String>>>,
    problem: Option<String>,
    focus: bool,
}

pub enum Outcome {
    Open,
    Cancelled,
    Saved(String),
}

impl Editor {
    pub fn add() -> Self {
        // A week is the careful default for a folder nobody has studied yet.
        Self::with(None, "", "", "", 7)
    }

    pub fn change(e: &Entry) -> Self {
        Self::with(Some(e.id.clone()), &e.path, &e.name, &e.tldr, e.min_age_days)
    }

    fn with(id: Option<String>, path: &str, name: &str, tldr: &str, keep_days: u32) -> Self {
        Editor {
            id, path: path.into(), name: name.into(), tldr: tldr.into(), keep_days, asked: (String::new(), 0), changed: Instant::now(),
            checking: None, verdict: None, browsing: None, saving: None, problem: None, focus: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, cfg: &Config) -> Outcome {
        self.background(ctx, cfg);
        if let Some(r) = self.saving.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.saving = None;
            match r {
                Ok(name) => return Outcome::Saved(name),
                Err(e) => self.problem = Some(e),
            }
        }
        let mut cancel = false;
        let modal = egui::Modal::new("editor".into()).frame(egui::Frame::popup(&ctx.style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(540.0);
            let t = theme(ui);
            ui.add_space(4.0);
            ui.label(RichText::new(if self.id.is_none() { "Add folder" } else { "Edit folder" }).font(bold(20.0)).color(t.ink));
            ui.add_space(8.0);

            let l = ui.label("Folder to empty");
            ui.horizontal(|ui| {
                let w = ui.available_width() - 96.0;
                let r = ui.add(TextEdit::singleline(&mut self.path).desired_width(w).margin(Vec2::new(8.0, 6.0))
                    .hint_text(system::EXAMPLE_PATH)).labelled_by(l.id);
                if std::mem::take(&mut self.focus) && self.path.is_empty() { r.request_focus() }
                if ui.add(egui::Button::new("Browse...").min_size(Vec2::new(84.0, 30.0))).clicked() && self.browsing.is_none() {
                    self.browse(ctx);
                }
            });
            self.verdict_line(ui, &t);
            ui.add_space(8.0);

            let l = ui.label("Name");
            ui.add(TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY).margin(Vec2::new(8.0, 6.0))
                .hint_text("Short title for the list")).labelled_by(l.id);
            ui.add_space(8.0);

            let l = ui.label("Why it is safe to wipe");
            ui.add(TextEdit::multiline(&mut self.tldr).desired_width(f32::INFINITY).desired_rows(3).margin(Vec2::new(8.0, 6.0))
                .hint_text("What is in it, and what brings it back?")).labelled_by(l.id);
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let l = ui.label("Keep anything changed in the last");
                ui.add(egui::DragValue::new(&mut self.keep_days).range(0..=365).suffix(" days")).labelled_by(l.id)
                    .on_hover_text("0 days wipes everything in the folder that is not in use");
            });
            ui.add_space(12.0);

            if let Some(p) = &self.problem {
                ui.add(egui::Label::new(RichText::new(format!("Not saved: {p}")).color(t.critical)).wrap());
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let size = Vec2::new(96.0, 34.0);
                let ready = matches!(self.verdict, Some(Ok(_))) && self.saving.is_none()
                    && !self.name.trim().is_empty() && !self.tldr.trim().is_empty();
                let label = match (&self.saving, &self.id) { (Some(_), _) => "Saving...", (_, None) => "Add", _ => "Save" };
                let ink = if ready { Color32::WHITE } else { t.muted };
                let mut b = egui::Button::new(RichText::new(label).font(bold(14.0)).color(ink)).min_size(size).corner_radius(6);
                if ready { b = b.fill(t.accent).stroke(Stroke::NONE) }
                if ui.add_enabled(ready, b).on_disabled_hover_text("Needs an allowed folder, a name and a reason").clicked() {
                    self.save(ctx);
                }
                if ui.add(egui::Button::new("Cancel").min_size(size).corner_radius(6)).clicked() { cancel = true }
            });
        });
        // Escape closes; a stray click outside must not throw away typed text.
        if cancel || (self.saving.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            return Outcome::Cancelled;
        }
        let _ = modal;
        Outcome::Open
    }

    fn verdict_line(&self, ui: &mut egui::Ui, t: &Theme) {
        let mut say = |s: String, c: Color32| { ui.add(egui::Label::new(RichText::new(s).small().color(c)).wrap()); };
        match &self.verdict {
            _ if self.path.trim().is_empty() => say("Pick a folder, or paste a path. The folder stays; what is inside gets deleted.".into(), t.muted),
            None => say("Checking this folder...".into(), t.muted),
            Some(Err(e)) => say(format!("Cannot use this folder: {}", e.trim_start_matches("refused: ")), t.critical),
            Some(Ok(m)) => {
                let mut s = format!("Allowed. {} in {} files would be deleted now", human(m.ready_bytes), m.ready_files);
                if m.recent_bytes > 0 { s += &format!("; {} is too recent and stays", human(m.recent_bytes)) }
                if m.locations > 1 { s += &format!(" ({} folders match)", m.locations) }
                say(s + ".", t.ink);
                if m.personal_files > 0 {
                    say(format!("Careful: it holds {} documents, photos, videos or disk images. Look inside before you add it.", m.personal_files), t.critical);
                }
            }
        }
    }

    /// Re-check in the background shortly after typing stops.
    fn background(&mut self, ctx: &egui::Context, cfg: &Config) {
        if let Some(r) = self.browsing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.browsing = None;
            if let Some(p) = r {
                if self.name.trim().is_empty() {
                    self.name = p.rsplit(std::path::MAIN_SEPARATOR).find(|s| !s.is_empty()).unwrap_or("").into();
                }
                self.path = p;
            }
        }
        let want = (edit::tidy(&self.path), self.keep_days);
        if want != self.asked {
            self.asked = want.clone();
            self.changed = Instant::now();
            // Dropping the receiver makes a late answer about the old path harmless.
            self.checking = None;
            self.verdict = None;
            self.problem = None;
        }
        if let Some(r) = self.checking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.checking = None;
            self.verdict = Some(r);
        }
        if self.verdict.is_none() && self.checking.is_none() && !want.0.is_empty() {
            let wait = Duration::from_millis(400);
            if self.changed.elapsed() < wait {
                ctx.request_repaint_after(wait);
                return;
            }
            let (tx, rx) = channel();
            let (cfg, id, ctx) = (cfg.clone(), self.id.clone(), ctx.clone());
            self.checking = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(edit::vet(&edit::draft(&want.0, want.1), &cfg, id.as_deref()));
                ctx.request_repaint();
            });
        }
    }

    fn browse(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.browsing = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let p = rfd::FileDialog::new().set_title("Choose the folder to empty").pick_folder();
            let _ = tx.send(p.map(|p| p.display().to_string()));
            ctx.request_repaint();
        });
    }

    fn save(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.saving = Some(rx);
        self.problem = None;
        let (id, ctx) = (self.id.clone(), ctx.clone());
        let new = Entry { name: self.name.trim().into(), tldr: self.tldr.trim().into(), added_by: "you".into(), ..edit::draft(&self.path, self.keep_days) };
        std::thread::spawn(move || {
            let name = new.name.clone();
            let r = match id {
                None => edit::add(new).map(|_| ()),
                Some(id) => edit::update(&id, |e| {
                    (e.path, e.name, e.tldr, e.min_age_days) = (new.path, new.name, new.tldr, new.min_age_days);
                }).map(|_| ()),
            };
            let _ = tx.send(r.map(|_| name));
            ctx.request_repaint();
        });
    }
}
