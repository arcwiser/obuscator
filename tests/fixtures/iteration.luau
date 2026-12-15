local function sum(t)
    local n = 0
    for _, v in t do n += v end
    return n
end

local mt = setmetatable({}, {__index = function() error("unexpected lookup") end})
assert(sum(setmetatable({2, 3}, mt)) == 5)
local function invalid(value)
    local ok, message = pcall(sum, value)
    assert(not ok)
    print(assert(string.match(tostring(message), ":(%d+: attempt to .+)$")))
end
invalid(nil)
invalid(false)
invalid(12)
invalid("text")
invalid(setmetatable({4}, {__iter = false}))
invalid(setmetatable({5}, {__call = false}))
invalid(setmetatable({}, {__iter = function() return nil end}))
invalid(setmetatable({}, {__iter = function() return false end}))
local custom = setmetatable({}, {
    __iter = function() return next, {6, 7}, nil end,
    __call = function() error("iterator takes precedence") end,
})
assert(sum(custom) == 13)

-- False is a valid control value. Only nil ends the loop.
local function step(state, key)
    assert(state == "state")
    if key == nil then return false, "first", 42 end
    if key == false then return 0 end
    assert(key == 0)
    return nil, "ignored"
end

local count = 0
for key in step, "state" do
    count += 1
    assert(key == false or key == 0)
end
assert(count == 2)
count = 0
for key, value in step, "state" do
    count += 1
    if count == 1 then assert(key == false and value == "first")
    else assert(key == 0 and value == nil) end
end
assert(count == 2)
count = 0
for key, value, extra in step, "state" do
    count += 1
    if count == 1 then assert(key == false and value == "first" and extra == 42)
    else assert(key == 0 and value == nil and extra == nil) end
end
assert(count == 2)
print("iteration passed")
