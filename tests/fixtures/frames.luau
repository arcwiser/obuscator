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

local function inspect(...)
    return debug.info(3, "f"), select("#", ...)
end
local function protected(produce)
    local ok, caller, count = pcall(inspect, produce())
    assert(ok)
    local success, other, size = pcall(inspect, "prefix", produce())
    assert(success and other == caller and size == count + 1)
    return caller, count
end
-- Indirect calls keep the optimizer from inlining the frame under test.
local cases = {
    function() end,
    function() return nil end,
    function() return false, nil end,
    function() return 1, nil, 3, nil end,
}
local dispatch = {protected}
for i, produce in cases do
    local caller, count = dispatch[1](produce)
    assert(caller == protected and count == ({0, 1, 2, 4})[i])
end
