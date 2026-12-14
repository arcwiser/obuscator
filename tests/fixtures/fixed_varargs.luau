local function plain(...)
    local a = ...
    local b, c = ...
    local d, e, f = ...
    local g, h, i, j = ...
    return a, b, c, d, e, f, g, h, i, j
end

local function prefixed(x, y, ...)
    local a = ...
    local b, c = ...
    local d, e, f = ...
    local g, h, i, j = ...
    return a, b, c, d, e, f, g, h, i, j
end

local function check(...)
    local a, b, c, d = ...
    local function verify(...)
        local values = table.pack(...)
        assert(values.n == 10)
        assert(values[1] == a and values[2] == a and values[3] == b)
        assert(values[4] == a and values[5] == b and values[6] == c)
        assert(values[7] == a and values[8] == b and values[9] == c and values[10] == d)
    end
    verify(plain(...))
    verify(prefixed("skip", false, ...))
end

check()
check(false)
check(nil, 2, nil, false, 5)
check(table.unpack(table.create(1000, 42)))
print("fixed varargs passed")
