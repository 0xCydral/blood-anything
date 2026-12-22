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
$dir = "dist\$name"
if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
New-Item -ItemType Directory -Force "$dir\bin", "$dir\share\blood" | Out-Null
Copy-Item "$Install\bin\blood.exe" "$dir\bin\"
Copy-Item -Recurse "$Install\share\blood\std-store" "$dir\share\blood\std-store"
foreach ($f in 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'UNICODE-LICENSE.txt') { Copy-Item "$src\$f" $dir }
$exe = (Get-FileHash "$dir\bin\blood.exe" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$PWD\$dir\UNOFFICIAL-BUILD.txt", @"
UNOFFICIAL BUILD of the Blood compiler $Version for Windows x86-64

This is not a release of the Blood project, and the Blood project has not checked it.
Please do not report its faults there before they also show with an official build.

Source      https://github.com/anomalyco/blood, tag v$Version, commit $commit, unchanged
Built by    the scripts windows-compiler.sh and windows-compiler.ps1 of https://github.com/0xCydral/blood-anything
How         The official Linux release compiled this source to Windows code. Clang made objects from it on Linux.
            They were linked on Windows, and the resulting compiler built its own standard library.
blood.exe   SHA-256 $exe

Checked     A compiler rebuilt from this source on Linux wrote the same Windows code as the official release, 279 of 279 files.
Not tested  That this compiler reproduces itself on Windows.

Not signed: Windows may warn about it. Blood is early pre-alpha, and its cryptography and TLS are unaudited.

Needs       Windows 10 or 11, a CPU with AVX2, the Visual C++ runtime. To build programs also Clang 16 or newer with
            lld-link and the Visual Studio C++ Build Tools with a Windows SDK. No part of LLVM is in this package.
Use         Unpack it anywhere, keep bin and share together, and in PowerShell:
              `$env:BLOOD = 'FOLDER\bin\blood.exe'; `$env:BLOOD_CC = 'LLVM-FOLDER\bin\clang.exe'
              & `$env:BLOOD new hello
Licences    Blood is MIT licensed: LICENSE. Notices for code inside it: THIRD-PARTY-NOTICES.md, UNICODE-LICENSE.txt.
"@)
$zip = "$PWD\dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
& $tar -a -cf $zip -C dist $name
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
$blood = "$try\$name\bin\blood.exe"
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
