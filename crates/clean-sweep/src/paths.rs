//! Turning a listed path such as "%LOCALAPPDATA%\*\Cache" or "~/.cache/*/Cache" into the real files and folders it
//! means today.

use std::fs;
use std::path::{MAIN_SEPARATOR as SEP, Path, PathBuf};

/// No trailing slash. For comparing, never for opening. Linux takes names as they are, so nothing else is changed.
#[cfg(not(windows))]
pub fn norm(p: &str) -> String {
    p.trim_end_matches('/').to_string()
}

/// Lower-case, backslashes only, no \\?\ prefix, no trailing slash. For comparing, never for opening.
#[cfg(windows)]
pub fn norm(p: &str) -> String {
    let p = p.replace('/', "\\").to_lowercase();
    let p = p.strip_prefix(r"\\?\").unwrap_or(&p);
    p.trim_end_matches('\\').to_string()
}

pub fn norm_path(p: &Path) -> String {
    norm(&p.to_string_lossy())
}

/// True when `inner` is `outer` or lies inside it. Both must be normalised.
pub fn within(inner: &str, outer: &str) -> bool {
    inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with(SEP))
}

/// "~" at the start, $NAME and ${NAME}, as in a shell.
#[cfg(not(windows))]
pub fn expand_env(s: &str) -> Result<String, String> {
    let home = || dirs::home_dir().map(|p| p.display().to_string()).ok_or("the home folder is not known");
    let mut out = String::new();
    let mut rest = s;
    if s == "~" || s.starts_with("~/") {
        out = home()?;
        rest = &s[1..];
    }
    while let Some(a) = rest.find('$') {
        let after = &rest[a + 1..];
        let (name, end) = match after.strip_prefix('{').and_then(|r| r.split_once('}')) {
            Some((name, _)) => (name, name.len() + 2),
            None => {
                let len = after.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(after.len());
                (&after[..len], len)
            }
        };
        out.push_str(&rest[..a]);
        rest = &after[end..];
        if name.is_empty() {
            out.push('$'); // A plain dollar sign.
            continue;
        }
        // Desktops leave these unset when they are the usual ones.
        let usual = match name {
            "XDG_CACHE_HOME" => Some("/.cache"),
            "XDG_CONFIG_HOME" => Some("/.config"),
            "XDG_DATA_HOME" => Some("/.local/share"),
            "XDG_STATE_HOME" => Some("/.local/state"),
            _ => None,
        };
        match (std::env::var(name).ok().filter(|v| !v.is_empty()), usual) {
            (Some(value), _) => out.push_str(&value),
            (None, Some(usual)) => out += &(home()? + usual),
            (None, None) => return Err(format!("${name} is not set on this machine")),
        }
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(windows)]
pub fn expand_env(s: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        let Some(len) = rest[a + 1..].find('%') else { break };
        let name = &rest[a + 1..a + 1 + len];
        let val = std::env::var(name).map_err(|_| format!("%{name}% is not set on this machine"))?;
        out.push_str(&rest[..a]);
        out.push_str(&val);
        rest = &rest[a + len + 2..];
    }
    out.push_str(rest);
    Ok(out.replace('/', "\\"))
}

/// Everything on disk the listed path refers to right now. Wildcards stay within one path segment.
pub fn resolve(listed: &str) -> Result<Vec<PathBuf>, String> {
    let full = expand_env(listed)?;
    let mut segs = full.trim_end_matches(SEP).split(SEP);
    // Nothing on Linux, where a path starts with the separator.
    let drive = segs.next().unwrap_or("");
    let mut found = vec![PathBuf::from(format!("{drive}{SEP}"))];
    for seg in segs {
        found = if seg.contains(['*', '?']) {
            // Windows takes "cache" and "Cache" for the same name.
            let fold = |s: &str| if cfg!(windows) { s.to_lowercase() } else { s.to_string() };
            let pat = fold(seg);
            found.iter()
                .filter_map(|d| fs::read_dir(d).ok())
                .flat_map(|rd| rd.flatten())
                .filter(|e| wild(&pat, &fold(&e.file_name().to_string_lossy())))
                .map(|e| e.path())
                .collect()
        } else {
            found.into_iter().map(|d| d.join(seg)).filter(|p| p.symlink_metadata().is_ok()).collect()
        };
    }
    Ok(found)
}

fn wild(pat: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&p[1..], t) || (!t.is_empty() && go(p, &t[1..])),
            (Some('?'), Some(_)) => go(&p[1..], &t[1..]),
            (Some(a), Some(b)) if a == b => go(&p[1..], &t[1..]),
            _ => false,
        }
    }
    go(&pat.chars().collect::<Vec<_>>(), &text.chars().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_respects_segment_borders() {
        let p = |s: &str| s.replace('/', std::path::MAIN_SEPARATOR_STR);
        assert!(within(&p("/temp/a"), &p("/temp")));
        assert!(within(&p("/temp"), &p("/temp")));
        assert!(!within(&p("/temporary"), &p("/temp")));
    }

    #[test]
    fn wildcards() {
        assert!(wild("*cache*", "gpucache2"));
        assert!(!wild("cache?", "cache"));
    }

    #[cfg(windows)]
    #[test]
    fn env() {
        assert!(expand_env(r"%LOCALAPPDATA%\Temp").unwrap().ends_with(r"\Temp"));
        assert!(expand_env(r"%NO_SUCH_VAR_X%\a").is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn env() {
        let home = dirs::home_dir().unwrap().display().to_string();
        assert_eq!(expand_env("~/.cache/a b").unwrap(), format!("{home}/.cache/a b"));
        assert_eq!(expand_env("$HOME/x").unwrap(), format!("{home}/x"));
        assert_eq!(expand_env("${HOME}x/~/$").unwrap(), format!("{home}x/~/$"));
        assert!(expand_env("$XDG_CACHE_HOME/x").unwrap().ends_with("/x"));
        // Never "/a", which is another folder.
        assert!(expand_env("$NO_SUCH_VAR_X/a").is_err());
    }
}
