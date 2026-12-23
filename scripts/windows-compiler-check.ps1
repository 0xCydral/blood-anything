# On Windows, after scripts\windows-compiler.ps1: does the native compiler write the same code for itself as the
# official Linux release did? Every file is compared by SHA-256 with the list the Linux side made. When all are the same,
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
$want = @{}
foreach ($line in Get-Content $Manifest) {
  if ($line -match '^(\S+\.ll) (\d+) ([0-9a-f]{64})$') { $want[$Matches[1]] = $Matches[3] }
}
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
$have = @(Get-ChildItem "$out\*.ll")
$same = 0
foreach ($f in $have) {
  if ($want[$f.Name] -eq (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()) { $same++ } else { "differs: $($f.Name)" }
}
"$same of $($want.Count) files are the same as those of the official release; this compiler wrote $($have.Count)"
Remove-Item -Recurse -Force $out
if ($same -ne $want.Count -or $have.Count -ne $want.Count) { exit 1 }
# windows-package.ps1 says that this compiler reproduces itself only when it finds this note about the very same file.
[IO.File]::WriteAllText("$Work\reproduced.txt", "$((Get-FileHash $Blood -Algorithm SHA256).Hash.ToLower()) $same`n")
