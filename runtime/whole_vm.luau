-- Register VM generated from Luau compiler instructions.
local function _clearTemplateKeys(template: any, keys: {any})
    for _, key in keys do template[key] = nil end
    return template
end
local program: any = __PROGRAM__
-- Bind runtime dependencies once. Each guest closure gets its own native frame.
local envOf, bindEnv = getfenv, setfenv
local rawField = rawget
local attach, store = setmetatable, rawset
local lib, kindOf, metaOf, iterate, fail = table, type, getmetatable, next, error
local maximum, pick, numeric = math.max, select, tonumber
local sourceName = debug.info(1, "s")
local valueType = typeof
local function guestFailure(line: number, message: string)
    local location = if line > 0 then sourceName .. ":" .. line .. ": " else ""
    fail(location .. message, 0)
end
-- Only level one refers to the current guest instruction. Other levels
-- must reach the native error function from the original calling frame.
local function errorArgs(line: number, message: any, level: any)
    if line > 0 and (kindOf(message) == "string" or kindOf(message) == "number")
        and (level == nil or numeric(level) == 1) then
        return sourceName .. ":" .. line .. ": " .. message, 0
    end
    return message, level
end
local function registerErrorArgs(line: number, registers: any, base: number, count: number)
    return errorArgs(line, if count > 0 then registers[base+1] else nil,
        if count > 1 then registers[base+2] else nil)
end
local function loopNumber(value: any, part: string, line: number): number
    local result = numeric(value)
    if result == nil then
        guestFailure(line, "invalid 'for' " .. part .. " (number expected, got " .. valueType(value) .. ")")
    end
    return result
end
local function checkIterator(value: any, line: number)
    local kind = kindOf(value)
    -- Tables and userdata may hide a callable metatable.
    if kind ~= "function" and kind ~= "table" and kind ~= "userdata" then
        guestFailure(line, "attempt to call a " .. valueType(value) .. " value")
    end
end
-- DUPCLOSURE shares the original template only while the captured values
-- and the closure environment still match. NEWCLOSURE never consults it.
local templates: any = {}
local same = rawequal
-- An escaped closure must never own the parent register file. Move captured
-- slots into shared cells, even when an error skips CLOSEUPVALS entirely.
local function capture(registers: any, open: any, slot: number)
    if open[slot] then return open[slot] end
    if not metaOf(registers) then
        attach(registers, {
            __index = function(_, key)
                local cell = open[key]
                if cell then return cell[1] end
                return nil
            end,
            __newindex = function(t, key, value)
                local cell = open[key]
                if cell then cell[1] = value else store(t, key, value) end
            end,
        })
    end
    local cell = {registers[slot]}
    store(registers, slot, nil)
    open[slot] = cell
    return cell
end
local function reusable(entry: any, ins: any, registers: any, up: any, environment: any)
    if not entry or not same(envOf(entry.fn), environment) then return false end
    for pos = 4, #ins do
        local descriptor = ins[pos]
        local slot = descriptor % 256
        local cell = entry.cells[pos-4]
        if descriptor < 256 then
            local current = if slot == ins[2] then entry.fn else registers[slot]
            if not same(cell[1], current) then return false end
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
