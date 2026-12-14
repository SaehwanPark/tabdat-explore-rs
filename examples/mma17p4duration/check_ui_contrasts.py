"""Compare UI profile contrasts and two joint tests to the R covariance calculation."""
from pathlib import Path
import json
import sys

from check_reference import close, rows

targets = {(r["model"], r["field"]): float(r["value"]) for r in rows(sys.argv[2])}
records = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
assert all(e.get("error") is None for e in records)
models = ["exponential", "weibull", "gompertz", "cox"]
results = [e for e in records if e["result_type"] in
           ["HazardContrastResult", "TestResult"] + [m.title()+"Result" for m in models]]
assert len(results) == 16 and len(targets) == 56
errors = []
for i, model in enumerate(models):
  block = results[4*i:4*i+4]
  assert [e["result_type"] for e in block] == [
      model.title()+"Result", "HazardContrastResult", "TestResult", "TestResult"]
  fit, comparison, products, joint = [e["data"] for e in block]
  n = fit["observation_count"]
  assert (n, fit["failure_count"]) in {(3343, 1073), (400, 120)}
  assert fit["sample"]["retained_indices"] == list(range(n)) and fit["robust"]
  assert fit["predictors"][:5] == ["reprate", "disrate", "ui", "rr_ui", "dr_ui"]
  assert len(fit["predictors"]) == 40
  assert comparison["conditional_on_frailty"] is False
  assert comparison["confidence_level"] == 95 and comparison["null_hazard_ratio"] == 1
  assert comparison["reference_distribution"] == "asymptotic_standard_normal"
  b, h = comparison["log_hazard_ratio"], comparison["hazard_ratio"]
  assert b["name"] == h["name"] and "dr_ui" in b["name"] and "rr_ui" in b["name"]
  assert b["statistic"] == h["statistic"] and b["p_value"] == h["p_value"]
  for index, test in enumerate((products, joint), 2):
    assert test["df"] == index and test["is_chi2"] and test["df_residual"] is None
  numbers = dict(log=b["value"], se=b["standard_error"], z=b["statistic"], p=b["p_value"],
                 lower=b["confidence_lower"], upper=b["confidence_upper"], hr=h["value"],
                 hr_se=h["standard_error"], hr_lower=h["confidence_lower"], hr_upper=h["confidence_upper"],
                 joint=joint["statistic"], joint_p=joint["p_value"],
                 interactions=products["statistic"], interactions_p=products["p_value"])
  for key, x in numbers.items():
    y = targets.pop((model, key))
    close(x, y, key == "p" or key.endswith("_p"))
    errors.append(abs(x-y)/(1+abs(y)))
  print(model, h["value"], h["confidence_lower"], h["confidence_upper"],
        "joint p", joint["p_value"], "interaction p", products["p_value"])
assert len(errors) == 56 and not targets
print("56 R checks. Maximum scaled error", max(errors))
