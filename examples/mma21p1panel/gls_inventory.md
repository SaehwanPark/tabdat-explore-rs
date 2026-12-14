# Chapter21 pooled-panel GLS companion source inventory

This source-scoped inventory pins the March2005 actual publisher program
[`mma21p4pangls.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.do)
SHA256 `dde40722e3de67cb2b447792e28ffc14e7b6144ad6dae89ecb23f0e0fa694b6f`
and [author output](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.txt)
SHA256 `eac03f7c644eb141819c31d6d39617a5e6616e979db5effecb8c7f332d34465b`.
The overview's `mma21p4panpangls.do` is a stale HTTP404 alias, not this source.
The header says Table 21.6. The executable comments and the printed comparison
on p. 725 identify [Table 21.7](pooled_gls.md). The example exports four
columns and records 500 separate stability checks. No publisher data or
program is bundled.

Common sample: `MOM.dat` 532 people x10 years1979–1988, N5320; unweighted
Gaussian identity-link `lnhr ~ 1 + lnwg`, no missing case deletion. The source
fits model-working and semi-robust unit-cluster covariance versions for each
working correlation; it stores each, then reports coefficients/SEs in two
comparative tables. Those are population-averaged working models, not causal
estimates, native FE, or automatically correct covariance assumptions.

| ID / source lines | Specified analysis and post-estimation | Current status / required work |
| --- | --- | --- |
| P4-LOAD / 54–70 | Read/describe/summarize MOM, define B500 | The [P4 report](gee_p4.md) checks all eight source variables, 40 summary cells and the ten-year person grid. |
| P4-IND / 74–81 | Gaussian independent-working `xtgee`, working and unit-semi-robust covariance, normal z/95 and chi-square | The validated bounded [SQL composition](independent_gee.md) checks all5,320 source/prediction rows, both full matrices and532 unit scores; its P4 sandwich uses `G/(G-1)`. The separate [native independent `xtgee`](native_independent_gee.md) retains GEE state and independently checks the uncorrected raw sandwich on the same design. The conventions differ by `G/(G-1)`; the native command's raw wage SE0.02924087388 is below the adjusted author-log0.02926839471. Working RSS/N and normal/chi-square inference are distinct from OLS t/CR1. Float32-input hypothesis matches24 printed facts; historical precision and exact Stata parity are not established. |
| P4-IND-BOOT / 82–85 | Reset seed10001; whole-person B500 coefficients/SE | Related [pooled person bootstrap](pooled_bootstrap.md) validates all500 native-stream refits, but author log says requested500 and displays only72 `Reps` for each coefficient. No historical RNG/draw or failed-replicate explanation established; do not claim exact source bootstrap parity. |
| P4-EXCH / 87–94 | Exchangeable-working GEE, working and unit-semi-robust covariance | Validated bounded [P4 exchangeable report](exchangeable_p4.md): existing legacy-Pearson fit/working covariance and full G/(G-1) unit sandwich, normal inference, all5,320 source/prediction rows and532 unit scores checked against R gee/dense matrices;25 P4 logged facts match printed precision. Raw sandwich and retained pooled OLS remain distinct; not automatically RE-GLS. |
| P4-EXCH-BOOT / 95–98 | Seed10001, whole-person exchangeable GEE B500, refitting working correlation | The [native exchangeable whole-person bootstrap](exchangeable_gee_bootstrap.md) refits Pearson scale, working correlation and both coefficients within each of 500 distinct-copy draws. The historical log shows 500 requested and only 72 reported per coefficient; its draw stream and shortfall remain unresolved. |
| P4-AR1 / 100–107 | Identity Gaussian AR(1) working GEE with explicit id/year, working and unit-semi-robust inference | Validated bounded [AR1 GEE composition](ar1_gee.md): keyed annual pairs, legacy Pearson rho/RSS-N, working and G/(G-1) unit covariance/normal inference; all5,320 source/prediction rows and532 unit scores checked against R gee/dense matrices;25 author facts match printed precision. The [native AR(1) fit](native_ar1_gee.md) retains the marginal model and separately validates the raw sandwich, working inference and all source/prediction rows against dense Base R. Iterations and bootstrap behavior are separate. |
| P4-AR1-BOOT / 108–111 | Seed10001, whole-person AR1 B500; bootstrap command omits `t(year)` present in original fit | The [native explicit-time B500 workflow](ar1_gee_bootstrap.md) validates all500 coefficient/rho/scale refits and266,000 ordered whole-person draws against independent references. Repeated draws have distinct copy positions. The log reports500 coefficient replications; the historical time omission, draw stream and duplicate-ID handling remain unresolved. |
| P4-UNSTRUCT / 113–120 | Homoskedastic unstructured working correlation, working and unit-semi-robust inference | [Native bounded `xtgee` variant](unstructured_gee.md) is executable with period-standardized residual moments, full matrices, prediction and named reports; this differs from Stata's pooled-denominator formula and author results. The optional [pooled-pivot sensitivity fit](pooled_pivot.md) uses all rows for moments and nine years for scores. Dense R verifies both matrices. A G/(G−1) sandwich adjustment recovers all 30 printed fit fields. The historical algorithm and last update remain unverified. |
| P4-UNSTRUCT-BOOT / 121–126 | Bootstrap command is commented out | The original has no result. The [selection diagnostic](pooled_gls.md) retains 431 successful refits and 69 failed attempts. It supplies no bootstrap inference. |
| P4-REPORT / 128–140 | Eight named coefficient/SE fits in two tables; three saved bootstrap SE vectors and one missing | The [native comparison](gee_comparison.md) runs both four-column coefficient reports on one cohort and exports all four fits’ predictions. It uses raw entity sandwiches and the declared period-standardized unstructured model. The [adjusted comparison](gee_p4.md) matches all 40 populated cells and 56 blanks. The pooled-pivot choice is explicit. The [ordered bootstrap matrices](gee_bootstrap_matrices.md) report three B=500 native SE vectors with all 1,500 refits checked against R. The log gives 72, 72 and 500 usable replicates. The historical SE differences remain open. Source attempts `matrix list unstrbootse` despite commenting out its definition; the author log ends with `matrix unstrbootse not found`, `r(111)`. Never claim a successful complete four-bootstrap report. |

References are source/log observations, not proof of native behavior or exact
historical internal precision. Complete source/chapter/book inventory, independent
numerical evidence and all deferred entries remain required.
