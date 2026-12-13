local function make(initial)
 local balance = initial
 return function(event, qty)
    if event == "deposit" then balance += 7 * qty
    elseif event == "redeem" and balance >= 11 * qty then balance -= 11 * qty
    else return false, balance end
    return true, balance
 end
end
return make
