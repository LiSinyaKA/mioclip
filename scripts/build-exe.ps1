# Build the local executable and its runtime resources only.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $app = Get-Content -Raw -Encoding UTF8 nsh.json | ConvertFrom-Json
    $out = Join-Path $PWD ".nsh/out/$($app.name)"
    $assets = Join-Path $out 'nsh'
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue "$assets/assets"
    nsh build --release -o $assets
    if ($LASTEXITCODE) { throw 'NSH build failed' }
    Remove-Item -Force -ErrorAction SilentlyContinue "$assets/bundle.js", "$assets/bundle.js.map"
    $manifest = '.nsh/rust/windows-app/Cargo.toml'
    cargo build --manifest-path $manifest --profile runner --no-default-features --features js,plot,updater,net
    if ($LASTEXITCODE) { throw 'Windows host build failed' }
    $metadata = cargo metadata --manifest-path $manifest --format-version 1 --no-deps | ConvertFrom-Json
    $bin = $metadata.packages | Where-Object name -eq 'nsh-app-mioclip-native-windows-app'
    if (!$bin) { throw 'Missing Windows host package' }
    $exe = Join-Path $out "$($app.name).exe"
    $meta = @{id=$app.id; name=$app.name; version=$app.version; appearance=$app.appearance; singleInstance=$app.singleInstance}
    $meta | ConvertTo-Json | Set-Content -Encoding utf8NoBOM "$assets/app.json"
    $feed = @{id=$app.id; name=$app.name; version=$app.version; build=$app.build; source=$app.updater.source; url=$app.updater.url; publicKey=$app.updater.publicKey}
    $feed | ConvertTo-Json | Set-Content -Encoding utf8NoBOM "$assets/assets/nsh-updater.json"
    Copy-Item assets/mioclip_icon.ico "$assets/icon.ico"
    Copy-Item (Join-Path $metadata.target_directory "runner/$($bin.name).exe") $exe
    Write-Output $exe
} finally { Pop-Location }
