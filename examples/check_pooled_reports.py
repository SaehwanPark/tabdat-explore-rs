"""Check named Chapter 23/24 snapshots against original fits, base R and author logs."""
import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path

LOGS = {
  "poispan": "92f68c76063cf083217724f1b1b45cfaf8ae7a8c7ce0b4a1d5f62accd86dc208",
  "poisclust": "b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e",
}
MODES = ("classical", "robust", "cluster")
KEYS = ("value", "standard_error", "statistic", "p_value")
COUNT_FIELDS = ("count_sum", "zero_count", "null_log_likelihood", "null_model",
                "mcfadden_r_squared")


def require(ok, context):
  if not ok:
    raise ValueError(context)


def audit_reports(rows, names, groups):
  def select(result):
    return [r["data"] for r in rows if r["result_type"] == result]

  require(all(r["schema_version"] == 1 and "error" not in r for r in rows), "script error")
  table, = select("EstimateTableResult")
  reports = table["models"]
  fits = select("PoissonResult")
  stores = select("EstimateStoreResult")
  require(len(reports) == len(fits) == len(stores) == 3, "three fitted and stored columns")
  require(table["parameter_names"] == fits[0]["covariance_parameter_names"], "term order")
  n = len(groups)
  g = len(set(groups))
  patents = names[-1] == "poispan"
  cluster = "id" if patents else "commune"
  covariance = ["model_based_poisson_information", "robust_sandwich_n_over_n_minus_1",
                "cluster_sandwich_g_over_g_minus_1"]
  for i, (report, fit, store) in enumerate(zip(reports, fits, stores, strict=True)):
    require(store == dict(name=names[i], estimator="poisson", stored_count=i+1)
            and report["name"] == names[i], "report order")
    require(report["estimator"] == "poisson" and report["covariance"] == covariance[i]
            and report["outcome"] == ("pat" if patents else "pharvis")
            and report["include_intercept"] and report["log_likelihood_convention"] == "poisson_count_pmf"
            and report["poisson_null_model"] == "intercept_only_estimated_mean", "model and likelihood")
    require(report["covariance_parameter_names"] == ["intercept", *report["predictors"]]
            == [c["name"] for c in report["coefficients"]] == table["parameter_names"],
            "coefficient and covariance order")
    for key in ("estimator", "outcome", "predictors", "include_intercept", "observation_count",
                "sample", "covariance", "covariance_parameter_names", "covariance_matrix",
                "log_likelihood", "log_likelihood_convention", "df_residual", "reference_distribution"):
      require(report[key] == fit[key], (names[i], key))
    for key in COUNT_FIELDS:
      require(report["poisson_"+key] == fit[key], key)
    require(report["sample"] == dict(retained_indices=list(range(n)), total_observations=n,
                                    dropped_observations=0, weights=None,
                                    cluster_groups=groups if i == 2 else None), "row/group mapping")
    require(report["cluster_variable"] == (fit.get("cluster") or {}).get("variable")
            == (cluster if i == 2 else None)
            and report["cluster_count"] == (g if i == 2 else None), "cluster provenance")
    require(report["poisson_covariance_correction"] == (1, n/(n-1), g/(g-1))[i], "multiplier")
    require(report["reference_distribution"] == "asymptotic_standard_normal"
            and report["inference_degrees_of_freedom"] is None
            and report["r_squared"] is None and report["root_mse"] is None, "Poisson inference")
    for saved, original in zip(report["coefficients"], fit["coefficients"], strict=True):
      require(saved == {k: original[k] for k in ("name", *KEYS)}, "stored coefficient")
  return reports


def audit_reference(reports, path, patents):
  with path.open(newline="") as stream:
    rows = list(csv.DictReader(stream))
  reference = {(r["mode"], r["quantity"], int(r["i"]), int(r["j"])): float(r["value"])
               for r in rows}
  require(len(reference) == len(rows), "duplicate R values")
  checked = 0
  for mode, report in zip(MODES, reports, strict=True):
    def check(key, value, i=0, j=0):
      nonlocal checked
      expected = reference[mode, key, i, j]
      if key.endswith("p_value"):
        tolerance = abs(expected) * (1e-9 if patents else 1e-8)
      elif key in ("observation_count", "count_sum", "zero_count", "df_residual"):
        tolerance = 0
      else:
        tolerance = (1+abs(expected))*1e-10 if patents else 1e-9
      require(math.isfinite(value) and abs(value-expected) <= tolerance,
              (mode, key, i, j, value, expected))
      checked += 1

    for key in ("observation_count", "df_residual", "log_likelihood"):
      check(key, report[key])
    for key in ("count_sum", "zero_count", "null_log_likelihood", "mcfadden_r_squared"):
      check(key, report["poisson_"+key])
    for i, c in enumerate(report["coefficients"]):
      for key in KEYS:
        check("coefficient_"+key, c[key], i)
      for j, value in enumerate(report["covariance_matrix"][i]):
        check("covariance", value, i, j)
  require(checked == (57 if patents else 516), "incomplete R comparison")
  return checked


def audit_printed(reports, names, raw_log):
  log = raw_log.decode("latin1")
  block = log.split(". estimates table "+" ".join(names)+",")[1].split("legend:")[0]
  lines = [s.strip().split("|") for s in block.splitlines() if "|" in s]
  require(lines[0][1].split() == names, "author model order")
  values = [{c["name"]: c for c in r["coefficients"]} for r in reports]
  checked = 0
  found = []
  name = None
  index = 0
  fields = ("value", "standard_error", "statistic") if names[-1]=="poispan" else ("value", "statistic")
  for label, cells in lines[1:]:
    label = label.strip()
    if not cells.strip():
      require(label in ("r2", "tss", "rss", "mss", "rmse", "df_r"), "unexpected blank")
      continue
    if label in ("N", "ll"):
      key = "observation_count" if label == "N" else "log_likelihood"
      targets = [r[key] for r in reports]
    else:
      if label:
        name = "intercept" if label == "_cons" else label.lower()
        found.append(name)
        index = 0
      else:
        index += 1
      targets = [v[name][fields[index]] for v in values]
    for actual, token in zip(targets, cells.split(), strict=True):
      printed = Decimal(token)
      half = Decimal("0.5").scaleb(printed.as_tuple().exponent)
      difference = abs(Decimal(str(actual))-printed)
      require(difference == 0 if label == "N" else difference <= half, (actual, token))
      checked += 1
  require(found == [*reports[0]["predictors"], "intercept"], "author term order")
  require(checked == (24 if names[-1]=="poispan" else 69), "author cell count")
  return checked


def run(work, reference, log):
  raw = log.read_bytes()
  digest = hashlib.sha256(raw).hexdigest()
  require(digest in LOGS.values(), "expected original Chapter 23 or 24 log")
  third = next(k for k, v in LOGS.items() if v == digest)
  names = ["poisiid", "poishet", third]
  patents = third == "poispan"
  with (work/("patents.csv" if patents else "vietnam_individual.csv")).open(newline="") as stream:
    source = list(csv.DictReader(stream))
  if patents:
    groups = [r["id"] for r in source]
  else:
    groups = [r["commune"] for r in sorted(source, key=lambda r:int(r["source_row"])) if r["pharvis"]]
  require((len(groups), len(set(groups))) == ((1730,346) if patents else (27765,194)), "cohort")
  rows = [json.loads(line) for line in (work/"result.jsonl").read_text().splitlines()]
  reports = audit_reports(rows, names, groups)
  checks = audit_reference(reports, reference/"reference.csv", patents)
  cells = audit_printed(reports, names, raw)
  print(" ".join(names), f"matched {len(groups)} group assignments, {checks} R values and {cells} printed cells")


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("work", type=Path)
  parser.add_argument("reference", type=Path)
  parser.add_argument("log", type=Path)
  args = parser.parse_args()
  run(args.work, args.reference, args.log)
