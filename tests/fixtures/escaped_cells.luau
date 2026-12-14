local weak = setmetatable({}, {__mode = "v"})
local read, write
local function create()
    local unrelated = {}
    weak[1] = unrelated
    local value = false
    read = function() return value end
    write = function(nextValue) value = nextValue end
    assert(read() == false)
    write(nil)
    assert(value == nil)
    value = 42
    assert(read() == 42)
    error("leave without closing locals")
end

assert(not pcall(create))
assert(read() == 42)
-- The standalone runner has no collectgarbage. Allocate transient arrays
-- to let the incremental collector finish several cycles.
for i = 1, 2048 do
    local scratch = table.create(1024, i)
    assert(scratch[1] == i)
end
assert(weak[1] == nil)
write(false)
assert(read() == false)
write(nil)
assert(read() == nil)
print("escaped cells passed")

local function batch(...)
    local a, b, c, d, e
    local function readAll() return a, b, c, d, e end
    a, b, c, d, e = ...
    local initial = table.pack(readAll())
    assert(initial.n == 5 and initial[1] == false and initial[5] == 5)
    a, b, c, d, e = table.unpack({1, false, 3, nil, 5}, 1, 5)
    return readAll, a, b, c, d
end

local result = table.pack(batch(false, nil, 3, nil, 5))
assert(result.n == 5 and result[2] == 1 and result[3] == false and result[4] == 3 and result[5] == nil)
local after = table.pack(result[1]())
assert(after.n == 5 and after[1] == 1 and after[2] == false and after[4] == nil and after[5] == 5)
