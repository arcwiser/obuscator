local function echo(...) return ... end
local a,b,c,d,e = echo(false,echo(nil,3,nil))
assert(a==false and b==nil and c==3 and d==nil and e==nil)
local function check(...)
    return select("#",...), select(2,...)
end
local n, value = check(echo(nil,false,nil))
assert(n==3 and value==false)
local empty = table.pack(echo(echo()))
assert(empty.n == 0)
local function calc(x)
    if x == nil or x == false then return "missing" end
    if x == "skip" or x == 0 then return "skip" end
    return 10-x, 20/x, x//3, math.max(x,4), x%5
end
for _, x in {false, "skip", 0, 4, 7} do print(calc(x)) end
print(calc(nil))
