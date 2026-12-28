//! wiz: scan a disk once (on Windows with the installed WizTree), keep a compact snapshot, answer questions from it.
//!
//! Every answer names the snapshot it came from, so a number can always be traced to a real scan.
//! This tool only reads the disk; it has no way to delete anything.

#[cfg_attr(windows, path = "scan/windows.rs")]
#[cfg_attr(not(windows), path = "scan/linux.rs")]
mod scan;
mod snapshot;

use clap::{Args, Parser, Subcommand};
use serde_json::json;
use snapshot::{Row, Snapshot};
use std::path::{MAIN_SEPARATOR as SEP, Path};

#[derive(Parser)]
#[command(name = "wiz", version, about = "Disk usage facts, for agents. Read-only.", after_help = scan::HELP)]
struct Cli {
    /// Print JSON instead of a table
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scan a drive and replace its snapshot (about half a minute). WizTree does it on Windows
    Scan {
        /// Drive to scan, such as C: on Windows or / on Linux
        #[arg(default_value = scan::DEFAULT)]
        drive: String,
    },
    /// List snapshots and how old they are
    Status,
    /// Show the biggest items directly inside a folder
    Top {
        #[arg(default_value = scan::DEFAULT_FOLDER)]
        path: String,
        #[command(flatten)]
        filter: Filter,
    },
    /// Find folders whose full path matches a wildcard pattern (* also crosses folders)
    Find {
        pattern: String,
        /// Match files (1 MB and larger) instead of folders
        #[arg(long)]
        files: bool,
        #[command(flatten)]
        filter: Filter,
    },
    /// Show what the snapshot says about one path, and whether it still exists
    Info { path: String },
}

#[derive(Args)]
struct Filter {
    /// Maximum rows to print
    #[arg(long, default_value_t = 25)]
    limit: usize,
    /// Hide anything smaller, for example 100MB or 1.5GB
    #[arg(long, default_value = "0", value_parser = parse_size)]
    min: u64,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        if cli.json {
            println!("{}", json!({ "error": e }));
        } else {
            eprintln!("error: {e}");
        }
        std::process::exit(1);
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    match &cli.cmd {
        Cmd::Scan { drive } => {
            let snap = scan::scan(drive)?;
            if cli.json {
                println!("{}", json!({ "snapshot": snap.meta_json() }));
            } else {
                println!("{}", snap.headline());
            }
        }
        Cmd::Status => {
            let all = snapshot::list();
            if cli.json {
                println!("{}", json!({ "snapshots": all.iter().map(|m| m.json()).collect::<Vec<_>>() }));
            } else if all.is_empty() {
                println!("No snapshots yet. Run: wiz scan {}", scan::DEFAULT);
            } else {
                all.iter().for_each(|m| println!("{}", m.headline()));
            }
        }
        Cmd::Top { path, filter } => {
            let snap = Snapshot::for_path(path)?;
            let dir = snapshot::folder_key(path)?;
            let parent = snap.rows.iter().find(|r| snapshot::same(&r.path, &dir))
                .ok_or_else(|| format!("{dir} is not a folder in the snapshot. Check the spelling, or rescan if it is new."))?;
            let mut rows: Vec<&Row> = snap.rows.iter().filter(|r| r.is_child_of(&dir)).collect();
            let listed: u64 = rows.iter().map(|r| r.bytes).sum();
            let rest = parent.bytes.saturating_sub(listed);
            rows.retain(|r| r.bytes >= filter.min);
            print_rows(cli, &snap, &rows, filter.limit, json!({ "parent": parent, "small_files_bytes": rest }), &format!(
                "{} holds {} in {} files; {} of that is files under 1 MB sitting directly in it",
                parent.path, human(parent.bytes), parent.files, human(rest)));
        }
        Cmd::Find { pattern, files, filter } => {
            let snap = Snapshot::for_path(pattern).or_else(|_| Snapshot::newest())?;
            let pat = pattern.to_lowercase();
            let pat = pat.trim_end_matches(SEP);
            let mut hits: Vec<&Row> = snap.rows.iter()
                .filter(|r| r.is_dir() != *files && wild(pat, &r.path.trim_end_matches(SEP).to_lowercase()))
                .collect();
            // Drop matches nested in another match, so the total never counts bytes twice.
            hits.sort_by_key(|r| r.path.to_lowercase());
            let mut kept: Vec<&Row> = Vec::new();
            for r in hits {
                let nested = kept.last().is_some_and(|k| k.is_dir() && r.path.to_lowercase().starts_with(&k.path.to_lowercase()));
                if !nested { kept.push(r) }
            }
            kept.retain(|r| r.bytes >= filter.min);
            let total: u64 = kept.iter().map(|r| r.bytes).sum();
            print_rows(cli, &snap, &kept, filter.limit, json!({ "total_bytes": total, "matches": kept.len() }),
                &format!("{} matches, {} in total (matches inside another match are folded into it)", kept.len(), human(total)));
        }
        Cmd::Info { path } => {
            let snap = Snapshot::for_path(path)?;
            let key = snapshot::folder_key(path)?;
            let key = key.trim_end_matches(SEP);
            let row = snap.rows.iter().find(|r| snapshot::same(r.path.trim_end_matches(SEP), key));
            let exists = Path::new(path).exists();
            if cli.json {
                println!("{}", json!({ "snapshot": snap.meta_json(), "exists_now": exists, "row": row }));
            } else {
                println!("{}", snap.headline());
                match row {
                    Some(r) => println!("{}\n  size on disk  {}\n  files         {}\n  folders       {}\n  last change   {}\n  exists now    {}",
                        r.path, human(r.bytes), r.files, r.folders, r.modified, if exists { "yes" } else { "no" }),
                    None => println!("{path}\n  not in the snapshot (files under 1 MB are only counted in their folder)\n  exists now    {}", if exists { "yes" } else { "no" }),
                }
            }
        }
    }
    Ok(())
}

fn print_rows(cli: &Cli, snap: &Snapshot, rows: &[&Row], limit: usize, extra: serde_json::Value, note: &str) {
    let mut rows = rows.to_vec();
    rows.sort_by_key(|r| std::cmp::Reverse(r.bytes));
    let hidden = rows.len().saturating_sub(limit);
    rows.truncate(limit);
    if cli.json {
        println!("{}", json!({ "snapshot": snap.meta_json(), "summary": extra, "rows": rows, "rows_not_shown": hidden }));
        return;
    }
    println!("{}\n{note}\n", snap.headline());
    println!("{:>10}  {:>8}  {:<20}  PATH", "SIZE", "FILES", "LAST CHANGE (UTC)");
    for r in rows {
        println!("{:>10}  {:>8}  {:<20}  {}", human(r.bytes), r.files, r.modified, r.path);
    }
    if hidden > 0 {
        println!("... {hidden} more, raise --limit to see them");
    }
}

/// Case is already folded by the caller. "*" matches any run of characters, "?" exactly one.
fn wild(pat: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pat.chars().collect(), text.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < t.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if let Some((si, sj)) = star {
            i = si + 1;
            j = sj + 1;
            star = Some((si, sj + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

pub fn human(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else { format!("{v:.1} {}", U[i]) }
}

fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim().to_uppercase();
    let num = s.trim_end_matches(|c: char| c.is_alphabetic() || c == ' ');
    let mult: u64 = match s[num.len()..].trim() {
        "" | "B" => 1,
        "K" | "KB" => 1 << 10,
        "M" | "MB" => 1 << 20,
        "G" | "GB" => 1 << 30,
        other => return Err(format!("unknown unit {other}; use KB, MB or GB")),
    };
    let n: f64 = num.parse().map_err(|_| format!("{s} is not a size; try 100MB"))?;
    Ok((n * mult as f64) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards() {
        assert!(wild(r"*\cache", r"c:\a\b\cache"));
        assert!(wild(r"c:\*\te?p", r"c:\a\b\temp"));
        assert!(!wild(r"*\cache", r"c:\a\cache\b"));
        assert!(!wild(r"*\cache", r"c:\a\mycache"));
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1.5GB").unwrap(), 1_610_612_736);
        assert_eq!(parse_size("100 mb").unwrap(), 104_857_600);
        assert!(parse_size("ten").is_err());
    }
}
