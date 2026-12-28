# Clean Sweep: how agents work with this disk

Clean Sweep (Windows 10 and 11, and Linux: see [On Linux](#on-linux)) empties a fixed list of junk folders when the **user** clicks Clean. Your job is to keep
that list right: find what fills the disk, prove it is junk, add it with a reason.

**Never clean the disk yourself.** Do not click Clean, do not write `clean.request`, do not delete the
folders by other means. The user always makes that click.

## Tools

Installed in `%LOCALAPPDATA%\Programs\CleanSweep` (not on PATH, so call them by full path). Both print
JSON with `--json` and exit non-zero on error.

| Tool | Does | Can it delete? |
|---|---|---|
| `wiz.exe` | Disk facts from the installed WizTree: `scan`, `status`, `top`, `find`, `info` | No |
| `sweep.exe` | Edits the list: `list`, `check`, `add`, `edit`, `remove`, `settings` | No |
| `clean-sweep.exe` | Dashboard; `--tray` runs the tray icon | Yes, on the user's click |

`wiz scan` needs WizTree. If it says WizTree64.exe was not found, ask the user whether to use a copy they have
(set `WIZTREE_EXE` to its path) or to install it (`install.ps1 -InstallWizTree`, which pins the tested version). Do not install
or upgrade it unasked.

## Protocol

1. **Scan.** `wiz scan C:` takes about half a minute. Every answer prints the age of its snapshot; rescan
   if it is over a day old.
2. **Find what is big.** `wiz top "C:\Users\<name>\AppData\Local"`, then go down into the large ones.
   `wiz find "*cache*" --min 100MB` and `wiz find "*\Temp"` catch the usual suspects. Quote only numbers that
   these commands printed.
3. **Prove it is junk.** Look inside the folder; a name like "cache" is not proof. You need all three:
   - you can say which program wrote it and what the files are;
   - the program recreates or re-downloads it by itself, or it is a leftover nobody reads;
   - it holds no user work, settings, sign-ins, chat media or history.
   If one is missing, leave it out and tell the user why.
4. **Test it.** `sweep check "<path>" --min-age-days N` applies the guardrails and measures. A warning about
   documents or photos means: look at those files first.
5. **Add it.**
   ```
   sweep add "%LOCALAPPDATA%\npm-cache\_cacache" --name "npm downloads" --by <your name> ^
     --tldr "Copies of packages npm already installed. npm downloads them again when needed."
   ```
   The tl;dr is read by a person deciding whether to click. Say what it holds, what brings it back, and
   what wiping costs. Plain words, one to three sentences.
6. **Report** what you added, what you left out, and the new total from `sweep list`.

An open dashboard and the tray icon pick up edits within seconds.

The user edits the same list in the dashboard (Add folder, Edit, Remove) and has the final say. Entries with
`added_by` "you" are the user's own: do not change or remove them unless asked, and do not re-add what they removed.

## Choosing path and age

- Use `%LOCALAPPDATA%`, `%APPDATA%`, `%SystemRoot%` and so on. `*` and `?` match within one path segment:
  `...\User Data\*\Cache` covers every browser profile.
- List the narrowest folder that holds only junk. A listed folder is emptied, not removed.
- `--min-age-days 7` or more for shared temp folders, where a running installer may still need its files.
  An item (a direct child of the listed folder) is kept whole if *anything* inside it is newer.
- `0` for caches owned by one program. Folders with a file open are skipped anyway. That check does not
  help if a program reads files and closes them, as Node does; do not list folders that running programs load code from.

## What the app refuses

Whole drives, Windows system folders, Program Files, Documents, Desktop, Downloads, Pictures and the like,
credential folders, live browser and app profiles, and any parent of these. Checked when adding and again
right before deleting, on the real location behind any junction. If you hit a refusal, do not work around it.

## Data

`%APPDATA%\CleanSweep`: `config.json` (list and settings; edit through `sweep`), `state.json` (last sizes),
`history.jsonl` (every clean). Snapshots are in `%LOCALAPPDATA%\wiz`.

## On Linux

The protocol is the same. This is different:

- **Tools.** `wiz`, `sweep` and `clean-sweep` are in `~/.cargo/bin`. `wiz scan /` reads the disk by itself and takes seconds, so scan
  again whenever a number matters. Folders that only root may read are missing from it, and the first line says how many.
- **Paths.** `~`, `$HOME` and `$XDG_CACHE_HOME` instead of `%LOCALAPPDATA%`, and names in upper and lower case are different. Use single
  quotes, or your shell puts the full path or all matches in: `sweep add '~/.cache/google-chrome/*/Cache' ...`
- **Where junk is.** `~/.cache/<program>`, `~/.npm/_cacache`, `~/.cargo/registry`, `~/.var/app/*/cache`, and folders named Cache inside
  `~/.config/<program>`. Leave `/tmp` out: it is empty after a restart.
- **Not for this list.** It works without root, so package caches are for the user to clean with the package manager's own command
  (`sudo paccache -r` on Arch). The same goes for `journalctl --vacuum-size` and old snapshots. Tell the user when these are big.
- **Files in use.** Linux deletes them without a word, so Clean Sweep looks up what programs have open, sandboxed ones too, and leaves such
  items whole. It cannot see a file that a program closed again, nor those of a few system programs such as the window manager.
- **Also refused:** system folders, everything in `/mnt`, `/media` and `/run` (other disks), git repositories, and the folders directly in
  the home folder that are not hidden.
- **Data:** `~/.config/clean-sweep`, and snapshots in `~/.cache/wiz`.
- **Install:** `install.sh` asks about starting at sign-in. Without a terminal it changes nothing about that unless
  `--start-at-sign-in yes|no` is given. Do not answer yes for the user.

## Working on the code

Both systems stay whole: code for one of them is in a file named `windows.rs` or `linux.rs`, or behind `cfg`.

Rust workspace: `crates/wiz` and `crates/clean-sweep` (`guard.rs` what is off limits, `engine.rs` measuring and
deleting, `edit.rs` changes to the list, `bin/` front ends). `cargo test` deletes only throwaway folders that it creates; keep it that way.
Set `CLEAN_SWEEP_HOME` to a scratch folder to try things without touching the real list.
`install.ps1` installs, from ready-made programs in `bin\` (release zip) or by building the source. It asks about WizTree; without a console it uses the copy it finds, or goes on without one
(`-WizTree <path>`, `-InstallWizTree` and `-NoWizTree` decide it up front). It also asks about starting with Windows and a desktop icon; without a
console it changes neither unless `-StartWithWindows yes|no` or `-DesktopIcon yes|no` is given. Do not answer yes for the user. `install.ps1 -Uninstall` removes the app and keeps the list.

WizTree is free for personal use only; work use needs a supporter code (diskanalyzer.com/donate).
