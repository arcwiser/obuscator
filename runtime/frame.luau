local instructions = program[proto]
local registers: any = {}
local open: any = {}
-- Keep excess parameters in the native vararg frame until requested.
-- A single assignment requests exactly one value from the native frame.
-- select(1, ...) would first copy the entire argument list.
if instructions[0] > 0 then registers[0] = ... end
for index = 2, instructions[0] do
    registers[index - 1] = pick(index, ...)
end
local top = instructions[0] - 1
local pc = 1
while true do
    local ins = instructions[pc]
    if ins == nil then fail("VM program counter out of range") end
    local op, a, b, c = ins[1], ins[2], ins[3], ins[4]
    pc += 1
    if op == 95 or op == 41 then
        local receiver = registers[b]
        local kind = kindOf(receiver)
        if kind ~= "table" and not metaOf(receiver) and kind ~= "userdata" and kind ~= "vector" then
            guestFailure(ins[6], "attempt to index " .. kind .. " with '" .. c .. "'")
        end
        local method = if kind == "userdata" then ins[5] else receiver[c]
        if kindOf(method) ~= "function" then
            if method == nil then
                guestFailure(ins[6], "attempt to call missing method '" .. c .. "' of " .. valueType(receiver))
            elseif kindOf(method) == "boolean" or kindOf(method) == "number" or kindOf(method) == "string" then
                guestFailure(ins[6], "attempt to call a " .. valueType(method) .. " value")
            end
        end
        registers[a], registers[a+1] = method, receiver
        if op == 95 then
            local argc, wanted = ins[7], ins[8]
            if method == fail then fail(registerErrorArgs(ins[6], registers, a, argc+1)) end
            local result
            if argc == 0 then result = method(receiver)
            elseif argc == 1 then result = method(receiver, registers[a+2])
            else result = method(receiver, registers[a+2], registers[a+3]) end
            if wanted == 1 then registers[a] = result end
            top = a+wanted-1
        end
    elseif op >= 84 then
        if op == 84 then registers[a] = registers[b] == registers[c]
        elseif op == 85 then registers[a] = registers[b] <= registers[c]
        elseif op == 86 then registers[a] = registers[b] < registers[c]
        elseif op == 87 then registers[a] = registers[b] ~= registers[c]
        elseif op == 88 then registers[a] = not (registers[b] <= registers[c])
        elseif op == 89 then registers[a] = not (registers[b] < registers[c])
        elseif op == 90 then registers[a] = registers[b] == c
        elseif op == 91 then registers[a] = registers[b] ~= c
        elseif op == 92 then
            local value = registers[b]
            registers[a] = value
            if value then pc = c end
        elseif op == 93 then
            local value = registers[b]
            registers[a] = value
            if not value then pc = c end
        elseif op == 94 then
            -- The intermediate register can remain live after this pair.
            registers[a] = not registers[b]
            registers[c] = not registers[a]
        elseif op == 96 then
            registers[a] = envOf(1)[b]
            registers[c] = envOf(1)[ins[5]]
        elseif op == 97 then
            registers[a] = b
            envOf(1)[c] = b
        elseif op == 98 then
            registers[a] = b
            if registers[c] == b then pc = ins[5] end
        elseif op == 99 then
            registers[a] = b
            if registers[c] ~= b then pc = ins[5] end
        else fail("invalid VM opcode") end
    elseif op == 2 then registers[a] = nil
    elseif op == 3 then registers[a] = b ~= 0; pc = c
    elseif op == 4 or op == 5 then registers[a] = b
    elseif op == 66 then registers[a] = b; return b
    elseif op == 6 then registers[a] = registers[b]
    elseif op == 7 then registers[a] = envOf(1)[b]
    elseif op == 8 then envOf(1)[b] = registers[a]
    elseif op == 9 then registers[a] = registers[b][registers[c]]
    elseif op == 10 then registers[b][registers[c]] = registers[a]
    elseif op == 11 then registers[a] = registers[b][c]
    elseif op == 12 then registers[b][c] = registers[a]
    elseif op == 13 then registers[a] = registers[b][c]
    elseif op == 14 then registers[b][c] = registers[a]
    elseif op == 15 then
        if c then
            local t = lib.clone(c)
            lib.clear(t)
            registers[a] = t
        else
            registers[a] = lib.create(b)
        end
    elseif op == 16 then
        local size = if c == -1 then top-b+1 else c
        for index = 0, size - 1 do
            registers[a][ins[5] + index] = registers[b + index]
        end
    elseif op == 56 or op == 65 then
        local child = b
        local environment = envOf(1)
        if op == 65 and reusable(templates[child], ins, registers, up, environment) then
            registers[a] = templates[child].fn
            continue
        end
        local captures: any = {}
        registers[a] = bindEnv(make(child, captures), environment)
        for pos = 4, #ins do
            local n = pos - 4
            local kind, slot = ins[pos] // 256, ins[pos] % 256
            if kind == 0 then
                captures[n] = {registers[slot]}
            elseif kind == 1 then
                captures[n] = capture(registers, open, slot)
            else
                captures[n] = up[slot]
            end

        end
        if op == 65 and not templates[child] then
            templates[child] = {fn = registers[a], cells = captures}
        end
    elseif op == 57 then
        local f = registers[a]
        local value
        if f == fail then fail(registerErrorArgs(ins[5], registers, a, b)) end
        if b == 0 then value = f()
        elseif b == 1 then value = f(registers[a+1])
        elseif b == 2 then value = f(registers[a+1], registers[a+2])
        else value = f(registers[a+1], registers[a+2], registers[a+3]) end
        if c == 1 then registers[a] = value end
        top = a+c-1
    elseif op == 55 then
        registers[a] = b
        local lhs, rhs, action = registers[ins[5]], registers[ins[6]], ins[7]
        if action == 0 then registers[c] = lhs + rhs
        elseif action == 1 then registers[c] = lhs - rhs
        elseif action == 2 then registers[c] = lhs * rhs
        elseif action == 3 then registers[c] = lhs / rhs
        elseif action == 4 then registers[c] = lhs % rhs
        else registers[c] = lhs ^ rhs end
    elseif op == 59 then
        local value = envOf(1)[b]
        for i = 4, #ins do value = value[ins[i]] end
        registers[a] = value
    elseif op == 67 then registers[a] = registers[b] + c
    elseif op == 68 then registers[a] = registers[b] - c
    elseif op == 69 then registers[a] = registers[b] * c
    elseif op == 70 then registers[a] = registers[b] / c
    elseif op == 71 then registers[a] = registers[b] % c
    elseif op == 72 then registers[a] = registers[b] ^ c
    elseif op == 73 then registers[a] = registers[b] and c
    elseif op == 74 then registers[a] = registers[b] or c
    elseif op == 75 then registers[a] = registers[b] // c
    elseif op == 76 then registers[a] = c - registers[b]
    elseif op == 77 then registers[a] = c / registers[b]
    elseif op == 62 then
        if (registers[a] == ins[5]) ~= (c == 1) then pc = b end
    elseif op == 82 then
        -- Resolve the import after the producer runs, then call the consumer
        -- from this frame so debug.info and getfenv see the guest caller.
        local last = if b == -1 then top else a+b
        if registers[a] == fail then fail(registerErrorArgs(ins[7], registers, a, last-a)) end
        local args = lib.pack(registers[a](lib.unpack(registers, a+1, last)))
        local consumer = envOf(1)[ins[6]]
        local results
        -- Explicit unpack bounds consume two more C stack slots than
        -- unpack(t). Pass two values directly to preserve the same limit.
        if args.n < 2 then
            if a == c+2 then
                results = lib.pack(consumer(registers[c+1], lib.unpack(args, 1, args.n)))
            else
                results = lib.pack(consumer(registers[c+1], registers[c+2], lib.unpack(args, 1, args.n)))
            end
        elseif a == c+2 then
            results = lib.pack(consumer(registers[c+1], args[1], args[2], lib.unpack(args, 3, args.n)))
        else
            results = lib.pack(consumer(registers[c+1], registers[c+2], args[1], args[2], lib.unpack(args, 3, args.n)))
        end
        lib.move(results, 1, ins[5], c, registers)
        top = c+ins[5]-1
    elseif op == 58 then
        local last = if b == -1 then top else a+b
        local wanted = ins[5]
        local results
        if registers[a] == fail then fail(registerErrorArgs(ins[6], registers, a, last-a)) end
        if registers[c] == fail then
            -- Evaluate the producer exactly once, even with two fixed arguments.
            local message, level = registers[a](lib.unpack(registers, a+1, last))
            if a == c+2 then message, level = registers[c+1], message
            elseif a == c+3 then message, level = registers[c+1], registers[c+2] end
            fail(errorArgs(ins[7], message, level))
        elseif a == c+1 then
            results = lib.pack(registers[c](registers[a](lib.unpack(registers, a+1, last))))
        elseif a == c+2 then
            results = lib.pack(registers[c](registers[c+1], registers[a](lib.unpack(registers, a+1, last))))
        else
            results = lib.pack(registers[c](registers[c+1], registers[c+2], registers[a](lib.unpack(registers, a+1, last))))
        end
        lib.move(results, 1, wanted, c, registers)
        top = c+wanted-1
    elseif op == 81 then
        -- Let native assignment discard surplus results and pad missing slots.
        local last = if b == -1 then top else a+b
        local f = registers[a]
        if f == fail then fail(registerErrorArgs(ins[5], registers, a, last-a)) end
        if c == 0 then f(lib.unpack(registers, a+1, last))
        elseif c == 1 then registers[a] = f(lib.unpack(registers, a+1, last))
        elseif c == 2 then registers[a], registers[a+1] = f(lib.unpack(registers, a+1, last))
        elseif c == 3 then registers[a], registers[a+1], registers[a+2] = f(lib.unpack(registers, a+1, last))
        else registers[a], registers[a+1], registers[a+2], registers[a+3] = f(lib.unpack(registers, a+1, last)) end
        top = a+c-1
    elseif op == 18 then
        local count = if b == -1 then top - a else b
        if registers[a] == fail then fail(registerErrorArgs(ins[5], registers, a, count)) end
        local results = lib.pack(registers[a](lib.unpack(registers, a+1, a+count)))
        local resultCount = if c == -1 then results.n else c
        for index = 1, resultCount do registers[a + index - 1] = results[index] end
        top = a + resultCount - 1
    elseif op == 64 then
        local last = if b == -1 then top else a+b
        if registers[a] == fail then fail(registerErrorArgs(c, registers, a, last-a)) end
        return registers[a](lib.unpack(registers, a+1, last))
    elseif op == 63 then
        -- Forward a native variadic tail without table.pack's C argument limit.
        if b == 0 then return ... end
        if b == 1 then return registers[a], ... end
        return registers[a], registers[a+1], ...
    elseif op == 83 then
        -- Direct indexing observes open cells. Raw table.unpack would miss them.
        if b == 0 then return end
        if b == 1 then return registers[a] end
        if b == 2 then return registers[a], registers[a+1] end
        if b == 3 then return registers[a], registers[a+1], registers[a+2] end
        if b == 4 then return registers[a], registers[a+1], registers[a+2], registers[a+3] end
        return registers[a], registers[a+1], registers[a+2], registers[a+3], registers[a+4]
    elseif op == 20 then
        local count = if b == -1 then top - a + 1 else b
        if count == 0 then return end
        if count == 1 then return registers[a] end
        if count == 2 then return registers[a], registers[a+1] end
        return lib.unpack(registers, a, a+count-1)
    elseif op == 21 or op == 22 then pc = a
    elseif op == 23 then if registers[a] then pc = b end
    elseif op == 24 then if not registers[a] then pc = b end
    elseif op == 25 then if registers[a] == registers[b] then pc = c end
    elseif op == 26 then if registers[a] ~= registers[b] then pc = c end
    elseif op == 27 then if registers[a] < registers[b] then pc = c end
    elseif op == 28 then if registers[a] <= registers[b] then pc = c end
    elseif op == 29 then if not (registers[a] < registers[b]) then pc = c end
    elseif op == 30 then if not (registers[a] <= registers[b]) then pc = c end
    elseif op == 31 then registers[a] = registers[b] + registers[c]
    elseif op == 32 then registers[a] = registers[b] - registers[c]
    elseif op == 33 then registers[a] = registers[b] * registers[c]
    elseif op == 34 then registers[a] = registers[b] / registers[c]
    elseif op == 35 then registers[a] = registers[b] % registers[c]
    elseif op == 36 then registers[a] = registers[b] ^ registers[c]
    elseif op == 37 then
        -- An expired temporary can otherwise keep weak-table values
        -- alive across every allocating concatenation in a loop.
        if (a < b or a > c) and not open[a] then registers[a] = nil end
        local value = registers[c]
        for i = c-1,b,-1 do value = registers[i] .. value end
        registers[a] = value
    elseif op == 38 then registers[a] = not registers[b]
    elseif op == 39 then registers[a] = -registers[b]
    elseif op == 40 then registers[a] = #registers[b]
    elseif op == 42 then
        local limit, step, index = registers[a], registers[a + 1], registers[a + 2]
        -- Luau validates in source order, which differs from register order.
        if kindOf(index) ~= "number" then index = loopNumber(index, "initial value", c) end
        if kindOf(limit) ~= "number" then limit = loopNumber(limit, "limit", c) end
        if kindOf(step) ~= "number" then step = loopNumber(step, "step", c) end
        registers[a], registers[a + 1], registers[a + 2] = limit, step, index
        if not (if step > 0 then index <= limit else index >= limit) then pc = b end
    elseif op == 43 then
        local index = registers[a + 2] + registers[a + 1]
        registers[a + 2] = index
        local limit, step = registers[a], registers[a + 1]
        if (if step > 0 then index <= limit else index >= limit) then pc = b end
    elseif op == 44 then registers[a] = lib.clone(b)
    elseif op == 45 then
        local cell = up[b]
        registers[a] = cell[1]
    elseif op == 46 then
        local cell = up[b]
        cell[1] = registers[a]
    elseif op == 48 then
        for slot, cell in open do
            if slot >= a then
                open[slot] = nil
                store(registers, slot, cell[1])
            end
        end
    elseif op == 78 then
        -- Fixed-width assignments truncate extra arguments and pad with nil.
        -- Keep top unchanged, as with a fixed-width GETVARARGS.
        if c == 0 then
            if b == 1 then registers[a] = ...
            elseif b == 2 then registers[a], registers[a+1] = ...
            elseif b == 3 then registers[a], registers[a+1], registers[a+2] = ...
            else registers[a], registers[a+1], registers[a+2], registers[a+3] = ... end
        elseif b == 1 then registers[a] = pick(c+1, ...)
        elseif b == 2 then registers[a], registers[a+1] = pick(c+1, ...)
        elseif b == 3 then registers[a], registers[a+1], registers[a+2] = pick(c+1, ...)
        else registers[a], registers[a+1], registers[a+2], registers[a+3] = pick(c+1, ...) end
    elseif op == 49 then
        local fixed = instructions[0]
        if b == -1 then
            b = maximum(0, pick("#", ...)-fixed)
            top = a+b-1
        end
        if b > 0 then
            local extras = lib.pack(pick(fixed+1, ...))
            lib.move(extras, 1, b, a, registers)
        end
    elseif op == 50 then
        local obj = registers[a]
        if kindOf(obj) ~= "function" then
            local mt: any = metaOf(obj)
            -- Metamethod lookup bypasses __index. Only nil means absent.
            local hasMeta = kindOf(mt) == "table"
            local iter: any = if hasMeta then rawField(mt, "__iter") else nil
            if iter ~= nil then
                checkIterator(iter, c)
                registers[a], registers[a+1], registers[a+2] = iter(obj)
                checkIterator(registers[a], c)
            elseif hasMeta and rawField(mt, "__call") ~= nil then
                if kindOf(rawField(mt, "__call")) ~= "function" then
                    guestFailure(c, "attempt to call a " .. valueType(obj) .. " value")
                end
            else
                if kindOf(obj) ~= "table" then
                    guestFailure(c, "attempt to iterate over a " .. valueType(obj) .. " value")
                end
                registers[a], registers[a+1], registers[a+2] = iterate, obj, nil
            end
        end
        pc = b
    elseif op == 79 then
        local key = registers[a](registers[a+1], registers[a+2])
        if key ~= nil then
            registers[a+2], registers[a+3] = key, key
            pc = b
        end
    elseif op == 80 then
        local key, value = registers[a](registers[a+1], registers[a+2])
        if key ~= nil then
            registers[a+2], registers[a+3], registers[a+4] = key, key, value
            pc = b
        end
    elseif op == 51 then
        local items = lib.pack(registers[a](registers[a+1],registers[a+2]))
        if items[1] ~= nil then
            registers[a+2] = items[1]
            for i=1,c do registers[a+2+i] = items[i] end
            pc = b
        end
    elseif op == 52 then registers[a] = registers[b] // registers[c]
    elseif op == 53 then registers[a] = registers[b] and registers[c]
    elseif op == 54 then registers[a] = registers[b] or registers[c]
    else
        fail("invalid VM opcode")
    end
end
