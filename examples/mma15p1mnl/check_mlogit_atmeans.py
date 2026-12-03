"""Audit the fishing-mode at-means display against R and the author log."""
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import sys


work = Path(sys.argv[1])
author_log = (work / "mma15p1mnl.txt").read_bytes()
assert hashlib.sha256(author_log).hexdigest() == (
  "f1a9f8edaf0cac9359cfedfd262bc640a79132abfb5194c4b799dc0c8e628247"
)
records = [json.loads(line) for line in (work / "mlogit.jsonl").read_text().splitlines()]
assert all(record["schema_version"] == 1 and "error" not in record for record in records)
value, = [record["data"] for record in records if record["result_type"] == "MultinomialEffectsAtMeansResult"]
assert value["observation_count"] == 1182 and value["predictors"] == ["ydiv1000"]
assert value["base_outcome"] == 1 and value["category_levels"] == [1, 2, 3, 4]
assert value["estimator"] == "mlogit" and value["effect"] == "continuous_predictor_column_derivative_at_means"
assert value["sample"] == "retained_estimation_design"
assert value["uncertainty"] == "conditional_on_predictor_means_delta_method"
assert value["covariance"] == "model_based_joint_fisher_information" and value["covariance_correction"] == 1
assert value["confidence_level"] == 95.0 and value["reference_distribution"] == "asymptotic_standard_normal"
assert abs(sum(value["probabilities_at_means"]) - 1) < 1e-14
assert abs(sum(estimate["value"] for estimate in value["effects"])) < 1e-14
mean, = value["predictor_means"]
with (work / "R_atmeans.csv").open(newline="") as stream:
  reference = list(csv.DictReader(stream))

maximum = {}


def check(name, actual, expected, tolerance):
  delta = abs(actual - float(expected))
  assert math.isfinite(actual) and delta <= tolerance, (name, actual, expected)
  maximum[name] = max(maximum.get(name, 0.0), delta)


section = author_log.decode("ascii").split(". *** (1B) Calculate the marginal effects", 1)[1]
section = section.split(". * Better is to evaluate marginal effect", 1)[0]
historical_probabilities = re.findall(r"^\s*=\s+(\.\d+)\s*$", section, re.MULTILINE)
historical_effects = re.findall(r"^\s*ydiv1000\s+\|\s+(\S+)\s+(\S+)", section, re.MULTILINE)
assert len(historical_probabilities) == len(historical_effects) == len(reference) == 4
for category, (effect, probability, expected, printed_p, printed_effect) in enumerate(
    zip(value["effects"], value["probabilities_at_means"], reference,
        historical_probabilities, historical_effects, strict=True), 1):
  assert effect["category"] == int(expected["category"]) == category
  assert effect["name"] == "ydiv1000"
  check("mean", mean, expected["income_mean"], 1e-12)
  check("probability", probability, expected["probability_at_means"], 1e-10)
  for name in ("value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper"):
    tolerance = 1e-9 * float(expected[name]) if name == "p_value" else 1e-9
    check(name, effect[name], expected[name], tolerance)
  check("historical_probability", probability, printed_p, 5e-9)
  check("historical_derivative", effect["value"], printed_effect[0], 5e-8)
  check("historical_standard_error", effect["standard_error"], printed_effect[1], 5e-6)

print("Verified the mean income, four category probabilities and 24 delta quantities.")
for name, difference in maximum.items():
  print(f"{name}: maximum absolute difference {difference:.3g}")
