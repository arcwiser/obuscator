local function check(fn, ...)
    local ok, message = pcall(fn, ...)
    assert(not ok)
    print(type(message), string.match(message, ":(%d+: .+)$") or message)
end

local raise: any = error
check(function() raise(42) end)
check(function() return raise("tail") end)
check(function() raise("explicit", 1) end)
check(function() raise("bare", 0) end)
check(function(...) raise(...) end, "variadic")
check(function()
    local a, b = raise("pair")
    return a, b
end)
check(function() raise("default", nil) end)
check(function() raise("converted", "1") end)

local calls = 0
local function produce(...)
    calls += 1
    return ...
end
check(function() raise(produce("forwarded", 1)) end)
check(function() raise("prefix", produce(0)) end)
check(function() raise("two", 1, produce(false)) end)
check(function() print(raise("producer")) end)
assert(calls == 3)

local marker = {}
local ok, object = pcall(function() return raise(marker) end)
assert(not ok and object == marker)
local function invoke(error)
    return error("ordinary")
end
assert(invoke(function(value) return value end) == "ordinary")
