# On Windows: turns the objects from scripts/windows-compiler.sh into a native Blood compiler with its standard library.
#   scripts\windows-compiler.ps1 -Llvm C:\LLVM -Work D:\blood-native
# Needs the Visual Studio C++ Build Tools, a Windows SDK, Clang 16+ with lld-link, Git, and about 12 GB of free memory.
# Changes nothing outside -Work and -Install. PATH stays as it is.
param(
  [string]$Objects = 'target\win\compiler',
  [Parameter(Mandatory)][string]$Llvm,
  [Parameter(Mandatory)][string]$Work,
  [string]$Install = "$env:LOCALAPPDATA\Programs\Blood",
  [string]$Version = '0.0.19',
  [int]$Jobs = 4
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$Objects = (Resolve-Path $Objects).Path
New-Item -ItemType Directory -Force $Work | Out-Null
$env:CC = $env:BLOOD_CC = "$Llvm\bin\clang.exe"
$env:BLOOD_JOBS = "$Jobs"
# Only for this process: the compiler looks for lld-link.exe and LLVM-C.dll beside Clang or here.
$env:PATH = "$Llvm\bin;$env:PATH"
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

function Step([string]$name, [scriptblock]$body) {
  $t = Get-Date
  & $body
  if ($LASTEXITCODE) { throw "$name failed with code $LASTEXITCODE" }
  '{0}: {1:n0} s' -f $name, ((Get-Date) - $t).TotalSeconds
}

$src = "$Work\src"
if (-not (Test-Path "$src\.git")) {
  Step 'source' { git clone -q --depth 1 --branch "v$Version" -c core.autocrlf=false -c core.eol=lf -c core.symlinks=false https://github.com/anomalyco/blood.git $src }
}

$seed = "$Work\blood0.exe"
$rsp = "$Work\objects.rsp"
[IO.File]::WriteAllLines($rsp, @(Get-ChildItem "$Objects\*.obj" | ForEach-Object { '"' + $_.FullName.Replace('\', '/') + '"' }))
Step 'link the first compiler' {
  & $env:CC -fms-runtime-lib=dll -fuse-ld=lld '-Wl,/Brepro' '-Wl,/NODEFAULTLIB:libcmt' '-Wl,/STACK:8388608' '-Wl,/OPT:REF' '-Wl,/OPT:SAFEICF' '-Wl,/DEBUG:NONE' `
    --target=x86_64-pc-windows-msvc -o $seed "@$rsp" -lkernel32 -lsynchronization -lbcrypt -lws2_32 -llegacy_stdio_definitions -lmsvcrt -lucrt -lvcruntime
}
& $seed --version

Push-Location $src
try {
  Step 'load the source' { & $seed load --stage-only . }
  Step 'build the compiler with itself' { & $seed build blood.drive.main -o "$Work\blood.exe" }
  & "$Work\blood.exe" --version
  Remove-Item -Recurse -Force "$Work\std-store" -ErrorAction SilentlyContinue
  Step 'build the standard library' { & "$Work\blood.exe" build --std-store "$Work\std-store" }
} finally { Pop-Location }

# The layout the compiler expects: bin\blood.exe finds ..\share\blood\std-store by itself.
New-Item -ItemType Directory -Force "$Install\bin", "$Install\share\blood" | Out-Null
Copy-Item "$Work\blood.exe" "$Install\bin\blood.exe" -Force
Copy-Item "$src\LICENSE" "$Install\LICENSE" -Force
if (Test-Path "$Install\share\blood\std-store") { Remove-Item -Recurse -Force "$Install\share\blood\std-store" }
Copy-Item -Recurse "$Work\std-store" "$Install\share\blood\std-store"
& "$Install\bin\blood.exe" --version
"installed in $Install"
"use it with:  `$env:BLOOD = '$Install\bin\blood.exe'; `$env:BLOOD_CC = '$Llvm\bin\clang.exe'"
