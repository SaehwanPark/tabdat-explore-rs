"""Cross-check nine conditional fits, restrictions and every current row against R."""
import json
import math
from pathlib import Path
import sys

from check_sandwich import TAGS, read


def compare(events, report, ref):
  checks = 0
  maximum = tail_max = 0.0

  def check(key, observed, expected):
    nonlocal checks, maximum, tail_max
    x, y = float(observed), float(expected)
    assert math.isfinite(x) and math.isfinite(y), (key, x, y)
    err = abs(x - y)
    if key.endswith("p_value"):
      scaled = err / max(1e-300, abs(y))
      assert scaled < 1e-8, (key, x, y, scaled)
      tail_max = max(tail_max, scaled)
    else:
      scaled = err / max(1, abs(y))
      assert scaled < 1e-10, (key, x, y, scaled)
      maximum = max(maximum, scaled)
    checks += 1

  actual = read(report)
  expected = read(ref / "profiles.csv")
  n = len(expected)
  assert n in (240, 5999)
  used = sum(bool(row["lnmed"]) for row in expected)
  groups = len({row["commune"] for row in expected if row["lnmed"]})
  assert (used, groups) == ((5006, 194) if n == 5999 else (229, 24))
  lines = [json.loads(line) for line in events.read_text().splitlines()]
  assert len(lines) == 55 and all("error" not in line for line in lines)
  stream = iter(lines[3:-1])

  def take(kind):
    line = next(stream)
    assert line["result_type"] == kind, (line["result_type"], kind)
    return line["data"]

  names = ["intercept", "lntotal", "farm", "hhsize"]
  cases = {}
  for percent in [25, 50, 75]:
    for mode, tag in TAGS.items():
      fit = take("QuantileRegressionResult")
      assert fit["covariance"] == tag and fit["quantile"] == percent / 100
      assert fit["include_intercept"] and fit["observation_count"] == used
      assert fit["sample"] == {"total_observations": n, "dropped_observations": n - used}
      assert fit["covariance_parameter_names"] == names
      assert [v["name"] for v in fit["coefficients"]] == names
      assert fit["reference_distribution"] == "asymptotic_standard_normal"
      assert fit["relative_duality_gap"] <= 1e-8 and fit["max_score_violation"] <= 1e-7
      if mode == "cluster":
        assert fit["sandwich"]["cluster_variable"] == "commune"
        assert fit["sandwich"]["cluster_count"] == groups
      profile, difference = take("LincomResult"), take("LincomResult")
      joint, unit = take("TestResult"), take("TestResult")
      for c in profile, difference:
        assert c["ci_level"] == 95 and c["df_residual"] is None
      for test, df in [(joint, 2), (unit, 1)]:
        assert test["df"] == df and test["is_chi2"] and test["df_residual"] is None
        assert len(test["constraints"]) == df
      cases[f"q{percent}_{mode}"] = dict(fit=fit, profile=profile, difference=difference,
                                         joint=joint, unit=unit)
    take("PredictionResult")
    take("PredictionResult")
  assert next(stream, None) is None
  table = read(ref / "reference.csv")
  assert len(table) == len({(v["case"], v["path"]) for v in table}) == 9 * 36
  for entry in table:
    value = cases[entry["case"]]
    for k in entry["path"].split("/"):
      value = value[int(k)] if k.isdigit() else value[k]
    check(entry["case"] + "/" + entry["path"], value, entry["expected"])

  assert len(actual) == n
  source = ["source_row", "commune", "lntotal", "lnmed", "farm", "hhsize"]
  for i, (row, truth) in enumerate(zip(actual, expected, strict=True), 1):
    assert list(row) == list(truth) and len(row) == 18
    assert int(row["source_row"]) == i
    for key in source:
      if truth[key]:
        assert float(row[key]) == float(truth[key]), (key, i, row[key], truth[key])
      else:
        assert row[key] == "" and key == "lnmed"
    for key in list(row)[6:]:
      check(f"{key}[{i}]", row[key], truth[key])
  assert checks == 324 + 12 * n
  print(f"{checks} R checks on {n} rows, max scaled error {maximum:.3g}, "
        f"max relative p error {tail_max:.3g}")


if __name__ == "__main__":
  compare(*map(Path, sys.argv[1:]))
