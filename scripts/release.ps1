# Releases the version in Cargo.toml, when that is higher than the newest
# release on GitHub.
#   powershell -NoProfile -File scripts/release.ps1            says what it would do
#   powershell -NoProfile -File scripts/release.ps1 -Plan      is there something to release?
#   powershell -NoProfile -File scripts/release.ps1 -Publish   releases it
#
# A build machine runs this, so it asks nothing and wants no branch: it
# releases the commit that is checked out. `gh` has to be signed in, which
# GH_TOKEN does. -Plan also writes `release` and `version` for the next
# steps. The checks of scripts/check.ps1 are not run here.
#
# Every Notch that looks for updates offers the release from then on.
param([switch]$Plan, [switch]$Publish)

$ErrorActionPreference = 'Stop'
# Exit codes are looked at below, in every version of PowerShell.
$PSNativeCommandUseErrorActionPreference = $false
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$maxBytes = 4000000
$program = Join-Path $root 'target\release\notch.exe'

function Stop-Release([string]$reason) {
    Write-Host "No release: $reason"
    exit 1
}

# What a program answers, or the end of the release when it fails.
function Read-Answer([string]$name) {
    $answer = & $name @args
    if ($LASTEXITCODE -ne 0) { Stop-Release "$name $($args[0]) $($args[1]) failed." }
    return $answer
}

# Every release on GitHub, drafts included. No release is an answer too,
# and something else than a GitHub that cannot be reached.
function Read-Releases {
    $text = (Read-Answer gh release list --repo $repository --limit 100 --json 'tagName,isDraft,isPrerelease') -join "`n"
    # Windows PowerShell hands a list over as one thing.
    return @(ConvertFrom-Json $text | ForEach-Object { $_ })
}

# The lines under the heading of this version, up to the next heading.
function Read-Notes {
    $notes = New-Object System.Collections.Generic.List[string]
    $inside = $false
    foreach ($line in [IO.File]::ReadAllLines((Join-Path $root 'CHANGELOG.md'))) {
        if ($line.StartsWith('## ')) { $inside = $line.Trim() -eq "## $version"; continue }
        if ($inside) { $notes.Add($line) }
    }
    return ($notes -join "`n").Trim()
}

# The highest version that is out, or nothing.
function Get-Newest($releases) {
    $tags = $releases | Where-Object { -not $_.isDraft -and -not $_.isPrerelease } | ForEach-Object { $_.tagName }
    $versions = $tags | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } | ForEach-Object { [version]$_.Substring(1) }
    return $versions | Sort-Object -Descending | Select-Object -First 1
}

function Write-Plan([bool]$release) {
    if ($Plan -and $env:GITHUB_OUTPUT) {
        $word = $release.ToString().ToLowerInvariant()
        [IO.File]::AppendAllText($env:GITHUB_OUTPUT, "release=$word`nversion=$version`n")
    }
}

# Builds the program that is released and looks at what came out.
function New-Program {
    & powershell -NoProfile -File "$PSScriptRoot\low.ps1" build --release | Out-Host
    if ($LASTEXITCODE -ne 0) { Stop-Release 'the build failed.' }
    $file = Get-Item -LiteralPath $program
    if ($file.VersionInfo.ProductVersion -ne $version) { Stop-Release "notch.exe says it is version $($file.VersionInfo.ProductVersion)." }
    if ($file.Length -ge $maxBytes) { Stop-Release "notch.exe is $($file.Length) bytes; the limit is $maxBytes." }
    if (Read-Answer git status --porcelain) { Stop-Release 'the build changed files.' }
    Write-Host "notch.exe: $($file.Length) bytes, SHA-256 $((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash.ToLowerInvariant())"
}

# Takes away the draft that was made here. There was none for this tag
# before, and a release that is out is never touched.
function Remove-Draft {
    $mine = Read-Releases | Where-Object { $_.isDraft -and $_.tagName -eq $tag }
    if ($mine) { & gh release delete $tag --repo $repository --yes | Out-Host }
}

# A draft first, which nobody sees. It comes out, and GitHub makes the tag,
# once the file is there: no Notch is offered a release without its program.
function Publish-Release {
    $notesFile = Join-Path $root 'target\release-notes.md'
    [IO.File]::WriteAllText($notesFile, $notes)
    $done = $false
    try {
        & gh release create $tag $program --repo $repository --target $commit --title "Notch $version" --notes-file $notesFile --draft | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Release 'GitHub did not take the draft.' }
        $text = (Read-Answer gh release view $tag --repo $repository --json 'isDraft,assets') -join "`n"
        $draft = ConvertFrom-Json $text
        $files = @($draft.assets)
        $size = (Get-Item -LiteralPath $program).Length
        if (-not $draft.isDraft -or $files.Count -ne 1 -or $files[0].name -ne 'notch.exe' -or $files[0].size -ne $size -or $files[0].state -ne 'uploaded') {
            Stop-Release 'the draft on GitHub does not hold notch.exe as it was built.'
        }
        & gh release edit $tag --repo $repository --draft=false --latest | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Release 'GitHub did not publish the draft.' }
        $done = $true
    }
    finally {
        if (-not $done) { Remove-Draft }
    }
    Write-Host "Published $tag at $commit."
}

if ($Plan -and $Publish) { Stop-Release 'choose -Plan or -Publish.' }
$manifest = [IO.File]::ReadAllText((Join-Path $root 'Cargo.toml'))
if ($manifest -notmatch '(?m)^version = "(\d+\.\d+\.\d+)"') { Stop-Release 'Cargo.toml has no version like 1.2.3.' }
$version = $Matches[1]
$tag = "v$version"
# What the program asks GitHub about is where the release has to go.
$source = [IO.File]::ReadAllText((Join-Path $root 'src\updates\source.rs'))
if ($source -notmatch '(?s)macro_rules! repository.*?"([\w.-]+/[\w.-]+)"') { Stop-Release 'src\updates\source.rs names no repository.' }
$repository = $Matches[1]

$releases = Read-Releases
$newest = Get-Newest $releases
if ($newest -and [version]$version -le $newest) {
    Write-Host "Nothing to release: Cargo.toml says $version and $newest is out."
    Write-Plan $false
    exit 0
}
$notes = Read-Notes
if (-not $notes) { Stop-Release "CHANGELOG.md has no entry for $version." }
if (Read-Answer git ls-remote --tags origin "refs/tags/$tag") { Stop-Release "the tag $tag exists already." }
if ($releases | Where-Object { $_.isDraft -and $_.tagName -eq $tag }) { Stop-Release "there is a draft for $tag on GitHub already. Remove it first." }
$commit = Read-Answer git rev-parse HEAD

Write-Host "To release: $version on $repository, at $commit"
Write-Host ''
Write-Host $notes
Write-Host ''
Write-Plan $true
if ($Plan) { exit 0 }
if (-not $Publish) {
    Write-Host "With -Publish this builds notch.exe and creates the tag $tag and the release on GitHub. Nothing was done."
    exit 0
}
if (Read-Answer git status --porcelain) { Stop-Release 'there are changes that are not committed.' }
New-Program
Publish-Release
