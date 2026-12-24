# Clean Sweep

[![Latest release](https://img.shields.io/github/v/release/handleDMCS/clean-sweep)](https://github.com/handleDMCS/clean-sweep/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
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

![The Clean Sweep window: 6.4 GB ready to clean, and a list of folders, each with the reason why it is safe to empty](docs/dashboard.png)

- **13 seconds for 850,000 files.** [WizTree](https://diskanalyzer.com/) reads the drive's own file index instead of opening every
  folder (measured on a 160 GB drive).
- **A free AI plan is enough.** You need the agent about once. After that, everything runs without AI.
- **Under 10 MB of memory.** A small Rust program sits in the tray and measures the listed folders once an hour.
- **A red light instead of a full disk.** The tray icon turns red when 5 GB of junk has piled up; you choose the limit.
- **The AI can add, not delete.** The tools it gets cannot remove a file, and they refuse your documents, passwords, browser
  profiles and Windows itself. The Clean button is yours.

---

# For users

## 1. Install

You need Windows 10 or 11, 64-bit. Nothing else has to be installed first.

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

  ... winget downloads and installs WizTree; Windows asks for admin rights ...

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

The broom icon now sits next to the clock, maybe behind the **^** arrow. The list in the window is still empty; that is the next step.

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

<a name="2-make-your-list"></a>
## 2. Connect your AI agent

Clean Sweep works with the AI tool you already have. The agent reads [AGENTS.md](AGENTS.md), searches your disk and fills the list for
you. You do this about once; come back only when something new fills the disk.

- [Free plan](#free-plan): Google Antigravity or opencode
- [Paid plan](#paid-plan): Claude Code, Codex, Cursor and others
- [No AI](#no-ai): add folders by hand

### Free plan

| | What you get for free | |
|---|---|---|
| **Google Antigravity** | A weekly quota with a personal Google account ([plans](https://antigravity.google/docs/plans)) | [Download](https://antigravity.google) |
| **opencode** | Models with "Free" in their name; which ones changes over time ([list](https://opencode.ai/docs/console/models/)) | [Download](https://opencode.ai/docs/) |

1. Open the extracted `clean-sweep` folder in the app. In opencode, pick a free model with `/models`.
2. Paste this. It starts small, so that it fits in a free quota:

   ```text
   Follow AGENTS.md. Scan C:, find the ten biggest junk folders and add the safe ones
   to Clean Sweep. Do not delete anything.
   ```

3. If the quota runs out halfway, what was added stays. Next time, paste this:

   ```text
   Follow AGENTS.md. Run sweep list, then look for the next ten junk folders
   that are not on it yet. Do not delete anything.
   ```

4. Go to [3. Clean](#3-clean). Smaller models make more mistakes, so read their reasons with more care.

### Paid plan

These steps use Claude Code, which needs a paid Claude plan. Codex, Cursor and other agents that read `AGENTS.md` work the same way:
open the folder, paste the prompt.

**Step 1. Open the `clean-sweep` folder in Claude Code**

| In the terminal | In the Claude desktop app |
|---|---|
| Install it once, in PowerShell: `irm https://claude.ai/install.ps1 \| iex` | Install the [desktop app](https://code.claude.com/docs/en/desktop-quickstart) and sign in |
| Open the extracted `clean-sweep` folder in Explorer, type `powershell` in the address bar and press Enter | Open the **Code** tab and choose **Local** |
| Type `claude`, press Enter and sign in the first time | Click the project folder, then **Open folder…**, and pick `clean-sweep` |

**Step 2. Paste the first prompt**

```text
Follow AGENTS.md. Scan all my drives and go through every folder above 200 MB that could be junk.
Look inside before you decide. Add what is safe to Clean Sweep, and give me a table of what you
left out and why. Do not delete anything.
```

**Step 3. Let it work**

- Windows may ask for admin rights once per drive: that is WizTree reading the drive.
- Claude may ask before it runs `wiz` or `sweep`. Neither can delete your files.
- At the end you get what was added, what was left out, and the new total.

**Step 4. Check the list in Clean Sweep**

1. Open Clean Sweep from the Start menu or the tray. The new folders are already there.
2. Read the reason under each one. Click its path to look inside with Explorer.
3. Not sure about one? Untick it, and ask Claude:

   ```text
   Look again at "npm downloads" in sweep list. Show me what is inside, which program made it,
   and what I would notice after wiping it.
   ```

4. Click **Clean**.

**Later, when something new fills the disk**

```text
Follow AGENTS.md. Scan C: again and run sweep list. Find big junk that is not on the list yet and
add what is safe, and check that the old entries are still right. Do not delete anything.
```

### No AI

1. Open Clean Sweep and click **Add folder**.
2. Pick the folder. Clean Sweep tells you at once whether it is allowed and how much is in it.
3. Give it a name and write down why it is safe to wipe, then click **Add**.

### What the AI gets to see

| | |
|---|---|
| **Sent to the AI provider** | Names of the folders and files it looks at, including your Windows user name, and the contents of files it opens |
| **Used for training?** | By some free models. Antigravity lets you opt out in its settings; for opencode, the model list above says what each free model does |
| **Sent by Clean Sweep itself** | Nothing |

## 3. Clean

1. Open Clean Sweep and read the reason under each folder.
2. Untick what you want to keep.
3. Click **Clean**.
4. Do it again whenever the tray light turns red.

**Deleted files do not go to the Recycle Bin.** So before it deletes anything, Clean Sweep checks again that:

- the folder is not a protected place, even through a link: whole drives, Windows system folders, Program Files, Documents, Desktop, Downloads,
  Pictures, credentials, browser profiles;
- no program has a file open in it, otherwise the item is skipped whole;
- it is old enough, for folders such as Temp, where the last days are kept.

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
