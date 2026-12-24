//! Turning a listed path such as "%LOCALAPPDATA%\*\Cache" into the real files and folders it means today.

use std::fs;
use std::path::{Path, PathBuf};

/// Lower-case, backslashes only, no \\?\ prefix, no trailing slash. For comparing, never for opening.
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
    inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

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
    let mut segs = full.trim_end_matches('\\').split('\\');
    let drive = segs.next().unwrap_or("");
    let mut found = vec![PathBuf::from(format!("{drive}\\"))];
    for seg in segs {
        found = if seg.contains(['*', '?']) {
            let pat = seg.to_lowercase();
            found.iter()
                .filter_map(|d| fs::read_dir(d).ok())
                .flat_map(|rd| rd.flatten())
                .filter(|e| wild(&pat, &e.file_name().to_string_lossy().to_lowercase()))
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
        assert!(within(r"c:\temp\a", r"c:\temp"));
        assert!(within(r"c:\temp", r"c:\temp"));
        assert!(!within(r"c:\temporary", r"c:\temp"));
    }

    #[test]
    fn env_and_wildcards() {
        assert!(expand_env(r"%LOCALAPPDATA%\Temp").unwrap().ends_with(r"\Temp"));
        assert!(expand_env(r"%NO_SUCH_VAR_X%\a").is_err());
        assert!(wild("*cache*", "gpucache2"));
        assert!(!wild("cache?", "cache"));
    }
}
