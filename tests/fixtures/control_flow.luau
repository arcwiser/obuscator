local total = 0
for index = 1, 5 do
    total += index * 2
end
local value = 3
while value > 0 do
    total += value
    value -= 1
end
repeat
    total -= 1
until total < 20
local object = {name = "score", count = total}
if object.count == 19 and object.name ~= "other" then
    print("branch", object.count)
else
    print("wrong")
end
print("math", 2 ^ 3, 17 % 5, -7, not false, #"abc")
