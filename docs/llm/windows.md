# A port for Windows

Blood 0.0.19 has no Windows release. Two ways, both measured on Windows 11:

| | Needs on Windows | Choose it when |
|---|---|---|
| A. Native compiler | Visual Studio 2022 C++ Build Tools, LLVM 16 or newer | you work on Windows; needs a Linux machine once |
| B. Build on Linux, check on Windows | Visual Studio 2022 C++ Build Tools | you have a Linux machine or CI anyway |

## A. Native compiler

Once. The Linux machine needs 16 GB of memory, Clang and the Blood release (`blood-anything doctor` there gives the command):

```sh
# on Linux, in this repository: writes target/win/compiler, 279 objects, 88 MB; about 5 minutes
scripts/windows-compiler.sh
# on Windows, in this repository, with that folder copied over; about 10 minutes
powershell -ExecutionPolicy Bypass -File scripts\windows-compiler.ps1 -Llvm C:\LLVM -Work D:\blood-native
```

It installs into `%LOCALAPPDATA%\Programs\Blood` and does not change PATH. In every session after that:

```powershell
$env:BLOOD = "$env:LOCALAPPDATA\Programs\Blood\bin\blood.exe"; $env:BLOOD_CC = 'C:\LLVM\bin\clang.exe'
blood-anything -C DIR gate        # and every other command, as on Linux
```

- `std-store` works only with the very `blood.exe` that built it. Never mix two builds.
- Tested: `blood new check test build run`, the selftest and every example gate. A compiler rebuilt from the source on Linux wrote the same
  Windows code as the release did, 279 of 279 files (`scripts/windows-compiler-check.sh`). **Not tested:** that `blood.exe`, running on
  Windows, writes that code too (`-Rebuild`, needs about 9 GB of memory).
- On Windows the port is not kept from opening files or starting programs while it is checked. On Linux x86-64 it is.

## B. Build on Linux, check on Windows

`DIR` is the port's folder, the one with `blood-anything.json`. It must be the same on both sides: same commit, LF line ends.

```sh
# on Linux
blood-anything -C DIR gate                       # 1. PASS on Linux first
blood-anything -C DIR build --windows bundle     # 2. makes the folder `bundle` with objects and bundle.json
scp -r bundle WINDOWS-PC:REPO/                   # 3. or any other way to copy a folder

# on Windows, in the same repository
blood-anything -C DIR gate --bundle bundle       # 4. links with link.exe and runs every check on Windows
blood-anything -C DIR next                       # 5. says "done", or what to do
```

- The DLL is `DIR/.work/bridge.dll` after step 4, its C header `DIR/.work/bridge.h` after step 2.
- Any change to the port or the project file makes the bundle invalid: do steps 1 to 4 again.
- The Windows report trusts the bundle that `blood check` and `blood test` passed on Linux, and says so.

`python3` often does not exist on Windows. Set `"windows_command": ["python", "original.py"]` in `"original"`; `init` does.

## Rules for the program that loads the DLL

1. After every call, on the same thread, read `blood_cdylib_last_trap()`. If it is not 0, the result is worthless: use the original.
2. After a trap, stop using the port. The memory of that call is lost.
3. Load the DLL once and never unload it: unloading ends the process (0xC0000005).
4. Running out of stack ends the process and sets no flag. Write loops, not recursion.
5. An endless loop never returns and nothing can stop it. Use loops with a fixed end.
6. The CPU needs AVX2 and BMI2. Check before loading, and keep the original for older machines.
