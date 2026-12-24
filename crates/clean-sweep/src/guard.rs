//! The last line of defence: locations that must never be wiped, whatever the list says.
//!
//! Checked when a path is added AND again on every real target just before deleting,
//! because the list is a plain file and wildcards can match new folders later.

use crate::paths::{norm, norm_path, within};
use std::path::{Path, PathBuf};

/// Personal and credential folders inside any user profile. Nothing in them may be listed.
const PROFILE_SEALED: &[&str] = &[
    "documents", "desktop", "downloads", "pictures", "music", "videos", "onedrive", "favorites", "contacts",
    "saved games", "links", "searches", ".ssh", ".gnupg", ".aws", ".azure", ".kube",
    r"appdata\roaming\microsoft\credentials", r"appdata\roaming\microsoft\protect", r"appdata\local\microsoft\credentials",
    r"appdata\roaming\microsoft\windows\start menu", r"appdata\local\wsl",
];
/// Folders that hold many programs' data: something inside may be listed, the folder itself may not.
const PROFILE_SHARED: &[&str] = &[
    r"appdata\local\microsoft", r"appdata\local\packages", r"appdata\local\programs", r"appdata\local\google",
    r"appdata\roaming\microsoft", r".cargo\bin",
    // Browser and mail profiles: bookmarks, passwords, messages.
    r"appdata\local\google\chrome\user data", r"appdata\local\microsoft\edge\user data",
    r"appdata\local\bravesoftware\brave-browser\user data", r"appdata\local\coccoc\browser\user data",
    r"appdata\roaming\mozilla\firefox\profiles", r"appdata\roaming\thunderbird\profiles",
];
const WINDOWS_SEALED: &[&str] = &[
    "system32", "syswow64", "winsxs", "installer", "fonts", "assembly", "servicing", "boot", "systemapps", "inf",
    "microsoft.net", "systemresources",
];
/// Files that mark a browser or mail profile. Any folder containing one of these is not a cache.
const PROFILE_MARKERS: &[&str] =
    &["login data", "bookmarks", "history", "cookies", "web data", "local state", "places.sqlite", "logins.json", "key4.db"];

pub struct Guard {
    /// Refused itself, and so is any parent; children are allowed.
    shared: Vec<String>,
    /// Refused itself, any parent, and anything inside.
    sealed: Vec<String>,
    users: String,
}

impl Guard {
    pub fn system() -> Self {
        let env = |k: &str, d: &str| norm(&std::env::var(k).unwrap_or_else(|_| d.into()));
        let windows = env("SystemRoot", r"C:\Windows");
        let sys = env("SystemDrive", "C:");
        let program_data = env("ProgramData", r"C:\ProgramData");
        let users = format!("{sys}\\users");
        let mut sealed: Vec<String> = WINDOWS_SEALED.iter().map(|s| format!("{windows}\\{s}")).collect();
        sealed.extend([
            env("ProgramFiles", r"C:\Program Files"),
            env("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            format!("{program_data}\\package cache"),
            format!(r"{program_data}\microsoft\windows\start menu"),
            format!("{sys}\\recovery"),
            format!("{sys}\\boot"),
            norm_path(&crate::store::home()),
        ]);
        // Personal folders may have been moved to another drive; ask Windows where they really are.
        let known = [dirs::document_dir(), dirs::desktop_dir(), dirs::download_dir(), dirs::picture_dir(), dirs::audio_dir(), dirs::video_dir()];
        sealed.extend(known.into_iter().flatten().map(|p| norm_path(&p)));
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) {
            sealed.push(norm_path(&dir));
        }
        let mut shared = vec![windows, program_data, users.clone()];
        shared.extend(dirs::home_dir().map(|p| norm_path(&p)));
        Guard { shared, sealed, users }
    }

    #[cfg(test)]
    pub fn sealing(mut self, dir: &Path) -> Self {
        self.sealed.push(norm_path(&std::fs::canonicalize(dir).unwrap()));
        self
    }

    /// Err explains, in words fit for the user, why this location is off limits.
    pub fn check(&self, target: &Path) -> Result<(), String> {
        self.check_text(&norm_path(target))?;
        // Look through junctions and short names (PROGRA~1) to the real location as well.
        if let Ok(real) = std::fs::canonicalize(target) {
            self.check_text(&norm_path(&real))?;
            let holds = |dir: &Path| {
                PROFILE_MARKERS.iter().find(|m| dir.join(m).is_file())
            };
            if let Some(m) = holds(&real) {
                return Err(format!("{} contains \"{m}\", so it is a program's live profile, not a cache", target.display()));
            }
        }
        Ok(())
    }

    fn check_text(&self, p: &str) -> Result<(), String> {
        let b = p.as_bytes();
        if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' || (b.len() > 2 && b[2] != b'\\') {
            return Err(format!("{p} is not a full path on a local drive"));
        }
        let segs: Vec<&str> = p[2..].split('\\').skip(1).collect();
        if segs.is_empty() {
            return Err(format!("{p} is a whole drive"));
        }
        if segs.iter().any(|s| s.is_empty() || s.contains(':') || s.ends_with(['.', ' '])) {
            return Err(format!("{p} is not a plain path (no .., empty or trailing-dot segments)"));
        }
        if matches!(segs[0], "system volume information" | "$recycle.bin" | "efi") || segs[0].contains(['*', '?']) {
            return Err(format!("{p} is a drive-level system location or too broad"));
        }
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
        // The same rules for every account on the machine, not just the current one.
        if let Some(rest) = p.strip_prefix(&format!("{}\\", self.users)) {
            let Some((_, inner)) = rest.split_once('\\') else {
                return Err(format!("{p} is a whole user profile"));
            };
            for s in PROFILE_SEALED {
                if within(inner, s) || within(s, inner) {
                    return Err(format!("{p} is, contains or is inside the profile folder \"{s}\", which is protected"));
                }
            }
            for s in PROFILE_SHARED {
                if within(s, inner) {
                    return Err(format!("{p} is or contains \"{s}\", shared by many programs"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_matters() {
        let g = Guard::system();
        for p in [
            r"C:\", r"C:", r"relative\temp", r"\\server\share\temp", r"C:\Windows", r"C:\Windows\System32\LogFiles", r"C:\Windows\WinSxS\Temp",
            r"C:\Windows\Installer", r"C:\Users", r"C:\Users\someone", r"C:\Users\someone\AppData", r"C:\Users\someone\AppData\Local",
            r"C:\Users\someone\Documents\tmp", r"C:\Users\someone\Downloads", r"C:\Users\*\Desktop", r"C:\Program Files\App\cache",
            r"C:\ProgramData", r"C:\ProgramData\Package Cache", r"C:\temp\..\Windows", r"C:\*\Temp", r"C:\$Recycle.Bin\x",
            r"C:\Users\someone\AppData\Local\Packages", r"C:\Users\someone\AppData\Local\Google\Chrome",
            r"C:\Users\someone\.ssh", r"C:/Windows/System32/", r"C:\PROGRA~1\Common Files",
        ] {
            assert!(g.check(Path::new(p)).is_err(), "should refuse {p}");
        }
        assert!(g.check(&crate::store::home()).is_err());
        assert!(g.check(&dirs::document_dir().unwrap()).is_err());
    }

    #[test]
    fn allows_real_junk() {
        let g = Guard::system();
        for p in [
            r"C:\Windows\Temp", r"C:\Windows\SoftwareDistribution\Download", r"C:\Users\someone\AppData\Local\Temp",
            r"C:\Users\someone\AppData\Local\Google\Chrome\User Data\Default\Cache", r"C:\Users\someone\AppData\Local\npm-cache",
        ] {
            assert_eq!(g.check(Path::new(p)), Ok(()), "should allow {p}");
        }
    }
}
