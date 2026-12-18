# Build a single fast dev executable (no release optimization flags).
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build -p mioclip-app --bin MioClip
    if ($LASTEXITCODE) { throw 'MioClip dev build failed' }
    Write-Output (Join-Path $PWD 'target\debug\MioClip.exe')
} finally { Pop-Location }
