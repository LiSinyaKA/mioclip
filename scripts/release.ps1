# flyclip release build.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Run
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -SkipChecks
#
# Builds an optimised flyclip.exe, drops it in dist\ next to a zip, and prints
# what it produced. Tests and clippy run first by default: this script's output
# is what gets handed to someone else, and shipping something that does not
# pass its own checks is not worth the seconds saved.

[CmdletBinding()]
param(
    # Launch flyclip once the build finishes.
    [switch]$Run,
    # Skip tests and clippy. For iterating, not for anything you hand out.
    [switch]$SkipChecks,
    # Leave the zip out and produce only the loose exe.
    [switch]$NoArchive
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    function Step($text) { Write-Host "==> $text" -ForegroundColor Cyan }
    function Fail($text) { Write-Host "!!  $text" -ForegroundColor Red; exit 1 }

    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Fail 'cargo is not on PATH. Install Rust from https://rustup.rs and reopen the shell.'
    }

    # Read the version straight out of the workspace manifest rather than
    # keeping a copy here that would quietly go stale.
    $version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"(.+)"' |
        Select-Object -First 1).Matches[0].Groups[1].Value
    Step "flyclip $version"

    if (-not $SkipChecks) {
        Step 'cargo test --workspace'
        cargo test --workspace --quiet
        if ($LASTEXITCODE -ne 0) { Fail 'tests failed; nothing was built' }

        Step 'cargo clippy --workspace --all-targets -- -D warnings'
        cargo clippy --workspace --all-targets --quiet -- -D warnings
        if ($LASTEXITCODE -ne 0) { Fail 'clippy found something; nothing was built' }
    } else {
        Write-Host '    (checks skipped)' -ForegroundColor DarkYellow
    }

    Step 'cargo build --release -p flyclip'
    cargo build --release -p flyclip
    if ($LASTEXITCODE -ne 0) { Fail 'the release build failed' }

    $exe = Join-Path $root 'target\release\flyclip.exe'
    if (-not (Test-Path $exe)) { Fail "expected $exe, and it is not there" }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $staged = Join-Path $dist 'flyclip.exe'
    Copy-Item $exe $staged -Force

    if (-not $NoArchive) {
        $archive = Join-Path $dist "flyclip-$version-windows-x64.zip"
        if (Test-Path $archive) { Remove-Item $archive }
        Compress-Archive -Path $staged -DestinationPath $archive
    }

    $size = [math]::Round((Get-Item $staged).Length / 1MB, 2)
    Write-Host ''
    Step 'done'
    Write-Host "    exe   $staged  ($size MB)"
    if (-not $NoArchive) { Write-Host "    zip   $archive" }
    Write-Host ''
    Write-Host '    flyclip has no window at startup - look for the tray icon.' -ForegroundColor DarkGray
    Write-Host '    Settings: %APPDATA%\flyclip\settings.json' -ForegroundColor DarkGray

    if ($Run) {
        Step 'starting flyclip'
        Start-Process $staged
    }
} finally {
    Pop-Location
}
