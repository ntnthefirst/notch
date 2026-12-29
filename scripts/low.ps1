# Runs cargo with the given arguments, with the toolchain prepared and at
# below-normal priority.
#   powershell -NoProfile -File scripts/low.ps1 test --features dev
Set-Location (Split-Path -Parent $PSScriptRoot)
. "$PSScriptRoot\toolchain.ps1"
& cargo @args
exit $LASTEXITCODE
