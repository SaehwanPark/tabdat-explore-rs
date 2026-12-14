# Cox regression with changing covariates

The [Stanford data](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/heart.html)
record the time at which transplant status changes. Counting someone as
transplanted for their entire follow-up would put time spent waiting in
the wrong group. [The script](heart.td) uses the supplied follow-up
intervals and estimates the conditional association with the event
hazard. This is an external methods example for Chapters 17–19. The result
is descriptive and has no causal or clinical interpretation.

## Construct the risk sets

There are 103 patients, 172 intervals, 31,954 days at risk and 75 events
at 62 distinct times. For 69 patients a second interval starts when the
first ends. The script checks unique patient and start keys, chronological
continuity, positive interval length and no earlier event for a patient
with a subsequent record. A subject at risk on day t contributes their
row with `start < t <= stop`. An interval beginning at an event time
does not join the risk set until after that time. The first three failure
times have 103, 102 and 99 patients at risk, with 1, 3 and 3 events.

```text
stcox stop age year surgery transplant, failure(event) enter(start) cluster(id) kp
predict xb, xb
predict H, cumhaz
predict S, survival
predict kp, kpsurvival
predict jump, hazjump
predict martingale, martingale
```

`enter(start)` reads the start of each risk interval. A single row per
subject also supports left truncation. Covariates are constant within
a row. Split them at known changes. Gaps are allowed by the estimator.
An overlapping row counts separately, even with the same cluster key.
`cluster(id)` affects covariance only. Sort by subject and start time
and check histories before fitting. An event at an earlier stop is
allowed for a recurrent-event analysis with an appropriate risk process.
The supplied script checks the stricter single-event design of this sample.

## Read the output

Both fits use Breslow ties and no intercept. The partial log likelihood
is −290.794535. The baseline reference takes the means over all retained
rows, including the binary columns. Each interval contributes once to
these means regardless of length. The coefficient estimates stay fixed
when the covariance changes.

| Variable | Log hazard coefficient | Model SE | Cluster SE |
| --- | ---: | ---: | ---: |
| age | 0.027152 | 0.013721 | 0.013944 |
| year | −0.146116 | 0.070466 | 0.073108 |
| surgery | −0.635843 | 0.367211 | 0.359171 |
| transplant | −0.011896 | 0.313644 | 0.316960 |

The joint clustered Wald statistic is 16.75277 on four degrees of freedom.
The age p-value changes from 0.04783 to 0.05150. This illustrates why
the uncertainty convention should follow the sampling unit. The model
assumes proportional effects, an appropriate observation process and
predictable covariates. Cluster inference allows dependence within patients
and assumes independence across patients. It cannot correct a misspecified
risk set, selection into treatment or time-dependent confounding.

For each interval, H sums scaled Breslow increments strictly after entry
through exit. S is exp(−H). The KP column uses Kalbfleisch–Prentice factors
over the same interval. Multiply conditional survivals over successive
intervals to evaluate a fixed covariate history. `jump` uses only the
current exit and predictors. The martingale residual is the observed
event indicator minus H. Across the original fitted sample H sums to 75
and the residuals sum to zero up to rounding. This identity need not
hold after changing data.

## Reproduce and verify

Use Python 3.10+ and R with the survival package for the developer replay.
Tested with R 4.6.2 and survival 3.8-12. TabDat reads the prepared CSV and
has no production R or Python dependency. From the repository root run

```sh
cargo build --locked --release --bin tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
ex="$PWD/examples/heart-cox"
work="$(mktemp -d)"
cd "$work"
Rscript "$ex/replay.R"
"$bin" --json -f "$ex/heart.td" > heart.json
python3 "$ex/check.py"
mkdir text
cp observations.csv text/
(cd text && "$bin" --text -f "$ex/heart.td" > heart.txt)
cmp heart_native.csv text/heart_native.csv
```

To check table declarations on the same records, repeat in a fresh
directory using [declared.td](declared.td) for both runs and pass
`--declared` to `check.py`. The [declaration guide](../mma17p2kmextra/declared.md)
explains how `id(id)` checks the histories and how to request clustered
inference.

[Preparation](replay.R) exports the published interval records in order,
converts the transplant factor to its displayed numeric codes, and
checks all 103 patient histories. The [independent calculation](reference.R)
uses [R coxph](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/coxph.html)
and reconstructs the at-risk and event matrices using
[open-left, closed-right intervals](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/Surv.html).
At each failure time, sum the centered row covariates multiplied by the
event indicator minus the fitted hazard increment for every at-risk
interval. Here centering uses that risk set's weighted mean. Accumulate
these score contributions within patients before forming the sandwich.
The unadjusted result agrees with R's clustered covariance. TabDat applies
the [G/(G−1) convention](https://www.stata.com/manuals/ststcox.pdf#page=3),
here 103/102. The row-robust option uses N/(N−1) instead. Both withhold the
model-based likelihood-ratio p-value.

[The audit](check.py) checks all 1,376 original cells and patient keys,
62 exact risk and failure counts per fit, 597 estimation and baseline
values including both full covariance matrices, and 1,032 predictions.
Independent Newton iterations, summation order and KP root finding
motivate a tolerance of 1e-9 times `1 + abs(reference)`. The largest scaled
error was below 7.1e-15. A synthetic 72-interval fixture adds recurrent
events and shuffled rows. Unit tests also split constant-covariate
intervals, exhaust a risk set before new entries and test cluster rank.

To check a failure, set `replace start = stop` before fitting. The fit
rejects the first retained zero-length interval and clears stale estimates.
Invalid intervals during prediction fail before any column is written.
The initial fit has no strata, weights, Efron ties or simultaneous bands.

## Check proportional hazards

Use [ph.td](ph.td) with the same `observations.csv` for a separate
model-based fit. The explicit `id(id)` verifies the histories. This
diagnostic does not use the clustered covariance from `heart.td`.

```sh
ref="$ex/../mma17p4duration"
"$bin" --json -f "$ex/ph.td" > ph.json
Rscript "$ref/ph_reference.R" observations.csv ph_reference.csv
python3 -B "$ref/check_ph.py" ph.json ph_reference.csv
```

For analysis time the global χ²(4) is 4.685239 with p = 0.3211.
Log time, exit midranks and the Kaplan–Meier transform give p = 0.7145,
0.6123 and 0.4825. These tests do not detect a trend in the coefficients
on the chosen scales. Other time dependence may still be present.
All 20 global and per-slope tests agree with R survival and direct
risk-set calculations to the [documented tolerances](../mma17p4duration/ph.md).

## Strata that change within a subject

[This extension](strata.td) uses separate baseline hazards before and
after transplantation. It drops the transplant slope. Age, year and
prior surgery have common slopes. Among the 103 patients, 69 change
strata. The first stratum has 103 intervals with 30 events at 23 times.
The second has 69 intervals with 45 events at 41 times. The two partial
log likelihoods sum to −254.999835 at the shared estimates. At each event
the risk interval is open at entry and closed at exit. Pool each patient's
score across both strata for the clustered sandwich.

Using the `observations.csv` from the initial preparation, run

```sh
ref="$ex/../mma17p4duration"
"$bin" --json -f "$ex/strata.td" > strata.json
Rscript "$ref/strata_reference.R" observations.csv heart_reference
python3 -B "$ref/check_strata.py" observations.csv strata.json stratified.csv heart_reference
```

The first fit uses model-based covariance. Its global analysis-time
score test gives χ²(3) = 3.357473, p = 0.3397. The second fit clusters on
patient ID and adds hazard ratios and conditional predictions. All
1,667 comparisons passed the [same checks](../mma17p4duration/strata.md)
as the re-employment application. This is an observational example of
changing risk sets. It does not identify a transplant effect.

## Efron ties with changing strata

To repeat the same stratified analysis with fractional risk sets,
run [efron.td](efron.td) in the directory containing `observations.csv`.

```sh
ref="$ex/../mma17p4duration"
"$bin" --json -f "$ex/efron.td" > efron.json
Rscript "$ref/strata_reference.R" observations.csv efron_reference efron
python3 -B "$ref/check_strata.py" observations.csv efron.json efron.csv efron_reference efron
```

The two groups still contribute 23 and 41 failure times. The Efron
fit has partial log likelihood −254.714439. In the first fit the
analysis-time global test gives χ²(3) = 3.367031, p = 0.3384. The
second fit combines each patient's scores across all risk intervals
before computing the cluster covariance. The [independent reference](../mma17p4duration/efron.md)
checks both fits, tied exposures and every prediction in 1,685 comparisons.
