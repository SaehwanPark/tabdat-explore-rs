"""Compare TabDat's ordered-logit report and predictions with the R benchmark."""
import csv
import json
import math
from pathlib import Path
import sys


work = Path(sys.argv[1])


def read_csv(name):
  with (work / name).open(newline="") as stream:
    return list(csv.DictReader(stream))


records = [json.loads(line) for line in (work / "ologit.jsonl").read_text().splitlines()]
assert all(record["schema_version"] == 1 and "error" not in record for record in records)
fit, = [record["data"] for record in records if record["result_type"] == "OrdinalLogitResult"]
assert sum(record["result_type"] == "PredictionResult" for record in records) == 4

expected_fit, = read_csv("fit.csv")
n = int(expected_fit["n"])
assert fit["estimator"] == "ologit" and fit["link"] == "logit"
assert fit["outcome"] == "satisfaction" and fit["observation_count"] == n == 1681
assert fit["category_levels"] == [1, 2, 3]
assert fit["category_counts"] == [int(expected_fit[key]) for key in ("low", "medium", "high")]
assert fit["covariance"] == "model_based_joint_observed_information"
assert fit["covariance_correction"] == 1.0 and fit["confidence_level"] == 95.0
assert fit["null_model"] == "cutpoints_only_estimated_category_shares"
assert fit["likelihood_ratio_df"] == int(expected_fit["lr_df"])
assert fit["sample"]["retained_indices"] == list(range(n))
assert fit["sample"]["total_observations"] == n
assert fit["sample"]["dropped_observations"] == 0
assert fit["converged"] and fit["max_abs_scaled_score"] <= 1e-10
assert fit["max_abs_scaled_newton_step"] <= 1e-10
assert [(cut["lower_category"], cut["upper_category"]) for cut in fit["cutpoints"]] == [(1, 2), (2, 3)]

maxima = {}


def close(quantity, actual, expected, tolerance=1e-9, relative=False):
  expected = float(expected)
  actual = float(actual)
  distance = abs(actual - expected)
  limit = tolerance * abs(expected) if relative else tolerance
  assert math.isfinite(actual) and distance <= limit, (quantity, actual, expected)
  maxima[quantity] = max(maxima.get(quantity, 0.0), distance)


for key in ("log_likelihood", "null_log_likelihood", "likelihood_ratio"):
  close(key, fit[key], expected_fit[key])
close("likelihood_ratio_p_value", fit["likelihood_ratio_p_value"], expected_fit["lr_p_value"], relative=True)
close("mcfadden_r_squared", fit["mcfadden_r_squared"],
      1.0 - float(expected_fit["log_likelihood"]) / float(expected_fit["null_log_likelihood"]))

estimates = fit["coefficients"] + fit["cutpoints"]
expected_estimates = read_csv("estimates.csv")
terms = [row["term"] for row in expected_estimates]
assert len(estimates) == len(terms) == 8
assert fit["predictors"] == terms[:6]
assert [estimate["name"] for estimate in estimates] == terms
for actual, expected in zip(estimates, expected_estimates, strict=True):
  for key, ref in (
      ("value", "estimate"), ("standard_error", "se"), ("statistic", "z"),
      ("p_value", "probability"), ("confidence_lower", "lower"), ("confidence_upper", "upper")):
    close(key, actual[key], expected[ref], relative=key == "p_value")

reference_covariance = read_csv("covariance.csv")
matrix = fit["covariance_matrix"]
assert len(matrix) == len(terms) and all(len(row) == len(terms) for row in matrix)
assert [(row["row_term"], row["column_term"]) for row in reference_covariance] == [
  (row, column) for row in terms for column in terms
]
for actual, expected in zip((value for row in matrix for value in row), reference_covariance, strict=True):
  close("covariance", actual, expected["value"])

native = read_csv("housing_predictions.csv")
design = read_csv("housing.csv")
expected_predictions = read_csv("predictions.csv")
assert len(native) == len(design) == len(expected_predictions) == n
probabilities = ("low", "medium", "high")
assert list(native[0]) == ["source_row", "satisfaction", *fit["predictors"], "index", *probabilities]
for i, (actual, source, expected) in enumerate(zip(native, design, expected_predictions, strict=True), 1):
  assert int(actual["source_row"]) == int(source["source_row"]) == int(expected["source_row"]) == i
  for key in ("satisfaction", *fit["predictors"]):
    assert float(actual[key]) == float(source[key])
  for key in ("index", *probabilities):
    close("index" if key == "index" else "probability", actual[key], expected[key], tolerance=1e-10)
  assert all(0.0 <= float(actual[key]) <= 1.0 for key in probabilities)
  assert abs(sum(float(actual[key]) for key in probabilities) - 1.0) < 1e-14

effect_reports = [record["data"] for record in records
                  if record["result_type"] == "OrdinalLogitMarginalEffectsResult"]
assert [report["effect"] for report in effect_reports] == ["continuous_derivative", "discrete_change_0_to_1"]
assert [report["discrete_predictor"] for report in effect_reports] == [None, "ContHigh"]
reference_effects = read_csv("effects.csv")
assert len(reference_effects) == 21
native_effects = []
for report in effect_reports:
  assert report["observation_count"] == n and report["category_levels"] == [1, 2, 3]
  assert report["sample"] == "retained_estimation_design"
  assert report["uncertainty"] == "conditional_on_observed_design_delta_method"
  assert report["covariance"] == fit["covariance"]
  assert report["reference_distribution"] == "asymptotic_standard_normal"
  assert report["confidence_level"] == 95.0 and report["covariance_correction"] == 1.0
  for predictor in {effect["predictor"] for effect in report["effects"]}:
    selected = [effect for effect in report["effects"] if effect["predictor"] == predictor]
    assert [effect["category"] for effect in selected] == [1, 2, 3]
    assert abs(sum(effect["value"] for effect in selected)) < 1e-14
  native_effects.extend((report["effect"], effect) for effect in report["effects"])
for (kind, actual), expected in zip(native_effects, reference_effects, strict=True):
  assert (kind, actual["category"], actual["predictor"]) == (
    expected["effect"], int(expected["category"]), expected["predictor"]
  )
  for key in ("value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper"):
    tolerance = 2e-8 if key in ("statistic", "p_value") else 1e-10
    close("effect_" + key, actual[key], expected[key], tolerance, relative=key == "p_value")

print(f"Verified 117 fit and 126 effect quantities, {n} ordered rows and {4 * n} predictions.")
for quantity, maximum in sorted(maxima.items()):
  print(f"{quantity}: maximum absolute difference {maximum:.3g}")
