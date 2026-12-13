type Tag = "tag" | "other"
local greeting: Tag = "tag"
local values = { ["answer"] = 42, "line\nfeed", [=[
long text]=] }
local function combine(prefix: string, count: number)
    local result = prefix
    for index = 1, count do
        result ..= ":" .. tostring(index)
    end
    return result
end
local unicode = "\u{1F600}"
local bytes = "\x00\255\z   \nB"
print(greeting, values["answer"], values[1] == "line\nfeed", values[2])
print(combine("item", 3), unicode, #bytes, string.byte(bytes, 1, #bytes))
print(`interpolation: {greeting} {"quoted"}`)
