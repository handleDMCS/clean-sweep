# Clean Sweep

![Platform: Windows 10 and 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4)
![License: MIT](https://img.shields.io/badge/license-MIT-green)

A one-click disk cleaner for **Windows 10 and 11** that only empties folders on a list you can read.
Every folder on the list comes with a plain-language reason why it is safe to wipe.

An AI coding agent (or you) finds the junk and adds it to the list. **Only you press Clean.**

![The dashboard: total ready to clean, free space, and the list of folders with their reasons](docs/dashboard.png)

## What is in it

| Program | What it does | Can it delete files? |
|---|---|---|
| `clean-sweep.exe` | The dashboard, and a tray icon whose light turns red when junk passes your limit (5 GB by default) | Yes, when you click Clean |
| `sweep.exe` | Command line for the list: `list`, `check`, `add`, `edit`, `remove`, `settings` | No |
| `wiz.exe` | Shows what fills the disk, using [WizTree](https://diskanalyzer.com/): `scan`, `status`, `top`, `find`, `info` | No |

## Install

You need Windows 10 or 11 (64-bit), [Rust](https://rustup.rs) 1.90 or newer, and the Visual Studio C++ Build Tools,
which the Rust installer offers to set up. There are no ready-made downloads yet; the script builds from source.

```powershell
git clone https://github.com/handleDMCS/clean-sweep.git
cd clean-sweep
powershell -ExecutionPolicy Bypass -File install.ps1
```

It installs for your user only, in `%LOCALAPPDATA%\Programs\CleanSweep`, adds "Clean Sweep" to the Start menu and
starts the tray icon. It needs no admin rights itself.

### WizTree

`wiz` reads the disk through WizTree, a separate program that is not part of this project. The installer looks for it and
lets you choose:

- **Use the copy you have.** It is found automatically in the usual places, or you give its path.
- **Install it now** from its official winget package. Windows asks for admin rights for this step.
- **Continue without it.** The dashboard, tray icon and `sweep` work without WizTree; only `wiz scan` needs it.

To choose without being asked, use `-WizTree <path>`, `-InstallWizTree` or `-NoWizTree`.

WizTree is free for personal use only. Use at work needs a [supporter code](https://diskanalyzer.com/donate).

### Uninstall

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1 -Uninstall
```

This keeps your list in `%APPDATA%\CleanSweep` and leaves WizTree installed.

## Use

The list starts empty. Fill it in one of two ways:

- **By hand:** open Clean Sweep and click **Add folder**.
- **With an agent:** open this folder in a coding agent such as Claude Code and ask *"find what fills my disk and add the
  junk to Clean Sweep"*. [AGENTS.md](AGENTS.md) tells it how to look, what counts as proof, and never to clean by itself.

Or from the command line:

```powershell
cd "$env:LOCALAPPDATA\Programs\CleanSweep"
.\wiz scan C:
.\wiz find "*cache*" --min 100MB
.\sweep check "%LOCALAPPDATA%\npm-cache\_cacache"
.\sweep add "%LOCALAPPDATA%\npm-cache\_cacache" --name "npm downloads" --tldr "Copies of packages npm already installed. npm downloads them again when needed."
```

Then look over the list and click **Clean**.

## How it avoids deleting the wrong thing

- **Off-limits places are refused**, both when a folder is added and again right before deleting: whole drives, Windows system
  folders, Program Files, Documents, Desktop, Downloads, Pictures, credential folders, and browser profiles.
- **Links are not followed.** The real location behind a junction is checked, and links inside a folder are left alone.
- **Folders in use are skipped whole**, never half-deleted under a running program.
- **Recent files can be kept.** With an age limit, anything with a file changed in the last N days stays.
- **You see it first.** The size shown and the delete step use the same plan, and documents or photos raise a warning in `sweep`.

**Cleaning is permanent: files do not go to the Recycle Bin.** These checks lower the risk but cannot know what matters to
you, so read the list before you click. The software comes with no warranty (see [LICENSE](LICENSE)).

Clean Sweep itself makes no network connections. Your list, sizes and history stay in `%APPDATA%\CleanSweep`, disk snapshots
in `%LOCALAPPDATA%\wiz`.

## Development

```powershell
cargo test --workspace      # deletes only throwaway folders that it creates
cargo clippy --workspace --all-targets
```

Set `CLEAN_SWEEP_HOME` to a scratch folder to try things without touching your real list. The code layout is described at the end
of [AGENTS.md](AGENTS.md). Issues and pull requests are welcome; a change to what may be deleted needs a test.

## License

[MIT](LICENSE). WizTree is a product of Antibody Software; this project is not affiliated with it.
