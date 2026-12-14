# Compare the UI curves in MMA 17.11 under four failure-time weights.
use duration.csv
isid source_row
stset spell, fail(censor1=1)
sts test ui
sts test ui, wilcoxon
sts test ui, tware
sts test ui, peto
sts test ui, strata(female) logrank
sts test ui, strata(female) wilcoxon
sts test ui, strata(female) tware
sts test ui, strata(female) peto
