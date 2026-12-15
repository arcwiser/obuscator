local function run()
    yes = true
    if yes == true then print(yes) end
    yes = false
    if yes ~= false then error("false lost") end
    yes = nil
    if yes ~= nil then error("nil lost") end
    yes = -42
    if yes ~= -42 then error("number lost") end
    yes = "ok"
    if yes ~= "ok" then error("string lost") end
end

local log = {}
local saved = {}
setfenv(run, setmetatable({}, {
    __index = function(_, key)
        if key == "yes" then return saved.value end
        return getfenv(0)[key]
    end,
    __newindex = function(_, key, value)
        assert(key == "yes")
        table.insert(log, tostring(value))
        saved.value = value
    end,
}))
run()
assert(table.concat(log, ",") == "true,false,nil,-42,ok")
