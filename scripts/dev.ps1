# flyclip, in a console, with the log on screen.
#
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1 -Log debug
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1 -Example demo
#
# The release build hides its console (`windows_subsystem = "windows"`), which
# is right for a tray app and useless for watching what it does. Debug builds
# keep the console, so this is the way to see the log.

[CmdletBinding()]
param(
    # Tracing filter, in RUST_LOG syntax. `debug` turns on the capture chain's
    # per-selection reporting.
    [string]$Log = 'flyclip=debug,flyclip_core=debug,flyclip_ext=info,flyclip_exec=debug',
    # Run one of the examples instead of the app: demo, spike, hooktest,
    # main_probe, focus_probe, corpus, clipprobe.
    [string]$Example = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $env:RUST_LOG = $Log
    Write-Host "RUST_LOG=$Log" -ForegroundColor DarkGray

    # No piping of the child's output. cargo and tracing both write to stderr,
    # and PowerShell turns that into terminating errors the moment it goes
    # through a pipeline. flyclip writes its own log file instead — the path is
    # printed on its first line.
    Write-Host '    log file: %APPDATA%\flyclip\flyclip.log' -ForegroundColor DarkGray

    if ($Example) {
        # Each example lives in the crate that owns what it exercises.
        $crate = switch ($Example) {
            'demo'        { 'flyclip-ui' }
            'main_probe'  { 'flyclip-ui' }
            'focus_probe' { 'flyclip-ui' }
            'spike'       { 'flyclip-core' }
            'hooktest'    { 'flyclip-core' }
            'corpus'      { 'flyclip-ext' }
            'clipprobe'   { 'flyclip-core' }
            default       { '' }
        }
        if (-not $crate) {
            Write-Host "!!  unknown example '$Example'" -ForegroundColor Red
            Write-Host '    try: demo, main_probe, focus_probe, spike, hooktest, corpus, clipprobe'
            exit 1
        }
        Write-Host "==> cargo run -p $crate --example $Example" -ForegroundColor Cyan
        cargo run -p $crate --example $Example
    } else {
        Write-Host '==> cargo run -p flyclip' -ForegroundColor Cyan
        Write-Host '    Ctrl+C here to quit, or use the tray menu.' -ForegroundColor DarkGray
        cargo run -p flyclip
    }
} finally {
    Pop-Location
}
