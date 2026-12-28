# Clean Sweep

[![Latest release](https://img.shields.io/github/v/release/handleDMCS/clean-sweep)](https://github.com/handleDMCS/clean-sweep/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
![Linux, from source](https://img.shields.io/badge/Linux-from%20source-333333)
[![MIT license](https://img.shields.io/badge/license-MIT-green)](LICENSE)

**Windows PCs fill up on their own.** Every update, installer, browser and developer tool leaves temporary files behind: old
setup files in Temp, downloaded Windows updates, web caches, copies of packages you installed once. Much of it is never cleaned up,
so the C: drive shrinks month after month, even when you save nothing new. Then the red bar appears, and:

- **You can see what is big, but not what is safe.** A disk scanner shows a 4 GB folder called `_cacache`. It does not say what
  breaks if you delete it.
- **The junk hides in dozens of places.** Each program keeps its own cache, deep inside hidden folders such as `AppData`.
- **Cleaner apps ask for blind trust.** They delete a lot and explain little.
- **It never stays clean.** The caches grow back, and a few weeks later you look up the same folders again.

Clean Sweep turns that into one list you check once. An AI agent goes through your disk and writes down, for each junk folder, what
is in it and what brings it back if you wipe it. You keep what you agree with. From then on, a full disk is one click.

The idea comes from [WizTree](https://diskanalyzer.com/), which shows what fills a disk within seconds. Clean Sweep
uses it for every scan and adds the missing half: what is safe to delete.

![The Clean Sweep window: 6.4 GB ready to clean, and a list of folders, each with the reason why it is safe to empty](docs/dashboard.png)

- **13 seconds for 850,000 files.** [WizTree](https://diskanalyzer.com/) reads the drive's own file index instead of opening every
  folder (measured on a 160 GB drive).
- **A free AI plan is enough.** You need the agent about once. After that, everything runs without AI.
- **Under 10 MB of memory.** A small Rust program sits in the tray and measures the listed folders once an hour.
- **A red light instead of a full disk.** The tray icon turns red when 5 GB of junk has piled up, or at a limit you choose.
- **The AI can add, not delete.** The tools it gets cannot remove a file, and they refuse your documents, passwords, browser
  profiles and Windows itself. The Clean button is yours.

---

# For users

## 1. Install

You need Windows 10 or 11, 64-bit. Nothing else has to be installed first. For Linux, see [below](#on-linux).

1. Download [**clean-sweep-windows-x64.zip**](https://github.com/handleDMCS/clean-sweep/releases/latest/download/clean-sweep-windows-x64.zip)
   and extract it (right-click, *Extract All*).
2. Open the extracted `clean-sweep` folder and double-click **install.cmd**.
3. Answer three questions: WizTree, tray icon after a restart, desktop icon.

<details>
<summary><b>What you should see, if WizTree is not on your PC yet</b></summary>

```text
The wiz scanner reads the disk through WizTree, a separate program by Antibody Software.
WizTree is free for personal use; use at work needs a supporter code (https://diskanalyzer.com/donate).
WizTree was not found on this computer.
  1  Install version 4.35 now with winget
  2  Use another copy that I have
  3  Continue without it
Your choice: 1
Keep the tray icon after a restart (start with Windows)? [Y/n]: y
Put a Clean Sweep icon on the desktop? [Y/n]: y

  ... winget downloads and installs WizTree, and Windows asks for admin rights ...

WizTree: C:\Program Files\WizTree\WizTree64.exe (version 4.35)
Installed to C:\Users\you\AppData\Local\Programs\CleanSweep
Search for 'Clean Sweep' in the Start menu.
Press any key to continue . . .
```
</details>

<details>
<summary><b>What you should see, if you already have WizTree</b></summary>

The first question looks like this, and Enter is enough. The rest is the same.

```text
Found: C:\Program Files\WizTree\WizTree64.exe (version 4.35)
  1  Use this copy (default)
  2  Use another copy that I have
  3  Continue without it
Your choice:
```
</details>

The broom icon now sits next to the clock, maybe behind the **^** arrow. The list in the window is still empty. Filling it is the next step.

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

WizTree is a separate program by Antibody Software, not part of this project. It is free for personal use. Use at work needs a
[supporter code](https://diskanalyzer.com/donate). The installer gets version 4.35 through winget, the version Clean Sweep is tested
with, and Windows asks for admin rights for that step.
</details>

### On Linux

There is no ready-made download: `install.sh` builds it, which needs [Rust](https://rustup.rs) 1.90 or newer.

```bash
git clone --branch cachyos https://github.com/handleDMCS/clean-sweep.git
cd clean-sweep
./install.sh
```

It asks one question, whether to show the tray icon each time you sign in, and needs no root. The rest of this page applies, with
these differences:

- **No WizTree.** `wiz` reads the disk by itself: 540,000 files in 4 seconds, and in 1 second when the system has seen them before
  (measured on a USB SSD with Btrfs).
- **Files in use.** Windows refuses to move them, Linux does not. So Clean Sweep looks up which files programs have open, those in a
  sandbox such as Flatpak too, and leaves these items whole. When it runs in a sandbox itself it cannot see them, and does not clean.
- **Your own files only.** It has no root rights, so caches of the system, such as downloaded packages, are not for this list.
- **The tray icon** needs a desktop that shows them, such as KDE Plasma. It takes about 10 MB, and the window about 70 MB while it is open.
- **Tried on** CachyOS with KDE Plasma 6 and Wayland.

<a name="2-make-your-list"></a>
## 2. Connect your AI agent

Any coding agent that can read files and run commands on your PC will do. Open the extracted `clean-sweep` folder in it and say what you
want in your own words. [AGENTS.md](AGENTS.md) in that folder tells it how to search, what counts as junk, and to leave the cleaning
to you.

Most people do this about once, and come back when something new fills the disk. The tools and prompts below are suggestions to
get you started.

- [On a free plan](#free-plan)
- [On a paid plan](#paid-plan)
- [Manual setup](#manual-setup)

### Free plan

If you don't have an agent yet, we recommend one of these two:

- **[Google Antigravity](https://antigravity.google):** a weekly quota with a personal Google account
  ([plans](https://antigravity.google/docs/plans)).
- **[opencode](https://opencode.ai/docs/):** open source, with a changing choice of free models
  ([list](https://opencode.ai/docs/console/models/)). Pick one with `/models`.

Free quotas are limited, so it helps to start small. For example:

```text
Follow AGENTS.md. Find the ten biggest junk folders on C: and add the safe ones to Clean Sweep.
```

Whatever was added stays on the list, even if the quota runs out halfway. To pick it up again later, something like:

```text
Follow AGENTS.md. See what is already on the Clean Sweep list, then look for the next ten.
```

Smaller models make more mistakes, so give their reasons a closer look before you clean.

### Paid plan

With more quota you can let the agent go through everything in one run. Here is how that looks in Claude Code. Codex, Cursor and others
work much the same.

**1. Open the `clean-sweep` folder**

- **Terminal:** open the folder in Explorer, type `powershell` in the address bar, press Enter, then run `claude`.
- **Desktop app:** in the **Code** tab, choose **Local**, then **Open folder…**.

**2. Tell it what you want.** A sample to adapt, with your own drives, sizes or folders to skip:

```text
Follow AGENTS.md. Scan all my drives and look into every folder above 200 MB that could be junk.
Add what is safe to Clean Sweep, and show me what you left out and why.
```

**3. Let it work.** Windows may ask for admin rights when WizTree reads a drive. Claude may ask before it runs `wiz` or `sweep`. Neither
can delete your files.

**4. Look over the result in Clean Sweep.** New folders show up by themselves, each with its reason. Click a path to look inside.

You can keep talking to the agent about the list. A few ideas:

```text
What is inside "npm downloads", and what would I notice after wiping it?
```

```text
I work with Docker and Python every day. Is anything on the list a bad idea for me?
```

```text
My disk is filling up again. Scan C: and see if there is new junk worth adding.
```

### Manual setup

You can also build the list yourself, without an agent. Click **Add folder** in Clean Sweep and pick a folder. It tells you at once whether the folder is allowed and how much is in it. Add a
name and a short note on why it is safe to wipe, and it is on the list.

### What the AI gets to see

| | |
|---|---|
| **Sent to the AI provider** | Names of the folders and files it looks at, including your Windows user name, and the contents of files it opens |
| **Used for training?** | By some free models. Antigravity lets you opt out in its settings. For opencode, the model list above says what each free model does |
| **Sent by Clean Sweep itself** | Nothing |

## 3. Clean

1. Open Clean Sweep and read the reason under each folder.
2. Untick what you want to keep.
3. Click **Clean**.
4. Do it again whenever the tray light turns red.

**Deleted files do not go to the Recycle Bin.** So before it deletes anything, Clean Sweep checks again that:

- the folder is not a protected place, even through a link: whole drives, Windows system folders, Program Files, Documents, Desktop, Downloads,
  Pictures, credentials, browser profiles
- no program has a file open in it, otherwise the item is skipped whole
- it is old enough, for folders such as Temp, where the last days are kept

These checks cannot know what matters to you. Reading the list is your part, and there is no warranty.

**Keep it in view**

- **Next to the clock:** if Windows hides the tray icon behind the **^** arrow, drag it out.
- **On the taskbar:** right-click Clean Sweep in the Start menu and choose *Pin to taskbar*.

## Uninstall

Open a terminal in the extracted folder and run:

```powershell
.\install.cmd -Uninstall
```

- **Removed:** the programs, shortcuts and startup entry.
- **Kept:** your list in `%APPDATA%\CleanSweep`, the last scan in `%LOCALAPPDATA%\wiz`, and WizTree.

On Linux it is `./install.sh --uninstall`. It keeps your list in `~/.config/clean-sweep` and the last scan in `~/.cache/wiz`.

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
| `wiz.exe` | Runs WizTree, or on Linux reads the disk itself, and answers from the result: `scan`, `status`, `top`, `find`, `info` | No |

They are installed in `%LOCALAPPDATA%\Programs\CleanSweep`, on Linux in `~/.cargo/bin`. All state is plain JSON in `%APPDATA%\CleanSweep`, and `sweep` and `wiz` print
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

Code for one system is in a file named `windows.rs` or `linux.rs`, or behind `cfg`. On Linux one more test needs a mount namespace of
its own: `unshare -rm cargo test -- --ignored`.

Set `CLEAN_SWEEP_HOME` to a scratch folder to try things without touching your real list. Issues and pull requests are welcome. A
change to what may be deleted needs a test.

**WizTree version.** It is pinned at the top of `install.ps1`, and a GitHub check installs it and compares a scan with what Windows
reports. If a newer WizTree changes its export columns, `wiz` stops with an error instead of showing wrong numbers.

**Releases.** Set the version in `Cargo.toml` and push a tag such as `v0.1.0`. GitHub builds the zip, installs it on a clean machine with Rust
hidden, and publishes it only if that works. `scripts\package.ps1` builds the same zip locally.

## Credits

[WizTree](https://diskanalyzer.com/) by Antibody Software inspired this project and does all the scanning on Windows. If you like it, consider
[supporting its author](https://diskanalyzer.com/donate). Clean Sweep is not affiliated with Antibody Software.

## License

[MIT](LICENSE)
