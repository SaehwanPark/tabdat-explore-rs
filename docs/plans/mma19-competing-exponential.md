# Reproduce the Chapter 19 cause-specific exponential regressions

Use the author's DTA and the full 40-regressor design plus intercept on all
3,343 observed spells. Separate the full-time, part-time and unknown-status
re-employment indicators. Use the exact event/exposure likelihood implemented
by the robust Poisson primitive with log spell length as its offset.

Check the three Table 19.2 fit columns, full independent-spell sandwich,
model point predictions and the relationship between the native log-time
criterion and the continuous-time duration likelihood. Verify the source and
reported quantities with the existing independent R exponential reference and
the author program's log. Keep the inverse-Gaussian frailty analysis separate.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)
