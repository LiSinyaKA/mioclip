param(
    [Parameter(Mandatory)]
    [string]$Version,

    [string]$OutDir,

    [switch]$CheckOnly,

    [string]$RepoUrl = 'https://github.com/mioclip/mioclip'
)

$ErrorActionPreference = 'Stop'

$ver = $Version.Trim()
if ($ver -cmatch '^v(.*)$') {
    $ver = $Matches[1]
}
if ($ver -cnotmatch '^\d+\.\d+\.\d+$') {
    throw "Invalid version '$Version'. Expected semantic version X.Y.Z or vX.Y.Z."
}

if (-not $CheckOnly -and [string]::IsNullOrWhiteSpace($OutDir)) {
    throw 'Parameter -OutDir is required unless -CheckOnly is specified.'
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)

function Read-ChangelogSection {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [Parameter(Mandatory)][string]$TargetVersion
    )
    if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
        throw "Changelog file not found: $FilePath"
    }
    $content = [System.IO.File]::ReadAllText($FilePath, $utf8NoBom)
    $content = $content -replace "`r`n", "`n"
    $escaped = [regex]::Escape($TargetVersion)
    $headerMatch = [regex]::Match($content, "(?m)^## \[$escaped\](?:\s*-\s*.*)?$")
    if (-not $headerMatch.Success) {
        throw "Version [$TargetVersion] section not found in $FilePath"
    }
    $start = $headerMatch.Index + $headerMatch.Length
    $rest = $content.Substring($start)
    $nextMatch = [regex]::Match($rest, '(?m)^## \[')
    $section = if ($nextMatch.Success) {
        $rest.Substring(0, $nextMatch.Index)
    } else {
        $rest
    }
    $trimmed = $section.Trim()
    if ([string]::IsNullOrWhiteSpace($trimmed)) {
        throw "Version [$TargetVersion] section is empty in $FilePath"
    }
    return $trimmed
}

function ConvertTo-PlainNotes {
    param([Parameter(Mandatory)][string]$Markdown)
    $text = $Markdown -replace "`r`n", "`n"
    $text = [regex]::Replace($text, '(?m)^###\s+(.+)$', '$1:')
    $text = [regex]::Replace($text, '(?m)^-\s+', '• ')
    $text = [regex]::Replace($text, '\[([^\]]+)\]\([^)]+\)', '$1')
    $text = [regex]::Replace($text, '\*\*([^*]+)\*\*', '$1')
    $text = [regex]::Replace($text, '`([^`]+)`', '$1')
    $text = [regex]::Replace($text, "`n{3,}", "`n`n")
    return $text.Trim()
}

$enSection = Read-ChangelogSection -FilePath (Join-Path $repoRoot 'CHANGELOG.md') -TargetVersion $ver
$zhSection = Read-ChangelogSection -FilePath (Join-Path $repoRoot 'CHANGELOG.zh-CN.md') -TargetVersion $ver

if ($CheckOnly) {
    Write-Output "OK: Found non-empty release notes for v$ver in CHANGELOG.md and CHANGELOG.zh-CN.md."
    exit 0
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$notesEn = (ConvertTo-PlainNotes -Markdown $enSection) + "`n"
$notesZh = (ConvertTo-PlainNotes -Markdown $zhSection) + "`n"

$bodyParts = @(
    '## 中文更新说明',
    '',
    $zhSection,
    '',
    '---',
    '',
    '## English Release Notes',
    '',
    $enSection
)

$targetSemver = [version]$ver
$prevTag = $null
$gitCmd = Get-Command git -ErrorAction SilentlyContinue
if ($gitCmd) {
    $tags = & git -C $repoRoot tag --list 'v*.*.*' --sort=-v:refname 2>$null
    if ($LASTEXITCODE -eq 0 -and $tags) {
        foreach ($tag in $tags) {
            $t = $tag.Trim()
            if ($t -cmatch '^v(\d+\.\d+\.\d+)$' -and $t -cne "v$ver") {
                if ([version]$Matches[1] -lt $targetSemver) {
                    $prevTag = $t
                    break
                }
            }
        }
    }
}

if ($prevTag) {
    $cleanRepo = $RepoUrl.TrimEnd('/')
    $bodyParts += @(
        '',
        "**Full Changelog**: $cleanRepo/compare/$prevTag...v$ver"
    )
}

$releaseBody = ($bodyParts -join "`n") + "`n"

[System.IO.File]::WriteAllText((Join-Path $OutDir 'notes.en.md'), $notesEn, $utf8NoBom)
[System.IO.File]::WriteAllText((Join-Path $OutDir 'notes.zh-CN.md'), $notesZh, $utf8NoBom)
[System.IO.File]::WriteAllText((Join-Path $OutDir 'release-body.md'), $releaseBody, $utf8NoBom)

Write-Output "Wrote release notes for v$ver to $OutDir"
