"""Compare did.td with the independent change-regression reference."""
import csv
import json
from pathlib import Path


def read(path):
  with Path(path).open(newline="") as f:
    return list(csv.DictReader(f))


def check():
  events = [json.loads(line) for line in Path("events").read_text().splitlines()]
  assert len(events)==14 and all("error" not in e for e in events)
  reference = read("did_reference.csv")
  errors = []
  for event,method,label in zip(events[6:9],["model","hc1","cluster"],
      ["nonrobust","robust","cluster(source_row)"],strict=True):
    assert event["result_type"]=="DidRegressionResult"
    f = event["data"]
    assert f["sample"]=={"total_observations":5350,"dropped_observations":0}
    assert f["covariance"]==label and f["covariance_parameter_names"]==["did_interaction"]
    assert f["group_count"]==2675 and f["treated_units"]==185
    assert f["period_count"]==2 and f["pre_period_count"]==1
    values = [f[k] for k in ["observation_count","group_count","df_residual",
                             "inference_degrees_of_freedom"]]
    cells = f["cells"]
    assert [2*c["treated"]+c["post"] for c in cells]==list(range(4))
    values += [c["count"] for c in cells]+[c["mean"] for c in cells]
    values.append(f["raw_diff_in_diff"])
    b = f["coefficients"][0]
    assert b["name"]=="did_interaction"
    values += [b[k] for k in ["value","standard_error","statistic","p_value",
                               "confidence_lower","confidence_upper"]]
    values.append(f["covariance_matrix"][0][0])
    for observed,r in zip(values,reference,strict=True):
      expected = float(r[method])
      error = abs(expected-observed)
      assert error < 2e-9 + 1e-11*abs(expected),(method,expected,observed)
      errors.append(error)
  assert len(errors)==60
  print(f"{len(errors)} fit values, max absolute error {max(errors):.4g}")
  diag,lc,test = (e["data"] for e in events[9:12])
  assert diag["headers"]==["Test","Metric","Value"]
  metrics = {k:v for name,k,v in diag["rows"] if name=="did_interaction"}
  assert len(metrics)==16 and metrics["observation_count"]==5350
  for k,j in [("coefficient","value"),("std_error","standard_error"),
              ("statistic","statistic"),("p_value","p_value")]:
    assert metrics[k]==b[j]
  for c in cells:
    label = ("treated" if c["treated"] else "untreated")+("_post" if c["post"] else "_pre")
    for suffix in ["count","mean"]:
      assert metrics[label+"_"+suffix]==c[suffix]
  for g in ["treated","untreated"]:
    assert metrics[g+"_change"]==metrics[g+"_post_mean"]-metrics[g+"_pre_mean"]
  assert metrics["raw_diff_in_diff"]==metrics["treated_change"]-metrics["untreated_change"]
  assert lc["df_residual"]==test["df_residual"]==2674 and test["df"]==1
  assert abs(lc["estimate"]-b["value"])<1e-9
  assert abs(lc["ci_lower"]-b["confidence_lower"])<1e-9
  assert abs(lc["ci_upper"]-b["confidence_upper"])<1e-9
  assert abs(test["statistic"]-b["statistic"]**2)<1e-10
  assert abs(test["p_value"]-lc["p_value"])<1e-12
  output,ref = read("did_earnings.csv"),read("did_predictions.csv")
  assert len(output)==len(ref)==5350
  errors = []
  for o,r in zip(output,ref,strict=True):
    for x,y in [("source_row","id"),("year","time"),("treat","treat"),("post","post"),("earnings","y")]:
      assert float(o[x])==float(r[y])
    errors.append(abs(float(o["treatment_component"])-float(r["xb"])))
  assert max(errors)<1e-9
  print(f"16 diagnostics, test, lincom, {len(errors)} predictions, max error {max(errors):.4g}")


if __name__=="__main__":
  check()
