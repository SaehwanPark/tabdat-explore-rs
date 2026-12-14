"""Compare the paired ATT replay to base R estimates and bootstrap refits."""
import csv
import json
import math
from pathlib import Path


def read(name):
  with Path(name).open(newline="") as stream:
    return list(csv.DictReader(stream))


def check():
  events = [json.loads(s) for s in Path("events").read_text().splitlines()]
  assert len(events)==13 and all("error" not in e for e in events)
  ref = {v["method"]:v for v in read("reference.csv")}
  diag, = read("diagnostics.csv")
  draws = read("refits.csv")
  assert len(draws)==200
  errors = []

  def compare(value, expected):
    expected = float(expected)
    errors.append(abs(value-expected))
    assert math.isclose(value, expected, rel_tol=1e-8, abs_tol=1e-9), (value, expected)

  for i,method in enumerate(["or","ipw","aipw","aipw"]):
    event = events[5+2*i]
    assert event["result_type"]=="DrDidRegressionResult"
    fit = event["data"]
    assert fit["method"]==method and fit["observation_count"]==5350
    assert fit["treated_units"]==185 and fit["control_units"]==2490
    assert fit["group_count"]==fit["candidate_group_count"]==2675
    assert fit["sample"]=={"total_observations":5350,"dropped_observations":0}
    assert fit["covariates"]==["age","educ","black","hisp","marr","re74"]
    expected = ref[method]
    a = fit["analytic"]
    for field,key in zip(["value","standard_error","confidence_lower","confidence_upper","p_value"],
        ["att","se","lower","upper","p_value"],strict=True):
      compare(a[field],expected[key])
    table = events[6+2*i]["data"]
    assert table["headers"]==["Diagnostic Metric","Value"]
    rows = table["rows"]
    assert [v[1] for v in rows[:3]]==[method.upper(),"185 / 185","2490 / 2490"]
    if method=="or":
      assert fit["overlap"] is None and len(rows)==3
    else:
      ps = fit["overlap"]
      assert ps["extreme_scores"] and "Warning" in rows[6][1]
      assert len(rows)==11 and rows[8][1]=="73.172955" and rows[9][1]=="0.036480"
      for field,key in zip(["minimum","maximum","mean","trimmed_controls",
          "control_weight_sum","effective_controls","largest_control_share"],
          ["min_ps","max_ps","mean_ps","trimmed","mass","effective","largest"],strict=True):
        compare(ps[field],diag[key])
      assert math.isclose(ps["minimum"],float(diag["min_ps"]),rel_tol=1e-8)
    b, = fit["coefficients"]
    assert fit["lci"]==b["confidence_lower"] and fit["uci"]==b["confidence_upper"]
    assert b["name"]=="ATT" and b["value"]==a["value"]
    boot = fit["bootstrap"]
    if boot is None:
      assert i!=3 and b==a and fit["covariance_method"]=="paired_unit_influence"
      continue
    assert fit["covariance_method"]=="paired_refit_iqr"
    assert boot["replications"]==200 and boot["seed"]==10101
    compare(b["standard_error"],expected["boot_se"])
    compare(fit["lci"],expected["boot_lower"])
    compare(fit["uci"],expected["boot_upper"])
    compare(boot["standard_deviation"],expected["boot_sd"])
    compare(boot["mean"],expected["boot_mean"])
    for observed,replay in zip(boot["estimates"],draws,strict=True):
      compare(observed,replay[method])
  print(f"{len(errors)} paired comparisons, max absolute difference {max(errors):.3g}")


if __name__=="__main__":
  check()
