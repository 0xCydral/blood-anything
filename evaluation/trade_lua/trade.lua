-- Prices a list of offers against a budget and describes the result.
local M = {}

local function round(x, places)
  local f = 10 ^ places
  return math.floor(x * f + 0.5) / f
end

-- offers: list of {name, price, count, rarity or nil}
function M.trade(offers, budget, haggle)
  local spent, bought, parts = 0, 0, {}
  local cheapest
  for i, offer in ipairs(offers) do
    local factor = 1
    if offer.rarity == "rare" then
      factor = 1.5
    elseif offer.rarity == "junk" then
      factor = 0.25
    end
    local price = round(offer.price * factor * (1 - math.min(haggle, 50) / 100), 2)
    if price > 0 then
      local can = math.min(offer.count, math.floor((budget - spent) / price))
      if can > 0 then
        spent = spent + can * price
        bought = bought + can
        parts[#parts + 1] = can .. "x " .. offer.name .. " @" .. price
        if not cheapest or price < cheapest.price then
          cheapest = { price = price, index = i }
        end
      end
    end
    if budget - spent < 0.01 then break end
  end
  return {
    spent = spent,
    left = round(budget - spent, 2),
    bought = bought,
    cheapest = cheapest and cheapest.index or nil,
    code = (bought * 7 - 3) % 11,
    text = #parts > 0 and table.concat(parts, ", ") or "nothing",
  }
end

return M
