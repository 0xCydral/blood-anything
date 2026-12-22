# A port for Windows

Blood 0.0.19 has no Windows release. Build on any Linux x86-64 machine (a server, a cloud machine or WSL2), then check on Windows.
The Windows PC needs the Visual Studio 2022 Build Tools with "Desktop development with C++". It needs neither Blood nor Clang.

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
- `python3` often does not exist on Windows. Set `"windows_command": ["python", "original.py"]` in `"original"`.
- The Windows report trusts the bundle that `blood check` and `blood test` passed on Linux, and says so.

## Rules for the program that loads the DLL

1. After every call, on the same thread, read `blood_cdylib_last_trap()`. If it is not 0, the result is worthless: use the original.
2. After a trap, stop using the port. The memory of that call is lost.
3. Load the DLL once and never unload it: unloading ends the process (0xC0000005).
4. Running out of stack ends the process and sets no flag. Write loops, not recursion.
5. An endless loop never returns and nothing can stop it. Use loops with a fixed end.
6. The CPU needs AVX2 and BMI2. Check before loading, and keep the original for older machines.
