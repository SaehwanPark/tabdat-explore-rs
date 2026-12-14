"""Check eight panel profiles against independent R fits and matrix calculations."""
import csv
import json
import math
from pathlib import Path
import sys


def read(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def verify(events, report, ref):
  largest = tail_max = 0.0
  count = 0

  def check(name, value, expected):
    nonlocal largest, count, tail_max
    a, b = float(value), float(expected)
    assert math.isfinite(a) and math.isfinite(b), (name, value, expected)
    if name.endswith("p_value"):
      err = abs(a - b) / max(1e-300, abs(b))
      assert err < 1e-8, (name, a, b, err)
      tail_max = max(tail_max, err)
    else:
      err = abs(a - b) / max(1, abs(b))
      assert err < 1e-10, (name, a, b, err)
      largest = max(largest, err)
    count += 1

  expected = read(ref / "profiles.csv")
  total = len(expected)
  used = [i for i, row in enumerate(expected) if row["lnexp12m"]]
  n = len(used)
  g = len({expected[i]["commune"] for i in used})
  assert (total, n, g) in [(180, 179, 16), (5999, 5006, 194)]
  lines = [json.loads(line) for line in events.read_text().splitlines()]
  assert len(lines) == 60 and all("error" not in v for v in lines)
  stream = iter(lines[3:-1])

  def take(kind):
    line = next(stream)
    assert line["result_type"] == kind, (kind, line["result_type"])
    return line["data"]

  cases = {}
  be = "BetweenEffectsResult"
  fe = "FixedEffectsResult"
  gls = "UnbalancedRandomEffectsGlsResult"
  ml = "UnbalancedRandomEffectsMlResult"
  cluster = "cluster(commune)"
  for tag, kind, cov, df in [
      ("between", be, "model_based_between", g - 7),
      ("hc1", be, "hc1_between_unit_means", g - 7),
      ("withinfit", fe, "nonrobust", n - g - 6),
      ("swar", gls, "nonrobust", None),
      ("swarunit", gls, cluster, None),
      ("equal", gls, "nonrobust", None),
      ("ml", ml, "observed_information", None),
      ("mlunit", ml, cluster, None),
  ]:
    data = take(kind)
    assert data["observation_count"] == n and data["group_count"] == g
    assert data["covariance"] == cov
    assert data["reference_distribution"] == ("student_t" if df else "normal")
    assert data["sample"]["total_observations"] == total
    assert data["sample"]["dropped_observations"] == total - n
    if kind == be:
      assert data["sample"]["retained_indices"] == used
    if kind == gls:
      method = "equal_group_between" if tag == "equal" else "unbalanced_swamy_arora"
      assert data["variance_component_method"] == method
    columns = ["lnhhexp", "age", "sex", "hhsize", "farm", "educ"]
    if kind == fe:
      params = data["normalized_level"]
      assert params["parameter_names"] == ["_cons", *columns]
      b = params["parameters"]
    else:
      params = data
      assert params["covariance_parameter_names"] == ["intercept", *columns]
      b = [c["value"] for c in data["coefficients"]]
    fit = dict(beta=b, covariance=params["covariance_matrix"])
    profile, difference = take("LincomResult"), take("LincomResult")
    joint, unit = take("TestResult"), take("TestResult")
    for c in profile, difference:
      assert c["ci_level"] == 95 and c["df_residual"] == df
    for test, q in [(joint, 2), (unit, 1)]:
      assert test["df"] == q and test["is_chi2"] == (df is None)
      assert test["df_residual"] == df and len(test["constraints"]) == q
    cases[tag] = dict(fit=fit, profile=profile, difference=difference, joint=joint, unit=unit)
    take("PredictionResult")
    take("PredictionResult")
  assert next(stream, None) is None
  entries = read(ref / "reference.csv")
  assert len(entries) == len({(v["case"], v["path"]) for v in entries}) == 8 * 72
  for row in entries:
    value = cases[row["case"]]
    for k in row["path"].split("/"):
      value = value[int(k)] if k.isdigit() else value[k]
    check(row["case"] + "/" + row["path"], value, row["expected"])
  for i, (row, truth) in enumerate(zip(read(report), expected, strict=True), 1):
    assert list(row) == list(truth) and len(row) == 41
    for field in list(row)[:9]:
      if truth[field]:
        assert float(row[field]) == float(truth[field]), (field, i, row[field], truth[field])
      else:
        assert row[field] == "" and field == "lnexp12m"
    for field in list(row)[9:]:
      check(f"{field}[{i}]", row[field], truth[field])
  assert count == 576 + 32 * total
  print(f"{count} R checks on {total} rows, max scaled error {largest:.3g}, "
        f"max relative p error {tail_max:.3g}")


if __name__ == "__main__":
  verify(*map(Path, sys.argv[1:]))
