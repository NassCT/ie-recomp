# Runs the launcher in development with a game kit you built yourself (docs/development.md).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev.ps1 -Kit C:\kits\ie-recomp-kit-0.1.58-windows.zip
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev.ps1 -Built   # the exe of "npm run tauri build"
#
# -Kit: a kit .zip or an unpacked kit folder (IE_RECOMP_DEV_KIT). Without it, the newest
#       ie-recomp-kit-*-windows.zip in ..\ie-recomp-engine\build\release (or ..\kits, ..\ie2-recomp\build\release).
# The development launcher uses its own folders, laid out like the player's (paths.rs):
# %APPDATA%\IE Recomp Dev (settings, saves, mods, savestates, logs, backups),
# %LOCALAPPDATA%\IE Recomp Dev (cartridge copy, prepared game, kit, web view data) and
# Pictures\IE Recomp Dev (screenshots); never the player's real folders.
# The game's interface is the one chosen in its own menu (Display); $env:NTR_INTERFACE = "original",
# "original_hd" or "new" before the script forces one for the test.
# -Dir: everything in this directory (IE_RECOMP_DIR), with prepared binaries grouped in game/
#       and edition artwork in artwork/. Existing player data stays where it is.
# -LegacyLayout: keep the previous flat development layout, even with -Dir.
param(
    [string]$Kit = "",
    [string]$Dir = "",
    [switch]$Built,
    [switch]$LegacyLayout
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $Kit) {
    $parent = Split-Path -Parent $root
    $release = @((Join-Path $parent "ie-recomp-engine\build\release"), (Join-Path $parent "kits"),
                 (Join-Path $parent "ie2-recomp\build\release"))
    $found = Get-ChildItem -Path $release -Filter "ie-recomp-kit-*-windows.zip" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $found) { throw "No kit given (-Kit) and no ie-recomp-kit-*-windows.zip in $($release -join ' or ')" }
    $Kit = $found.FullName
}
if (-not (Test-Path -LiteralPath $Kit)) { throw "Kit not found: $Kit" }
$env:IE_RECOMP_DEV_KIT = (Resolve-Path -LiteralPath $Kit).ProviderPath
$env:IE_RECOMP_DEV = "1"
# Only for the kits older than that choice, whose new screens were a switch; the others do not read it.
if (-not $env:NTR_NATIVE_SCREENS) { $env:NTR_NATIVE_SCREENS = "1" }
# To test « Report a bug » against your bot locally, set $env:IE_REPORT_URL before running this script.
Write-Host "Kit:     $env:IE_RECOMP_DEV_KIT"
$screens = if ($env:NTR_INTERFACE) { $env:NTR_INTERFACE } else { "the choice in the game, Display page" }
Write-Host "Screens: $screens"
if ($Dir) {
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $env:IE_RECOMP_DIR = (Resolve-Path -LiteralPath $Dir).ProviderPath
    if ($LegacyLayout) {
        Remove-Item Env:IE_RECOMP_LAYOUT -ErrorAction SilentlyContinue
    } else {
        $env:IE_RECOMP_LAYOUT = "organized"
    }
    Write-Host "Folder:  $env:IE_RECOMP_DIR"
} else {
    Remove-Item Env:IE_RECOMP_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:IE_RECOMP_LAYOUT -ErrorAction SilentlyContinue
    Write-Host "Folders: $(Join-Path $env:APPDATA 'IE Recomp Dev'), $(Join-Path $env:LOCALAPPDATA 'IE Recomp Dev')"
}

Push-Location $root
try {
    if ($Built) {
        $exe = Join-Path $root "src-tauri\target\release\ie2-launcher.exe"
        if (-not (Test-Path -LiteralPath $exe)) { throw "Not built yet: run npm run tauri build" }
        & $exe
    } else {
        if (-not (Test-Path -LiteralPath "node_modules")) {
            npm ci
            if ($LASTEXITCODE) { exit $LASTEXITCODE }
        }
        npm run tauri dev
    }
} finally {
    Pop-Location
}
