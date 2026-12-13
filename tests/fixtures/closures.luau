local function counter(start)
    local value = start
    return function(step)
        value += step
        return value
    end
end
local first = counter(10)
print("counter", first(2), first(3))
local second = counter(100)
print("other", second(1), first(1))
local function variable(...)
    local sum = 0
    for _, item in ipairs({...}) do
        sum += item
    end
    return sum, "ok"
end
print("vararg", variable(1, 2, 3))
