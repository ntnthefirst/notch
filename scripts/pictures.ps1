# Makes the pictures of the README again: renders every scene from sample
# data, off screen, and copies the ones the README shows to docs/images.
#   powershell -NoProfile -File scripts/pictures.ps1
$root = Split-Path -Parent $PSScriptRoot
$scenes = Join-Path $root 'target\scenes'
$images = Join-Path $root 'docs\images'

& powershell -NoProfile -File "$PSScriptRoot\low.ps1" run --features dev -- --render $scenes
if ($LASTEXITCODE -ne 0) {
    Write-Output 'Rendering failed.'
    exit $LASTEXITCODE
}

# Picture in the README = scene it is made from. All in English, at 200 percent.
$pictures = [ordered]@{
    'home'        = 'home'
    'calendar'    = 'calendar-month'
    'media'       = 'media'
    'tray'        = 'tray'
    'clipboard'   = 'clipboard'
    'ai-question' = 'ai-question'
}

New-Item -ItemType Directory -Force $images | Out-Null
foreach ($picture in $pictures.GetEnumerator()) {
    $from = Join-Path $scenes "$($picture.Value)@200-en.png"
    Copy-Item -LiteralPath $from -Destination (Join-Path $images "$($picture.Key).png") -ErrorAction Stop
}
Write-Output "Pictures written to $images"
