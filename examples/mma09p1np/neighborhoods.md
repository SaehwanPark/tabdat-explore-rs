# Chapter 9 PSID neighborhood regressions

Run the two additional PSID regressions on the original selected sample.
The centered rank smoother uses a 53-row window at the original sample
size and reports both shortened and full neighborhoods. Sort equal
education levels by source row for deterministic evaluation order.
The Epanechnikov regression uses a bandwidth of three years and 100
equally spaced education values with a local constant fit.

The native rank convention matches R on all 177 source rows. The
full-window comparison retains the 125 interior rows. The author log
also has counts of 177 and 125, but its corresponding means are
2.180308 and 2.184309. The stable education/source-row convention
produces 2.184977 and 2.172332. The historical mapping remains unresolved.

The independent R result matches all 100 kernel evaluations. The largest
absolute difference across both exported tables was `2.71e-13`. The
replication uses the same PSID preparation as the
[Figure 9.1 histogram](histogram.md). Run `neighborhoods.td` in the
prepared analysis directory to write both CSVs and both SVGs.

```sh
python3 examples/mma09p1np/verify_neighborhoods.py \
  target/debug/tabdat-explore-rs author-files neighborhoods-audit
```

[The native local regression workflow](local.md) checks all 100 kernel
means against this SQL composition. It adds local slopes, standard errors
and plots of the number of observations contributing to each estimate.

The CSV replay and SVGs are byte-identical in text and JSON mode. A
pre-existing first CSV is preserved and the other outputs are skipped.
