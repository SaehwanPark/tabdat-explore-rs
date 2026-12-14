"""Audit MOM unit-clustered comparisons against the three independent R references."""

import csv
import json
import math
import sys
from pathlib import Path

if not __debug__:
  raise SystemExit("Run without -O to enable checks")

work, refs = map(Path, sys.argv[1:])
errors = []


def rows(path):
  with path.open(encoding="utf-8", newline="") as f:
    return list(csv.DictReader(f))


def compare(x, y):
  x, y = float(x), float(y)
  err = abs(x - y) / max(1, abs(y))
  assert math.isfinite(x) and math.isfinite(y) and err <= 1e-9, (x, y)
  errors.append(err)


with (work / "results.jsonl").open(encoding="utf-8") as f:
  events = [json.loads(line) for line in f]
assert events[-1]["result_type"] == "EstimateTableResult"
models = events[-1]["data"]["models"]
assert [m["name"] for m in models] == ["classical", "within", "gls", "ml"]
classic, within, gls, ml = models
fits = [e["data"] for e in events if e["result_type"] in
        ("FixedEffectsResult", "RandomEffectsResult")]
assert len(fits) == len(models) == 4
assert "linear_cluster" not in classic["panel"]
assert classic["covariance_parameter_names"] == ["intercept", "lnwg"]
assert classic["inference_degrees_of_freedom"] == 4787
assert classic["coefficients"][1]["value"] == within["coefficients"][0]["value"]
assert within["covariance_parameter_names"] == ["lnwg"]
assert not within["include_intercept"] and within["reference_distribution"] == "student_t"
assert within["inference_degrees_of_freedom"] == 531 and within["df_residual"] == 4787

# Compare the original partition by identifier, independent of the key encoding.
sources = rows(work / "MOM.csv")
assert len(sources) == 5320
ids = [int(float(r["id"])) for r in sources]
assert ids == [i for i in range(1, 533) for _ in range(10)]
for m in models:
  assert m["observation_count"] == m["sample"]["total_observations"] == 5320
  assert m["sample"]["retained_indices"] == list(range(5320))
  groups = m["sample"]["cluster_groups"]
  assert len(groups) == 5320 and len(set(groups)) == len(set(zip(ids, groups))) == 532
  assert m["panel"]["group_count"] == 532 and m["sample"]["weights"] is None

for m, original, multiplier in zip(models[1:], fits[1:],
                                   [532/531, 532/531 * 5319/5318, 532/531]):
  assert m["cluster_variable"] == "id" and m["cluster_count"] == 532
  c = m["panel"]["linear_cluster"]
  compare(c["finite_sample_multiplier"], multiplier)
  compare(c["finite_sample_multiplier"], original["cluster"]["finite_sample_multiplier"])
  assert m["covariance_matrix"] == original["covariance_matrix"]
  assert len(m["coefficients"]) == len(original["coefficients"])
  for saved, current in zip(m["coefficients"], original["coefficients"]):
    for key in ("name", "value", "standard_error", "statistic", "p_value"):
      assert saved[key] == current[key]

fe = {(r["section"], r["quantity"]): float(r["value"])
      for r in rows(refs / "fe/reference.csv") if r["covariance"] == "cluster(id)"}
for key in ("value", "standard_error", "statistic", "p_value"):
  compare(within["coefficients"][0][key], fe["coefficient", key])
compare(within["covariance_matrix"][0][0], fe["covariance", "value"])
compare(within["panel"]["linear_cluster"]["normalized_fe_intercept"], fe["fit", "common_intercept"])
for key, field in [("r_squared", "within_r_squared"), ("root_mse", "root_mse"),
                   ("total_sum_of_squares", "within_total_sum_of_squares"),
                   ("residual_sum_of_squares", "residual_sum_of_squares")]:
  compare(within["linear_panel_statistics"][key], fe["fit", field])
for m in (gls, ml):
  assert m["covariance_parameter_names"] == ["intercept", "lnwg"] and m["include_intercept"]
  assert m["reference_distribution"] == "asymptotic_standard_normal"
  assert m["inference_degrees_of_freedom"] is None
  assert "normalized_fe_intercept" not in m["panel"]["linear_cluster"]
  ref = {r["path"]: float(r["value"]) for r in rows(refs / m["name"] / "reference.csv")}
  prefix = "/gls" if m is ml else ""
  cov = "/gls/covariance/matrix" if m is ml else "/covariance_matrix"
  for i in range(2):
    for key in ("value", "standard_error", "statistic", "p_value"):
      compare(m["coefficients"][i][key], ref[f"{prefix}/coefficients/{i}/{key}"])
    for j in range(2):
      compare(m["covariance_matrix"][i][j], ref[f"{cov}/{i}/{j}"])
  if m is ml:
    for name in ("sigma_e", "sigma_u"):
      sd = m["linear_panel_statistics"][name]
      base = f"/ml/variance_component_inference/{name}_squared"
      estimate = math.sqrt(ref[f"{base}/estimate"])
      se = ref[f"{base}/standard_error"] / (2 * estimate)
      compare(sd["estimate"], estimate)
      compare(sd["standard_error"], se)
      compare(sd["estimate_se_ratio"], estimate / se)

predictions = rows(work / "clustered_hours.csv")
assert len(predictions) == len(sources)
for file, actual, expected in [
    ("fe/within_predictions.csv", "within_hours", "fe_cluster_xbu"),
    ("gls/predictions.csv", "gls_hours", "re_cluster_xb"),
    ("ml/mom_predictions.csv", "ml_hours", "population_xb")]:
  expected_rows = rows(refs / file)
  assert len(expected_rows) == len(sources)
  for row, source, reference in zip(predictions, sources, expected_rows):
    for key in ("source_row", "id", "year"):
      assert float(row[key]) == float(source[key]) == float(reference[key])
    compare(row[actual], reference[expected])
print(f"4 reports, 532 groups, {len(errors)} checks, maximum scaled error {max(errors):.3g}")
