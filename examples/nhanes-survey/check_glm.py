"""Shared checks for one-stage NHANES survey regressions against R survey."""

import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path


def read(path):
  with open(path+".csv", newline="", encoding="utf-8") as stream:
    return list(csv.DictReader(stream))


count, maximum = Counter(), Counter()


def check(key, actual, reference, *, probability=False):
  actual, reference = float(actual), float(reference)
  difference = abs(actual-reference)/(1+abs(reference))
  assert math.isfinite(actual) and difference <= 3e-10, (key, actual, reference)
  if probability:
    assert math.isclose(actual, reference, rel_tol=3e-9), (key, actual, reference)
  count[key] += 1
  maximum[key] = max(maximum[key], difference)


def events_for(name):
  sha = "979f1f605655901d93159f8baf1a4eaaaeb5073a5a51acf5e52b10224f942b00"
  assert hashlib.sha256(Path("nhanes2d.dta").read_bytes()).hexdigest() == sha
  events = [json.loads(s) for s in Path(f"{name}.jsonl").read_text().splitlines()]
  assert not any(e.get("error") for e in events)
  return events


def compare_model(events, i, rows, key, estimator, outcome, domain, members_n, domain_size, domain_psus):
  model, lc, joint = (e["data"] for e in events[i:i+3])
  sub = key.endswith("_sub")
  odds = estimator == "logistic"
  table = read(key+"_terms")
  tests, = read(key+"_tests")
  glm = model["glm"]
  assert model["outcome"] == outcome
  assert model["design"] == {"weight": "finalwgt", "psu": "psu", "strata": "strata"}
  assert model["estimator"] == glm["model"] == estimator
  assert model["parameter_names"] == [r["name"] for r in table]
  assert model["predictors"] == model["parameter_names"][1:]
  assert model["subpopulation"] == (domain if sub else None)
  assert model["variance"] == "taylor_linearized_with_replacement"
  assert model["parameter_scale"] == "linear_index"
  assert model["reported_scale"] == ("odds_ratio" if odds else "linear_index")
  assert model["ci_level"] == 95 and model["ci_distribution"] == "student_t"
  assert model["test_distribution"] == "adjusted_wald_f"
  assert model["information"] == "expected_fisher" and model["r_squared"] is None
  assert 0 < glm["iterations"] <= 60 and glm["max_score"] <= (3e-12 if estimator == "poisson" else 1e-12)
  assert ("odds_ratios" in glm) == odds
  sample, summary = model["sample"], model["summary"]
  idx = list(range(len(rows)))
  members = [j for j in idx if not sub or rows[j][domain] == "1"]
  assert sample["retained_indices"] == idx and sample["dropped_observations"] == 0
  assert sample["total_observations"] == len(rows)
  assert sample["weights"] == [int(r["w"]) for r in rows]
  assert summary["observation_count"] == len(idx) == int(tests["n"])
  assert summary["population_size"] == sum(sample["weights"]) == int(tests["population"]) == 117157513
  assert summary["design_df"] == summary["strata"] == int(tests["df"]) == 31
  assert summary["psus"] == 62
  assert model["domain_psus"] == (domain_psus if sub else 62)
  assert model["domain_indices"] == (members if sub else None)
  assert model["domain_count"] == len(members) == int(tests["members"]) == (members_n if sub else 10351)
  assert model["domain_size"] == sum(int(rows[j]["w"]) for j in members) == int(tests["size"])
  assert model["domain_size"] == (domain_size if sub else 117157513)
  count["weights"] += len(idx)
  check("log_score", glm["mean_log_score"], tests["logscore"])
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
  assert joint["df"] == int(tests["test_q"]) == 2
  assert joint["df_residual"] == int(tests["test_denom"]) == 30 and not joint["is_chi2"]
  for field in ["estimate", "standard_error", "statistic", "p_value", "ci_lower", "ci_upper"]:
    check("contrast", lc[field], tests[field], probability=field == "p_value")
  check("wald", joint["statistic"], tests["test_F"])
  check("wald", joint["p_value"], tests["test_p"], probability=True)
  slope = glm["slope_test"]
  assert slope["df_num"] == int(tests["q"]) == len(table)-1
  assert slope["df_denom"] == int(tests["denom"]) == 32-slope["df_num"]
  check("wald", slope["chi2_statistic"], tests["W"])
  check("wald", slope["f_statistic"], tests["F"])
  check("wald", slope["p_value"], tests["p"], probability=True)
  return model, table, tests
