-- The original for the gate: one stat's total from a list of modifiers.
local Store = require("modstore")
local KIND = { [0] = "FLAG", "BASE", "INC", "MORE" }

local M = {}

-- Turns the arguments into the tables the store works on. Not part of the timing.
function M.prepare(mods, flags, keywords, conditions, multipliers)
  local list = {}
  for i, m in ipairs(mods) do
    local mod = { name = "S", type = KIND[m.kind], value = m.value, flags = m.flags, keywordFlags = m.keywords }
    if m.tag == 1 or m.tag == 2 then
      mod[1] = { type = "Condition", var = "C" .. m.var, neg = m.tag == 2 or nil }
    elseif m.tag == 3 then
      mod[1] = { type = "Multiplier", var = "M" .. m.var, div = m.div }
    end
    list[i] = mod
  end
  local store = setmetatable({ mods = { S = list }, conditions = {}, multipliers = {} }, Store)
  for i, on in ipairs(conditions) do store.conditions["C" .. (i - 1)] = on end
  for i, v in ipairs(multipliers) do store.multipliers["M" .. (i - 1)] = v end
  return { store, flags, keywords }
end

function M.answer(p)
  return p[1]:total(p[2], p[3], "S")
end

return M
