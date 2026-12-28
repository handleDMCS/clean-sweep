//! sweep: edit the Clean Sweep path list from a terminal. Made for agents; add --json to any command.
//!
//! There is deliberately no command that wipes: that click belongs to the user, in the dashboard or the tray menu.

use clap::{Parser, Subcommand};
use clean_sweep::edit;
use clean_sweep::engine::Measure;
use clean_sweep::job;
use clean_sweep::store::{self, Config, Entry};
use clean_sweep::human;
use serde_json::{Value, json};

const MIN_TLDR: usize = 30;

#[cfg(windows)]
const HELP: &str = "Paths may use %VARS% and * or ? within one segment. A listed folder is emptied, not removed.\nThis tool cannot wipe anything: the user does that from the dashboard.\n\nExample:\n  sweep check \"%LOCALAPPDATA%\\npm-cache\\_cacache\"\n  sweep add \"%LOCALAPPDATA%\\npm-cache\\_cacache\" --name \"npm downloads\" --by claude \\\n    --tldr \"Copies of packages npm already installed. npm downloads them again when needed.\"";
#[cfg(not(windows))]
const HELP: &str = "Paths may use ~ and $VARS, and * or ? within one segment. Put them in single quotes, so that the shell leaves them alone.\nA listed folder is emptied, not removed.\nThis tool cannot wipe anything: the user does that from the dashboard.\n\nExample:\n  sweep check '~/.npm/_cacache'\n  sweep add '~/.npm/_cacache' --name \"npm downloads\" --by claude \\\n    --tldr \"Copies of packages npm already installed. npm downloads them again when needed.\"";

#[derive(Parser)]
#[command(name = "sweep", version, about = "Edit the list of folders that Clean Sweep wipes.",
    after_help = HELP)]
struct Cli {
    /// Print JSON instead of text
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show every listed path with its tl;dr and what a clean would remove now
    List,
    /// Test a path against the guardrails and measure it, without listing it
    Check {
        path: String,
        #[arg(long, default_value_t = 0)]
        min_age_days: u32,
    },
    /// Add a path; refused if protected or already covered
    Add {
        path: String,
        /// Short title for the dashboard
        #[arg(long)]
        name: String,
        /// Why this is safe to wipe: what it holds, what brings it back, what it costs
        #[arg(long)]
        tldr: String,
        /// Leave items alone that changed within this many days (use 7 or more for shared temp folders)
        #[arg(long, default_value_t = 0)]
        min_age_days: u32,
        /// Who is adding it
        #[arg(long, default_value = "user")]
        by: String,
    },
    /// Change an entry; a new path needs a new tl;dr
    Edit {
        id: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        tldr: Option<String>,
        #[arg(long)]
        min_age_days: Option<u32>,
        /// true or false; a disabled entry stays listed but is not wiped
        #[arg(long)]
        enabled: Option<bool>,
    },
    /// Take a path off the list (deletes nothing on disk)
    Remove { id: String },
    /// Show or change settings
    Settings {
        /// The tray light turns red at this many GB ready to clean
        #[arg(long)]
        alert_gb: Option<f64>,
        /// Minutes between background checks
        #[arg(long)]
        check_every: Option<u32>,
    },
}

fn main() {
    let cli = Cli::parse();
    match run(&cli) {
        Ok((v, text)) => println!("{}", if cli.json { v.to_string() } else { text }),
        Err(e) => {
            if cli.json { println!("{}", json!({ "error": e })) } else { eprintln!("error: {e}") }
            std::process::exit(1);
        }
    }
}

type Out = Result<(Value, String), String>;

fn run(cli: &Cli) -> Out {
    match &cli.cmd {
        Cmd::List => list(&store::load_config()?),
        Cmd::Check { path, min_age_days } => {
            let e = edit::draft(path, *min_age_days);
            let m = edit::vet(&e, &store::load_config()?, None)?;
            Ok((json!({ "ok": true, "measure": m }), format!("Allowed: {path}\n{}", facts(&e, &m))))
        }
        Cmd::Add { path, name, tldr, min_age_days, by } => {
            let e = Entry { name: name.trim().into(), tldr: good_tldr(tldr)?, added_by: by.clone(), ..edit::draft(path, *min_age_days) };
            let (e, m) = edit::add(e)?;
            Ok((json!({ "added": e, "measure": m }), format!("Added {}: {path}\n{}", e.id, facts(&e, &m))))
        }
        Cmd::Edit { id, path, name, tldr, min_age_days, enabled } => {
            if path.is_some() && tldr.is_none() {
                return Err("a new --path needs a new --tldr: the old one explained a different folder".into());
            }
            let tldr = tldr.as_deref().map(good_tldr).transpose()?;
            let e = edit::update(id, |e| {
                if let Some(v) = path { e.path = edit::tidy(v) }
                if let Some(v) = name { e.name = v.trim().into() }
                if let Some(v) = tldr { e.tldr = v }
                if let Some(v) = min_age_days { e.min_age_days = *v }
                if let Some(v) = enabled { e.enabled = *v }
            })?;
            Ok((json!({ "updated": e }), format!("Updated {id}")))
        }
        Cmd::Remove { id } => {
            let (_, e) = edit::remove(id)?;
            Ok((json!({ "removed": e }), format!("Removed {id} from the list. Nothing on disk was touched.")))
        }
        Cmd::Settings { alert_gb, check_every } => {
            let change = |cfg: &mut Config| {
                if let Some(v) = alert_gb {
                    if !v.is_finite() || *v <= 0.0 { return Err("--alert-gb must be above 0".to_string()) }
                    cfg.alert_gb = *v;
                }
                if let Some(v) = check_every {
                    if *v < 5 { return Err("--check-every must be at least 5 minutes".to_string()) }
                    cfg.check_every_minutes = *v;
                }
                Ok(cfg.clone())
            };
            let cfg = if alert_gb.is_some() || check_every.is_some() { store::update_config(change)? } else { store::load_config()? };
            Ok((json!({ "alert_gb": cfg.alert_gb, "check_every_minutes": cfg.check_every_minutes }),
                format!("Red light at {} GB, checked every {} minutes", cfg.alert_gb, cfg.check_every_minutes)))
        }
    }
}

fn list(cfg: &Config) -> Out {
    job::measure(cfg, |_, _| {})?;
    let state = store::load_state();
    let mut rows: Vec<(&Entry, Measure)> = cfg.entries.iter().map(|e| (e, state.measures.get(&e.id).cloned().unwrap_or_default())).collect();
    rows.sort_by_key(|(_, m)| std::cmp::Reverse(m.ready_bytes));
    let total = cfg.ready(&state);
    let text = rows.iter().map(|(e, m)| {
        let off = if e.enabled { "" } else { "  [disabled]" };
        format!("{:>9}  {}{off}\n           {}\n           {}\n           {}", human(m.ready_bytes), e.id, e.path, e.tldr, facts(e, m).replace('\n', "\n           "))
    }).collect::<Vec<_>>().join("\n");
    let json_rows: Vec<Value> = rows.iter().map(|(e, m)| json!({ "entry": e, "measure": m })).collect();
    Ok((json!({ "ready_bytes": total, "alert_gb": cfg.alert_gb, "entries": json_rows }),
        format!("{} ready to clean in {} listed paths (red light at {} GB)\n{text}", human(total), rows.len(), cfg.alert_gb)))
}

fn facts(e: &Entry, m: &Measure) -> String {
    if let Some(b) = &m.blocked {
        return format!("BLOCKED, will not be wiped: {b}");
    }
    let mut s = format!("matches {} location(s); {} in {} files ready", m.locations, human(m.ready_bytes), m.ready_files);
    if e.min_age_days > 0 {
        s += &format!("; {} kept, changed in the last {} days", human(m.recent_bytes), e.min_age_days);
    }
    if m.personal_files > 0 {
        s += &format!("\nWARNING: {} documents, photos or disk images inside. Look at them before trusting this path.", m.personal_files);
    }
    s
}

fn good_tldr(t: &str) -> Result<String, String> {
    let t = t.trim();
    if t.chars().count() < MIN_TLDR {
        return Err(format!("--tldr must say why wiping is safe in at least {MIN_TLDR} characters: what it holds, and what brings it back"));
    }
    Ok(t.into())
}
