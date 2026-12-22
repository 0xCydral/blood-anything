-- A modifier store of the kind game build planners use: tables per stat, string types, 53-bit flags in doubles,
-- one pass over the list for every Sum and More. 
local band, floor = bit.band, math.floor
local MATCH_ALL = 0x40000000
local TWO32 = 0x100000000

local function and53(a, b)
  local high = band(floor(a / TWO32), floor(b / TWO32))
  local low = band(a % TWO32, b % TWO32)
  return band(high, 0x1FFFFF) * TWO32 + low % TWO32
end

local function keywords_match(wanted, own)
  local masked = and53(own, 0x1FFFFFBFFFFFFF)
  local asked = and53(wanted, 0x1FFFFFBFFFFFFF)
  if and53(own, MATCH_ALL) ~= 0 then return and53(asked, masked) == masked end
  return masked == 0 or and53(asked, masked) ~= 0
end

local Store = {}
Store.__index = Store

-- The value of a modifier with tags, or nothing when a condition does not hold.
function Store:eval(mod)
  local value = mod.value
  for _, tag in ipairs(mod) do
    if tag.type == "Multiplier" then
      value = value * floor((self.multipliers[tag.var] or 0) / (tag.div or 1) + 0.0001)
    elseif tag.type == "Condition" then
      local match = self.conditions[tag.var] or false
      if tag.neg then match = not match end
      if not match then return end
    end
  end
  return value
end

function Store:sum(kind, flags, keywords, stat)
  local result = 0
  local list = self.mods[stat]
  if list then
    for i = 1, #list do
      local mod = list[i]
      if mod.type == kind and and53(flags, mod.flags) == mod.flags and keywords_match(keywords, mod.keywordFlags) then
        if mod[1] then
          result = result + (self:eval(mod) or 0)
        else
          result = result + mod.value
        end
      end
    end
  end
  return result
end

function Store:more(flags, keywords, stat)
  local result = 1
  local list = self.mods[stat]
  if list then
    for i = 1, #list do
      local mod = list[i]
      if mod.type == "MORE" and and53(flags, mod.flags) == mod.flags and keywords_match(keywords, mod.keywordFlags) then
        local value
        if mod[1] then value = self:eval(mod) or 0 else value = mod.value end
        result = result * (1 + value / 100)
      end
    end
  end
  return floor(result * 100 + 0.5) / 100
end

function Store:total(flags, keywords, stat)
  return self:sum("BASE", flags, keywords, stat) * (1 + self:sum("INC", flags, keywords, stat) / 100) * self:more(flags, keywords, stat)
end

return Store
