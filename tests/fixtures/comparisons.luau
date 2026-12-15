local function compare(a, b)
    return a == b, a ~= b, a < b, a <= b, a > b, a >= b, not (a < b), not (a <= b)
end
print(compare(0/0, 1))
print(compare(1, 0/0))
print(compare(0, -0))
print(compare(-math.huge, math.huge))
print(compare("a", "b"))

local function literals(x)
    return x == nil, x ~= nil, x == false, x ~= true, x == 0, x ~= "x"
end
print(literals(nil))
for _, x in {false, true, 0, "x", {}} do print(literals(x)) end

local events = {}
local mt = {
    __eq = function(a, b)
        table.insert(events, "eq")
        return a.n == b.n
    end,
    __lt = function(a, b)
        table.insert(events, "lt" .. a.n)
        return a.n < b.n
    end,
    __le = function(a, b)
        table.insert(events, "le" .. a.n)
        return a.n <= b.n
    end,
}
print(compare(setmetatable({n=1}, mt), setmetatable({n=2}, mt)))
print(table.concat(events, ","))
