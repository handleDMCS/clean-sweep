//! What is off limits on Linux.

use super::Guard;
use crate::paths::norm_path;
use std::path::Path;

/// The system, what other programs manage, and other disks. Nothing in them may be listed. The caches of the package
/// manager need root anyway, and it has a command of its own for them.
const SYSTEM_SEALED: &[&str] = &[
    "/bin", "/boot", "/dev", "/efi", "/etc", "/lib", "/lib64", "/lost+found", "/media", "/mnt", "/nix", "/opt", "/proc", "/root", "/run",
    "/sbin", "/snap", "/srv", "/swap", "/sys", "/usr", "/var/lib", "/.snapshots", "/home/.snapshots",
];
/// Folders that hold many programs' data: something inside may be listed, the folder itself may not.
const SYSTEM_SHARED: &[&str] = &["/home", "/tmp", "/var", "/var/cache", "/var/log", "/var/tmp"];

/// Personal and credential folders inside any home folder. Nothing in them may be listed.
const HOME_SEALED: &[&str] = &[
    "Desktop", "Documents", "Downloads", "Music", "Pictures", "Public", "Templates", "Videos", ".snapshots",
    ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".pki", ".password-store", ".local/share/keyrings", ".local/share/kwalletd",
    ".local/share/Trash", ".local/bin", ".local/lib", ".local/opt", ".cargo/bin", ".rustup/toolchains", ".config/autostart", ".config/systemd",
];
const HOME_SHARED: &[&str] = &[
    ".cache", ".config", ".local/share", ".local/state", ".var/app", ".cargo", ".rustup", ".local/share/Steam", ".wine",
    // Browser and mail profiles: bookmarks, passwords, messages.
    ".config/google-chrome", ".config/chromium", ".config/BraveSoftware/Brave-Browser", ".config/microsoft-edge", ".config/vivaldi",
    ".config/coccoc", ".mozilla/firefox", ".config/mozilla/firefox", ".thunderbird",
];

pub fn system() -> Guard {
    let list = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect();
    let users = norm_path(&dirs::home_dir().unwrap_or_else(|| "/root".into()));
    Guard { shared: list(SYSTEM_SHARED), sealed: list(SYSTEM_SEALED), users }
}

/// Work, however deep in a cache it is.
pub fn check_contents(folder: &Path) -> Result<(), String> {
    if folder.join(".git").exists() {
        return Err(format!("{} is a git repository, so it holds somebody's work", folder.display()));
    }
    Ok(())
}

pub fn check_text(guard: &Guard, p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err("that is the whole disk".into());
    }
    let Some(rest) = p.strip_prefix('/') else {
        return Err(format!("{p} is not a full path: it has to start with / or ~"));
    };
    let segs: Vec<&str> = rest.split('/').collect();
    if segs.iter().any(|s| matches!(*s, "" | "." | "..")) {
        return Err(format!("{p} is not a plain path (no .., . or empty segments)"));
    }
    if segs[0].contains(['*', '?']) {
        return Err(format!("{p} is too broad"));
    }
    guard.check_lists(p)?;
    // The same rules for every home folder on the machine, not just that of this user.
    let mine = p.strip_prefix(&guard.users).and_then(|rest| rest.strip_prefix('/'));
    let inner = match (mine, p.strip_prefix("/home/")) {
        (Some(inner), _) => inner,
        (None, Some(rest)) => rest.split_once('/').ok_or(format!("{p} is a whole home folder"))?.1,
        (None, None) => return Ok(()),
    };
    super::check_profile(p, inner, HOME_SEALED, HOME_SHARED)?;
    // Programs keep their things in hidden folders. What can be seen there was made by the user.
    if !inner.starts_with('.') && !inner.contains('/') {
        return Err(format!("{p} is a folder of your own. List the one inside it that holds nothing but junk"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_matters() {
        let g = Guard::system();
        let home = dirs::home_dir().unwrap().display().to_string();
        for p in [
            "", "/", "relative/tmp", "/usr", "/usr/lib/x", "/etc", "/boot/EFI", "/var", "/var/cache", "/var/lib/pacman", "/tmp", "/home", "/home/",
            "/home/someone", "/home/someone/.cache", "/home/someone/.cache/", "/home/someone/.config", "/home/someone/.local",
            "/home/someone/Documents/tmp", "/home/someone/Downloads", "/home/*/Desktop", "/home/someone/dev", "/home/someone/*",
            "/home/someone/.config/google-chrome", "/home/someone/.config/BraveSoftware", "/home/someone/.mozilla", "/home/someone/.ssh/x",
            "/home/someone/.local/share/Trash/files", "/home/someone/.cargo/bin", "/home/someone/.cache/../dev", "/*/x", "/home//x",
            "/mnt/win/Windows/Temp", "/run/media/me/disk/cache", "/.snapshots/1/snapshot", "/dev/shm/x", "/home/./someone/.cache/x",
        ] {
            assert!(g.check(Path::new(p)).is_err(), "should refuse {p}");
        }
        for p in ["", "/.cache", "/.config", "/.ssh", "/Documents", "/any-project"] {
            assert!(g.check(Path::new(&format!("{home}{p}"))).is_err(), "should refuse ~{p}");
        }
        assert!(g.check(&crate::store::home()).is_err());
    }

    #[test]
    fn allows_real_junk() {
        let g = Guard::system();
        for p in [
            "/tmp/build-of-something", "/var/tmp/x", "/home/someone/.cache/npm", "/home/someone/.npm/_cacache", "/home/someone/.cargo/registry/cache",
            "/home/someone/.config/google-chrome/Default/Service Worker/CacheStorage", "/home/someone/.cache/google-chrome/*/Cache",
            "/home/someone/dev/tool/target", "/home/someone/.var/app/org.x.Y/cache",
        ] {
            assert_eq!(g.check(Path::new(p)), Ok(()), "should allow {p}");
        }
    }
}
