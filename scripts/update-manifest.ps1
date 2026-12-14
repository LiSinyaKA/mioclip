param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Directory = (Get-Location).Path,
    [string]$Notes = ''
)
$ErrorActionPreference = 'Stop'
function Get-UpdateAsset([string]$Suffix) {
    $file = Get-Item -LiteralPath (Join-Path $Directory "flyclip-v$Version-windows-x86_64-$Suffix")
    if ($file.Length -le 0 -or $file.Length -gt 512MB) { throw "Invalid asset size: $file" }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = $file.OpenRead()
        try { $digest = $sha.ComputeHash($stream) } finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
    return [ordered]@{ size = $file.Length; sha256 = [BitConverter]::ToString($digest).Replace('-', '').ToLowerInvariant() }
}
$manifest = [ordered]@{
    version = $Version
    notes = $Notes
    installer = Get-UpdateAsset 'setup.exe'
    portable = Get-UpdateAsset 'portable.zip'
}
[IO.File]::WriteAllText((Join-Path $Directory 'latest.json'), ($manifest | ConvertTo-Json -Depth 3), [Text.UTF8Encoding]::new($false))
