"""Compare the 445-person terminal replay with the independent DML fit."""
import csv
import json
import math
from pathlib import Path


def read(name):
  with Path(name).open(newline="") as stream:
    return list(csv.DictReader(stream))


def check():
  events = [json.loads(line) for line in Path("events").read_text().splitlines()]
  reference = read("reference.csv")
  assert len(events)==18 and len(reference)==6 and not any("error" in e for e in events)
  errors = []
  for j,r in enumerate(reference):
    event = events[9+j+j//2]
    assert event["result_type"]=="DmlRegressionResult"
    fit = event["data"]
    assert fit["outcome"]=="y78" and fit["treatment_variable"]=="treat"
    assert fit["controls"]==["age10","edu10","black","hisp","married","nodegree","y74","y75"]
    assert fit["sample"]=={"total_observations":445,"dropped_observations":0}
    assert fit["observation_count"]==445 and fit["df_residual"]==444
    assert fit["count_treated"]==185 and fit["count_control"]==260
    assert fit["folds"]==5 and fit["seed"]==int(r["seed"]) and fit["alpha"]==float(r["alpha"])
    assert fit["covariance"]==("robust" if int(r["robust"]) else "nonrobust")
    assert fit["include_intercept"] and fit["one_arm_training_folds"]==0
    b, = fit["coefficients"]
    assert b["name"]=="ATE"
    fields = dict(fit,**b)
    for key in list(r)[5:]:
      v = float(r[key])
      assert math.isclose(fields[key],v,rel_tol=2e-9,abs_tol=2e-10), (key,fields[key],v)
      errors.append(abs(fields[key]-v))
    held = read(f"held_{r['seed']}_{r['alpha']}.csv")
    assert len(held)==445 and len(fit["diagnostics"])==5
    for k,fold in enumerate(fit["diagnostics"],1):
      assert fold["fold"]==k and fold["validation_count"]==89
      assert fold["validation_treated"]==sum(int(v["fold"])==k for v in held[260:])
      assert 0<=fold["max_relative_kkt_error"]<=1e-12
    if j%2:
      table = events[10+j+j//2]["data"]
      assert table["headers"]==["Diagnostic Metric","Value"]
      rows = [v for _,v in table["rows"]]
      assert len(rows)==18 and rows[:2]==["PARTIAL_LINEAR_DML","5"]
      assert rows[3:6]==["185","260","445"] and rows[10]==r["seed"]
      for i,name in enumerate(["outcome_rmse","treatment_rmse","raw_min","raw_max","raw_mean"],11):
        assert rows[i]==f"{float(r[name]):.6f}"
  print(f"{len(errors)} numbers, maximum absolute difference {max(errors):.3g}")


if __name__=="__main__":
  check()
