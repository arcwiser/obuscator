local values = {"", "a", "ab", "abc", "abcd", "\000\255\128", "ab", "\u{1F600}"}
assert(values[1] == "" and values[7] == values[3])
assert(values[6] == string.char(0, 255, 128))
assert(values[8] == utf8.char(0x1f600))
print(table.concat(values, "|", 1, 5), #values[8])

local function readGlobals()
    return math, string
end
local events = {}
setfenv(readGlobals, setmetatable({}, {
    __index = function(_, key)
        table.insert(events, key)
        return #events
    end,
}))
local first, second = readGlobals()
assert(first == 1 and second == 2)
assert(table.concat(events, ",") == "math,string")
