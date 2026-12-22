-- The line protocol around trade.lua: one JSON request per line, one answer per line.
package.path = "./?.lua;" .. package.path
local trade = require("trade").trade

local SPECIAL = { NaN = 0 / 0, Infinity = math.huge, ["-Infinity"] = -math.huge }
local NULL = {}

local function utf8(c)
  if c < 0x80 then return string.char(c) end
  if c < 0x800 then return string.char(0xC0 + math.floor(c / 64), 0x80 + c % 64) end
  if c < 0x10000 then return string.char(0xE0 + math.floor(c / 4096), 0x80 + math.floor(c / 64) % 64, 0x80 + c % 64) end
  return string.char(0xF0 + math.floor(c / 262144), 0x80 + math.floor(c / 4096) % 64, 0x80 + math.floor(c / 64) % 64, 0x80 + c % 64)
end

local ESCAPES = { n = "\n", t = "\t", r = "\r", b = "\b", f = "\f" }
local function parse(s, i)
  i = s:find("%S", i)
  local c = s:sub(i, i)
  if c == '"' then
    local out = {}
    i = i + 1
    while s:sub(i, i) ~= '"' do
      if s:sub(i, i) ~= "\\" then
        out[#out + 1] = s:sub(i, i)
        i = i + 1
      elseif s:sub(i + 1, i + 1) == "u" then
        local code = tonumber(s:sub(i + 2, i + 5), 16)
        i = i + 6
        if code >= 0xD800 and code < 0xDC00 then
          code = 0x10000 + (code - 0xD800) * 1024 + tonumber(s:sub(i + 2, i + 5), 16) - 0xDC00
          i = i + 6
        end
        out[#out + 1] = utf8(code)
      else
        local e = s:sub(i + 1, i + 1)
        out[#out + 1] = ESCAPES[e] or e
        i = i + 2
      end
    end
    return table.concat(out), i + 1
  elseif c == "[" or c == "{" then
    local out, close = {}, c == "[" and "]" or "}"
    i = s:find("%S", i + 1)
    while s:sub(i, i) ~= close do
      local key = #out + 1
      if close == "}" then
        key, i = parse(s, i)
        i = s:find(":", i, true) + 1
      end
      out[key], i = parse(s, i)
      i = s:find("%S", i)
      if s:sub(i, i) == "," then i = s:find("%S", i + 1) end
    end
    return out, i + 1
  elseif s:sub(i, i + 3) == "null" then
    return NULL, i + 4
  end
  local word = s:match("^[%w%.%+%-]+", i)
  return tonumber(word), i + #word
end

local function number(x) return SPECIAL[x] or x end
local function read(args)
  for _, offer in ipairs(args[1]) do
    offer.price = number(offer.price)
    if offer.rarity == NULL then offer.rarity = nil end
  end
  return { args[1], number(args[2]), number(args[3]) }
end

local function write(x)
  if x ~= x then return '"NaN"' elseif x == math.huge then return '"Infinity"' elseif x == -math.huge then return '"-Infinity"' end
  return string.format("%.17g", x)
end
local function quote(s)
  return '"' .. s:gsub('[%c"\\]', function(c) return string.format("\\u%04x", c:byte()) end) .. '"'
end

io.stdout:setvbuf("no")
for line in io.lines() do
  local q = parse(line, 1)
  if q.bench then
    local cases = {}
    for i, args in ipairs(q.bench) do cases[i] = read(args) end
    local start = os.clock()
    for _ = 1, q.reps do
      for i = 1, #cases do trade(cases[i][1], cases[i][2], cases[i][3]) end
    end
    io.write(string.format('{"ns":%.0f}\n', (os.clock() - start) * 1e9))
  else
    local r = trade(unpack(read(q.args)))
    io.write(string.format('{"ok":{"spent":%s,"left":%s,"bought":%s,"cheapest":%s,"code":%s,"text":%s}}\n', write(r.spent), write(r.left), write(r.bought),
      r.cheapest and tostring(r.cheapest) or "null", write(r.code), quote(r.text)))
  end
end
