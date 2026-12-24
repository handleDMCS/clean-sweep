# Clean Sweep

![Platform: Windows 10 and 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4)
![License: MIT](https://img.shields.io/badge/license-MIT-green)

A one-click disk cleaner for **Windows 10 and 11** that only empties folders on a list you can read.
Every folder on the list comes with a plain-language reason why it is safe to wipe.

An AI coding agent (or you) finds the junk and adds it to the list. **Only you press Clean.**
A [free AI plan is enough](#fill-the-list-with-an-ai-agent-for-free): the search is almost a one-time job.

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
starts the tray icon. It needs no admin rights itself. It asks before doing any of these:

- **setting up WizTree** (see below);
- **starting the tray icon with Windows**, so that it is still there after a restart. You can change this later at the bottom of
  the dashboard;
- **putting a Clean Sweep icon on your desktop**.

Windows may hide the tray icon behind the **^** arrow next to the clock: drag it out to keep it in view. To have Clean Sweep on
the taskbar, right-click it in the Start menu and choose *Pin to taskbar*. Windows leaves both of these to you.

To answer the questions up front, use `-StartWithWindows yes` and `-DesktopIcon yes` (or `no`).

### WizTree

`wiz` reads the disk through WizTree, a separate program that is not part of this project. The installer looks for it and
lets you choose:

- **Use the copy you have.** It is found automatically in the usual places, or you give its path.
- **Install it now** from its official winget package. Windows asks for admin rights for this step.
  The installer always picks **version 4.35**, the one Clean Sweep is tested with, so a new WizTree release cannot break a fresh
  install. If your copy is older, it offers to update it, because 4.35 also fixes security issues.
- **Continue without it.** The dashboard, tray icon and `sweep` work without WizTree; only `wiz scan` needs it.

To choose without being asked, use `-WizTree <path>`, `-InstallWizTree` or `-NoWizTree`.

If you later move to a newer WizTree, `wiz` checks the layout of its export on every scan. When it does not recognise the
columns, it stops with an error instead of showing wrong numbers.

WizTree is free for personal use only. Use at work needs a [supporter code](https://diskanalyzer.com/donate).

### Uninstall

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1 -Uninstall
```

This removes the program, its shortcuts and the start-with-Windows setting. It keeps your list in `%APPDATA%\CleanSweep` and leaves WizTree installed.

## Use

The list starts empty. Fill it once, look it over, then click **Clean** whenever the tray light turns red.

### Fill the list with an AI agent, for free

You do not need a paid AI plan. Searching the disk is the only part that uses AI, and it is **almost a one-time job**: once the
list is made, Clean Sweep measures and cleans those folders by itself, without AI. Ask an agent again only when something new
fills the disk.

If you are on a free tier, use one of these. Both read [AGENTS.md](AGENTS.md) by themselves:

| Agent | What is free | Get it |
|---|---|---|
| **Google Antigravity** | A weekly quota with a personal Google account ([plans](https://antigravity.google/docs/plans)) | [antigravity.google](https://antigravity.google) |
| **opencode** (open source) | Models with "Free" in their name; which ones changes over time ([list](https://opencode.ai/docs/console/models/)) | Desktop app, or `npm install -g @opencode/cli` ([docs](https://opencode.ai/docs/)) |

Already paying for Claude Code, Codex or another coding agent? That works too.

1. Install Clean Sweep and WizTree as described above.
2. Open the `clean-sweep` folder in the agent. For opencode in a terminal: `cd clean-sweep`, then `opencode`, then pick a free
   model with `/models`.
3. Paste this:

   > Follow AGENTS.md. Scan C:, find the biggest junk folders and add the safe ones to Clean Sweep. Start with the ten largest.
   > Do not delete anything.

4. Open Clean Sweep, read the reason under each folder and untick or remove what you do not want. Then click **Clean**.

If the free quota runs out halfway, nothing is lost: every folder already added stays on the list. Continue later with
*"Run sweep list, then continue where we stopped."*

Two things to know about free models:

- **Check their work.** Smaller models make more mistakes. Clean Sweep refuses protected places whoever adds them, but you decide
  about the rest.
- **They see your folder and file names**, including your Windows user name, and sometimes file contents if the agent opens a file.
  Some free models use this data for training. Antigravity lets you opt out in its settings; for opencode, the list above
  says what each free model does.

### Fill the list by hand, without AI

Click **Add folder** in Clean Sweep, or use the command line:

```powershell
cd "$env:LOCALAPPDATA\Programs\CleanSweep"
.\wiz scan C:
.\wiz find "*cache*" --min 100MB
.\sweep check "%LOCALAPPDATA%\npm-cache\_cacache"
.\sweep add "%LOCALAPPDATA%\npm-cache\_cacache" --name "npm downloads" --tldr "Copies of packages npm already installed. npm downloads them again when needed."
```

## How it avoids deleting the wrong thing

- **Off-limits places are refused**, both when a folder is added and again right before deleting: whole drives, Windows system
  folders, Program Files, Documents, Desktop, Downloads, Pictures, credential folders, and browser profiles.
- **Links are not followed.** The real location behind a junction is checked, and links inside a folder are left alone.
- **Folders in use are skipped whole**, never half-deleted under a running program.
- **Recent files can be kept.** With an age limit, anything with a file changed in the last N days stays.
- **You see it first.** The size shown and the delete step use the same plan, and documents or photos raise a warning in `sweep`.

**Cleaning is permanent: files do not go to the Recycle Bin.** These checks lower the risk but cannot know what matters to
you, so read the list before you click. The software comes with no warranty (see [LICENSE](LICENSE)).

Clean Sweep itself makes no network connections; an AI agent that you use with it does. Your list, sizes and history stay in `%APPDATA%\CleanSweep`, disk snapshots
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
