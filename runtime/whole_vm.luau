-- Register VM generated from Luau compiler instructions.
local program: any = __PROGRAM__
-- Bind runtime dependencies once. Each guest closure gets its own native frame.
local envOf, bindEnv = getfenv, setfenv
local lib, kindOf, metaOf, iterate, fail = table, type, getmetatable, next, error
local maximum, pick, numeric = math.max, select, tonumber
local sourceName = debug.info(1, "s")
local function make(proto: number, up: any): any
    -- NAMED_FRAMES
    return function(...): ...any
        -- FRAME_BODY
    end
end
-- ROOT_FRAME
