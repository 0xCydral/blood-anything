# On Windows, after scripts\windows-compiler.ps1: does the native compiler write the same code for itself as the
# official Linux release did? The compiler lists every file it writes with size and checksum; the two lists are compared. When all are the same,
# building the compiler with itself again gives the same compiler. Needs about 9 GB of memory. Changes nothing outside -Work.
#   scripts\windows-compiler-check.ps1 -Llvm C:\LLVM -Work D:\blood-native
param(
  [Parameter(Mandatory)][string]$Llvm,
  [Parameter(Mandatory)][string]$Work,
  [string]$Manifest = 'target\win\compiler\MANIFEST.txt',
  [string]$Blood = "$env:LOCALAPPDATA\Programs\Blood\bin\blood.exe",
  [int]$Jobs = 1
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
# Name -> size and checksum. The checksum is the compiler's own kind, not SHA-256, so only such lists can be compared.
function Read-List([string]$Path) {
  $list = @{}
  foreach ($line in Get-Content $Path) { if ($line -match '^(\S+\.ll) (\d+ [0-9a-f]{64})$') { $list[$Matches[1]] = $Matches[2] } }
  $list
}
$want = Read-List $Manifest
if ($want.Count -eq 0) { throw "$Manifest names no files" }
$env:CC = $env:BLOOD_CC = "$Llvm\bin\clang.exe"
$env:BLOOD_JOBS = "$Jobs"
$env:PATH = "$Llvm\bin;$env:PATH"
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'
$out = "$Work\ir-again"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
Push-Location "$Work\src"
try {
  if (& git status --porcelain --untracked-files=no) { throw 'the source was changed' }
  "source: $(& git rev-parse HEAD)"
  "compiler: SHA-256 $((Get-FileHash $Blood -Algorithm SHA256).Hash.ToLower())"
  $t = Get-Date
  & $Blood load --stage-only .
  if ($LASTEXITCODE) { throw 'loading the source failed' }
  & $Blood build blood.drive.main --emit ir --target x86_64-pc-windows-msvc -o $out
  if ($LASTEXITCODE) { throw 'the compiler failed on its own source' }
  'built in {0:n0} s' -f ((Get-Date) - $t).TotalSeconds
} finally { Pop-Location }
$have = Read-List "$out\MANIFEST.txt"
$same = 0
foreach ($name in $have.Keys | Sort-Object) {
  # The size on disk ties the list to the files.
  $size = (Get-Item "$out\$name").Length
  if ($want[$name] -eq $have[$name] -and $have[$name].StartsWith("$size ")) { $same++ } else { "differs: $name" }
}
if (@(Get-ChildItem "$out\*.ll").Count -ne $have.Count) { throw 'the compiler wrote files it does not list' }
"$same of $($want.Count) files are the same as those of the official release; this compiler wrote $($have.Count)"
if ($same -ne $want.Count -or $have.Count -ne $want.Count) { "the files are left in $out"; exit 1 }
Remove-Item -Recurse -Force $out
# windows-package.ps1 says that this compiler reproduces itself only when it finds this note about the very same file.
[IO.File]::WriteAllText("$Work\reproduced.txt", "$((Get-FileHash $Blood -Algorithm SHA256).Hash.ToLower()) $same`n")
