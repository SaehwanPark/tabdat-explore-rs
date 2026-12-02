# Chapter 9 PSID neighborhood regressions

Run the two additional PSID regressions on the original selected sample.
The centered rank smoother uses a 53-row window at the original sample
size and reports both shortened and full neighborhoods. Sort equal
education levels by source row for deterministic evaluation order.
The Epanechnikov regression uses a bandwidth of three years and 100
equally spaced education values with a local constant fit.

Compare the three rank-window or local-linear curves and the kernel
regression against an independent base R calculation. Check historical
sample counts and published summaries. Document the effect of education
ties on the historical mapping.
