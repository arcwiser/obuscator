local function count(...)
    return select("#", ...)
end
assert(count() == 0 and count(nil) == 1)
assert(count(false,nil) == 2 and count(nil,nil,nil) == 3)
local function calc(x)
    return x+2, x-3, 4*x, 60/x, x%5, x^2
end
for i=10,1,-1 do
    if i%3 == 0 then continue end
    print(calc(i))
end
local obj = setmetatable({}, {
    __call = function(_, x) return 5*x end,
    __iter = function() return ipairs({3,4,5}) end,
})
assert(obj(4)==20)
local sum = 0
for _, v in obj do sum += v end
assert(sum == 12)
local function worker()
    for i=1,3 do coroutine.yield(i, nil, 2*i) end
end
local co = coroutine.create(worker)
for i=1,3 do
    local ok, x, y, z = coroutine.resume(co)
    assert(ok and x==i and y==nil and z==2*i)
end
local ok, err = pcall(function() error("expected",0) end)
assert(not ok and err=="expected")
print(sum, coroutine.status(co))
