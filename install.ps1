# Installs blood-anything on Windows x86-64. For you alone: no administrator rights.
# Download this file, read it, and run it from the folder it is in:
#
#   powershell -ExecutionPolicy RemoteSigned -File install.ps1
#   powershell -ExecutionPolicy RemoteSigned -File install.ps1 uninstall
#
# Everything goes into BLOOD_ANYTHING_HOME (%LOCALAPPDATA%\Programs\blood-anything), with a copy of this file for removing it.
# That copy always means its own folder. Uninstall deletes only what the script put there.
# It changes no PATH and no setting: it prints the lines that do. Blood itself has no Windows release, so the script looks
# for a compiler and says how to get one.
param([string]$Action = 'install')

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Version = '0.3.0'
$Repo = 'https://github.com/0xCydral/blood-anything'
$Releases = if ($env:BLOOD_ANYTHING_RELEASES) { $env:BLOOD_ANYTHING_RELEASES } else { "$Repo/releases/download" }
$BloodVersion = '0.0.19'
$Mark = 'installed-by-install.ps1'
# An installed copy means its own folder, whatever is set.
$Dir = if (Test-Path -LiteralPath "$PSScriptRoot\$Mark") { $PSScriptRoot }
  elseif ($env:BLOOD_ANYTHING_HOME) { $env:BLOOD_ANYTHING_HOME }
  else { "$env:LOCALAPPDATA\Programs\blood-anything" }
$Exe = "$Dir\bin\blood-anything.exe"
if (-not [IO.Path]::IsPathRooted($Dir)) { throw 'BLOOD_ANYTHING_HOME must be an absolute path.' }

# The first line a program prints, or nothing when it does not start.
function Get-FirstLine([string]$Path) {
  try { [string](& $Path --version 2>$null | Select-Object -First 1) } catch { '' }
}

function Find-Blood {
  $onPath = Get-Command blood -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  foreach ($p in $env:BLOOD, $(if ($onPath) { $onPath.Source }), "$env:LOCALAPPDATA\Programs\Blood\bin\blood.exe") {
    if ($p -and (Test-Path -LiteralPath $p) -and (Get-FirstLine $p) -match "^blood $([regex]::Escape($BloodVersion))( |`$)") { return $p }
  }
}

# Path and version of a Clang that is new enough, else of the newest one that is not.
function Find-Clang {
  $onPath = Get-Command clang -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  $places = @($env:BLOOD_CC, $(if ($onPath) { $onPath.Source }), "$env:ProgramFiles\LLVM\bin\clang.exe")
  $places += @(Get-ChildItem 'C:\LLVM*\bin\clang.exe' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
  $best = $null
  foreach ($p in $places) {
    if ($p -and (Test-Path -LiteralPath $p) -and (Get-FirstLine $p) -match 'clang version (\d+)') {
      $found = @{ Path = $p; Major = [int]$Matches[1] }
      if ($found.Major -ge 16) { return $found }
      if (-not $best -or $found.Major -gt $best.Major) { $best = $found }
    }
  }
  $best
}

function Install-Tool([string]$Temp) {
  if ((Test-Path $Exe) -and (Test-Path -LiteralPath "$Dir\version") -and ([IO.File]::ReadAllText("$Dir\version").Trim() -eq $Version)) {
    Write-Host "kept      blood-anything $Version"; return
  }
  $name = "blood-anything-$Version-windows-x86_64"
  $sums = $null
  try { Invoke-WebRequest -UseBasicParsing "$Releases/v$Version/SHA256SUMS.txt" -OutFile "$Temp\sums"; $sums = [IO.File]::ReadAllLines("$Temp\sums") }
  catch {
    $code = if ($_.Exception.Response) { [int]$_.Exception.Response.StatusCode } else { 0 }
    if ($code -ne 404) { throw "Cannot read $Releases ($($_.Exception.Message)). Try again later." }
  }
  if ($sums) {
    Write-Host "fetching  blood-anything $Version"
    Invoke-WebRequest -UseBasicParsing "$Releases/v$Version/$name.zip" -OutFile "$Temp\$name.zip"
    $wanted = @($sums | Where-Object { $_ -match "^[0-9a-f]{64}  $([regex]::Escape($name))\.zip`$" } | ForEach-Object { $_.Substring(0, 64) })
    if ($wanted.Count -ne 1 -or (Get-FileHash "$Temp\$name.zip" -Algorithm SHA256).Hash -ne $wanted[0]) {
      throw "The SHA-256 of $name.zip is not the one in SHA256SUMS.txt. Nothing was installed."
    }
    Expand-Archive "$Temp\$name.zip" $Temp
    $built = "$Temp\$name\blood-anything.exe"; $now = $Version
  } else {
    Write-Host "There is no release $Version yet, so this builds from the source. It takes a minute or two."
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
      throw 'Building needs Rust 1.88 or newer. Get it from https://rustup.rs, open a new terminal and run this again.'
    }
    $rust = [string](& cargo --version)
    if ($rust -notmatch '^cargo 1\.(\d+)\.' -or [int]$Matches[1] -lt 88) { throw "Building needs Rust 1.88 or newer, and this is $rust. Run: rustup update stable" }
    & cargo install --quiet --locked --git $Repo --root "$Dir\cargo" blood-anything
    if ($LASTEXITCODE) { throw 'The build failed. The lines above say why. Rust on Windows needs the Visual Studio C++ Build Tools.' }
    $built = "$Dir\cargo\bin\blood-anything.exe"; $now = 'source'
  }
  & $built help | Out-Null
  if ($LASTEXITCODE) { throw 'The program does not start on this system. Nothing was changed.' }
  New-Item -ItemType Directory -Force "$Dir\bin" | Out-Null
  try { Copy-Item $built $Exe -Force } catch { throw "Cannot replace $Exe. Is it running? Close it and run this again." }
  [IO.File]::WriteAllText("$Dir\version", "$now`n")
  Write-Host "installed blood-anything ($now)"
}

function Remove-IfEmpty([string]$Folder) {
  if ((Test-Path -LiteralPath $Folder) -and -not (Get-ChildItem -LiteralPath $Folder -Force | Select-Object -First 1)) { Remove-Item -LiteralPath $Folder -Force }
}

if ($Action -eq 'uninstall') {
  if (-not (Test-Path -LiteralPath "$Dir\$Mark")) { Write-Host "Nothing of this script in $Dir"; return }
  Get-ChildItem -LiteralPath $Dir -Directory | Where-Object { $_.Name -match '^tmp-install-\d+$' } | Remove-Item -Recurse -Force
  foreach ($f in 'bin\blood-anything.exe', 'cargo\bin\blood-anything.exe', 'cargo\.crates.toml', 'cargo\.crates2.json', 'version', 'install.ps1', $Mark) {
    if (Test-Path -LiteralPath "$Dir\$f") { Remove-Item -LiteralPath "$Dir\$f" -Force }
  }
  foreach ($d in 'bin', 'cargo\bin', 'cargo', '') { Remove-IfEmpty "$Dir\$d".TrimEnd('\') }
  if (Test-Path -LiteralPath $Dir) {
    Write-Host "kept      $Dir, because these are not from this script:"
    Get-ChildItem -LiteralPath $Dir -Force | ForEach-Object { Write-Host "            $($_.Name)" }
  } else { Write-Host "removed   $Dir" }
  Write-Host 'Your own projects, Blood and Clang are untouched. If you added the folder to PATH or set BLOOD and BLOOD_CC, take that out yourself.'
  return
}
if ($Action -ne 'install') { throw "Unknown word '$Action'. Use nothing, or uninstall." }

if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -ne 'AMD64') { throw 'This script is for Windows on x86-64.' }
if ((Test-Path -LiteralPath $Dir) -and -not (Test-Path -LiteralPath "$Dir\$Mark") -and (Get-ChildItem -LiteralPath $Dir -Force | Select-Object -First 1)) {
  throw "$Dir exists and is not from this script. Set BLOOD_ANYTHING_HOME to another folder."
}
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
New-Item -ItemType Directory -Force $Dir | Out-Null
[IO.File]::WriteAllText("$Dir\$Mark", "Made by install.ps1 of $Repo`n")
if ($PSCommandPath -ne "$Dir\install.ps1") { Copy-Item -LiteralPath $PSCommandPath "$Dir\install.ps1" -Force }
$temp = "$Dir\tmp-install-$PID"
New-Item -ItemType Directory -Force $temp | Out-Null
try { Install-Tool $temp } finally { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue }

$lines = @()
if (($env:PATH -split ';') -notcontains "$Dir\bin") { $lines += "`$env:PATH = `"$Dir\bin;`$env:PATH`"" }
$blood = Find-Blood
if ($blood) {
  Write-Host "kept      Blood $BloodVersion at $blood"
  if ($env:BLOOD -ne $blood) { $lines += "`$env:BLOOD = '$blood'" }
}
$clang = Find-Clang
if ($clang -and $clang.Major -ge 16) {
  Write-Host "kept      Clang $($clang.Major) at $($clang.Path)"
  if ($env:BLOOD_CC -ne $clang.Path) { $lines += "`$env:BLOOD_CC = '$($clang.Path)'" }
}

if (-not $blood) {
  Write-Host ''
  Write-Host "BLOOD IS MISSING: Blood $BloodVersion has no Windows release. Two ways, step by step:"
  Write-Host "  $Repo/blob/main/docs/llm/windows.md"
  Write-Host '  You build a native compiler once, or you build on Linux and check on Windows, which needs no compiler here.'
}
if (-not $clang -or $clang.Major -lt 16) {
  Write-Host ''
  if ($clang) { Write-Host "CLANG IS TOO OLD: this is $($clang.Major), and Blood needs 16 or newer." }
  else { Write-Host 'CLANG IS MISSING: Blood needs version 16 or newer to build and to run tests.' }
  Write-Host '  winget install LLVM.LLVM'
  Write-Host '  It also needs the Visual Studio C++ Build Tools with a Windows SDK.'
}
Write-Host ''
if ($lines) {
  Write-Host 'Nothing was set. For this terminal, or in your PowerShell profile for later ones:'
  $lines | ForEach-Object { Write-Host "  $_" }
}
Write-Host 'Check it:  blood-anything doctor'
Write-Host 'Remove it:'
Write-Host "  powershell -ExecutionPolicy RemoteSigned -File `"$Dir\install.ps1`" uninstall"
