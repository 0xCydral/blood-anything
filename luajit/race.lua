-- Every way to do the same work. Each entry is run(reps), which loops inside Lua, so entering Lua is not timed.
local lib_path, rust_totals, DBS, STATS, SETUPS, N, TAGGED, seed = ...
local ffi = require("ffi")
local Store = require("modstore")
ffi.cdef [[
typedef struct { double value, div; uint64_t flags, keywords; uint32_t var; uint8_t kind, tag; } Mod;
typedef struct { uint64_t flags, keywords; } Setup;
typedef uint64_t (*Totals)(const Mod *, size_t, const uint32_t *, size_t, const Setup *, size_t, const bool *, size_t, const double *, size_t, double *, size_t);
uint64_t race_totals(const Mod *, size_t, const uint32_t *, size_t, const Setup *, size_t, const bool *, size_t, const double *, size_t, double *, size_t);
int32_t blood_cdylib_last_trap(void);
]]
local blood = ffi.load(lib_path)
local rust = ffi.cast("Totals", rust_totals)
local floor, band = math.floor, bit.band
math.randomseed(seed)
local random = math.random

local KIND = { BASE = 1, INC = 2, MORE = 3 }
local KINDS = { "BASE", "INC", "INC", "MORE" }
local function some_flags(chance) return random() < chance and 2 ^ random(0, 40) or 0 end

local stats = {}
for s = 1, STATS do stats[s] = "Stat" .. s end
local setups = {}
for i = 1, SETUPS do setups[i] = { flags = 0, keywords = 0 } end
for i, s in ipairs(setups) do
  for b = 0, 40 do
    if random() < 0.5 then s.flags = s.flags + 2 ^ b end
    if random() < 0.5 then s.keywords = s.keywords + 2 ^ b end
  end
end

local c_setups = ffi.new("Setup[?]", SETUPS)
for i, s in ipairs(setups) do c_setups[i - 1].flags, c_setups[i - 1].keywords = s.flags, s.keywords end

local VAR_ID = {}
for i = 0, 7 do VAR_ID["Var" .. i] = i end

local function fill(m, mod)
  m.value, m.flags, m.keywords, m.kind = mod.value, mod.flags, mod.keywordFlags, KIND[mod.type]
  local tag = mod[1]
  if tag then
    m.var, m.div = VAR_ID[tag.var], tag.div or 1
    m.tag = tag.type == "Multiplier" and 3 or tag.neg and 2 or 1
  else
    m.var, m.div, m.tag = 0, 1, 0
  end
end

local dbs = {}
for d = 1, DBS do
  local store = setmetatable({ mods = {}, conditions = {}, multipliers = {} }, Store)
  for i = 0, 7 do
    store.conditions["Var" .. i] = random() < 0.5
    store.multipliers["Var" .. i] = random(0, 50)
  end
  for i = 1, N do
    local stat = stats[random(STATS)]
    local mod = { name = stat, type = KINDS[random(4)], value = random(1, 60), flags = some_flags(0.4), keywordFlags = some_flags(0.3), source = "Item:" .. i }
    if random() < TAGGED then
      if random() < 0.5 then
        mod[1] = { type = "Condition", var = "Var" .. random(0, 7), neg = random() < 0.3 or nil }
      else
        mod[1] = { type = "Multiplier", var = "Var" .. random(0, 7), div = random(1, 5) }
      end
    end
    store.mods[stat] = store.mods[stat] or {}
    table.insert(store.mods[stat], mod)
  end
  local db = { store = store, mods = ffi.new("Mod[?]", N), starts = ffi.new("uint32_t[?]", STATS + 1),
    conditions = ffi.new("bool[8]"), multipliers = ffi.new("double[8]"), out = ffi.new("double[?]", STATS * SETUPS) }
  dbs[d] = db
end

-- Lua tables to flat memory: what a caller pays when the data lives in Lua.
local function copy_in(db)
  local store, n = db.store, 0
  for s = 1, STATS do
    db.starts[s - 1] = n
    local list = store.mods[stats[s]]
    if list then
      for i = 1, #list do
        fill(db.mods[n], list[i])
        n = n + 1
      end
    end
  end
  db.starts[STATS] = n
  for name, i in pairs(VAR_ID) do
    db.conditions[i], db.multipliers[i] = store.conditions[name], store.multipliers[name]
  end
end
for d = 1, DBS do copy_in(dbs[d]) end

local COUNT = STATS * SETUPS
local results = {}
for i = 1, COUNT do results[i] = 0 end

local function tables(db)
  local store, n = db.store, 0
  for s = 1, SETUPS do
    local setup = setups[s]
    for i = 1, STATS do
      n = n + 1
      results[n] = store:total(setup.flags, setup.keywords, stats[i])
    end
  end
end

-- The same flat data and single pass as the port, in LuaJIT: what better Lua alone would give.
-- 64-bit C numbers are only fast here because these flags are compared in two 32-bit halves.
local H = ffi.typeof("const uint32_t *")
local flat_flags = {}
for i, s in ipairs(setups) do
  flat_flags[i] = { bit.tobit(s.flags % 2 ^ 32), bit.tobit(floor(s.flags / 2 ^ 32)), bit.tobit(s.keywords % 2 ^ 32), bit.tobit(floor(s.keywords / 2 ^ 32)) }
end
local function flat(db)
  local mods, words, starts, conditions, multipliers = db.mods, ffi.cast(H, db.mods), db.starts, db.conditions, db.multipliers
  local n = 0
  for s = 1, SETUPS do
    local f = flat_flags[s]
    local f_lo, f_hi, k_lo, k_hi = f[1], f[2], f[3], f[4]
    for i = 1, STATS do
      local base, inc, more = 0, 0, 1
      for j = starts[i - 1], starts[i] - 1 do
        local w = j * 10
        local a, b = bit.tobit(words[w + 4]), bit.tobit(words[w + 5])
        if band(f_lo, a) == a and band(f_hi, b) == b then
          local c, d = bit.tobit(words[w + 6]), bit.tobit(words[w + 7])
          local c1 = band(c, 0xBFFFFFFF)
          local ok
          if band(c, 0x40000000) ~= 0 then
            ok = band(k_lo, c1) == c1 and band(k_hi, d) == d
          else
            ok = (c1 == 0 and d == 0) or band(k_lo, c1) ~= 0 or band(k_hi, d) ~= 0
          end
          if ok then
            local m = mods[j]
            local value, tag, kind = m.value, m.tag, m.kind
            if tag ~= 0 then
              if tag == 3 then
                value = value * floor(multipliers[m.var] / m.div + 0.0001)
              elseif conditions[m.var] == (tag == 2) then
                value = 0
              end
            end
            if kind == 1 then base = base + value elseif kind == 2 then inc = inc + value else more = more * (1 + value / 100) end
          end
        end
      end
      n = n + 1
      results[n] = base * (1 + inc / 100) * (floor(more * 100 + 0.5) / 100)
    end
  end
end

local function call(f, db)
  return f(db.mods, N, db.starts, STATS + 1, c_setups, SETUPS, db.conditions, 8, db.multipliers, 8, db.out, COUNT)
end
local function read_out(db) for i = 1, COUNT do results[i] = db.out[i - 1] end end

local C = blood
local ways = {
  { "LuaJIT, tables and three passes", tables },
  { "LuaJIT, flat memory and one pass", flat },
  { "Blood, data ready, results left in memory", function(db) call(C.race_totals, db); if C.blood_cdylib_last_trap() ~= 0 then error("trap") end end },
  { "Blood, data ready, results read into Lua", function(db) call(C.race_totals, db); if C.blood_cdylib_last_trap() ~= 0 then error("trap") end read_out(db) end },
  { "Blood, copying Lua tables in and results out", function(db) copy_in(db); call(C.race_totals, db); if C.blood_cdylib_last_trap() ~= 0 then error("trap") end read_out(db) end },
  { "Rust, data ready, results left in memory", function(db) call(rust, db) end },
  { "only the copying in", copy_in },
}

local out = {}
for i, w in ipairs(ways) do
  -- A loop of its own for each way, so that their traces do not share one.
  local run = loadstring("local work, dbs, n = ...; return function(reps) for r = 1, reps do work(dbs[r % n + 1]) end end")(w[2], dbs, DBS)
  out[i] = { w[1], run }
end

-- Every way must give the same bits for every database.
local function check()
  for d = 1, DBS do
    local db = dbs[d]
    tables(db)
    local want = {}
    for i = 1, COUNT do want[i] = results[i] end
    for _, w in ipairs(ways) do
      ffi.fill(db.out, 8 * COUNT)
      if w[2] ~= copy_in then
        for i = 1, COUNT do results[i] = 0 end
        w[2](db)
        if w[1]:find("left in memory") then read_out(db) end
        for i = 1, COUNT do assert(results[i] == want[i], w[1] .. " differs") end
      end
    end
  end
  return DBS * COUNT
end

return out, check
