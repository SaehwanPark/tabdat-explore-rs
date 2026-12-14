"""Check fixed-penalty RAND estimates and every projection against the R export."""
import csv
import json
import math
from pathlib import Path
import sys

if len(sys.argv) != 3 or not __debug__:
  raise SystemExit("usage: python3 check_regularized.py TABDAT_DIRECTORY R_DIRECTORY")
run, ref = map(Path, sys.argv[1:])
records = [json.loads(line) for line in (run / "events").read_text().splitlines()]
models = [r for r in records if r["result_type"] in (
  "LassoRegressionResult", "RidgeRegressionResult", "ElasticnetRegressionResult",
  "PostlassoRegressionResult")]
assert len(models) == 8
maximum = {"fit": 0., "prediction": 0., "input": 0.}
counts = dict.fromkeys(maximum, 0)


def close(actual, expected, label, kind="fit"):
  x, y = float(actual), float(expected)
  error = abs(x-y)
  tol = {"input": 1e-13, "fit": 2e-10, "prediction": 1e-9}[kind]
  if kind == "fit" and label.endswith(".rss"):
    tol = 2e-9
  if kind == "fit" and ".p_" in label:
    assert y > 0 and abs(x / y - 1) < 1e-9, (label, x, y)
  assert math.isfinite(x) and math.isfinite(y) and error <= tol, (label, x, y, error)
  counts[kind] += 1
  maximum[kind] = max(maximum[kind], error)


def verify_fit(event, key, columns):
  with (ref / (key + ".csv")).open() as stream:
    expected = {r["field"]:float(r["value"]) for r in csv.DictReader(stream)}
  kind = key.split("_")[0]
  assert event["result_type"] == kind.capitalize() + "RegressionResult"
  r = event["data"]
  assert r["estimator"] == kind and r["outcome"] == "y" and r["include_intercept"]
  assert r["predictors"] == columns and r["observation_count"] == 4281
  assert r["sample"] == {"dropped_observations": 1293, "total_observations": 5574}
  selected = [c for c in columns if abs(expected["screen_"+c]) > 1e-12]
  assert r["selected_predictors"] == selected and r["selection_threshold"] == 1e-12
  if kind == "ridge":
    assert r["solver"] == "jacobi_svd" and r["sweeps"] is None
  else:
    assert r["solver"] == "cyclic_coordinate_descent" and r["kkt_error"] <= 1e-12
  actual = dict(n=r["observation_count"], alpha=r["alpha"], l1=r["l1_penalty"],
                l2=r["l2_penalty"], objective=r["penalized_objective"], selected=len(selected),
                screen_intercept=r["penalized_intercept"], rss=r["rss"], r_squared=r["r_squared"])
  actual.update({"screen_"+k:v for k,v in zip(columns, r["penalized_slopes"], strict=True)})
  coefficients = r["coefficients"]
  if kind == "postlasso":
    assert r["covariance"] == "robust" and r["inference"] == "fixed_selected_design_only"
    assert [c["name"] for c in coefficients] == ["intercept", *selected]
    actual.update(df=r["residual_df"], root_mse=r["root_mse"], adjusted=r["adjusted_r_squared"])
    for c in coefficients:
      for short, field in [("coef","value"),("se","standard_error"),("t","statistic"),("p","p_value")]:
        actual[short + "_" + c["name"]] = c[field]
    matrix = r["covariance_matrix"]
    assert len(matrix) == len(coefficients) and all(len(row) == len(matrix) for row in matrix)
    for i, v in enumerate(v for row in matrix for v in row):
      actual[f"V{i+1}"] = v
  else:
    assert r["covariance_matrix"] is None and r["inference"] is None
    assert [c["name"] for c in coefficients] == ["intercept", *columns]
    for c in coefficients:
      assert actual["screen_"+c["name"]] == c["value"] and c["standard_error"] is None
  assert expected.keys() == actual.keys()
  for name, value in actual.items():
    close(value, expected[name], f"{key}.{name}")


with (run / "regularized_predictions.csv").open() as stream, (ref / "rows.csv").open() as source:
  actual_rows, expected_rows = csv.DictReader(stream), csv.DictReader(source)
  assert sorted(actual_rows.fieldnames) == sorted(expected_rows.fieldnames)
  names = expected_rows.fieldnames[2:19]
  for i, model in enumerate(models):
    columns = names.copy()
    if i >= 4:
      columns[12] = "age10"
    key = ["lasso", "ridge", "elasticnet", "postlasso"][i % 4] + ("_years" if i < 4 else "_decades")
    verify_fit(model, key, columns)
  for n, (actual, expected) in enumerate(zip(actual_rows, expected_rows, strict=True),1):
    assert actual["source_position"] == expected["source_position"]
    for j, (field, value) in enumerate(expected.items()):
      if not value:
        assert not actual[field], (n,field,actual[field])
      else:
        close(actual[field], value, (n,field), "input" if j < 20 else "prediction")
  assert n == 5574 and counts["prediction"] == 8*(5574+4281)
print("Compared", counts)
print("Largest absolute errors", maximum)
