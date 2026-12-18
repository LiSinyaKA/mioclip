param(
    [switch]$SkipBuild,
    [switch]$SkipInstaller
)

$ErrorActionPreference = 'Stop'

Push-Location (Join-Path $PSScriptRoot '..')
try {
    $config = Get-Content -Raw 'nsh.json' | ConvertFrom-Json
    $cargoToml = Get-Content -Raw 'Cargo.toml'
    if ($cargoToml -notmatch '(?ms)\[workspace\.package\][^\[]*?version\s*=\s*"([^"]+)"') {
        throw 'Could not parse [workspace.package].version from Cargo.toml'
    }
    $cargoVersion = $Matches[1]
    if ($cargoVersion -cne $config.version) {
        throw "Version mismatch: Cargo.toml has '$cargoVersion' while nsh.json has '$($config.version)'"
    }

    if (-not $SkipBuild) {
        cargo build --release -p mioclip-app --bin MioClip
        if ($LASTEXITCODE) { throw 'Release build failed' }
    }

    $exePath = Join-Path $PWD 'target\release\MioClip.exe'
    $icoPath = Join-Path $PWD 'assets\mioclip_icon.ico'
    if (!(Test-Path $exePath)) { throw "Missing release binary: $exePath" }
    if (!(Test-Path $icoPath)) { throw "Missing app icon: $icoPath" }

    $stagePath = Join-Path $PWD "dist\$($config.name)"
    $nshDir = Join-Path $stagePath 'nsh'
    $assetsDir = Join-Path $nshDir 'assets'
    if (Test-Path $stagePath) {
        Remove-Item -LiteralPath $stagePath -Recurse -Force
    }
    New-Item -ItemType Directory -Path $assetsDir -Force | Out-Null

    Copy-Item -LiteralPath $exePath -Destination (Join-Path $stagePath 'MioClip.exe') -Force
    Copy-Item -LiteralPath $icoPath -Destination (Join-Path $nshDir 'icon.ico') -Force

    $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    $appJson = ([ordered]@{
        name           = $config.name
        id             = $config.id
        version        = $config.version
        appearance     = $config.appearance
        singleInstance = [bool]$config.singleInstance
    } | ConvertTo-Json -Compress)
    [System.IO.File]::WriteAllText((Join-Path $nshDir 'app.json'), $appJson, $utf8NoBom)

    $updaterJson = ([ordered]@{
        id        = $config.id
        version   = $config.version
        name      = $config.name
        url       = $config.updater.url
        source    = $config.updater.source
        publicKey = $config.updater.publicKey
        build     = [int]$config.build
    } | ConvertTo-Json -Compress)
    $updaterPath = Join-Path $assetsDir 'nsh-updater.json'
    [System.IO.File]::WriteAllText($updaterPath, $updaterJson, $utf8NoBom)

    $embedded = Get-Content -Raw $updaterPath | ConvertFrom-Json
    if ($embedded.id -cne $config.id -or $embedded.version -cne $config.version -or $embedded.publicKey -cne $config.updater.publicKey) {
        throw 'Unexpected updater identity'
    }
    if (Test-Path (Join-Path $stagePath 'dxcompiler.dll')) {
        throw 'Unexpected dxcompiler.dll in slim package directory'
    }

    $releaseDir = Join-Path $PWD 'release'
    New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
    $archiveName = "$($config.name)-$($config.version)-windows-x86_64.zip"
    $archivePath = Join-Path $releaseDir $archiveName
    if (Test-Path $archivePath) {
        Remove-Item -LiteralPath $archivePath -Force
    }

    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::Open($archivePath, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $rootPrefix = "$($config.name)/"
        $stageNorm = (Resolve-Path $stagePath).Path.TrimEnd('\', '/')
        Get-ChildItem -LiteralPath $stagePath -Recurse -File | ForEach-Object {
            $rel = $_.FullName.Substring($stageNorm.Length + 1).Replace('\', '/')
            $entryName = "$rootPrefix$rel"
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $zip,
                $_.FullName,
                $entryName,
                [System.IO.Compression.CompressionLevel]::Optimal
            ) | Out-Null
        }
    } finally {
        $zip.Dispose()
    }

    if (-not $SkipInstaller) {
        $iscc = @(
            (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source),
            'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
            'C:\Program Files\Inno Setup 6\ISCC.exe'
        ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
        if (-not $iscc) { throw 'Inno Setup compiler (ISCC.exe) not found' }

        $installerName = "$($config.name)-$($config.version)-windows-x86_64-setup.exe"
        $resolvedStage = (Resolve-Path $stagePath).Path
        $resolvedRelease = (Resolve-Path $releaseDir).Path
        & $iscc '/Qp' "/DMyAppVersion=$($config.version)" "/DSourceDir=$resolvedStage" "/DOutputDir=$resolvedRelease" 'installer\MioClip.iss'
        if ($LASTEXITCODE) { throw "ISCC.exe failed with exit code $LASTEXITCODE" }
        if (!(Test-Path (Join-Path $releaseDir $installerName))) {
            throw "Missing bilingual installer: release\$installerName"
        }
    }

    Write-Output "Packaged staging: $stagePath"
    Write-Output "Packaged archive: $archivePath"
} finally {
    Pop-Location
}
