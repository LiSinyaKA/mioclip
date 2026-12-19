# mioclip, in a console, with the log on screen.
#
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1 -Log debug
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1 -Example spike
#
# Launch MioClip via `nsh run`, or run a Rust diagnostic example with `-Example`.

[CmdletBinding()]
param(
    # Tracing filter, in RUST_LOG syntax. `debug` turns on the capture chain's
    # per-selection reporting.
    [string]$Log = 'mioclip_app=debug,mioclip_runtime=debug,mioclip_core=debug,mioclip_ext=info,mioclip_exec=debug',
    # Run one of the examples instead of the app: spike, hooktest, corpus, clipprobe.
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
    # through a pipeline. mioclip writes its own log file instead — the path is
    # printed on its first line.
    Write-Host '    log file: %LOCALAPPDATA%\com.unifan.mioclip\local\mioclip.log' -ForegroundColor DarkGray

    if ($Example) {
        # Each example lives in the crate that owns what it exercises.
        $crate = switch ($Example) {
            'spike'       { 'mioclip-core' }
            'hooktest'    { 'mioclip-core' }
            'corpus'      { 'mioclip-ext' }
            'clipprobe'   { 'mioclip-core' }
            default       { '' }
        }
        if (-not $crate) {
            Write-Host "!!  unknown example '$Example'" -ForegroundColor Red
            Write-Host '    try: spike, hooktest, corpus, clipprobe'
            exit 1
        }
        Write-Host "==> cargo run -p $crate --example $Example" -ForegroundColor Cyan
        cargo run -p $crate --example $Example
    } else {
        Write-Host '==> nsh run -v' -ForegroundColor Cyan
        Write-Host '    Ctrl+C here to quit, or use the tray menu.' -ForegroundColor DarkGray
        nsh run -v
    }
} finally {
    Pop-Location
}
