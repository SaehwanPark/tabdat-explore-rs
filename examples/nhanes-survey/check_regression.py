"""Compare both survey regressions and every prediction to R survey."""

import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path


def read(path):
  with open(path + ".csv", newline="", encoding="utf-8") as stream:
    return list(csv.DictReader(stream))


count, maximum = Counter(), Counter()


def check(key, actual, reference, *, probability=False):
  actual, reference = float(actual), float(reference)
  difference = abs(actual-reference)/(1+abs(reference))
  assert math.isfinite(actual) and difference <= 3e-11, (key, actual, reference)
  if probability:
    assert math.isclose(actual, reference, rel_tol=3e-9), (key, actual, reference)
  count[key] += 1
  maximum[key] = max(maximum[key], difference)


digest = "890844566ca3c07e14e180be0224a44192803364f5aa56e5e66fc9191b288139"
assert hashlib.sha256(Path("nhanes2f.dta").read_bytes()).hexdigest() == digest
events = [json.loads(s) for s in Path("regression.jsonl").read_text().splitlines()]
assert not any(e.get("error") for e in events)
fit_types = ["SurveyRegressionResult", "LincomResult", "TestResult"]
assert [e["result_type"] for e in events] == [
  "LoadResult", "SvysetResult", *fit_types, "PredictionResult", "PredictionResult",
  *fit_types, "SvysetResult", "KeepResult", "PredictionResult", "PredictionResult", "ExportResult",
]
rows = read("sample_ref")
assert len(rows) == 10337
for i, key in [(2, "full"), (7, "sub")]:
  sub = key == "sub"
  model, lc, joint = (e["data"] for e in events[i:i+3])
  table = read(key + "_ref")
  tests, = read(key + "_tests_ref")
  assert model["outcome"] == "zinc"
  assert model["design"] == {"weight": "finalwgt", "psu": "psuid", "strata": "stratid"}
  assert model["parameter_names"] == [r["name"] for r in table]
  assert model["predictors"] == model["parameter_names"][1:]
  assert model["subpopulation"] == ("female" if sub else None)
  assert model["variance"] == "taylor_linearized_with_replacement"
  assert model["ci_level"] == 95 and model["ci_distribution"] == "student_t"
  assert model["test_distribution"] == "adjusted_wald_f"
  sample, summary = model["sample"], model["summary"]
  idx = [j for j, r in enumerate(rows) if r["missing"] == "0" or (sub and r["female"] == "0")]
  members = [j for j in idx if not sub or rows[j]["female"] == "1"]
  assert sample["retained_indices"] == idx
  assert sample["total_observations"] == len(rows)
  assert sample["dropped_observations"] == len(rows)-len(idx)
  assert sample["weights"] == [int(rows[j]["w"]) for j in idx]
  assert summary["observation_count"] == len(idx) == int(tests["n"])
  assert summary["population_size"] == sum(sample["weights"]) == int(tests["pop"])
  assert summary["design_df"] == summary["strata"] == int(tests["df"]) == 31
  assert summary["psus"] == model["domain_psus"] == 62
  assert model["domain_indices"] == (members if sub else None)
  assert model["domain_count"] == len(members) == int(tests["members"])
  assert model["domain_size"] == sum(int(rows[j]["w"]) for j in members) == int(tests["size"])
  count["weights"] += len(idx)
  check("r_squared", model["r_squared"], tests["r2"])
  for j, (row, b, cov) in enumerate(zip(table, model["coefficients"],
                                        model["covariance_matrix"], strict=True)):
    assert b["name"] == row["name"]
    for native, field in [("value", "value"), ("standard_error", "se"),
                          ("statistic", "t"), ("p_value", "p")]:
      check("coefficients", b[native], row[field], probability=field == "p")
    for field in ["lower", "upper"]:
      check("coefficients", model[field][j], row[field])
    assert len(cov) == len(table)
    for k, value in enumerate(cov, 1):
      check("covariance", value, row[f"X{k}"])
  assert lc["df_residual"] == lc["design_df"] == joint["design_df"] == 31
  assert joint["df"] == 2 and joint["df_residual"] == 30 and not joint["is_chi2"]
  for field in ["estimate", "standard_error", "statistic", "p_value", "ci_lower", "ci_upper"]:
    check("contrast", lc[field], tests[field], probability=field == "p_value")
  check("wald", joint["statistic"], tests["Fstat"])
  check("wald", joint["p_value"], tests["pf"], probability=True)

for row, native, expected in zip(rows, read("survey_predictions"), read("predictions_ref"), strict=True):
  assert row["sampl"] == native["sampl"] == expected.pop("sampl")
  assert len(expected) == 8
  for field, value in expected.items():
    check("predictions", native[field], value)
assert count == dict(weights=18918, coefficients=90, covariance=113, r_squared=2,
                     contrast=12, wald=4, predictions=82696)
print("Counts", dict(count))
print("Maximum scaled differences", dict(maximum))
