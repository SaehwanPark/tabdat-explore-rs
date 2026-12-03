"""Audit the income perturbation and beach/pier refit in the author program."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import struct
import sys


work = Path(sys.argv[1])
source = (work / "Nldata.asc").read_bytes()
author = (work / "mma15p1mnl.txt").read_bytes()
assert hashlib.sha256(source).hexdigest() == (
  "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22"
)
assert hashlib.sha256(author).hexdigest() == (
  "f1a9f8edaf0cac9359cfedfd262bc640a79132abfb5194c4b799dc0c8e628247"
)
tokens = source.split()
assert len(tokens) == 1182 * 16


def read_csv(name):
  with (work / name).open(newline="") as stream:
    return list(csv.DictReader(stream))


def float32(value):
  return struct.unpack("<f", struct.pack("<f", float(value)))[0]


maxima = {}


def compare(key, actual, expected, tolerance):
  difference = abs(float(actual) - float(expected))
  assert math.isfinite(difference) and difference <= tolerance, (key, actual, expected)
  maxima[key] = max(maxima.get(key, 0.0), difference)


results = [json.loads(line) for line in (work / "income_forward.jsonl").read_text().splitlines()]
assert all(record["schema_version"] == 1 and "error" not in record for record in results)
fit, reduced = [record["data"] for record in results if record["result_type"] == "MultinomialLogitResult"]
assert fit["observation_count"] == 1182 and fit["category_counts"] == [134, 178, 418, 452]
assert fit["base_outcome"] == 1 and fit["predictors"] == ["ydiv1000"]
assert reduced["observation_count"] == 312 and reduced["category_counts"] == [134, 178]
assert reduced["base_outcome"] == 2 and reduced["predictors"] == ["income_after"]
assert [m["sample"]["dropped_observations"] for m in (fit, reduced)] == [0, 0]

observed_rows = read_csv("fishing_forward_rows.csv")
reference_rows = read_csv("R_forward_rows.csv")
assert len(observed_rows) == len(reference_rows) == 4728
for i, (observed, expected) in enumerate(zip(observed_rows, reference_rows, strict=True)):
  person, mode = divmod(i, 4)
  assert int(observed["source_row"]) == int(expected["source_row"]) == person + 1
  assert int(observed["category"]) == int(expected["category"]) == mode + 1
  assert float(observed["mode"]) == float(expected["mode"]) == float(tokens[person * 16])
  x = float32(float32(tokens[person * 16 + 15]) / 1000)
  assert float(observed["income_before"]) == float32(expected["income_before"]) == x
  assert float(observed["income_after"]) == float32(expected["income_after"]) == float32(x + 0.0001)
  for name in ("p_old", "p_new"):
    compare("probability", observed[name], expected[name], 2e-10)
  shifted = float32(10000 * (float32(observed["p_new"]) - float32(observed["p_old"])))
  assert float(observed["difference"]) == float32(expected["difference"]) == shifted

log = author.decode("ascii")
summary_section = log.split(". sum dp1dy dp2dy dp3dy dp4dy", 1)[1].split(". * ASIDE:", 1)[0]
printed = re.findall(r"^\s*dp([1-4])dy\s+\|\s+(\d+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s*$",
                     summary_section, re.MULTILINE)
assert len(printed) == 4
different = {}
for category, (actual, expected, history) in enumerate(zip(
    read_csv("fishing_forward_summary.csv"), read_csv("R_forward_summary.csv"), printed, strict=True), 1):
  assert int(actual["category"]) == int(expected["category"]) == int(history[0]) == category
  assert int(actual["count"]) == int(expected["count"]) == int(history[1]) == 1182
  for name, printed_cell in zip(("mean", "std_dev", "minimum", "maximum"), history[2:], strict=True):
    compare("summary", actual[name], expected[name], 1e-12)
    last_unit = float(Decimal(1).scaleb(Decimal(printed_cell).as_tuple().exponent))
    if abs(float(actual[name]) - float(printed_cell)) > 0.500001 * last_unit:
      different[category, name] = abs(float(actual[name]) - float(printed_cell))
assert set(different) == {(2, "mean"), (2, "std_dev")}, different

reduced_reference, = read_csv("R_forward_reduced.csv")
for name in ("log_likelihood", "likelihood_ratio"):
  compare("reduced_" + name, reduced[name], reduced_reference[name], 1e-9)
assert [(term["category"], term["name"]) for term in reduced["coefficients"]] == [
  (1, "intercept"), (1, "income_after")
]
for name, term in zip(("intercept", "slope"), reduced["coefficients"], strict=True):
  compare("reduced_coefficient", term["value"], reduced_reference[name], 1e-9)
  compare("reduced_standard_error", term["standard_error"], reduced_reference[name + "_se"], 1e-9)
historical_reduced = log.split(". * ASIDE: Binary logit will differ a little from MNL", 1)[1]
historical_reduced = historical_reduced.split("CONDITIONAL LOGIT: ALTERNATIVE-SPECIFIC REGRESSOR", 1)[0]
reduced_se_differences = {}
for label, term in zip(("_cons", "ydiv1000"), reduced["coefficients"], strict=True):
  printed_value, printed_se = re.search(
    rf"^\s*{label}\s+\|\s+(\S+)\s+(\S+)", historical_reduced, re.MULTILINE).groups()
  compare("historical_reduced_coefficient", term["value"], printed_value, 5e-8)
  se_difference = abs(term["standard_error"] - float(printed_se))
  if se_difference > 5e-8:
    reduced_se_differences[label] = se_difference
assert set(reduced_se_differences) == {"_cons"}

print("Verified 4,728 row/category differences, 9,456 probabilities, 20 summary cells and the 312-row refit.")
for name, maximum in maxima.items():
  print(f"{name}: maximum absolute difference {maximum:.3g}")
for (_, name), difference in different.items():
  print(f"Pier {name}: difference from the printed Stata log {difference:.3g}")
print(f"Reduced intercept SE: difference from the printed Stata log {reduced_se_differences['_cons']:.3g}")
