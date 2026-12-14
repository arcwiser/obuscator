local calls = 0
local function values(...)
    calls += 1
    return ...
end

local function verify(...)
    values(...)
    local first = values(...)
    local a, b = values(...)
    local c, d, e = values(...)
    local f, g, h, i = values(...)
    local j, k, l, m, n = values(...)
    assert(first == j and a == j and b == k)
    assert(c == j and d == k and e == l)
    assert(f == j and g == k and h == l and i == m)
    print(j, k, l, m, n)
end

verify()
verify(false)
verify(1, nil, false, nil, 5, 6)
assert(calls == 18)

local callable = setmetatable({}, {
    __call = function(_, x) return x, nil, false, 4, 5 end,
})
local a, b, c, d = callable(1)
assert(a == 1 and b == nil and c == false and d == 4)

local function pause()
    return coroutine.yield("waiting")
end
local co = coroutine.create(function()
    local x, y, z = pause()
    assert(x == nil and y == false and z == 3)
end)
local ok, message = coroutine.resume(co)
assert(ok and message == "waiting")
assert(coroutine.resume(co, nil, false, 3, 4))

local function produce()
    return nil, false, 7, nil
end
local function collect(...)
    return select("#", ...), ...
end
local success, n, first, second, third = pcall(collect, produce())
assert(success and n == 4 and first == nil and second == false and third == 7)
local passed, size, prefix, hole, flag = pcall(collect, "prefix", produce())
assert(passed and size == 5 and prefix == "prefix" and hole == nil and flag == false)
