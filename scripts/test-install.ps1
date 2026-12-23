# Tries install.ps1 in a throw-away folder, against a release served on this machine. Needs dist\ from scripts/release.sh and Python.
#   scripts\test-install.ps1           seconds, no network
#   scripts\test-install.ps1 -Source   also the source build, while there is no release
param([switch]$Source)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$ver = [regex]::Match([IO.File]::ReadAllText("$root\Cargo.toml"), '(?m)^version = "(.*)"').Groups[1].Value
$zip = "blood-anything-$ver-windows-x86_64.zip"
$t = Join-Path ([IO.Path]::GetTempPath()) "blood-anything-install-test-$PID"
$www = "$t\www\v$ver"
New-Item -ItemType Directory -Force $www, "$t\fake", "$t\profile" | Out-Null
Copy-Item "$root\dist\$zip" $www
$sum = (Get-FileHash "$www\$zip" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$www\SHA256SUMS.txt", "$sum  $zip`n")
$port = Get-Random -Minimum 20000 -Maximum 40000
$server = Start-Process (Get-Command python).Source "-m http.server $port --bind 127.0.0.1 --directory `"$t\www`"" -WindowStyle Hidden -PassThru
$dir = "$t\profile\tool"
$out = ''

function Fail([string]$Why) { throw "FAIL: $Why`n--- last output`n$script:out" }
function Has([string]$Text) { if (-not $script:out.Contains($Text)) { Fail "the output does not say: $Text" } }

# The way people run it: the file, in a PowerShell of its own. The settings are put back afterwards.
function Run([int]$Want, [hashtable]$Settings = @{}, [string]$Action = 'install', [string]$File = "$t\install.ps1") {
  $s = @{ BLOOD_ANYTHING_HOME = $dir; BLOOD_ANYTHING_RELEASES = "http://127.0.0.1:$port"; BLOOD = "$t\fake\blood.cmd"; BLOOD_CC = "$t\fake\clang.cmd" }
  foreach ($k in $Settings.Keys) { $s[$k] = $Settings[$k] }
  $before = @{}
  foreach ($k in $s.Keys) { $before[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $s[$k]) }
  $ErrorActionPreference = 'Continue'
  try { $script:out = (& "$PSHOME\powershell.exe" -NoProfile -ExecutionPolicy RemoteSigned -File $File $Action 2>&1 | Out-String -Width 400); $code = $LASTEXITCODE }
  finally { foreach ($k in $before.Keys) { [Environment]::SetEnvironmentVariable($k, $before[$k]) } }
  if ($code -ne $Want) { Fail "exit code $code, not $Want" }
}

try {
  # The file as people download it, only blind to a Clang in C:\LLVM* of this PC.
  [IO.File]::WriteAllText("$t\install.ps1", [IO.File]::ReadAllText("$root\install.ps1").Replace('C:\LLVM*', "$t\no-LLVM*"))
  # Stand-ins for the compiler and for Clang: these cases are about the script.
  [IO.File]::WriteAllText("$t\fake\blood.cmd", "@echo blood 0.0.19 (#test)`r`n")
  [IO.File]::WriteAllText("$t\fake\clang.cmd", "@echo clang version 21.1.8`r`n")
  [IO.File]::WriteAllText("$t\fake\old.cmd", "@echo clang version 14.0.0`r`n")
  $nothing = @{ BLOOD = ''; BLOOD_CC = ''; LOCALAPPDATA = "$t\profile"; ProgramFiles = "$t\profile"; PATH = "$env:SystemRoot\System32" }
  for ($i = 0; $i -lt 20; $i++) { try { Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$port/" | Out-Null; break } catch { Start-Sleep -Milliseconds 250 } }

  Run 0; Has "installed blood-anything ($ver)"; Has 'kept      Blood 0.0.19'; Has 'kept      Clang 21'; Has "$dir\bin;"
  & "$dir\bin\blood-anything.exe" help | Out-Null; if ($LASTEXITCODE) { Fail 'the installed program does not start' }
  if (Get-ChildItem $dir -Filter 'tmp-*') { Fail 'the temporary folder is still there' }
  'ok    installs a release'
  Run 0; Has "kept      blood-anything $ver"; 'ok    keeps what is there'
  Run 0 $nothing; Has 'BLOOD IS MISSING'; Has 'CLANG IS MISSING'; 'ok    says what is missing'
  $nothing.BLOOD_CC = "$t\fake\old.cmd"; Run 0 $nothing; Has 'CLANG IS TOO OLD: this is 14'; 'ok    says that Clang is too old'
  Run 0 @{} 'uninstall' "$dir\install.ps1"; if ((Test-Path $dir) -or -not (Test-Path "$t\fake\blood.cmd")) { Fail 'uninstall left something, or took too much' }; 'ok    uninstalls only its own files, with its own copy'
  Run 0 @{} 'uninstall'; Has 'Nothing of this script'; 'ok    uninstalls twice without harm'
  # Two installations. The copy that the script names for the second is run later, when no folder is set any more.
  $default = @{ BLOOD_ANYTHING_HOME = ''; LOCALAPPDATA = "$t\profile" }; $first = "$t\profile\Programs\blood-anything"
  Run 0 $default; Run 0
  $printed = [regex]::Match($script:out, '-File "([^"]+)" uninstall').Groups[1].Value
  Run 0 $default 'uninstall' $printed
  if (Test-Path $dir) { Fail 'the printed command left its own installation' }
  if (-not (Test-Path "$first\bin\blood-anything.exe")) { Fail 'the printed command removed another installation' }
  'ok    the printed command removes its own installation and no other'
  New-Item -ItemType Directory "$first\bin\more" | Out-Null; [IO.File]::WriteAllText("$first\notes", 'mine'); [IO.File]::WriteAllText("$first\bin\more\file", 'mine')
  Run 0 $default 'uninstall'; Has 'not from this script'; Has 'notes'
  if (-not (Test-Path "$first\notes") -or -not (Test-Path "$first\bin\more\file")) { Fail 'uninstall deleted a file it did not make' }
  if ((Test-Path "$first\bin\blood-anything.exe") -or (Test-Path "$first\version")) { Fail 'uninstall left its own files' }
  Remove-Item -LiteralPath $first -Recurse -Force; 'ok    uninstall leaves files of others in its folder'
  New-Item -ItemType Directory $dir | Out-Null; [IO.File]::WriteAllText("$dir\file", 'mine')
  Run 1; Has 'not from this script'; Run 0 @{} 'uninstall'; if (-not (Test-Path "$dir\file")) { Fail 'it deleted a file it did not make' }
  Remove-Item -Recurse $dir; 'ok    leaves a folder of others alone'
  [IO.File]::WriteAllText("$www\SHA256SUMS.txt", "$('0' * 64)  $zip`n")
  Run 1; Has 'SHA-256'; if (Test-Path "$dir\bin\blood-anything.exe") { Fail 'it installed a file with a wrong checksum' }; 'ok    refuses a wrong checksum'
  Stop-Process $server; $server.WaitForExit(); $server = $null
  Run 1; Has 'Try again later'; 'ok    stops without a network'
  Run 1 @{} 'something'; Has 'Unknown word'; 'ok    refuses an unknown word'
  if ($Source) {
    Run 0 @{ BLOOD_ANYTHING_RELEASES = '' }; Has 'There is no release'; Has 'installed blood-anything (source)'
    & "$dir\bin\blood-anything.exe" help | Out-Null; if ($LASTEXITCODE) { Fail 'the built program does not start' }
    Run 0 @{} 'uninstall' "$dir\install.ps1"; if (Test-Path $dir) { Fail 'uninstall left something' }; 'ok    builds from the source while there is no release'
  }
} finally {
  if ($server) { Stop-Process $server }
  Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue
}
