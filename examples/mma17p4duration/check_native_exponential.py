"""Compare streg with R survreg and the separately executable event-offset fit."""
import json
import math
from pathlib import Path
import sys

from check_reference import close, rows


def result(filename, kind):
  events = [json.loads(s) for s in Path(filename).read_text().splitlines()]
  assert all(e.get("error") is None for e in events)
  models = [e["data"] for e in events if e["result_type"] == kind]
  assert len(models) == 1
  return models[0]


def lookup(obj, pointer):
  for key in pointer.strip("/").split("/"):
    obj = obj[int(key)] if isinstance(obj, list) else obj[key]
  return obj


ref = Path(sys.argv[1])
fit = result("duration.json", "ExponentialResult")
offset = result("native.json", "PoissonResult")
names = (ref/"parameter_names.txt").read_text().splitlines()
source = rows("duration.csv")
expected = rows(ref/"predictions.csv")
original = rows(ref/"source_hex.csv")
points = rows("exponential_points.csv")
n = len(source)
assert n > 41 and len(expected) == len(original) == len(points) == n
assert fit["estimator"] == "streg_exponential" and fit["robust"]
assert fit["time_variable"] == "spell" and fit["failure_variable"] == "censor1"
assert fit["sample"] == offset["sample"]
assert fit["sample"]["retained_indices"] == list(range(n))
assert fit["covariance_parameter_names"] == names == [c["name"] for c in fit["coefficients"]]
assert fit["predictors"] == names[1:] and len(names) == 41
assert fit["covariance"] == "robust_score_sandwich"
assert fit["covariance_correction"] == n/(n-1)
assert fit["likelihood_ratio_p_value"] is None
assert fit["reference_distribution"] == "asymptotic_standard_normal"
assert "shape" not in fit and "pearson_chi_square" not in fit
assert fit["failure_count"] == sum(int(x["censor1"]) for x in source)
assert fit["censored_count"] == n-fit["failure_count"]
adjustment = math.fsum(math.log(float(x["spell"])) for x in source if x["censor1"] == "1")
close(fit["log_likelihood"]+adjustment, fit["normalized_log_likelihood"])
close(fit["null_log_likelihood"]+adjustment, fit["null_normalized_log_likelihood"])
offset["duration_density_log_likelihood"] = offset["log_likelihood"]-adjustment

# Reference pointers use the normalized likelihood as the primary field
# in the earlier offset example. streg makes the density value primary.
aliases = {
  "/count_sum": "/failure_count",
  "/log_likelihood": "/normalized_log_likelihood",
  "/duration_density_log_likelihood": "/log_likelihood",
  "/null_log_likelihood": "/null_normalized_log_likelihood",
}
gates = rows(ref/"reference.csv")
assert len(gates) == 1936
errors = []
for gate in gates:
  path = gate["path"]
  x = lookup(fit, aliases.get(path, path))
  y = float(gate["value"])
  close(x, y, path.endswith("/p_value"))
  close(x, lookup(offset, path), path.endswith("/p_value"))
  errors.append(abs(x-y)/(1+abs(y)))

assert set(points[0]) == (set(expected[0])-{
    "log_spell", "log_cumulative_hazard", "ui0_cumulative_hazard", "ui1_cumulative_hazard"}) | {"log_hazard"}
for raw, hexes, pred, target in zip(source, original, points, expected, strict=True):
  assert len(hexes) == 44
  for name, cell in hexes.items():
    assert float.fromhex(cell) == float(raw[name]) == float(pred[name])
  for name, cell in pred.items():
    x = float(cell)
    y = math.log(float(target["hazard"])) if name == "log_hazard" else float(target[name])
    close(x, y, y > 0 and ("hazard" in name or "survival" in name or name == "mean_net_duration"))
    errors.append(abs(x-y)/(1+abs(y)))

for ui in ("0", "1"):
  group = [x for x in points if float(x["ui"]) == float(ui)]
  assert group and abs(math.fsum(float(x["event_score_residual"]) for x in group)) < 1e-8
print(n, "spells,", len(gates), "fit checks against R and offset,", len(points[0])*n, "export cells")
print("Maximum scaled R error", max(errors))
