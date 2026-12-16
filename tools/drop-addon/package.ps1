# Builds the add-on zip and its SHA-256 into dist\ from the checked-out source. -Tag is the release it ships as:
# the updater compares it with the newest release.
param([Parameter(Mandatory)][string]$Tag)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
$dist = Join-Path $root 'dist'
$out = Join-Path $dist 'addon'
Remove-Item $dist -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $out 'mod-runtime') | Out-Null

# crt-static: players need no Visual C++ runtime installed.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --target x86_64-pc-windows-msvc --manifest-path "$root\Cargo.toml" -p mvs-app --bin mvs
if ($LASTEXITCODE) { throw 'The mod runtime did not build.' }
Copy-Item "$root\target\x86_64-pc-windows-msvc\release\mvs.exe" "$out\mod-runtime\MVS Classic.exe"
Copy-Item "$root\LICENSE" "$out\mod-runtime\LICENSE.txt"

$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$refs = '/r:System.Windows.Forms.dll', '/r:System.Web.Extensions.dll', '/r:System.IO.Compression.FileSystem.dll'
& $csc /nologo /target:winexe /optimize $refs "/out:$out\Play Online or Drop Mod.exe" "$PSScriptRoot\Launch.cs" "$PSScriptRoot\Update.cs"
if ($LASTEXITCODE) { throw 'The launcher did not compile.' }
& $csc /nologo /target:winexe /optimize $refs "/out:$out\Play Installed Mods.exe" "$PSScriptRoot\PlayInstalledMods.cs"
if ($LASTEXITCODE) { throw 'The shortcut did not compile.' }

Set-Content -Encoding ascii "$out\mod-runtime\addon-version.txt" $Tag

$zip = Join-Path $dist 'MVS-Classic-Official-Drop-Addon.zip'
Compress-Archive -Path "$out\*" -DestinationPath $zip
"$((Get-FileHash $zip).Hash.ToLower())  MVS-Classic-Official-Drop-Addon.zip" | Set-Content -Encoding ascii "$zip.sha256"
