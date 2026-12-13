"""Verify the named patents comparison after checking every native model against R."""
import argparse
from decimal import Decimal
import hashlib
import json
from pathlib import Path

from check_linear_panel import audit, close, rows

NAMES = ["linolspan", "linfe", "linre"]
ESTIMATORS = ["ols", "within_fixed_effects", "swamy_arora_random_effects_gls"]
COVARIANCE = ["cluster(id)", "model_based_within_fe_normalized_levels",
              "model_based_quasi_gls_rss_over_n_minus_k"]
LOG_SHA = "92f68c76063cf083217724f1b1b45cfaf8ae7a8c7ce0b4a1d5f62accd86dc208"


def compare(events, groups, reference):
  def select(name):
    return [r["data"] for r in events if r["result_type"] == name]

  table, = select("EstimateTableResult")
  models = table["models"]
  assert table["parameter_names"] == ["intercept", "logr"]
  assert [r["name"] for r in models] == NAMES
  assert select("EstimateStoreResult") == [
    dict(name=name, estimator=ESTIMATORS[i], stored_count=i+1) for i, name in enumerate(NAMES)
  ]
  pooled, = select("RegressionResult")
  fe, = select("FixedEffectsResult")
  re, = select("RandomEffectsResult")
  n, g = len(groups), len(set(groups))
  for i, fit in enumerate((pooled, fe, re)):
    r = models[i]
    assert r["outcome"] == "lpat" and r["predictors"] == ["logr"] and r["include_intercept"]
    assert r["estimator"] == ESTIMATORS[i] and r["covariance"] == COVARIANCE[i]
    assert r["sample"] == dict(retained_indices=list(range(n)), total_observations=n,
                               dropped_observations=0, cluster_groups=groups, weights=None)
    assert r["observation_count"] == n == fit["observation_count"]
    assert r["df_residual"] == [n-2, n-g-1, n-2][i]
    assert r["inference_degrees_of_freedom"] == [g-1, n-g-1, None][i]
    assert r["reference_distribution"] == ("asymptotic_standard_normal" if i == 2 else "student_t")
    assert r["covariance_parameter_names"] == table["parameter_names"]
    assert r["covariance_matrix"] == fit.get("normalized_level", fit)["covariance_matrix"]
    if i:
      convention = ["observation_weighted_zero_effects", "population_mean_intercept"][i-1]
      assert r["panel"] == dict(entity_variable="id", time_variable="year", group_count=g,
                                intercept_convention=convention)
      assert r["log_likelihood"] is None and r["r_squared"] is None and r["root_mse"] is None
    else:
      assert r["cluster_variable"] == "id" and r["cluster_count"] == g
    original = fit["coefficients"]
    if i == 1:
      original = [fit["common_intercept_statistics"], *original]
    for name, stored, actual in zip(table["parameter_names"], r["coefficients"], original, strict=True):
      assert stored["name"] == name
      for field in ("value", "standard_error", "statistic", "p_value"):
        assert stored[field] == actual[field], (r["name"], name, field)
  summary, = [r for r in select("TableResult") if r["headers"][0] == "estimate"]
  assert summary["headers"] == list(reference[0])
  assert len(summary["rows"]) == 3
  diagnostics = []
  for row, ref in zip(summary["rows"], reference, strict=True):
    values = dict(zip(summary["headers"], row, strict=True))
    for key, text in ref.items():
      if not text:
        assert values[key] is None, key
      elif key in ("estimate", "basis"):
        assert values[key] == text, key
      elif key in ("n", "rmse_df", "inference_df"):
        assert values[key] == int(text), key
      else:
        close(values[key], float(text), key)
    diagnostics.append(values)
  close(models[0]["log_likelihood"], diagnostics[0]["gaussian_profile_ll"], "pooled Gaussian LL")
  close(fe["within_r_squared"], diagnostics[1]["r_squared"], "within R2")
  close(fe["within_total_sum_of_squares"], diagnostics[1]["basis_ss"], "within total")
  return models, diagnostics


def printed(raw, models, diagnostics):
  assert hashlib.sha256(raw).hexdigest() == LOG_SHA
  block = raw.decode("latin1").split(". estimates table linolspan linfe linre,")[1].split("legend:")[0]
  lines = [line.split("|") for line in block.splitlines() if "|" in line]
  fields = ["n", "gaussian_profile_ll", "r_squared", "total_ss", "rss", "model_ss",
            "rmse", "inference_df"]
  assert [label.strip() for label, _ in lines] == [
    "Variable", "LOGR", "", "", "_cons", "", "", "N", "ll", "r2", "tss", "rss", "mss", "rmse", "df_r"
  ]
  assert all(len(line) == 39 for _, line in lines)
  assert lines[0][1].split() == NAMES
  count = blanks = 0
  for i, (_, line) in enumerate(lines[1:]):
    for j, model in enumerate(models):
      token = line[13*j:13*(j+1)].strip()
      if i < 6:
        key = ("value", "standard_error", "statistic")[i % 3]
        target = model["coefficients"][1-i//3][key]
      else:
        key = fields[i-6]
        # The log only prints TSS in the FE column, using overall variation.
        target = None if j == 0 and key == "total_ss" else diagnostics[j][key]
      if target is None:
        assert not token, (i, j, token)
        blanks += 1
        continue
      display = Decimal(token)
      half = Decimal("0.5").scaleb(display.as_tuple().exponent)
      assert abs(Decimal(str(target))-display) <= half, (i, j, target, token)
      count += 1
  assert (count, blanks) == (34, 8)
  print("34 historical printed cells and 8 blank positions verified")


def main():
  if not __debug__:
    raise RuntimeError("validation requires Python assertions")
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("work", type=Path)
  parser.add_argument("reference", type=Path)
  parser.add_argument("source", type=Path)
  parser.add_argument("log", type=Path)
  args = parser.parse_args()
  output = args.work/"result.jsonl"
  assert audit(args.work, args.reference, output, args.source) == (1730, 106, 24)
  events = [json.loads(line) for line in output.read_text().splitlines()]
  groups = [r["id"] for r in rows(args.work/"patents.csv")]
  models, diagnostics = compare(events, groups, rows(args.reference/"comparison.csv"))
  printed(args.log.read_bytes(), models, diagnostics)
  print("3 immutable reports, 1730 firm-years, 106 R fit/test values and 3 decomposition rows")


if __name__ == "__main__":
  main()
