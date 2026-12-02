# Chapter 13 normal prior and posterior

Figure 13.1 uses 50 independent normal observations with known observation
variance 100 and sample mean 10. The prior for the unknown mean is normal
with mean 5 and variance 3. The sample-mean variance is 2. Combining the
two precisions gives posterior mean 8 and posterior variance 1.2.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma13p1bayesthm.do)

The workflow reports those parameters and evaluates prior, posterior and
normalized likelihood at 150 points from 0.1 through 15.0. The likelihood
curve is scaled to integrate to one over the candidate mean. The posterior
curve is the normal distribution obtained after conditioning on the
provided sample mean.

Copy [normal_prior.csv](normal_prior.csv) into a fresh directory and run
the script there.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma13p1bayesthm/normal.td
```

The script exports `normal_summary.csv`, `normal_curves.csv` and
`figure_13_1.svg`. The input takes one finite parameter row with a positive
whole sample size and positive variances. It requires a representable
posterior. Existing output files retain their bytes.

Download the companion `.do` and `.txt` files into one directory to
verify the results against R and the author log.

```sh
python3 examples/mma13p1bayesthm/verify_normal.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-audit
```

The R audit checks 608 values, including all 450 density values, with
maximum absolute difference `2.22e-16`. It checks all 450 line vertices
and the displayed author scalars and summaries at their printed precision.
Both output modes produce identical CSV and SVG bytes. Invalid variances
and an occupied first output fail before additional artifacts are written.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma13p1bayesthm.txt)
