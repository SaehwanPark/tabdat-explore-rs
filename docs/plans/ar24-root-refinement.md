# Refine robust AR boundaries near zero in scaled coordinates

The release workspace regression for the secondary 24-instrument one-way
CR1 design rejects a boundary root after bisection. Verify the cause at the
root solver, then recover the two independently bracketed confidence bounds
while retaining the existing residual and ambiguity checks. Recheck shared
scalar and projection boundaries and the independently validated neighboring
AR designs.
