"""Audit svy binary fits, domain membership and prediction against R and Stata."""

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


def printed(actual, text):
  half = 0.5 * 10**(-len(text.split(".")[1]))
  assert abs(actual-float(text)) <= half, (actual, text)
  count["printed"] += 1


# Stata SVY estimation example 2, pp. 8-9. Keep precision as printed.
stata = {
  "logit_full": (["368.33","0.0000"], {
    "height": ".9657022 .0051511 -6.54 0.000 .9552534 .9762654",
    "weight": "1.053023 .0026902 20.22 0.000 1.047551 1.058524",
    "age": "1.050059 .0019761 25.96 0.000 1.046037 1.054097",
    "female": ".6272129 .0368195 -7.95 0.000 .5564402 .706987",
    "intercept": ".716868 .6106878 -0.39 0.699 .1261491 4.073749",
  }),
  "logit_sub": (["227.53","0.0000"], {
    "height": ".9630557 .0074892 -4.84 0.000 .9479018 .9784518",
    "weight": "1.053197 .003579 15.25 0.000 1.045923 1.060522",
    "age": "1.066112 .0034457 19.81 0.000 1.059107 1.073163",
    "intercept": ".3372393 .4045108 -0.91 0.372 .029208 3.893807",
  }),
}

sha = "979f1f605655901d93159f8baf1a4eaaaeb5073a5a51acf5e52b10224f942b00"
assert hashlib.sha256(Path("nhanes2d.dta").read_bytes()).hexdigest() == sha
events = [json.loads(s) for s in Path("binary.jsonl").read_text().splitlines()]
assert not any(e.get("error") for e in events)
results = ["SurveyBinaryResult", "LincomResult", "TestResult"]
pred = ["PredictionResult"]*4
assert [e["result_type"] for e in events] == [
  "LoadResult", "KeepResult", "SvysetResult", *((results+pred)*3),
  *results, "SvysetResult", "DropResult", *pred, "ExportResult",
]

rows = read("binary_predictions")
assert len(rows) == 10351
for pos, key in enumerate(["logit_full", "logit_sub", "probit_full", "probit_sub"]):
  i = 3+7*pos
  model, lc, joint = (e["data"] for e in events[i:i+3])
  sub = key.endswith("_sub")
  odds = key.startswith("logit")
  table = read(key+"_terms")
  tests, = read(key+"_tests")
  glm = model["glm"]
  assert model["outcome"] == "highbp"
  assert model["design"] == {"weight": "finalwgt", "psu": "psu", "strata": "strata"}
  assert model["estimator"] == glm["model"] == ("logistic" if odds else "probit")
  assert model["parameter_names"] == [r["name"] for r in table]
  assert model["predictors"] == model["parameter_names"][1:]
  assert model["subpopulation"] == ("female" if sub else None)
  assert model["variance"] == "taylor_linearized_with_replacement"
  assert model["parameter_scale"] == "linear_index"
  assert model["reported_scale"] == ("odds_ratio" if odds else "linear_index")
  assert model["ci_level"] == 95 and model["ci_distribution"] == "student_t"
  assert model["test_distribution"] == "adjusted_wald_f"
  assert model["information"] == "expected_fisher" and model["r_squared"] is None
  assert 0 < glm["iterations"] <= 60 and glm["max_score"] <= 1e-12
  assert ("odds_ratios" in glm) == odds
  sample, summary = model["sample"], model["summary"]
  idx = list(range(len(rows)))
  members = [j for j in idx if not sub or rows[j]["female"] == "1"]
  assert sample["retained_indices"] == idx and sample["dropped_observations"] == 0
  assert sample["total_observations"] == len(rows)
  assert sample["weights"] == [int(r["w"]) for r in rows]
  assert summary["observation_count"] == len(idx) == int(tests["n"])
  assert summary["population_size"] == sum(sample["weights"]) == int(tests["population"]) == 117157513
  assert summary["design_df"] == summary["strata"] == int(tests["df"]) == 31
  assert summary["psus"] == model["domain_psus"] == 62
  assert model["domain_indices"] == (members if sub else None)
  assert model["domain_count"] == len(members) == int(tests["members"]) == (5436 if sub else 10351)
  assert model["domain_size"] == sum(int(rows[j]["w"]) for j in members) == int(tests["size"])
  assert model["domain_size"] == (60998033 if sub else 117157513)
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
    if odds:
      o = glm["odds_ratios"][j]
      assert o["name"] == b["name"]
      for native, field in [("value", "odds"), ("standard_error", "odds_se"),
                            ("lower", "odds_lower"), ("upper", "odds_upper")]:
        check("odds", o[native], row[field])
      values = [o["value"], o["standard_error"], b["statistic"], b["p_value"], o["lower"], o["upper"]]
      for actual, text in zip(values, stata[key][1][b["name"]].split(), strict=True):
        printed(actual, text)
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
  if odds:
    printed(slope["f_statistic"], stata[key][0][0])
    printed(slope["p_value"], stata[key][0][1])

for row, native in zip(rows, read("binary_native"), strict=True):
  assert row["sampl"] == native["sampl"] and row["female"] == native["female"]
  assert len(row) == 35
  for field, value in row.items():
    if field not in ("sampl", "w", "female"):
      check("predictions", native[field], value)

assert count == dict(weights=41404, coefficients=108, covariance=82, log_score=4,
                     odds=36, contrast=24, wald=20, predictions=331232, printed=58)
print("Counts", dict(count))
print("Maximum scaled differences", dict(maximum))
