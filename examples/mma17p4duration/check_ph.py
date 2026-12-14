"""Compare the global and termwise Cox time-interaction tests with R survival."""
import csv
import json
import math
from pathlib import Path
import sys


def check(result_file, reference):
  log = [json.loads(line) for line in Path(result_file).read_text().splitlines()]
  assert all(e.get("error") is None for e in log)
  fits = [e["data"] for e in log if e["result_type"] == "CoxResult"]
  reports = [e["data"] for e in log if e["result_type"] == "CoxPhTestResult"]
  assert len(fits) == 1 and len(reports) == 4
  fit = fits[0]
  n = fit["observation_count"]
  d, times, k = {3343: (1073, 24, 40), 400: (120, 28, 40), 172: (75, 62, 4)}[n]
  assert len(fit["predictors"]) == k and fit["failure_count"] == d
  assert fit["sample"]["retained_indices"] == list(range(n))
  assert not fit["robust"] and "ph_diagnostics" not in fit
  with open(reference, newline="") as stream:
    targets = list(csv.DictReader(stream))
  assert len(targets) == 4*(k+1)
  stats = []
  tails = []
  for report, transform in zip(reports, ("identity", "log", "rank", "km"), strict=True):
    assert report["time_scale"] == transform and report["method"] == "breslow_time_interaction_score"
    assert report["reference_distribution"] == "asymptotic_chi_square"
    assert (report["observation_count"], report["failure_count"], report["distinct_failure_times"]) == (n, d, times)
    assert report["degrees_of_freedom"] == k
    assert [x["name"] for x in report["terms"]] == fit["predictors"]
    for row in report["terms"]+[report]:
      r = targets.pop(0)
      assert r["transform"] == transform and r["name"] == row.get("name", "GLOBAL")
      assert int(r["df"]) == row.get("degrees_of_freedom", 1)
      statistic, p = float(r["chi_square"]), float(r["p_value"])
      assert math.isfinite(row["statistic"]) and 0 <= row["p_value"] <= 1
      stats.append(abs(row["statistic"]-statistic)/(1+abs(statistic)))
      tails.append(abs(row["p_value"]-p)/max(1e-300,p))
    print(transform, report["statistic"], report["p_value"])
  assert not targets and max(stats) < 1e-8 and max(tails) < 1e-7, (max(stats), max(tails))
  print(n, "rows", len(stats), "tests. Max scaled chi-square and relative p errors", max(stats), max(tails))


if __name__ == "__main__":
  check(*sys.argv[1:])
