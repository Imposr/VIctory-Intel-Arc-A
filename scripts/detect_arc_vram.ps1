# Prints "VRAM;<dedicated VRAM in MiB>;<adapter name>" for the Intel display
# adapter with the most dedicated VRAM, or nothing when there is none. Read by
# launch_arc_a580.cmd to choose the 8 GB or large-card texture profile; the
# "VRAM" tag lets it ignore any other text PowerShell prints.
#
# Reads HardwareInformation.qwMemorySize from the display adapter class key
# (no admin rights needed). Win32_VideoController.AdapterRAM is a 32-bit
# field and reports at most 4 GiB, so it cannot tell an 8 GB card from 16 GB.

$ErrorActionPreference = 'SilentlyContinue'
$class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
$bestBytes = [int64]0
$bestName = ''
foreach ($key in Get-ChildItem -Path $class) {
    $props = Get-ItemProperty -Path $key.PSPath
    $bytes = $props.'HardwareInformation.qwMemorySize'
    if (-not $bytes -or $props.MatchingDeviceId -notlike 'PCI\VEN_8086*') {
        continue
    }
    if ([int64]$bytes -gt $bestBytes) {
        $bestBytes = [int64]$bytes
        $bestName = $props.DriverDesc
    }
}
if ($bestBytes -gt 0) {
    'VRAM;{0};{1}' -f [int64]($bestBytes / 1MB), $bestName
}
