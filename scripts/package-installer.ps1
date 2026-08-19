# FlyClip Windows Installer Package Builder (Inno Setup)
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\package-installer.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\package-installer.ps1 -SkipChecks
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
    function Warn($text) { Write-Host "[!] $text" -ForegroundColor Yellow }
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
    Write-Host "  FlyClip Installer Builder (v$version)" -ForegroundColor Magenta
    Write-Host "==========================================" -ForegroundColor Magenta

    # 2. Locate Inno Setup Compiler (ISCC)
    Step 'Locating Inno Setup 6 Compiler (ISCC)...'
    $isccCmd = Get-Command 'iscc.exe' -ErrorAction SilentlyContinue
    $isccPath = $null

    if ($isccCmd) {
        $isccPath = $isccCmd.Source
    } else {
        $candidates = @(
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "${env:ProgramFiles}\Inno Setup 6\ISCC.exe",
            "${env:LOCALAPPDATA}\Programs\Inno Setup 6\ISCC.exe",
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe"
        )
        foreach ($c in $candidates) {
            if ($c -and (Test-Path $c)) {
                $isccPath = $c
                break
            }
        }
    }

    if (-not $isccPath) {
        Warn 'Inno Setup 6 is not installed or not found in standard paths.'
        Write-Host ''
        Write-Host '  To install Inno Setup on Windows, run:' -ForegroundColor Yellow
        Write-Host '    winget install JRSoftware.InnoSetup' -ForegroundColor White
        Write-Host '  Or download from: https://jrsoftware.org/isdl.php' -ForegroundColor Cyan
        Write-Host ''
        Fail 'Inno Setup Compiler (ISCC.exe) is required to build the installer.'
    }

    Success "Found Inno Setup Compiler: $isccPath"

    # 3. Checks & Build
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

    # 4. Compile Installer
    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $issFile = Join-Path $root 'installer\windows\flyclip.iss'

    if (-not (Test-Path $issFile)) {
        Fail "Inno Setup script not found at: $issFile"
    }

    Step 'Compiling Inno Setup installer package...'
    $outputName = "flyclip-v${version}-windows-x86_64-setup"
    $sourceDir = Join-Path $root 'target\release'

    & $isccPath "/DAppVersion=$version" "/DSourceDir=$sourceDir" "/O$dist" "/F$outputName" "$issFile"
    if ($LASTEXITCODE -ne 0) {
        Fail 'Inno Setup compilation failed'
    }

    $setupExe = Join-Path $dist "$outputName.exe"
    if (-not (Test-Path $setupExe)) {
        Fail "Expected installer at $setupExe, but it was not produced."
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

    $setupSize = [math]::Round((Get-Item $setupExe).Length / 1MB, 2)
    $setupHash = Get-Sha256 $setupExe

    Write-Host ''
    Write-Host "==========================================" -ForegroundColor Green
    Success "Installer Package Created Successfully!"
    Write-Host "  Installer:  $setupExe" -ForegroundColor White
    Write-Host "  File Size:  $setupSize MB" -ForegroundColor White
    Write-Host "  SHA256:     $setupHash" -ForegroundColor DarkGray
    Write-Host "==========================================" -ForegroundColor Green
}
finally {
    Pop-Location
}
