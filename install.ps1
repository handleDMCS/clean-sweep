# Installs Clean Sweep for the current user (Windows 10 and 11, no admin rights needed).
# From a release zip it installs the ready-made programs in bin\; from the source code it builds them first (needs Rust).
#
#   install.ps1                     asks about WizTree, starting with Windows and a desktop icon
#   install.ps1 -WizTree <path>     uses the copy of WizTree you already have (WizTree64.exe or its folder)
#   install.ps1 -InstallWizTree     installs the WizTree version below with winget
#   install.ps1 -NoWizTree          leaves WizTree out; only the wiz scanner needs it
#   install.ps1 -StartWithWindows yes|no   -DesktopIcon yes|no      answers those questions up front
#   install.ps1 -Uninstall          removes Clean Sweep (your list and WizTree are kept)
param(
    [string]$WizTree, [switch]$InstallWizTree, [switch]$NoWizTree,
    [ValidateSet('yes', 'no')][string]$StartWithWindows,
    [ValidateSet('yes', 'no')][string]$DesktopIcon,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'

# The WizTree version Clean Sweep is tested with. Before changing it, check that winget can still download it
# (old versions disappear) and that the "WizTree" workflow on GitHub passes with it.
$WizTreeVersion = '4.35'

$dest = Join-Path $env:LOCALAPPDATA 'Programs\CleanSweep'
$exe = Join-Path $dest 'clean-sweep.exe'
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Clean Sweep.lnk'
$desktopLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Clean Sweep.lnk'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Stop-Installed {
    # Only the installed copy, matched by its full path.
    Get-Process clean-sweep -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
        Stop-Process -Id $_.Id
        $_.WaitForExit(5000) | Out-Null
    }
}

# Accepts WizTree64.exe or the folder that holds it; returns the full path of the .exe, or nothing.
function Resolve-WizTree([string]$path) {
    $path = "$path".Trim().Trim('"')
    if (-not $path) { return }
    if (Test-Path -LiteralPath $path -PathType Container) { $path = Join-Path $path 'WizTree64.exe' }
    if ((Split-Path $path -Leaf) -eq 'WizTree64.exe' -and (Test-Path -LiteralPath $path -PathType Leaf)) {
        (Get-Item -LiteralPath $path).FullName
    }
}

# Where wiz.exe looks without being told.
function Get-StandardWizTree {
    foreach ($base in $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:LOCALAPPDATA) {
        if ($base) { Join-Path $base 'WizTree\WizTree64.exe' }
    }
}

function Find-WizTree {
    $places = @($env:WIZTREE_EXE, [Environment]::GetEnvironmentVariable('WIZTREE_EXE', 'User')) + @(Get-StandardWizTree)
    # Installed somewhere else: ask the list of installed programs. Read value by value, because one
    # malformed entry of another program makes Get-ItemProperty fail for all of them.
    foreach ($root in 'HKCU:\Software', 'HKLM:\Software', 'HKLM:\Software\WOW6432Node') {
        foreach ($key in Get-ChildItem "$root\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue) {
            if ("$($key.GetValue('DisplayName'))" -like 'WizTree*') { $places += "$($key.GetValue('InstallLocation'))" }
        }
    }
    $onPath = Get-Command WizTree64.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($onPath) { $places += $onPath.Source }
    foreach ($p in $places) {
        $hit = Resolve-WizTree $p
        if ($hit) { return $hit }
    }
}

# Such as 4.31, or nothing when the file does not say.
function Get-WizTreeVersion([string]$path) {
    $v = (Get-Item -LiteralPath $path).VersionInfo
    if ($v.FileMajorPart) { [version]"$($v.FileMajorPart).$($v.FileMinorPart)" }
}

function Test-OldWizTree([string]$path) {
    $v = Get-WizTreeVersion $path
    $v -and $v -lt [version]$WizTreeVersion
}

function Save-WizTreePath([string]$path) {
    [Environment]::SetEnvironmentVariable('WIZTREE_EXE', $path, 'User')
    $env:WIZTREE_EXE = $path
}

function Read-WizTreePath {
    while ($true) {
        $typed = Read-Host 'Path of WizTree64.exe or its folder (empty to go back)'
        if (-not $typed.Trim()) { return }
        $hit = Resolve-WizTree $typed
        if ($hit) { return $hit }
        Write-Host "No WizTree64.exe there."
    }
}

# Decides, but changes nothing yet: returns 'install', 'skip', or the path of the copy to use.
function Select-WizTree([bool]$canAsk) {
    if ($WizTree) {
        $hit = Resolve-WizTree $WizTree
        if (-not $hit) { throw "No WizTree64.exe at $WizTree" }
        return $hit
    }
    if ($InstallWizTree) { return 'install' }
    if ($NoWizTree) { return 'skip' }
    $found = Find-WizTree
    if (-not $canAsk) {
        if ($found) { return $found }
        return 'skip'
    }
    Write-Host ''
    Write-Host 'The wiz scanner reads the disk through WizTree, a separate program by Antibody Software.'
    Write-Host 'WizTree is free for personal use; use at work needs a supporter code (https://diskanalyzer.com/donate).'
    $old = $found -and (Test-OldWizTree $found)
    while ($true) {
        if ($found) {
            Write-Host "Found: $found (version $(Get-WizTreeVersion $found))"
            Write-Host '  1  Use this copy (default)'
        } else {
            Write-Host 'WizTree was not found on this computer.'
            Write-Host "  1  Install version $WizTreeVersion now with winget"
        }
        Write-Host '  2  Use another copy that I have'
        Write-Host '  3  Continue without it'
        if ($old) { Write-Host "  4  Update to $WizTreeVersion with winget (recommended: security fixes, and the version tested with Clean Sweep)" }
        $answer = (Read-Host 'Your choice').Trim()
        if ($found -and $answer -in '', '1') { return $found }
        if ($answer -eq '1') { return 'install' }
        if ($answer -eq '2') {
            $path = Read-WizTreePath
            if ($path) { return $path }
        }
        if ($answer -eq '3') { return 'skip' }
        if ($old -and $answer -eq '4') { return 'install' }
    }
}

function Set-WizTree([string]$choice) {
    if ($choice -eq 'install') {
        $done = $false
        if (Get-Command winget -ErrorAction SilentlyContinue) {
            # winget shows its own agreements and checks the installer's hash. Windows asks for admin rights.
            winget install --id AntibodySoftware.WizTree --version $WizTreeVersion --exact --source winget | Out-Host
            $done = $LASTEXITCODE -eq 0
        }
        if (-not $done) {
            Write-Warning "winget did not install WizTree $WizTreeVersion. You can get WizTree from https://diskanalyzer.com/download instead."
        }
        # Prefer the freshly installed copy over an older one that WIZTREE_EXE may still name.
        $choice = Get-StandardWizTree | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if (-not $choice) { $choice = Find-WizTree }
        if (-not $choice) { return }
    }
    if ($choice -eq 'skip') {
        Write-Host 'WizTree: not set up. The dashboard and sweep work without it; wiz scan needs it.'
        return
    }
    # wiz checks WIZTREE_EXE first, so set it whenever the choice is not what wiz would find by itself.
    $default = Get-StandardWizTree | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if ($choice -ne $default -or ($env:WIZTREE_EXE -and $env:WIZTREE_EXE -ne $choice)) {
        Save-WizTreePath $choice
        Write-Host 'Saved in the user variable WIZTREE_EXE; terminals opened from now on see it.'
    }
    Write-Host "WizTree: $choice (version $(Get-WizTreeVersion $choice))"
    if (Test-OldWizTree $choice) {
        Write-Warning "This WizTree is older than $WizTreeVersion, which fixes security issues. To update: install.ps1 -InstallWizTree"
    }
}

function Save-Shortcut([string]$path) {
    $s = (New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $s.TargetPath = $exe
    $s.WorkingDirectory = $dest
    $s.IconLocation = "$exe,0"
    $s.Description = 'Free up disk space from temporary folders'
    $s.Save()
}

# True only for our own shortcut, not for another one that happens to have the same name.
function Test-DesktopIcon {
    (Test-Path -LiteralPath $desktopLnk) -and
        (New-Object -ComObject WScript.Shell).CreateShortcut($desktopLnk).TargetPath -eq $exe
}

function Set-DesktopIcon([string]$choice) {
    if ($choice -eq 'yes') { Save-Shortcut $desktopLnk }
    if ($choice -eq 'no' -and (Test-DesktopIcon)) { Remove-Item -LiteralPath $desktopLnk }
}

# The same setting as "Start tray icon with Windows" in the dashboard.
function Test-StartWithWindows {
    $key = Get-Item $runKey -ErrorAction SilentlyContinue
    [bool]($key -and $key.GetValue('CleanSweep'))
}

function Set-StartWithWindows([string]$choice) {
    if ($choice -eq 'yes') {
        if (-not (Test-Path $runKey)) { New-Item $runKey -Force | Out-Null }
        Set-ItemProperty $runKey -Name CleanSweep -Value "`"$exe`" --tray"
    }
    if ($choice -eq 'no') { Remove-ItemProperty $runKey -Name CleanSweep -ErrorAction SilentlyContinue }
}

# Returns 'yes', 'no', or nothing to leave things as they are. Never says yes unless the user did.
function Select-YesNo([string]$given, [bool]$alreadyOn, [bool]$canAsk, [string]$question) {
    if ($given) { return $given }
    if ($alreadyOn -or -not $canAsk) { return }
    while ($true) {
        $answer = (Read-Host "$question [Y/n]").Trim()
        if ($answer -in '', 'y', 'yes') { return 'yes' }
        if ($answer -in 'n', 'no') { return 'no' }
    }
}

if ($Uninstall) {
    Stop-Installed
    Set-StartWithWindows 'no'
    Set-DesktopIcon 'no'
    foreach ($f in $lnk, $exe, (Join-Path $dest 'sweep.exe'), (Join-Path $dest 'wiz.exe')) {
        if (Test-Path $f) { Remove-Item $f }
    }
    if ((Test-Path $dest) -and -not (Get-ChildItem $dest)) { Remove-Item $dest }
    "Removed. Your list is still in $env:APPDATA\CleanSweep"
    if ([Environment]::GetEnvironmentVariable('WIZTREE_EXE', 'User')) { 'The user variable WIZTREE_EXE was left as it is.' }
    return
}

$bin = Join-Path $PSScriptRoot 'bin'
$build = -not (Test-Path -LiteralPath (Join-Path $bin 'clean-sweep.exe'))
if ($build -and -not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw ('This is the source code, and building it needs Rust (https://rustup.rs). ' +
        'To install without Rust, download the ready-made zip: https://github.com/handleDMCS/clean-sweep/releases/latest')
}
# Ask first, so that nobody has to wait for the build to answer.
$canAsk = [Environment]::UserInteractive -and -not [Console]::IsInputRedirected
$choice = Select-WizTree $canAsk
$startChoice = Select-YesNo $StartWithWindows (Test-StartWithWindows) $canAsk 'Keep the tray icon after a restart (start with Windows)?'
$iconChoice = Select-YesNo $DesktopIcon (Test-DesktopIcon) $canAsk 'Put a Clean Sweep icon on the desktop?'

if ($build) {
    Push-Location $PSScriptRoot
    try {
        cargo build --release --locked
        if ($LASTEXITCODE -ne 0) { throw 'The build failed; nothing was installed.' }
    } finally { Pop-Location }
    $bin = Join-Path $PSScriptRoot 'target\release'
}

Stop-Installed
New-Item -ItemType Directory -Force $dest | Out-Null
foreach ($f in 'clean-sweep.exe', 'sweep.exe', 'wiz.exe') {
    Copy-Item -LiteralPath (Join-Path $bin $f) $dest -Force
}

# A Start menu shortcut is what Windows search indexes.
Save-Shortcut $lnk
Set-DesktopIcon $iconChoice
Set-StartWithWindows $startChoice

Set-WizTree $choice
Start-Process $exe -ArgumentList '--tray'
"Installed to $dest"
"Search for 'Clean Sweep' in the Start menu."
if (-not (Test-StartWithWindows)) { 'The tray icon will not come back after a restart. You can change that at the bottom of the dashboard.' }
