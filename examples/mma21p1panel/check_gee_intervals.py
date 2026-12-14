#!/usr/bin/env python3
"""Check Chapters 21 and 23 marginal inference from independent R fit files."""
import argparse
import hashlib
import json
import math
from pathlib import Path
from statistics import NormalDist

from check_gee_comparison import G, N, SOURCE_FIELDS, SOURCE_SHA256, reference_covariances, rows

PATENT_HASH = "87525a1ae9112c235326bf3197cb57dced73c6f166d84e261395a737a390fee8"
Z90 = NormalDist().inv_cdf(0.95)
Z95 = NormalDist().inv_cdf(0.975)
PANELS = {"ind": "independent", "exch": "exchangeable", "ar1": "ar1",
          "unstr": "unstructured", "pivot": "pooled"}
PATENTS = {"pois": "gee", "gauss": "nls"}


def source_rows(path, log):
  data = path.read_bytes()
  assert hashlib.sha256(data).hexdigest() == (PATENT_HASH if log else SOURCE_SHA256)
  tokens = data.split()
  width = 25 if log else len(SOURCE_FIELDS)
  assert len(tokens) == width * (346 if log else N)
  for pos in range(0, len(tokens), width):
    fields = tokens[pos:pos+width]
    if log:
      for t in range(5):
        yield {"id": pos // width + 1, "year": 1975+t, "pat": float(fields[20+t]),
               "logr": float(fields[10+t])}
    else:
      yield {"source_row": pos // width + 1, **dict(zip(SOURCE_FIELDS, map(float, fields)))}


def reference(ref, name, log):
  if log:
    directory = ref / PATENTS[name]
    fit = {row["field"]: float(row["value"]) for row in rows(directory / "reference.csv")}
    def matrix(label):
      a, b, c = (fit[f"{label}_{key}"] for key in ("aa", "ab", "bb"))
      return [[a, b], [b, c]]
    v = {"working": matrix("working"), "sandwich": matrix("cluster")}
  else:
    method = PANELS[name]
    directory = ref / "panel" / method
    [fit] = rows(directory / "fit.csv")
    if method == "pooled":
      v = {key: [[float(x) for x in row.values()] for row in rows(directory / f"{key}.csv")]
           for key in ("working", "adjusted")}
      v["sandwich"] = v.pop("adjusted")
    else:
      v = reference_covariances(directory, method, fit)
      if method == "ar1":
        v["sandwich"] = [[x * G/(G-1) for x in row] for row in v["sandwich"]]
  return float(fit["intercept"]), float(fit["slope"]), v


def validate(work, ref, source, log):
  source_file, output, export, xname = (
    ("patr7079.asc", "patent", "patent", "logr") if log else ("MOM.dat", "panel", "hours", "lnwg")
  )
  data = list(source_rows(source/source_file, log))
  exported = rows(work/f"{export}_intervals.csv")
  for record, row in zip(data, exported, strict=True):
    assert all(float(row[key]) == value for key, value in record.items())
  ids = [str(int(record["id"])) for record in data]
  with (work/f"{output}.out").open() as stream:
    events = [json.loads(line) for line in stream]
  assert all(ev["schema_version"] == 1 and "Error" not in ev["result_type"] for ev in events)
  fits = [ev["data"] for ev in events if ev["result_type"].endswith("GeeResult")]
  contrasts = [ev["data"] for ev in events if ev["result_type"] == "LincomResult"]
  tests = [ev["data"] for ev in events if ev["result_type"] == "TestResult"]
  saved = [m for ev in events if ev["result_type"] == "EstimateTableResult" for m in ev["data"]["models"]]
  count, scaled_error, tail_error = 0, 0., 0.

  def check(actual, expected, p=False):
    nonlocal count, scaled_error, tail_error
    error = abs(float(actual)-expected) / (expected if p else 1+abs(expected))
    assert error < (1e-8 if p else 1e-10), (prefix, actual, expected, error)
    if p:
      tail_error = max(tail_error, error)
    else:
      scaled_error = max(scaled_error, error)
    count += 1

  methods = PATENTS if log else PANELS
  configs = [(key, sel) for key in methods for sel in ("working", "sandwich")]
  for (name, choice), fit, c, w, m in zip(configs, fits, contrasts, tests, saved, strict=True):
    prefix = f"{name}_{choice[0]}"
    assert fit["postestimation_covariance"] == choice and fit["predictors"] == [xname]
    assert m["name"] == prefix and m["covariance_parameter_names"] == ["intercept", xname]
    assert fit["group_count"] == len(set(ids))
    assert fit["sample"] == {"total_observations": len(data), "dropped_observations": 0}
    assert m["sample"] == {**fit["sample"], "weights": None,
                           "retained_indices": list(range(len(data))), "cluster_groups": ids}
    a, b, matrices = reference(ref, name, log)
    selected = fit[choice]
    assert [item["name"] for item in selected["coefficients"]] == ["_cons", xname]
    assert selected["covariance"] == m["covariance_matrix"]
    v = matrices[choice]
    for i, beta in enumerate([a, b]):
      check(selected["coefficients"][i]["value"], beta)
      check(selected["coefficients"][i]["standard_error"], math.sqrt(v[i][i]))
      for j in range(2):
        check(selected["covariance"][i][j], v[i][j])

    def se(x):
      return math.sqrt(v[0][0] + 2*x*v[0][1] + x*x*v[1][1])

    x0, target, slope = (1.5, 3., .55) if log else (2.5, 7.6, .1)
    d = a + b*x0 - target
    z = d/se(x0)
    assert c["df_residual"] is None and c["ci_level"] == 95
    check(c["estimate"], d)
    check(c["standard_error"], se(x0))
    check(c["statistic"], z)
    check(c["p_value"], math.erfc(abs(z)/math.sqrt(2)), True)
    check(c["ci_lower"], d-Z95*se(x0))
    check(c["ci_upper"], d+Z95*se(x0))
    # Equivalent point null on the original axes. Chi-square(2) survival is exponential.
    da, db = a-(target-slope*x0), b-slope
    stat = (da*da*v[1][1] - 2*da*db*v[0][1] + db*db*v[0][0]) / (
      v[0][0]*v[1][1] - v[0][1]**2)
    assert w["is_chi2"] and w["df"] == 2 and w["df_residual"] is None
    check(w["statistic"], stat)
    check(w["p_value"], math.exp(-stat/2), True)

    for record, row in zip(data, exported, strict=True):
      x = record[xname]
      eta, s = a+b*x, se(x)
      for suffix, value in [("", eta), ("_lower", eta-Z90*s), ("_upper", eta+Z90*s)]:
        if log:
          check(row[prefix+"_eta"+suffix], value)
        check(row[prefix+suffix], math.exp(value) if log else value)
      if log:
        check(row[prefix+"_stdp"], s)
      check(row[prefix+"_se"], s*math.exp(eta) if log else s)
    print(f"{prefix} Δ={d:.8f} SE={se(x0):.8f} Wald={stat:.6f} p={w['p_value']:.6g} "
          f"90% mean limits at {xname}={x0}",
          [f"{(math.exp(u) if log else u):.6f}" for u in (d+target-Z90*se(x0), d+target+Z90*se(x0))])
  print(f"{len(data)*len(fits)} source memberships, {count} numeric checks, "
        f"max scaled error {scaled_error:.3g}, max relative p error {tail_error:.3g}")


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  for argument in ["work", "ref", "source"]:
    parser.add_argument(argument, type=Path)
  args = parser.parse_args()
  for log_link in (False, True):
    validate(args.work, args.ref, args.source, log_link)
