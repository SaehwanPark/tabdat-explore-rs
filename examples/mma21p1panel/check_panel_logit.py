"""Compare the MOM replay with survival::clogit and enumerated subsets."""
import csv
import json
import sys
from pathlib import Path


def read(name):
  with Path(name).open(newline="") as file:
    return list(csv.DictReader(file))


def check(source):
  events = list(map(json.loads, Path("events").read_text().splitlines()))
  assert len(events) == 12 and all("error" not in e for e in events)
  assert events[3]["data"]["summary"]["common_time_grid"]
  expected = read("reference.csv")
  names = ["lnhr", "lnwg", "kids", "ageh"]
  errors = []
  for i, method in enumerate(["model", "cluster"]):
    event = events[5+i]
    assert event["result_type"] == "XtLogitRegressionResult"
    fit = event["data"]
    assert fit["predictors"] == fit["covariance_parameter_names"] == names
    assert fit["outcome"] == "disab" and not fit["include_intercept"]
    assert fit["id_variable"] == "id" and fit["time_variable"] == "year"
    assert fit["sample"] == {"dropped_observations":4240, "total_observations":5320}
    assert fit["all_zero_groups"] == 418 and fit["all_one_groups"] == 6
    assert fit["covariance_multiplier"] == [1,108/107][i]
    assert fit["robust"] == bool(i)
    assert fit["max_abs_scaled_score"] <= 1e-10
    assert fit["max_abs_scaled_newton_step"] <= 1e-10
    cells = [fit[k] for k in ["complete_observations","observation_count",
             "complete_groups","group_count","event_count","log_likelihood","null_log_likelihood"]]
    assert cells[:5] == [5320,1080,532,108,264]
    for name, b in zip(names,fit["coefficients"],strict=True):
      assert b["name"] == name
      cells.extend(b[k] for k in ["value","standard_error","statistic",
                   "p_value","confidence_lower","confidence_upper"])
    cells.extend(x for row in fit["covariance_matrix"] for x in row)
    for actual, ref in zip(cells,expected,strict=True):
      errors.append(abs(actual-float(ref[method])))
  assert len(errors) == 94 and max(errors) < 2e-9
  print(f"{len(errors)} fit cells, max error {max(errors):.4g}")

  actual = read("panel_logit.csv")
  reference = read("predictions.csv")
  raw = [list(map(float,l.split())) for l in Path(source).read_text().splitlines() if l.strip()]
  assert len(actual) == len(reference) == len(raw) == 5320
  errors = []
  totals = {}
  for i, (a,r,row) in enumerate(zip(actual,reference,raw,strict=True),1):
    assert int(a["source_row"]) == i
    assert [float(a[k]) for k in ["lnhr","lnwg","kids","ageh","agesq","disab","id","year"]] == row
    for k,j in [("slope_index","xb"),("conditional","pr"),("response_error","residuals")]:
      errors.append(abs(float(a[k])-float(r[j])))
    obs,prob = totals.get(a["id"],(0,0))
    totals[a["id"]] = (obs+float(a["disab"]),prob+float(a["conditional"]))
  assert len(errors)==15960 and max(errors)<2e-9
  assert len(totals)==532 and max(abs(y-p) for y,p in totals.values())<1e-10
  assert sum(y==0 and p==0 for y,p in totals.values())==418
  assert sum(y==10 and p==10 for y,p in totals.values())==6
  print(f"{len(errors)} predictions, max error {max(errors):.4g}, all {len(totals)} totals verified")


if __name__ == "__main__":
  check(sys.argv[1])
