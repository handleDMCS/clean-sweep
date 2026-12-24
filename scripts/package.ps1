# Builds the release zip: target\dist\clean-sweep-windows-x64.zip and its .sha256.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$dist = Join-Path $root 'target\dist'
$stage = Join-Path $dist 'clean-sweep'
$zip = Join-Path $dist 'clean-sweep-windows-x64.zip'

Push-Location $root
$flags = $env:RUSTFLAGS
try {
    # Link Microsoft's C++ runtime in, so the programs start on a PC that does not have it.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    cargo build --release --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
    $packages = cargo tree --workspace --locked --target $target -e normal --prefix none --format '{p}|{l}'
    if ($LASTEXITCODE -ne 0) { throw 'cargo tree failed.' }
} finally {
    $env:RUSTFLAGS = $flags
    Pop-Location
}

if (Test-Path $stage) { Remove-Item $stage -Recurse }
New-Item -ItemType Directory -Force (Join-Path $stage 'bin') | Out-Null
foreach ($f in 'clean-sweep.exe', 'sweep.exe', 'wiz.exe') {
    Copy-Item (Join-Path $root "target\$target\release\$f") (Join-Path $stage 'bin')
}
foreach ($f in 'install.cmd', 'install.ps1', 'README.md', 'LICENSE', 'AGENTS.md', 'CLAUDE.md') {
    Copy-Item (Join-Path $root $f) $stage
}
New-Item -ItemType Directory (Join-Path $stage 'docs') | Out-Null
Copy-Item (Join-Path $root 'docs\dashboard.png') (Join-Path $stage 'docs')

# The licences of the libraries inside the programs ask for their notices to travel along.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$notices = New-Object Text.StringBuilder
[void]$notices.AppendLine("The programs contain these open source libraries.")
foreach ($line in $packages | Sort-Object -Unique) {
    if ($line -notmatch '^(\S+) v(\S+)( \(proc-macro\))?\|([^(]*.*?)( \(\*\))?$') { continue }
    $name, $version, $license = $Matches[1], $Matches[2], $Matches[4]
    $dir = Get-Item (Join-Path $cargoHome "registry\src\*\$name-$version") -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $dir) { continue }
    [void]$notices.AppendLine("$([Environment]::NewLine)======== $name $version ($license)")
    Get-ChildItem $dir.FullName -Recurse -Depth 1 -File | Where-Object Name -match '^(LICEN[SC]E|COPYING|NOTICE|OFL|UFL)' | ForEach-Object {
        [void]$notices.AppendLine("$([Environment]::NewLine)-------- $($_.Name)$([Environment]::NewLine)$([IO.File]::ReadAllText($_.FullName))")
    }
}
[IO.File]::WriteAllText((Join-Path $stage 'THIRD-PARTY-LICENSES.txt'), $notices.ToString())

if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $stage $zip
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $(Split-Path $zip -Leaf)$([char]10)")
"$zip"
"$([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB, SHA-256 $hash"
