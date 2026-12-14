local function collect(first, last, step)
    local sum = 0
    for i = first, last, step do
        sum += i
    end
    return sum
end

assert(collect("1", "5", "2") == 9)
assert(collect("4", "1", "-1") == 10)
assert(collect(0/0, 1, 1) == 0)
assert(collect(1, 0/0, 1) == 0)

local function check(first, last, step)
    local ok, message = pcall(collect, first, last, step)
    assert(not ok)
    -- Source mode adds a prelude, so compare the diagnostic without its location.
    print(assert(string.match(tostring(message), ": (invalid 'for' .+)$")))
end
check(false, {}, nil)
check("1", {}, nil)
check(1, "3", nil)
check("no", 2, 1)
check(1, false, 1)
check(1, 2, function() end)
