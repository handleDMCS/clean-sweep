# Clean Sweep

[![Latest release](https://img.shields.io/github/v/release/handleDMCS/clean-sweep)](https://github.com/handleDMCS/clean-sweep/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT license](https://img.shields.io/badge/license-MIT-green)](LICENSE)

**Your C: drive is full again, and you don't know which of these folders you can delete.**

A disk scanner tells you that `_cacache` takes 4 GB. It does not tell you whether something breaks when it is gone. A cleaner
app deletes things for you, but does not say what or why. So you search the web folder by folder, win back some space, and a few
weeks later the same caches have grown back and you start over.

Clean Sweep lets you answer that question once per folder. An AI agent goes through your disk and makes a list: this folder, what
is in it, what brings it back if you wipe it. You read the list and keep what you agree with. From then on, a full disk is one
click.

![The Clean Sweep window: 6.4 GB ready to clean, and a list of folders, each with the reason why it is safe to empty](docs/dashboard.png)

The first look at your disk is quick, because [WizTree](https://diskanalyzer.com/) reads the drive's own file index instead of
opening every folder: about 850,000 files in 13 seconds on a 160 GB drive. After that the AI is done. A small Rust program sits in
the tray with less than 10 MB of memory, measures the listed folders once an hour, and turns its light red when 5 GB of junk has
piled up. Since you need the agent about once, the free plan of an AI tool is enough.

The tools the agent works with can add to the list but not delete, and they refuse your documents, passwords, browser profiles and
Windows itself. The Clean button is yours.

---

# For users

## 1. Install

You need Windows 10 or 11, 64-bit. Nothing else has to be installed first.

1. Download [**clean-sweep-windows-x64.zip**](https://github.com/handleDMCS/clean-sweep/releases/latest/download/clean-sweep-windows-x64.zip)
   and extract it (right-click, *Extract All*).
2. Open the extracted `clean-sweep` folder and double-click **install.cmd**.
3. Answer three questions:
   - **WizTree:** use the copy you have, let the installer get it, or go without. The AI setup below needs it.
   - **Keep the tray icon after a restart?**
   - **Put an icon on the desktop?**

Keep the extracted folder: your AI agent works from it in the next step.

<details>
<summary><b>Windows says "Windows protected your PC" or "unknown publisher"</b></summary>

The programs are not signed, because signing certificates cost money, so Windows does not know them. To check that your download is
the file that GitHub built from this source code, compare this with the `.sha256` file on the
[release page](https://github.com/handleDMCS/clean-sweep/releases/latest):

```powershell
Get-FileHash clean-sweep-windows-x64.zip
```

If they match and you trust this project, choose *More info*, then *Run anyway*. You can also [build it yourself](#build-from-source).
</details>

<details>
<summary><b>About WizTree</b></summary>

WizTree is a separate program by Antibody Software, not part of this project. It is free for personal use; use at work needs a
[supporter code](https://diskanalyzer.com/donate). The installer gets version 4.35 through winget, the version Clean Sweep is tested
with, and Windows asks for admin rights for that step.
</details>

## 2. Make your list

Pick the way that fits you. You do this about once; come back only when something new fills the disk.

### With a free AI plan

| | What you get for free | |
|---|---|---|
| **Google Antigravity** | A weekly quota with a personal Google account ([plans](https://antigravity.google/docs/plans)) | [Download](https://antigravity.google) |
| **opencode** | Models with "Free" in their name; which ones changes over time ([list](https://opencode.ai/docs/console/models/)) | [Download](https://opencode.ai/docs/) |

1. Open the extracted `clean-sweep` folder in the app. In opencode, pick a free model with `/models`.
2. Paste this. It starts small, so that it fits in a free quota:

   > Follow AGENTS.md. Scan C:, find the ten biggest junk folders and add the safe ones to Clean Sweep. Do not delete anything.

3. If the quota runs out halfway, what was added stays. Next time, say:

   > Follow AGENTS.md. Run sweep list, then look for the next ten junk folders that are not on it yet.

Smaller models make more mistakes, so read their reasons with more care.

### With a paid AI plan

Claude Code, Codex, Cursor and other coding agents that read `AGENTS.md` or `CLAUDE.md` all work. Open the extracted
`clean-sweep` folder in yours and let it go through everything in one run:

> Follow AGENTS.md. Scan all my drives and go through every folder above 200 MB that could be junk. Look inside before you decide.
> Add what is safe to Clean Sweep, and give me a table of what you left out and why. Do not delete anything.

### Without AI

Open Clean Sweep and click **Add folder**. It checks the folder and asks you for the reason.

### What the AI gets to see

Whichever agent you use, its provider receives the folder and file names it looks at, including your Windows user name, and the
contents of files it opens. Some free models use this for training. Antigravity lets you opt out in its settings; for opencode, the
model list above says what each free model does. Clean Sweep itself sends nothing anywhere.

## 3. Clean

Open Clean Sweep, read the reason under each folder, untick what you want to keep, and click **Clean**. Do it again whenever the
tray light turns red.

**Deleted files do not go to the Recycle Bin.** So before it deletes anything, Clean Sweep checks again that:

- the folder is not a protected place, even through a link: whole drives, Windows, Program Files, Documents, Desktop, Downloads,
  Pictures, credentials, browser profiles;
- no program has a file open in it, otherwise the item is skipped whole;
- it is old enough, for folders such as Temp, where the last days are kept.

These checks cannot know what matters to you. Reading the list is your part, and there is no warranty.

**Tips.** If Windows hides the tray icon behind the **^** arrow next to the clock, drag it out. For the taskbar, right-click Clean
Sweep in the Start menu and choose *Pin to taskbar*.

## Uninstall

In the extracted folder, open a terminal and run `.\install.cmd -Uninstall`. It removes the programs, shortcuts and startup entry. Your
list stays in `%APPDATA%\CleanSweep` and WizTree stays installed.

---

# For developers

## Build from source

You need [Rust](https://rustup.rs) 1.90 or newer and the Visual Studio C++ Build Tools, which the Rust installer offers to set up.

```powershell
git clone https://github.com/handleDMCS/clean-sweep.git
cd clean-sweep
.\install.cmd
```

The same installer builds the programs first when it runs from the source code. To skip its questions: `-WizTree <path>`,
`-InstallWizTree` or `-NoWizTree`, `-StartWithWindows yes|no`, `-DesktopIcon yes|no`.

## How it fits together

| Program | Role | Can it delete? |
|---|---|---|
| `clean-sweep.exe` | Dashboard and tray icon | Yes, on the user's click |
| `sweep.exe` | Edits the list: `list`, `check`, `add`, `edit`, `remove`, `settings` | No |
| `wiz.exe` | Runs WizTree and answers from its result: `scan`, `status`, `top`, `find`, `info` | No |

They are installed in `%LOCALAPPDATA%\Programs\CleanSweep`. All state is plain JSON in `%APPDATA%\CleanSweep`, and `sweep` and `wiz` print
JSON with `--json`:

```powershell
.\wiz scan C:
.\wiz find "*cache*" --min 100MB
.\sweep check "%LOCALAPPDATA%\npm-cache\_cacache"
.\sweep add "%LOCALAPPDATA%\npm-cache\_cacache" --name "npm downloads" --tldr "Copies of packages npm already installed. npm downloads them again when needed."
```

[AGENTS.md](AGENTS.md) is what agents follow: how to search, what counts as proof that a folder is junk, and a map of the code.

## Change it

```powershell
cargo test --workspace      # deletes only throwaway folders that it creates
cargo clippy --workspace --all-targets
```

Set `CLEAN_SWEEP_HOME` to a scratch folder to try things without touching your real list. Issues and pull requests are welcome; a
change to what may be deleted needs a test.

**WizTree version.** It is pinned at the top of `install.ps1`, and a GitHub check installs it and compares a scan with what Windows
reports. If a newer WizTree changes its export columns, `wiz` stops with an error instead of showing wrong numbers.

**Releases.** Set the version in `Cargo.toml` and push a tag such as `v0.1.0`. GitHub builds the zip, installs it on a clean machine with Rust
hidden, and publishes it only if that works. `scripts\package.ps1` builds the same zip locally.

## License

[MIT](LICENSE). Not affiliated with Antibody Software, the maker of WizTree.
