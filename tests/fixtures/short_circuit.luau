local function choose(value, object, fallback)
    return value and object.field, value or fallback(), not not value
end

local function check(value)
    local reads, calls = 0, 0
    local object = setmetatable({}, {__index = function()
        reads += 1
        return false
    end})
    local function fallback()
        calls += 1
        return "fallback", "ignored"
    end
    local result = table.pack(choose(value, object, fallback))
    assert(result.n == 3)
    if value then
        assert(result[1] == false and result[2] == value and result[3] == true)
        assert(reads == 1 and calls == 0)
    else
        assert(result[1] == value and result[2] == "fallback" and result[3] == false)
        assert(reads == 0 and calls == 1)
    end
end
check(nil)
check(false)
check(0)
check("")
check({})
print("short circuit passed")
