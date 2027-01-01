# Prepares the current shell for cargo. Dot-source it from the project root.
#
# - Drops to below-normal priority, so a build never gets in the way of
#   whoever is using the machine. Child processes inherit it.
# - Puts the linker tools that ship with the GNU Rust toolchain on PATH.
#   rustc needs dlltool to link Windows APIs, and does not look for it in
#   its own self-contained folder.
# - Leaves out a MinGW of the machine itself: rustc would expect to link with
#   that one, and then not find the libraries it brought along.
# - Turns off the fault dialogs of Windows for this shell. Child processes
#   inherit that, so a test that crashes ends with its exit code instead of
#   putting a window in front of whoever is using the machine.
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

$errorMode = Add-Type -Name 'ErrorMode' -Namespace 'NotchBuild' -PassThru -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);
[DllImport("kernel32.dll")] public static extern uint GetErrorMode();
'@
# SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX and SEM_NOOPENFILEERRORBOX.
[void]$errorMode::SetErrorMode(0x8003)

$sysroot = & rustc --print sysroot
if ($LASTEXITCODE -eq 0 -and $sysroot) {
    $tools = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
    if (Test-Path $tools) {
        $others = $env:PATH -split ';' | Where-Object {
            $_ -and -not (Test-Path (Join-Path $_ 'x86_64-w64-mingw32-gcc.exe') -ErrorAction SilentlyContinue)
        }
        $env:PATH = (@($tools) + @($others)) -join ';'
    }
}
