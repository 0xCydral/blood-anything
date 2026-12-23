# On Windows, after scripts\windows-compiler.ps1: packs the native compiler for other PCs, unpacks it again in a new
# folder and tries it there. Publishes nothing.
#   scripts\windows-package.ps1 -Llvm C:\LLVM -Work D:\blood-native
param(
  [Parameter(Mandatory)][string]$Llvm,
  [Parameter(Mandatory)][string]$Work,
  [string]$Install = "$env:LOCALAPPDATA\Programs\Blood",
  [string]$Version = '0.0.19'
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$tar = "$env:SystemRoot\System32\tar.exe"
$src = "$Work\src"
$commit = (& git -C $src rev-parse HEAD).Trim()
$name = "blood-$Version-windows-x86_64-unofficial"
# The standard library has long paths inside, so the folder in the zip has a short name.
$dir = "dist\$name\blood"
if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
New-Item -ItemType Directory -Force "$dir\bin", "$dir\share\blood" | Out-Null
Copy-Item "$Install\bin\blood.exe" "$dir\bin\"
Copy-Item -Recurse "$Install\share\blood\std-store" "$dir\share\blood\std-store"
foreach ($f in 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'UNICODE-LICENSE.txt') { Copy-Item "$src\$f" $dir }
$exe = (Get-FileHash "$dir\bin\blood.exe" -Algorithm SHA256).Hash.ToLower()
$again = 'Not tested  That this compiler reproduces itself on Windows.'
if ((Test-Path "$Work\reproduced.txt") -and [IO.File]::ReadAllText("$Work\reproduced.txt") -match "^$exe (\d+)") {
  $n = $Matches[1]
  $again = "            On Windows this very blood.exe compiled the same source once more, and again all $n files were the same."
}
# Everything in the package that is not Blood's own text or code would need its own licence here.
$foreign = @(Get-ChildItem $dir -Recurse -File | Where-Object { $_.Name -match '^(clang|lld|llvm|libclang|vcruntime|msvcp|ucrtbase)' })
if ($foreign) { throw "files of others in the package: $($foreign.Name -join ', ')" }
[IO.File]::WriteAllText("$PWD\$dir\UNOFFICIAL-BUILD.txt", @"
UNOFFICIAL BUILD of the Blood compiler $Version for Windows x86-64

It is not made, checked or supported by the makers of Blood.
Please do not report its faults there before they also show with an official build.

Source      https://github.com/anomalyco/blood, tag v$Version, commit $commit, unchanged
Built by    the scripts windows-compiler.sh and windows-compiler.ps1 of https://github.com/0xCydral/blood-anything
How         The official Linux release compiled this source to Windows code. Clang made objects from it on Linux.
            They were linked on Windows, and the resulting compiler built its own standard library.
            You can do the same: docs/llm/windows.md there has the steps.
Files       SHA256SUMS.txt lists every file of this package.
blood.exe   SHA-256 $exe

Checked     A compiler rebuilt from this source on Linux wrote the same Windows code as the official release, 279 of 279 files.
$again

Not signed: Windows may warn about it. Blood is early pre-alpha, and its cryptography and TLS are unaudited.

Needs       Windows 10 or 11, a CPU with AVX2, the Visual C++ runtime. To build programs also Clang 16 or newer with
            lld-link and the Visual Studio C++ Build Tools with a Windows SDK. No part of LLVM is in this package.
Use         Unpack it in a folder with a short path, at most 40 characters, such as C:\tools: Windows normally stops at
            260 characters, and the longest path in here has about 215. Keep bin and share together. In PowerShell:
              `$env:BLOOD = 'FOLDER\blood\bin\blood.exe'; `$env:BLOOD_CC = 'LLVM-FOLDER\bin\clang.exe'
              & `$env:BLOOD new hello
Licences    Blood is MIT licensed: LICENSE. Notices for code inside it: THIRD-PARTY-NOTICES.md, UNICODE-LICENSE.txt.
"@)
$root = (Resolve-Path $dir).Path.Length + 1
$sums = foreach ($f in Get-ChildItem $dir -Recurse -File | Sort-Object FullName) {
  '{0}  {1}' -f (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLower(), $f.FullName.Substring($root).Replace('\', '/')
}
[IO.File]::WriteAllText("$PWD\$dir\SHA256SUMS.txt", (($sums -join "`n") + "`n"))
$longest = ($sums | ForEach-Object { $_.Length - 66 } | Measure-Object -Maximum).Maximum + 'blood/'.Length
$zip = "$PWD\dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
& $tar -a -cf $zip -C "dist\$name" blood
if ($LASTEXITCODE) { throw 'packing failed' }
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$sum  $name.zip`n")
'{0}: {1:n0} MB, SHA-256 {2}' -f "$name.zip", ((Get-Item $zip).Length / 1MB), $sum

# As a new user would: another folder, no settings of ours except Clang.
$try = Join-Path $Work 'package-test'
if (Test-Path $try) { Remove-Item -Recurse -Force $try }
New-Item -ItemType Directory $try | Out-Null
& $tar -xf $zip -C $try
Remove-Item env:BLOOD, env:BLOOD_STD_STORE -ErrorAction SilentlyContinue
$env:BLOOD_CC = "$Llvm\bin\clang.exe"
foreach ($line in [IO.File]::ReadAllLines("$try\blood\SHA256SUMS.txt")) {
  $sum, $file = $line -split '  ', 2
  if ((Get-FileHash -LiteralPath "$try\blood\$file" -Algorithm SHA256).Hash -ne $sum) { throw "$file is not the file in SHA256SUMS.txt" }
}
"every file has its checksum: $(@($sums).Count)"
$blood = "$try\blood\bin\blood.exe"
"longest path in the zip: $longest characters"
if ($longest -gt 219) { throw 'the text in UNOFFICIAL-BUILD.txt promises shorter paths' }
& $blood new "$try\hello" | Out-Null
Push-Location "$try\hello"
try {
  foreach ($c in 'check', 'test', 'run') {
    $t = Get-Date
    & $blood $c
    if ($LASTEXITCODE) { throw "the packed compiler failed at: $c" }
    '{0}: {1:n1} s' -f $c, ((Get-Date) - $t).TotalSeconds
  }
} finally { Pop-Location }
Remove-Item -Recurse -Force $try
'the package works in a new folder'
