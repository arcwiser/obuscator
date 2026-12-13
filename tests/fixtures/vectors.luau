local function shift(v)
    return v + vector.create(1.25, -4, 9)
end
local function dot(v)
    return vector.dot(v, vector.create(-1, 2, 3))
end
local v = shift(vector.create(0.5, 5, 1))
assert(v.X == 1.75 and v.Y == 1 and v.Z == 10)
print(v, dot(v), vector.cross(v, vector.create(0, 1, 0)))
