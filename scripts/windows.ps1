# On a Windows PC: links the bundles made by scripts/cloud.sh and checks them. Needs Visual Studio C++ Build
# Tools, a Windows SDK and Python. Needs neither Blood nor LLVM.
#   scripts\windows.ps1 -Bundles target\win -Bin target\release
param([string]$Bundles = 'target\win', [string]$Bin = 'target\release')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$tool = Join-Path $Bin 'blood-anything.exe'
$bad = 0

foreach ($e in 'isqrt', 'weighted_mean', 'all_types', 'basket') {
  "== $e"
  & $tool -C "examples\$e" gate --bundle (Resolve-Path "$Bundles\$e").Path
  if ($LASTEXITCODE) { $bad++ }
}

# The probe has exports of its own, so it is linked here by hand, with the same line the tool uses.
'== trap probe'
$msvc = (Get-ChildItem 'C:\Program Files*\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*' -Directory | Sort-Object Name | Select-Object -Last 1).FullName
$sdk = (Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\Lib\*' -Directory | Sort-Object Name | Select-Object -Last 1).FullName
function Link-Bundle([string]$name) {
  $dll = Join-Path (Resolve-Path 'target').Path "$name.dll"
  $objs = @(Get-ChildItem "$Bundles\$name\*.obj" | ForEach-Object { $_.FullName })
  & "$msvc\bin\Hostx64\x64\link.exe" /NOLOGO /DLL /Brepro /MACHINE:X64 /NODEFAULTLIB:libcmt "/LIBPATH:$msvc\lib\x64" "/LIBPATH:$sdk\ucrt\x64" `
    "/LIBPATH:$sdk\um\x64" "/OUT:$dll" @objs msvcrt.lib ucrt.lib vcruntime.lib legacy_stdio_definitions.lib kernel32.lib synchronization.lib bcrypt.lib ws2_32.lib | Out-Null
  if ($LASTEXITCODE) { throw "link.exe failed: $LASTEXITCODE" }
  $dll
}
$dll = Link-Bundle 'probe'
& "$Bin\examples\trap_probe.exe" $dll
"trap probe ended with code $LASTEXITCODE"
if ($LASTEXITCODE) { $bad++ }
& "$Bin\examples\trap_probe.exe" $dll threads
"threads ended with code $LASTEXITCODE"
foreach ($what in 'call', 'trap', 'heap', 'heap-trap', 'heap-leave') { foreach ($how in 'unload', 'keep') {
  & "$Bin\examples\trap_probe.exe" $dll end $what $how
  'end after {0}, library {1}: exit {2:X}' -f $what, $how, $LASTEXITCODE
} }
# Each in a process of its own, because running out of stack is expected to end it.
foreach ($n in 1000, 100000000) {
  & "$Bin\examples\trap_probe.exe" $dll deep $n
  "deep $n ended with code $LASTEXITCODE"
}
if (Test-Path luajit\target\release\race.exe) {
  '== LuaJIT against Blood'
  $dll = Link-Bundle 'race'
  Push-Location luajit; & .\target\release\race.exe $dll; if ($LASTEXITCODE) { $bad++ }; Pop-Location
}
exit $bad
