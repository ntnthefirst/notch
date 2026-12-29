# Prepares the current shell for cargo. Dot-source it from the project root.
#
# - Drops to below-normal priority, so a build never gets in the way of
#   whoever is using the machine. Child processes inherit it.
# - Puts the linker tools that ship with the GNU Rust toolchain on PATH.
#   rustc needs dlltool to link Windows APIs, and does not look for it in
#   its own self-contained folder.
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

$sysroot = & rustc --print sysroot
if ($LASTEXITCODE -eq 0 -and $sysroot) {
    $tools = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
    if (Test-Path $tools) {
        $env:PATH = "$tools;$env:PATH"
    }
}
