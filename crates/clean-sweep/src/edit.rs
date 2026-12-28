//! Adding and changing entries. The dashboard and the `sweep` CLI both go through here, so the
//! guardrails and the saved file are the same whoever makes the edit.

use crate::engine::{self, Measure};
use crate::guard::Guard;
use crate::paths;
use crate::store::{self, Config, Entry};
use chrono::Local;

pub fn draft(path: &str, min_age_days: u32) -> Entry {
    Entry {
        id: String::new(), name: String::new(), path: tidy(path), tldr: String::new(), min_age_days,
        enabled: true, added_by: String::new(), added: Local::now().format("%Y-%m-%d").to_string(),
    }
}

/// Explorer's "Copy as path" wraps the path in quotes, and so do people on Linux.
pub fn tidy(path: &str) -> String {
    let quotes: &[char] = if cfg!(windows) { &['"'] } else { &['"', '\''] };
    path.trim().trim_matches(quotes).trim().to_string()
}

/// Guardrails on the path as written and on everything it matches, plus the overlap check.
pub fn vet(e: &Entry, cfg: &Config, except: Option<&str>) -> Result<Measure, String> {
    let guard = Guard::system();
    guard.check(std::path::Path::new(&paths::expand_env(&e.path)?)).map_err(|r| format!("refused: {r}"))?;
    if let Some(o) = engine::overlap(&e.path, cfg.entries.iter().filter(|o| Some(o.id.as_str()) != except)) {
        return Err(format!("already covered by \"{}\" ({}). Edit that entry instead.", o.name, o.path));
    }
    let m = engine::measure(e, &guard);
    match &m.blocked {
        Some(b) => Err(format!("refused: {b}")),
        None if m.locations == 0 => Err(format!("{} matches nothing on this machine", e.path)),
        None => Ok(m),
    }
}

fn complete(e: &Entry) -> Result<(), String> {
    if e.name.trim().is_empty() {
        return Err("give it a name".into());
    }
    if e.tldr.trim().is_empty() {
        return Err("say why it is safe to wipe".into());
    }
    Ok(())
}

/// Vet, give it an id and save.
pub fn add(mut e: Entry) -> Result<(Entry, Measure), String> {
    complete(&e)?;
    let (e, m) = store::update_config(|cfg| {
        let m = vet(&e, cfg, None)?;
        e.id = new_id(&e.name, cfg);
        cfg.entries.push(e.clone());
        Ok((e, m))
    })?;
    remember(&e.id, &m)?;
    Ok((e, m))
}

/// Change one entry. The path is vetted again only when it, or the age rule, changes.
pub fn update(id: &str, change: impl FnOnce(&mut Entry)) -> Result<Entry, String> {
    let (e, m) = store::update_config(|cfg| {
        let i = find(cfg, id)?;
        let old = cfg.entries[i].clone();
        let mut e = old.clone();
        change(&mut e);
        complete(&e)?;
        let m = if e.path != old.path { Some(vet(&e, cfg, Some(id))?) }
            else if e.min_age_days != old.min_age_days { Some(engine::measure(&e, &Guard::system())) }
            else { None };
        cfg.entries[i] = e.clone();
        Ok((e, m))
    })?;
    if let Some(m) = m { remember(id, &m)? }
    Ok(e)
}

/// Returns the entry and its position, so a removal can be undone.
pub fn remove(id: &str) -> Result<(usize, Entry), String> {
    store::update_config(|cfg| {
        let i = find(cfg, id)?;
        Ok((i, cfg.entries.remove(i)))
    })
}

pub fn restore(at: usize, e: Entry) -> Result<(), String> {
    store::update_config(|cfg| {
        if cfg.entries.iter().all(|x| x.id != e.id) {
            cfg.entries.insert(at.min(cfg.entries.len()), e);
        }
        Ok(())
    })
}

/// Lets every display show the size at once, ahead of the next full check.
fn remember(id: &str, m: &Measure) -> Result<(), String> {
    store::update_state(|s| { s.measures.insert(id.into(), m.clone()); })
}

fn find(cfg: &Config, id: &str) -> Result<usize, String> {
    cfg.entries.iter().position(|e| e.id == id)
        .ok_or_else(|| format!("no entry \"{id}\". Known: {}", cfg.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ")))
}

fn new_id(name: &str, cfg: &Config) -> String {
    let mut base = name.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    if base.is_empty() {
        base = "folder".into();
    }
    let taken = |id: &str| cfg.entries.iter().any(|e| e.id == id);
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !taken(id)).expect("endless range")
}
