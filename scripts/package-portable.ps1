# FlyClip Portable Package Builder
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\package-portable.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\package-portable.ps1 -SkipChecks
#

[CmdletBinding()]
param(
    [switch]$SkipChecks,
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

try {
    function Step($text) { Write-Host "==> $text" -ForegroundColor Cyan }
    function Success($text) { Write-Host "[+] $text" -ForegroundColor Green }
    function Fail($text) { Write-Host "[x] $text" -ForegroundColor Red; exit 1 }

    # Ensure cargo is on PATH (common when launched from Explorer without profile)
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
        if (Test-Path $cargoBin) {
            $env:PATH = "$cargoBin;$env:PATH"
        }
    }

    # 1. Read Version
    $versionMatch = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $versionMatch) {
        Fail 'Could not find version in Cargo.toml'
    }
    $version = $versionMatch.Matches[0].Groups[1].Value
    Write-Host "==========================================" -ForegroundColor Magenta
    Write-Host "  FlyClip Portable Package Builder (v$version)" -ForegroundColor Magenta
    Write-Host "==========================================" -ForegroundColor Magenta

    # 2. Checks & Build
    if (-not $NoBuild) {
        if (-not $SkipChecks) {
            Step 'Running workspace tests and checks...'
            cargo test --workspace --quiet
            if ($LASTEXITCODE -ne 0) { Fail 'Tests failed; aborting build' }
            cargo clippy --workspace --all-targets --quiet -- -D warnings
            if ($LASTEXITCODE -ne 0) { Fail 'Clippy found warnings; aborting build' }
            Success 'Tests and checks passed'
        } else {
            Write-Host '    (checks skipped)' -ForegroundColor DarkYellow
        }

        Step 'Building release binary (flyclip.exe)...'
        cargo build --release --bin flyclip
        if ($LASTEXITCODE -ne 0) { Fail 'Release build failed' }
        Success 'Release binary built successfully'
    }

    $exe = Join-Path $root 'target\release\flyclip.exe'
    if (-not (Test-Path $exe)) {
        Fail "Expected binary at $exe, but it was not found."
    }

    # 3. Assemble Portable Staging Directory
    Step 'Assembling portable directory structure...'
    $dist = Join-Path $root 'dist'
    $staging = Join-Path $dist "flyclip-v${version}-windows-x86_64-portable"
    if (Test-Path $staging) {
        Remove-Item -Recurse -Force $staging
    }
    New-Item -ItemType Directory -Force -Path $staging | Out-Null

    # Copy files
    Copy-Item $exe (Join-Path $staging 'flyclip.exe') -Force
    if (Test-Path (Join-Path $root 'assets\flyclip_icon.ico')) {
        Copy-Item (Join-Path $root 'assets\flyclip_icon.ico') (Join-Path $staging 'flyclip_icon.ico') -Force
    }
    if (Test-Path (Join-Path $root 'README.md')) {
        Copy-Item (Join-Path $root 'README.md') (Join-Path $staging 'README.md') -Force
    }
    if (Test-Path (Join-Path $root 'LICENSE')) {
        Copy-Item (Join-Path $root 'LICENSE') (Join-Path $staging 'LICENSE') -Force
    }

    # Create portable marker file so config stays in local data/ folder
    Set-Content -Path (Join-Path $staging 'flyclip.portable') -Value '' -NoNewline

    # 4. Create ZIP Archive
    Step 'Compressing into ZIP archive...'
    $zipName = "flyclip-v${version}-windows-x86_64-portable.zip"
    $zipPath = Join-Path $dist $zipName
    if (Test-Path $zipPath) {
        Remove-Item -Force $zipPath
    }

    function Get-Sha256($filePath) {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $stream = [System.IO.File]::OpenRead($filePath)
        try {
            $bytes = $sha.ComputeHash($stream)
            return ([System.BitConverter]::ToString($bytes) -replace '-').ToLower()
        }
        finally {
            $stream.Close()
        }
    }

    Compress-Archive -Path "$staging\*" -DestinationPath $zipPath
    $zipSize = [math]::Round((Get-Item $zipPath).Length / 1MB, 2)
    $zipHash = Get-Sha256 $zipPath

    Write-Host ''
    Write-Host "==========================================" -ForegroundColor Green
    Success "Portable Package Created Successfully!"
    Write-Host "  Zip Path:   $zipPath" -ForegroundColor White
    Write-Host "  File Size:  $zipSize MB" -ForegroundColor White
    Write-Host "  SHA256:     $zipHash" -ForegroundColor DarkGray
    Write-Host "==========================================" -ForegroundColor Green
}
finally {
    Pop-Location
}
