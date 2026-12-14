local function arithmetic(x)
    print(x + 3, x - 3, x * 3, x / 3, x % 3, x ^ 3, x // 3, 3 - x, 3 / x)
end

local function logical(x)
    print(x and "yes", x or "fallback", x and false, x or false)
end

arithmetic(-7)
arithmetic(2.5)
logical(nil)
logical(false)
logical(0)
logical("value")
