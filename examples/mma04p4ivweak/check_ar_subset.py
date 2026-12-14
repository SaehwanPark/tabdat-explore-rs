"""Check the DATA66 subset AR run against source positions and base R."""

import csv
import json
import math

if not __debug__:
  raise SystemExit("Run without -O to enable checks")


def read_csv(name):
  with open(name, newline="", encoding="utf-8") as f:
    return list(csv.DictReader(f))


data = read_csv("DATA66.csv")
selected = [i for i, row in enumerate(data, 1) if row["nlsflt"] == "1"]
positions = read_csv("school_ar_candidates.csv")
assert len(data) == 5225 and len(selected) == 5139
assert [int(row["source_position"]) for row in positions] == selected
# The converter emits exactly the model columns and the sample filter.
retained = [i for i, pos in enumerate(selected) if all(data[pos - 1].values())]
assert len(retained) == 3010
for i in retained:
  row = data[selected[i] - 1]
  assert float(row["grade76"]) + float(row["exp76"]) == float(row["age76"]) - 6

with open("results.jsonl", encoding="utf-8") as f:
  records = [json.loads(line) for line in f]
assert [r["result_type"] for r in records] == (
  ["LoadResult", "SqlCreateResult", "RegressionResult", "FirstStageResult",
   "ProjectedAndersonRubinConfidenceSet"]
  + ["SubsetAndersonRubinResult"] * 5
  + ["SubsetAndersonRubinConfidenceSet"] * 4
  + ["KeepResult", "ExportResult"]
)
fit, first, projection = [r["data"] for r in records[2:5]]
assert fit["sample"] == {"total_observations": 5139, "dropped_observations": 2129}
assert fit["observation_count"] == first["observation_count"] == 3010
assert first["sample"]["retained_indices"] == retained
assert first["include_intercept"] and first["exogenous"] == list(data[0])[7:-1]
assert projection["coefficient"] == "grade76" and projection["shape"] == "bounded"
old, = projection["intervals"]
assert abs(old["lower"] + 0.01438755244) < 1e-9
assert abs(old["upper"] - 0.50285323590) < 1e-9

grade, exp, square = endog = ["grade76", "exp76", "expsq76"]
cases = [
  ([grade], [0.1]), ([exp], [0.04]),
  ([grade, exp], [0.1, 0.04]), ([exp, grade], [0.04, 0.1]),
  ([grade, square], [0.1, -0.001]),
  ([grade], 95), ([grade], 90), ([grade], 99), ([exp], 95),
]
with open("reference.csv", encoding="utf-8", newline="") as f:
  reference = [list(map(float, line)) for line in csv.reader(f)]
assert len(reference) == len(cases) == 9
errors = []
for record, (names, value), expected in zip(records[5:-2], cases, reference):
  result = record["data"]
  assert result["tested_endogenous"] == names
  assert result["nuisance_endogenous"] == [x for x in endog if x not in names]
  assert result["excluded_instruments"] == ["col4", "age76", "agesq76"]
  assert result["observation_count"] == 3010
  assert result["auxiliary_parameter_count"] == 30
  assert result["auxiliary_residual_df"] == 2980
  assert result["degrees_of_freedom"] == len(names)
  assert result["reference_distribution"] == "asymptotic_chi_square_upper_bound"
  assert result["weak_iv_robust"] and result["covariance"] == "homoskedastic"
  if isinstance(value, list):
    assert result["null_values"] == value
    actual = [result["statistic"], result["p_value"]]
  else:
    assert result["confidence_level"] == value and result["shape"] == "bounded"
    assert result["all_real_conservative_fallback"] is False
    part, = result["intervals"]
    actual = [result["critical_chi_square"], part["lower"], part["upper"]]
  assert len(expected) == len(actual)
  for x, y in zip(actual, expected):
    assert math.isfinite(x) and math.isfinite(y)
    assert abs(x - y) <= 1e-9 * (1 + abs(y)), (names, value, x, y)
    errors.append(abs(x - y))
assert len(errors) == 22
print(f"{len(retained)} retained rows, {len(errors)} R checks, "
      f"largest absolute difference {max(errors):.3g}")
