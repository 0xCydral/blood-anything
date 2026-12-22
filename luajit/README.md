# LuaJIT against Blood

The same modifier sums in LuaJIT 2.1, Blood 0.0.19 and Rust, in one process. One call makes 60 totals from 200 or 1,000
modifiers with flag filters, conditions and multipliers. Every way must give the same bits, or the run stops.

- `scripts/cloud.sh race` builds and runs it on Linux. `scripts/windows.ps1` runs it on Windows from the bundle.
- Results: `docs/linux-luajit.txt`, `docs/windows-luajit.txt`. The Windows PC was fully loaded with other work at the time.
- `stat_total/` puts one of these totals through `gate`. It gives the same answers and does **not** pass on speed:
  for a short list, packing the arguments costs more than LuaJIT needs to add them.

What to take from it: Blood and Rust are equally fast here. Both gain most when the data stays in flat memory between
calls. If Lua tables are copied on every call, most of the gain is gone.
