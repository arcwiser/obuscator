local function sum(t)
    local n = 0
    for _, v in t do n += v end
    return n
end

local mt = setmetatable({}, {__index = function() error("unexpected lookup") end})
assert(sum(setmetatable({2, 3}, mt)) == 5)
assert(not pcall(sum, setmetatable({4}, {__iter = false})))
assert(not pcall(sum, setmetatable({5}, {__call = false})))
local custom = setmetatable({}, {
    __iter = function() return next, {6, 7}, nil end,
    __call = function() error("iterator takes precedence") end,
})
assert(sum(custom) == 13)
print("iteration passed")
