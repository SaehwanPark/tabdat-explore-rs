# Reuse storage during robust Anderson–Rubin determinant expansion

The 25-instrument scalar HC1 example takes 308.15 CPU seconds and 358.21
wall seconds in a build with an optimized stats crate. A stack sample
identifies polynomial multiplication and accumulation in the subset-minor
determinant as hot paths.

Keep the same subset traversal, signed minor contributions and coefficient
addition order. Reuse the multiplication scratch vector and accumulate
into the existing target minor. Verify the bordered polynomial determinant,
the existing fail-closed boundaries, and the actual robust HC1/CR1 CLI.
Compare an identically configured before/after run of the 25-instrument
workflow using its independent reference and complete JSON output.
