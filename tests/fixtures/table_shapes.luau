local function build(x)
    return {
        alpha = x, beta = x+1, gamma = x+2, delta = x+3,
        epsilon = x+4, zeta = x+5, theta = x+6, iota = x+7,
    }
end
local function mixed(x)
    return {a = 1, b = x, c = 3, d = x+1, e = 5, f = x+2, g = nil, h = false}
end

-- Compare traversal against this compiler build without hardcoding an order.
for _, obj in {build(4), mixed(2)} do
    local keys = {}
    for key in obj do table.insert(keys, key) end
    print(table.concat(keys, ","))
end
local first = mixed(7)
first.g = 11
first.b = nil
local second = mixed(8)
assert(second.g == nil and second.b == 8 and second.h == false)
