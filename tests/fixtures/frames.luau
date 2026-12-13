local function nested(depth)
    if depth == 0 then return 42 end
    return nested(depth-1)
end
assert(nested(10000) == 42)
local function factory()
    return function() return math.abs(-5) end
end
local normal, altered = factory(), factory()
setfenv(altered, {math = {abs = function(x) return x end}})
assert(normal() == 5 and altered() == -5)
local function rest(a, b, ...)
    local x, y, z = ...
    return a, b, x, y, z
end
local values = table.pack(rest(1, nil, false, nil, 9))
assert(values.n == 5 and values[3] == false and values[5] == 9)
print(1e999, -1e999, normal(), altered())
