# MMA §24.7, companion comparison in source order.
run individual_gamma_re.td
estimates store poisre
run individual_conditional_fe.td
estimates store poisfe
estimates table poisre poisfe
