local events = {}
local object
object = setmetatable({}, {
    __index = function(_, key)
        table.insert(events, key)
        return function(self, ...)
            assert(self == object)
            table.insert(events, select("#", ...))
            return false, nil, 3
        end
    end,
})
local function argument()
    table.insert(events, "argument")
    return 1
end
object:zero()
local one = object:one(argument())
local two = object:two(nil, false)
local a, b, c = object:many(1, 2, 3)
assert(one == false and two == false and a == false and b == nil and c == 3)
print(table.concat(events, ","))
local callable = setmetatable({}, {__call = function(_, self) return self.value end})
local proxy = {get = callable, value = 17}
assert(proxy:get() == 17)
local function missing(obj)
    return obj:missing(1)
end
local function invalid(obj)
    local result = obj:missing(1)
    return result
end
for _, fn in {missing, invalid} do
    for _, obj in {{}, {missing = false}, 1, "str", false} do
        local ok, message = pcall(fn, obj)
        assert(not ok)
        print(assert(string.match(tostring(message), ":(%d+: attempt to .+)$")))
    end
end
