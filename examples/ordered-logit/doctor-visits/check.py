"""Audit the ordered-logit score diagnostic on the published doctor-visit data."""
import csv
import hashlib
import json
import math
from pathlib import Path
import sys


work = Path(sys.argv[1])
source = (work / "racd3.asc").read_bytes()
assert hashlib.sha256(source).hexdigest() == (
  "345fa4de49f26737691f04364d1bb149b7f9b4f0988a7f692410bf9daa0ec553"
)
original = [line.split() for line in source.splitlines()]
assert len(original) == 5190 and all(len(row) == 19 for row in original)


def read_csv(name):
  with (work / name).open(newline="") as stream:
    return list(csv.DictReader(stream))


results = [json.loads(line) for line in (work / "score.jsonl").read_text().splitlines()]
assert all(record["schema_version"] == 1 and "error" not in record for record in results)
fit, = [record["data"] for record in results if record["result_type"] == "OrdinalLogitResult"]
test, = [record["data"] for record in results if record["result_type"] == "ProportionalOddsTestResult"]
reference, = read_csv("score.csv")

assert fit["category_counts"] == [4141, 782, 267]
assert fit["sample"]["total_observations"] == fit["observation_count"] == test["observation_count"] == 5190
assert fit["sample"]["retained_indices"] == list(range(5190)) and fit["sample"]["dropped_observations"] == 0
assert fit["category_levels"] == test["category_levels"] == [0, 1, 2]
assert fit["predictors"] == test["predictors"]
assert test["outcome"] == "visits_ordered" and test["estimator"] == "ologit"
assert test["test"] == "rao_score_test" and test["null"] == "equal_slopes_across_cutpoints"
assert test["information"] == "expected_conditional_on_retained_design"
assert test["reference_distribution"] == "asymptotic_chi_square"
assert test["degrees_of_freedom"] == int(reference["degrees_of_freedom"]) == 12
assert test["max_abs_restricted_score"] < 1e-8
assert round(fit["likelihood_ratio"], 4) == 734.2971

maxima = {}


def compare(key, value, expected, tolerance):
  distance = abs(float(value) - float(expected))
  assert math.isfinite(distance) and distance <= tolerance, (key, value, expected)
  maxima[key] = max(maxima.get(key, 0.0), distance)


compare("score", test["statistic"], reference["statistic"], 1e-8)
compare("score_p_value", test["p_value"], reference["p_value"], 1e-9 * float(reference["p_value"]))
for name in ("log_likelihood", "likelihood_ratio"):
  compare(name, fit[name], reference[name], 1e-8)

native = read_csv("doctor_visits_predictions.csv")
reference_predictions = read_csv("predictions.csv")
probabilities = ("no_visits", "one_visit", "two_or_more_visits")
for i, (raw, observed, expected) in enumerate(zip(original, native, reference_predictions, strict=True), 1):
  assert int(observed["source_row"]) == int(expected["source_row"]) == i
  assert int(observed["visits"]) == float(raw[12])
  assert int(observed["visits_ordered"]) == min(float(raw[12]), 2)
  for j, name in enumerate(fit["predictors"]):
    assert float(observed[name]) == float(raw[j])
  for name in probabilities:
    compare("probability", observed[name], expected[name], 1e-9)
  assert abs(sum(float(observed[name]) for name in probabilities) - 1.0) < 1e-14

print("Verified the 12-df score test, all 5,190 source rows and 15,570 probabilities.")
for name, value in maxima.items():
  print(f"{name}: maximum absolute difference {value:.3g}")
