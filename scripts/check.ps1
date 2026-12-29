# Runs every check a commit must pass, with the toolchain prepared and at
# below-normal priority.
Set-Location (Split-Path -Parent $PSScriptRoot)
. "$PSScriptRoot\toolchain.ps1"

$steps = @(
    @('fmt', '--check'),
    @('clippy', '--all-targets', '--', '-D', 'warnings'),
    @('clippy', '--all-targets', '--features', 'dev', '--', '-D', 'warnings'),
    @('test'),
    @('test', '--features', 'dev'),
    @('build', '--release')
)

foreach ($step in $steps) {
    Write-Output "== cargo $($step -join ' ')"
    & cargo @step
    if ($LASTEXITCODE -ne 0) {
        Write-Output "FAILED: cargo $($step -join ' ')"
        exit $LASTEXITCODE
    }
}
Write-Output 'All checks passed.'
