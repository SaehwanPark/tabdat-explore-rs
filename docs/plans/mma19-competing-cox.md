# Recreate the Chapter 19 competing-risks Cox regressions

Use the original displaced-worker DTA and the author program's full 40-column
design on all 3,343 spells. Run three independent Cox/Breslow fits for full-time,
part-time and unknown-status re-employment with the author robust correction.
Respond to each cause indicator in turn and keep all other exits in the risk
set through their observed times. Retain the 102 all-zero status rows.

Recreate the Cox coefficient columns of Table 19.3 and the zero-covariate
Breslow cumulative hazard series of Figure 19.2. Compare the full fits, all
three baseline series and step geometry with independent R survival results,
and compare the printed fits with the author Stata log. The author program
records a difference from the book table. Figure 19.1 uses the distinct
Kalbfleisch–Prentice baseline survivor, which needs its own validation.

[Author Stata program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)
