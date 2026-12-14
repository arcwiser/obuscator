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
