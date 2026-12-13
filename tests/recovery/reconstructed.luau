return function(initialBalance)
    local balance = initialBalance

    return function(action, amount)
        if action == "deposit" then
            balance = balance + 7 * amount
        elseif action == "redeem" and 11 * amount <= balance then
            balance = balance - 11 * amount
        else
            return false, balance
        end

        return true, balance
    end
end
