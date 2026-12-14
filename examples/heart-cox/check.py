"""Reconcile the two Cox fits and all patient-interval predictions with R."""
import argparse
import csv
import json
import math
from pathlib import Path


def rows(path):
  with open(path + ".csv", encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def check(declared=False):
  errors = []

  def compare(x, y):
    x, y = float(x), float(y)
    err = abs(x-y)/(1+abs(y))
    assert math.isfinite(err) and err <= 1e-9, (len(errors), x, y)
    errors.append(err)

  log = [json.loads(line) for line in Path("heart.json").read_text().splitlines()]
  assert all(e["schema_version"] == 1 and "error" not in e for e in log)
  if declared:
    event = log.pop(7)
    assert event["result_type"] == "StsetResult"
    assert event["data"]["declaration"] == dict(time_variable="stop", failure_variable="event",
      entry_variable="start", id_variable="id")
    s = event["data"]["summary"]
    assert s["sample"]["retained_indices"] == list(range(172))
    assert s["observation_count"] == 172 and s["subject_count"] == 103
    assert s["multiple_record_subjects"] == 69 and s["gap_count"] == 0
    assert s["failure_count"] == 75 and s["distinct_failure_times"] == 62
    assert s["time_at_risk"] == 31954 and s["earliest_entry"] == 0 and s["latest_exit"] == 1800
  assert [e["result_type"] for e in log] == (
    ["LoadResult", "IsidResult", "SqlCreateResult"] + ["AssertResult"]*4 +
    ["CoxResult"]*2 + ["PredictionResult"]*6 + ["ExportResult"])
  data = rows("observations")
  assert len(data) == 172
  variables = ["age", "year", "surgery", "transplant"]
  for idx, kind in enumerate(("model", "cluster"), 7):
    fit = log[idx]["data"]
    clustered = kind == "cluster"
    assert fit["entry_variable"] == "start" and fit["robust"] == clustered
    assert fit["predictors"] == variables == fit["covariance_parameter_names"]
    assert fit["ties"] == "breslow" and fit["baseline_uncertainty"] == "unavailable"
    assert fit["sample"]["retained_indices"] == list(range(172))
    assert fit["sample"]["dropped_observations"] == 0
    assert fit["sample"]["cluster_groups"] == ([r["id"] for r in data] if clustered else None)
    ref, = rows(kind + "_summary")
    assert fit["observation_count"] == int(ref["n"]) == 172
    assert fit["failure_count"] == int(ref["events"]) == 75
    assert len(fit["baseline"]) == int(ref["knots"]) == 62
    if clustered:
      assert fit["cluster_variable"] == "id" and fit["cluster_count"] == int(ref["groups"]) == 103
      assert fit["likelihood_ratio_p_value"] is None
      assert fit["likelihood_ratio_reference_distribution"] is None
    else:
      assert "cluster_variable" not in fit and "cluster_count" not in fit
      compare(fit["likelihood_ratio_p_value"], ref["lrp"])
    compare(fit["covariance_correction"], 103/102 if clustered else 1)
    compare(fit["null_log_likelihood"], ref["null"])
    compare(fit["log_likelihood"], ref["ll"])
    compare(fit["likelihood_ratio"], ref["lr"])
    assert fit["omnibus_wald"]["degrees_of_freedom"] == 4
    compare(fit["omnibus_wald"]["statistic"], ref["wald"])
    compare(fit["omnibus_wald"]["p_value"], ref["wp"])
    for i, (term, expected) in enumerate(zip(fit["coefficients"], rows(kind), strict=True)):
      assert variables[i] == term["name"] == expected["term"]
      compare(fit["baseline_reference_values"][i], expected["center"])
      for a,b in [("value","b"),("standard_error","se"),("statistic","z"),("p_value","p"),
                  ("confidence_lower","lower"),("confidence_upper","upper")]:
        compare(term[a],expected[b])
      for j in range(4):
        compare(fit["covariance_matrix"][i][j],expected[f"X{j+1}"])
    for h, kp, target in zip(fit["baseline"], fit["kp_baseline"], rows("baseline"), strict=True):
      assert h["time"] == kp["time"] == float(target["time"])
      assert h["risk_count"] == int(target["Y"]) and h["event_count"] == int(target["D"])
      compare(h["increment"],target["jump"])
      compare(h["cumulative_hazard"],target["H"])
      compare(h["survival"],target["S"])
      compare(kp["survival"],target["kp"])
  model_fields = len(errors)

  export = rows("heart_native")
  total = 0
  prediction_errors = []
  for i,(native,source,target) in enumerate(zip(export,data,rows("predictions"),strict=True)):
    assert int(native["id"]) == int(source["id"]) and int(target["row"]) == i+1
    assert float(native["previous_stop"]) == float(source["start"])
    assert int(native["previous_event"]) == 0
    for x in source:
      assert float(native[x]) == float(source[x])
    total += float(native["stop"]) - float(native["start"])
    for col in ("xb","H","S","kp","jump","martingale"):
      compare(native[col],target[col])
      prediction_errors.append(errors[-1])
  assert total == 31954
  assert abs(math.fsum(float(r["martingale"]) for r in export)) < 1e-10
  assert len(prediction_errors) == 1032
  print(f"{model_fields} inference and baseline values, {len(prediction_errors)} scores,"
        f" {len(data)*len(data[0])} source cells, 62 exact risk sets per model")
  print(f"Max scaled error {max(errors):.3g} overall, {max(prediction_errors):.3g} in predictions")


if __name__ == "__main__":
  parser = argparse.ArgumentParser()
  parser.add_argument("--declared", action="store_true")
  check(parser.parse_args().declared)
