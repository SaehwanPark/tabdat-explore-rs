# Preserve precision in robust Anderson–Rubin polynomial isolation

The degree-42 synthetic boundary test returns an endpoint outside its existing
1e-6 tolerance. Establish how much displacement is introduced by rounding the
input coefficients versus scaling and evaluating those coefficients inside the
solver. Preserve the tolerance and all 42 roots/22 components. Verify the
correction against independent high-precision roots of the rounded input.

Keep covariance checks, boundary acceptance, and the existing fail-closed
behavior on ambiguous high-degree inputs. Check independent robust HC1/CR1
and projected Anderson–Rubin examples that use the same solver. Benchmark the
high-dimensional verification path to identify what limits practical runs.
