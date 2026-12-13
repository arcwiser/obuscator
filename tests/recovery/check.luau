local original = require("./original")
local recovered = require("./reconstructed")
local generated = require("../../target/recovery")
local events = {"deposit", "redeem", "invalid", "redeem", "deposit"}
for initial = 1, 100 do
    local reference = original(initial)
    local vm = generated(initial)
    local reconstruction = recovered(initial)
    for step = 1, 100 do
        local action = events[step % #events + 1]
        local amount = (step * initial) % 13 - 2
        local ok, balance = reference(action, amount)
        local same, actual = vm(action, amount)
        local guess, predicted = reconstruction(action, amount)
        assert(ok == same and balance == actual, "VM result diverged")
        assert(ok == guess and balance == predicted, "Reconstruction diverged")
    end
end
print("Recovery demonstration matched 10,000 transitions")
