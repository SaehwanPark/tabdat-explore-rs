# Diagnose the Chapter 27 Gaussian imputation chains

Add optional `diagnostics(draws) into(completed estimates trace)` to the Gaussian imputation command.
The option runs four independent diagnostic chains with the command's burn-in
length, followed by `draws` consecutive posterior states per chain. Keep the
existing primary chain seed, draw schedule and completed-fit/pooling outputs.
Publish the raw trace under the fresh name `trace` with the other outputs in
the same transaction. Assess the three means, three marginal standard
deviations and three correlations of the working Gaussian model.

Report rank-normalized split R-hat with folding, and bulk and tail effective
sample sizes. Keep undefined values explicit and use a shared row-sweep bound
for the primary and diagnostic work. Describe the split, tie, tail and
initialization conventions. These diagnostics concern sampling from the
specified working model. Report the observed values without automatically
accepting or rejecting the imputation model.

Validate the statistic on synthetic tied, constant and autocorrelated traces
and against `posterior` in R on the exact native traces for the eight pinned
Chapter 27 inputs. Check trace keys, source order, output compatibility and
rollback on a conflicting trace name. Use the existing source and fit audits
as parallel checks on the completed datasets.

[Vehtari et al. (2021)](https://doi.org/10.1214/20-BA1221)
