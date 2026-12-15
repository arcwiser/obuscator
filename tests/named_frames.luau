local function left(start)
    local function update(delta)
        start += delta
        return start
    end
    return update
end

local function right(start)
    local function update(delta)
        start -= delta
        return start
    end
    return update
end

local a, b, c = left(10), right(10), left(50)
assert(a ~= b and a ~= c)
for _, fn in {a, b, c} do
    assert(debug.info(fn, "n") == "update")
end
assert(a(2) == 12 and b(2) == 8 and c(2) == 52)
assert(a(3) == 15 and b(3) == 5 and c(3) == 55)
