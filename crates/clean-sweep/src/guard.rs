//! The last line of defence: locations that must never be wiped, whatever the list says.
//!
//! Checked when a path is added AND again on every real target just before deleting,
//! because the list is a plain file and wildcards can match new folders later.
//! What is off limits on which system is in guard/.

use crate::paths::{norm_path, within};
use std::path::{Path, PathBuf};

#[cfg_attr(windows, path = "guard/windows.rs")]
#[cfg_attr(not(windows), path = "guard/linux.rs")]
mod rules;

/// Files that mark a browser or mail profile. Any folder containing one of these is not a cache.
const PROFILE_MARKERS: &[&str] =
    &["login data", "bookmarks", "history", "cookies", "web data", "local state", "places.sqlite", "logins.json", "key4.db"];

pub struct Guard {
    /// Refused itself, and so is any parent; children are allowed.
    shared: Vec<String>,
    /// Refused itself, any parent, and anything inside.
    sealed: Vec<String>,
    /// Windows: the folder that holds all user profiles. Linux: the home folder of this user.
    users: String,
}

impl Guard {
    pub fn system() -> Self {
        let mut guard = rules::system();
        guard.sealed.push(norm_path(&crate::store::home()));
        // Personal folders may have been moved, or have names in another language; ask the system where they really are.
        let known = [dirs::document_dir(), dirs::desktop_dir(), dirs::download_dir(), dirs::picture_dir(), dirs::audio_dir(), dirs::video_dir()];
        let home = dirs::home_dir();
        // On Linux, one that is switched off is the home folder itself.
        guard.sealed.extend(known.into_iter().flatten().filter(|p| Some(p) != home.as_ref()).map(|p| norm_path(&p)));
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) {
            guard.sealed.push(norm_path(&dir));
        }
        guard.shared.extend(home.map(|p| norm_path(&p)));
        guard
    }

    #[cfg(test)]
    pub fn sealing(mut self, dir: &Path) -> Self {
        self.sealed.push(norm_path(&std::fs::canonicalize(dir).unwrap()));
        self
    }

    /// Err explains, in words fit for the user, why this location is off limits.
    pub fn check(&self, target: &Path) -> Result<(), String> {
        rules::check_text(self, &norm_path(target))?;
        // Look through links and short names (PROGRA~1) to the real location as well.
        if let Ok(real) = std::fs::canonicalize(target) {
            rules::check_text(self, &norm_path(&real))?;
            // By reading the names: Linux takes "History" and "history" for two files.
            let files = std::fs::read_dir(&real).into_iter().flatten().flatten().filter(|e| e.path().is_file());
            let mut names = files.map(|e| e.file_name().to_string_lossy().to_lowercase());
            if let Some(m) = names.find(|name| PROFILE_MARKERS.contains(&name.as_str())) {
                return Err(format!("{} contains \"{m}\", so it is a program's live profile, not a cache", target.display()));
            }
            rules::check_contents(&real)?;
        }
        Ok(())
    }

    /// The two lists, for a path that has been found to be a plain one.
    fn check_lists(&self, p: &str) -> Result<(), String> {
        for s in &self.sealed {
            if within(p, s) {
                return Err(format!("{p} is inside {s}, which is protected"));
            }
        }
        for s in self.sealed.iter().chain(&self.shared) {
            if within(s, p) {
                return Err(format!("{p} is or contains {s}, which is protected"));
            }
        }
        Ok(())
    }
}

/// The rules for the inside of a home folder. `p` is the whole path, for the message.
fn check_profile(p: &str, inner: &str, sealed: &[&str], shared: &[&str]) -> Result<(), String> {
    if let Some(s) = sealed.iter().find(|s| within(inner, s) || within(s, inner)) {
        return Err(format!("{p} is, contains or is inside the profile folder \"{s}\", which is protected"));
    }
    if let Some(s) = shared.iter().find(|s| within(s, inner)) {
        return Err(format!("{p} is or contains \"{s}\", shared by many programs"));
    }
    Ok(())
}
