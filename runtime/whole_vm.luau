-- Register VM generated from Luau compiler instructions.
local program: any = __PROGRAM__
-- Bind runtime dependencies once. Each guest closure gets its own native frame.
local envOf, bindEnv = getfenv, setfenv
local rawField = rawget
local lib, kindOf, metaOf, iterate, fail = table, type, getmetatable, next, error
local maximum, pick, numeric = math.max, select, tonumber
local sourceName = debug.info(1, "s")
local valueType = typeof
local function loopNumber(value: any, part: string, line: number): number
    local result = numeric(value)
    if result == nil then
        local location = if line > 0 then sourceName .. ":" .. line .. ": " else ""
        fail(location .. "invalid 'for' " .. part .. " (number expected, got " .. valueType(value) .. ")", 0)
    end
    return result
end
-- DUPCLOSURE shares the original template only while the captured values
-- and the closure environment still match. NEWCLOSURE never consults it.
local templates: any = {}
local same = rawequal
local function reusable(entry: any, ins: any, registers: any, up: any, environment: any)
    if not entry or not same(envOf(entry.fn), environment) then return false end
    for pos = 4, #ins do
        local descriptor = ins[pos]
        local slot = descriptor % 256
        local cell = entry.cells[pos-4]
        if descriptor < 256 then
            local current = if slot == ins[2] then entry.fn else registers[slot]
            if not same(cell[1][cell[2]], current) then return false end
        elseif descriptor < 512 or not same(cell, up[slot]) then
            return false
        end
    end
    return true
end
local function make(proto: number, up: any): any
    -- NAMED_FRAMES
    return function(...): ...any
        -- FRAME_BODY
    end
end
-- ROOT_FRAME
