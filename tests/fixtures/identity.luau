local function constant()
    return function() return 10 end
end
local function fresh()
    local state = {}
    return function() return state end
end
local a = constant()
local b = constant()
local c = fresh()
local d = fresh()
print(a == b, c == d, c() == d())
local keyed = {[a] = 42}
print(keyed[b], keyed[d])
local function makeCounter()
    local count = 0
    return function()
        count += 1
        return count
    end
end
local first, second = makeCounter(), makeCounter()
assert(first() == 1 and first() == 2 and second() == 1)
