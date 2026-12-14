# Published Chapter 27 imputation cases

The [linear](normal_mi.md) and [logit](../mma27p3milogit/README.md) workflows
run on all eight published generated inputs. Each has 1,000 observations and
a fully observed outcome. This comparison holds the native initialization,
seed and ten-dataset schedule fixed across the reported cases.
[Change the spacing](spacing.md) to compare the last four book columns.
[Author program and data index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)

| Source | Missing per predictor | Missing both | Complete rows | Observed events |
| --- | ---: | ---: | ---: | ---: |
| `mma27linear1.asc` | 100 | 12 | 812 | |
| `mma27linear2.asc` | 250 | 64 | 564 | |
| `mma27linear3.asc` | 100 | 12 | 812 | |
| `mma27linear4.asc` | 250 | 64 | 564 | |
| `mma27logit1.asc` | 100 | 13 | 813 | 394 |
| `mma27logit2.asc` | 250 | 72 | 572 | 394 |
| `mma27logit3.asc` | 100 | 13 | 813 | 395 |
| `mma27logit4.asc` | 250 | 72 | 572 | 395 |

The values below are pooled estimates with standard errors in parentheses.
Linear estimates use finite-DF Barnard–Rubin inference with complete-data
DF 997. Logit estimates use original Rubin inference on the log-odds scale.

| Source | Intercept | x1missing | x2missing |
| --- | ---: | ---: | ---: |
| Linear 1 | 0.840678 (0.101131) | 1.114727 (0.142282) | 0.894342 (0.146475) |
| Linear 2 | 0.850977 (0.102737) | 1.031305 (0.168768) | 0.884727 (0.168227) |
| Linear 3 | 0.839360 (0.101498) | 1.084941 (0.113653) | 0.932619 (0.119653) |
| Linear 4 | 0.859443 (0.102968) | 0.992584 (0.132160) | 0.902897 (0.129140) |
| Logit 1 | −0.516997 (0.073141) | −0.596530 (0.108118) | −0.516364 (0.107729) |
| Logit 2 | −0.522612 (0.074464) | −0.604835 (0.144267) | −0.569523 (0.138381) |
| Logit 3 | −0.493824 (0.071912) | −0.625725 (0.087562) | −0.469438 (0.085416) |
| Logit 4 | −0.495752 (0.072400) | −0.607271 (0.105527) | −0.517397 (0.104040) |

The verifier pins all eight SHA-256 hashes, checks preparation against every
raw record and verifies all 80,000 completed keys and observed-value copies.
Independent Base R 4.6.2 fits agree on 480 estimate and standard-error fields.
The maximum absolute difference is `1.41e-14` for linear and `1.109e-12` for
logit. Independent pooling on identical fits agrees on 372 fields with
maximum absolute differences of `8.53e-13` for linear and `1.49e-10` for
logit. The completed, estimate and pooled CSVs match byte for byte between
text and JSON for all eight cases.

Download the eight source files to one directory. From the repository root,
run the verifier with a built CLI and a fresh output directory.

```sh
cargo build --locked
python3 examples/mma27p1milinear/verify_cases.py target/debug/tabdat-explore-rs /path/to/sources /path/to/new/verification
```

The native outputs, independent fit and pooling oracles, and text reports
are saved under the corresponding case directories. Add `--joint` for the
[full covariance and D1 checks](joint_inference.md). The author full-data
comparisons, historical SAS outputs, convergence diagnostics and other
Chapter 27 analyses remain open.
