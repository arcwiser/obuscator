local function factory(start)
    local score = start
    local function change(delta)
        score += delta
        return function() return score end
    end
    return change
end
local change = factory(2)
local read = change(3)
change(4)
assert(read() == 9)
local function tuple(fixed, ...)
    return fixed, select("#", ...), ...
end
local values = table.pack(tuple("first", nil, 3, nil))
assert(values.n == 5 and values[2] == 3 and values[4] == 3)
local callbacks = {}
for i = 1, 4 do
    local v = i
    callbacks[i] = function() v += 1; return v end
end
assert(callbacks[1]() == 2 and callbacks[4]() == 5)
local function factorial(n)
    if n < 2 then return 1 end
    return n * factorial(n - 1)
end
local game = {players = {Name = "Players"}}
function game:GetService(name)
    return self[string.lower(name)]
end
local service = game:GetService "Players"
local total = 0
for _, v in {1,2,3} do total += v end
local x = 1.0000000000000002
print(service.Name, total, factorial(6), 13 // 4, (x-1)*2^52)
print(string.byte("\000\013\255'\\",1,5))
