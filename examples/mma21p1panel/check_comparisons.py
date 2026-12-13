#!/usr/bin/env python3
"""Audit the three saved comparisons and historical equation blocks on original MOM."""
import csv
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

if not __debug__:
  raise SystemExit("Run with assertions enabled")
ROOT = Path(__file__).resolve().parent
SOURCE = "2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77"
LOG = "3c4e65bdfcd6fe8f77fe32361bc29e041ad7caf9268ba35ecf52e2c78d5b88f6"
TABLES = [
  ["polsiid", "polshet", "polspanel", "beiid", "feiid"],
  ["fdiffiid", "fdiffhet", "fdiffpanel", "reglsiid", "remleiid"],
  ["paiid"],
]
PANEL = {
  "feiid": ("within_fixed_effects", "model_based_within_fe_normalized_levels"),
  "reglsiid": ("swamy_arora_random_effects_gls", "model_based_quasi_gls_rss_over_n_minus_k"),
  "remleiid": ("gaussian_random_intercept_marginal_ml", "model_based_observed_marginal_information"),
  "paiid": ("gaussian_exchangeable_gee", "working_gaussian_exchangeable"),
}
BASIS = ["pooled", "between", "within", "differences"]
STATS = ["N", "ll", "r2", "tss", "rss", "mss", "rmse", "df_r"]


def near(value, expected, label):
  assert type(value) in (int, float) and math.isfinite(value), (label, value)
  assert math.isclose(value, expected, abs_tol=2e-11 if not label.endswith("p_value") else 0,
                      rel_tol=2e-9), (label, value, expected)


def audit_fit(model, sums):
  name = model["name"]
  fd, be, fe = name.startswith("fdiff"), name == "beiid", name == "feiid"
  panel, cluster = name in PANEL, name.endswith("panel")
  term = "dlnwg" if fd else "lnwg"
  assert model["outcome"] == ("dlnhr" if fd else "lnhr") and model["predictors"] == [term]
  assert model["include_intercept"] is True
  assert model["covariance_parameter_names"] == [c["name"] for c in model["coefficients"]] == ["intercept", term]
  assert [len(row) for row in model["covariance_matrix"]] == [2, 2]
  cov = "cluster(id)" if cluster else "robust" if name.endswith("het") else "nonrobust"
  assert (model["estimator"], model["covariance"]) == PANEL.get(name, ("ols", cov))
  assert model["cluster_variable"] == ("id" if cluster else None)
  assert model["cluster_count"] == (532 if cluster else None)
  expected = None
  if panel:
    expected = dict(entity_variable="id", group_count=532, time_variable=None if name == "paiid" else "year",
                    intercept_convention="observation_weighted_zero_effects" if fe else "population_mean_intercept")
  assert model.get("panel") == expected
  total = 532 if be else 5320
  positions = [i for i in range(total) if not fd or i % 10]
  groups = [str(i // 10 + 1) for i in positions] if cluster or panel else None
  n = len(positions)
  assert model["observation_count"] == n
  assert model["sample"] == dict(total_observations=total, retained_indices=positions,
                                 cluster_groups=groups, dropped_observations=total-n, weights=None)
  df = 4787 if fe else None if name == "paiid" else n-2
  normal = panel and not fe
  assert model["df_residual"] == df
  assert model["reference_distribution"] == ("asymptotic_standard_normal" if normal else "student_t")
  inference = None if normal else 531 if cluster else df
  assert model["inference_degrees_of_freedom"] == inference
  ll = model["log_likelihood"]
  convention = model["log_likelihood_convention"]
  if name == "remleiid":
    assert convention == "gaussian_random_intercept_marginal_ml_full_constants"
    assert model["linear_panel_statistics"]["method"] == "gaussian_marginal_ml"
  elif panel:
    assert ll is None and convention is None
  else:
    assert convention == "gaussian_working_model_ml_variance_rss_over_n"
  if panel:
    assert model["r_squared"] is None and model["root_mse"] is None
  if not fe and name != "remleiid":
    assert "linear_panel_statistics" not in model
  if normal:
    return [n, ll] + [None]*6

  s = sums["differences" if fd else "between" if be else "within" if fe else "pooled"]
  assert s["fit_n"] == n and s["rmse_df"] == df
  if cluster:
    assert s["cluster_df"] == inference
  info = model
  if fe:
    info = model["linear_panel_statistics"]
    assert info["method"] == "within"
    near(info["total_sum_of_squares"], s["basis_ss"], name)
    near(info["residual_sum_of_squares"], s["rss"], name)
    ll = s["gaussian_profile_ll"]
  near(ll, s["gaussian_profile_ll"], name)
  near(info["r_squared"], s["r_squared"], name)
  near(info["root_mse"], s["rmse"], name)
  return [s["source_n"], ll, info["r_squared"], s["printed_tss"], s["rss"], s["model_ss"],
          info["root_mse"], inference]


def historical(log, models, stats, single):
  """Compare the printed values at their own precision, including empty slots."""
  filled = blanks = 0
  mismatch = []
  for columns in TABLES:
    block = log.split(". estimates table " + " ".join(columns) + ",", 1)
    excerpt = block[1].split("legend: b/se", 1)[0]
    lines = [line.split("|") for line in excerpt.splitlines() if "|" in line]
    empty = [None]*len(columns)
    rows = [("Variable", columns)]

    def term(label, index, selected):
      for key in ("value", "standard_error"):
        rows.append((label if key == "value" else "",
          [models[name]["coefficients"][index][key] if name in selected else None for name in columns]))

    if columns == TABLES[1]:
      rows.append(("_", empty))
      term("dlnwg", 1, columns[:3])
      term("lnwg", 1, columns[3:4])
      term("_cons", 0, columns[:4])
      rows.append(("lnhr", empty))
      term("lnwg", 1, columns[-1:])
      term("_cons", 0, columns[-1:])
      for key in ("sigma_u", "sigma_e"):
        sd = models["remleiid"]["linear_panel_statistics"][key]
        rows += [(key, empty), ("_cons", [None]*4+[sd["estimate"]]),
                 ("", [None]*4+[sd["standard_error"]])]
      rows.append(("Statistics", empty))
    else:
      term("lnwg", 1, columns)
      term("_cons", 0, columns)
    rows += [(key, [stats[name][i] for name in columns]) for i, key in enumerate(STATS)]
    for (printed, line), (label, values) in zip(lines, rows, strict=True):
      assert printed.strip() == label and len(line) == 13*len(columns)
      for i, value in enumerate(values):
        token = line[i*13:(i+1)*13].strip()
        if label == "Variable":
          assert token == value
        elif value is None:
          assert token == ""
          blanks += int(values is not empty)
        else:
          filled += 1
          if f"{value:.3f}" != token:
            mismatch.append((columns[i], label, token))
  assert mismatch == [("remleiid", "ll", "-266.912")] and f"{single:.3f}" == "-266.912", mismatch
  assert (filled, blanks) == (109, 73), (filled, blanks)
  print("108/109 printed numbers agree, ML log likelihood agrees on binary32 input, 73 blanks verified")


def audit_text(text, tables, selections=TABLES):
  for table, names in zip(tables, selections, strict=True):
    _, block = text.split("Estimate\t" + "\t".join(names) + "\n")
    block = block.split("Statistics use each model", 1)[0].splitlines()
    models = table["models"]

    def row(label, values):
      line, = [s for s in block if s.startswith(label + "\t")]
      assert line.split("\t")[1:] == [
        "NA" if v is None else f"{v:.6f}" if isinstance(v, float) else str(v) for v in values
      ], line

    for label, field in [("Estimator","estimator"), ("Covariance","covariance"),
                         ("N","observation_count"), ("Log likelihood (descriptive)","log_likelihood"),
                         ("OLS R-squared","r_squared")]:
      row(label, [m[field] for m in models])
    for term in table["parameter_names"]:
      for suffix, field in [("coefficient","value"), ("standard error","standard_error"), ("statistic","statistic")]:
        row(f"{term} {suffix}", [next((c[field] for c in m["coefficients"] if c["name"] == term), None)
                                  for m in models])
    panel = [m.get("linear_panel_statistics", {}) for m in models]
    if any(s.get("method")=="within" for s in panel):
      for label, field in [("FE within R-squared","r_squared"), ("FE within TSS","total_sum_of_squares"),
                           ("FE within RSS","residual_sum_of_squares"), ("FE root MSE","root_mse")]:
        row(label, [s.get(field) if s.get("method")=="within" else None for s in panel])
    if any(s.get("method")=="gaussian_marginal_ml" for s in panel):
      for key in ("sigma_u", "sigma_e"):
        for suffix, field in [("","estimate"), (" delta SE","standard_error"), (" / SE","estimate_se_ratio")]:
          row("ML " + key + suffix, [s[key][field] if key in s else None for s in panel])


def audit(events, text, ref, log):
  assert all(e["schema_version"] == 1 and "error" not in e for e in events)
  tables = [e["data"] for e in events if e["result_type"] == "EstimateTableResult"]
  for table, names in zip(tables, TABLES, strict=True):
    assert [m["name"] for m in table["models"]] == names
    assert table["parameter_names"] == (["intercept", "dlnwg", "lnwg"] if names == TABLES[1]
                                        else ["intercept", "lnwg"])
  models = {m["name"]: m for t in tables for m in t["models"]}
  stored = [e["data"] for e in events if e["result_type"] == "EstimateStoreResult"]
  assert [s["stored_count"] for s in stored] == list(range(1,12))
  assert {s["name"]:s["estimator"] for s in stored} == {k:v["estimator"] for k,v in models.items()}
  table, = [e["data"] for e in events if e["data"].get("headers", [])[:1] == ["basis"]]
  assert table["headers"] == ["basis","source_n","fit_n","gaussian_profile_ll","r_squared","printed_tss",
                              "basis_ss","rss","model_ss","rmse","rmse_df","cluster_df"]
  assert [row[0] for row in table["rows"]] == BASIS
  sums = {row[0]:dict(zip(table["headers"],row,strict=True)) for row in table["rows"]}
  for key, s in sums.items():
    assert (s["printed_tss"] is None) == (key != "within")
    assert (s["cluster_df"] is None) == (key in ("between", "within"))
  facts = {**models, **sums}
  with (ref/"reference.csv").open() as f:
    values = {(r["model"], r["field"]):float(r["value"]) for r in csv.DictReader(f)}
  single = values.pop(("diagnostic", "binary32_ml_ll"))
  assert len(values) == 178
  for (name, field), value in values.items():
    actual = facts[name]
    for token in field.split("/"):
      actual = actual[int(token) if token.isdigit() else token]
    near(actual, value, name + "/" + field)
  stats = {name:audit_fit(m,sums) for name,m in models.items()}
  audit_text(text, tables)
  historical(log, models, stats, single)


def predictions(native, ref):
  with native.open() as a, (ref/"predictions.csv").open() as b:
    left, right = csv.DictReader(a), csv.DictReader(b)
    assert left.fieldnames == right.fieldnames and len(right.fieldnames) == 19
    count = missing = 0
    for got, expected in zip(left, right, strict=True):
      count += 1
      for key, token in expected.items():
        if token == "":
          assert got[key] == ""
          missing += 1
        elif key in ("id", "source_row", "year", "lnhr", "lnwg"):
          assert float(got[key]) == float(token)
        else:
          assert abs(float(got[key]) - float(token)) <= 2e-11, (count, key)
    assert (count, missing) == (5320, 2128)


def main(binary, source, ref):
  raw, log = source/"MOM.dat", source/"mma21p1panfeandre.txt"
  for path, digest in [(raw,SOURCE), (log,LOG)]:
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path
  with tempfile.TemporaryDirectory() as base:
    outputs = []
    for mode in ("--text", "--json"):
      work = Path(base)/mode
      work.mkdir()
      subprocess.run(["sh",ROOT/"prepare.sh",raw,work/"MOM.csv"], check=True)
      run = subprocess.run([binary,mode,"-f",ROOT/"comparisons.td"],cwd=work,
                           check=True,stdout=subprocess.PIPE,text=True)
      outputs.append(run.stdout)
      export = work/"panel_comparison_predictions.csv"
      if mode == "--text":
        predictions(export,ref)
        payload = export.read_bytes()
      else:
        assert export.read_bytes() == payload
    audit([json.loads(s) for s in outputs[1].splitlines()],outputs[0],ref,log.read_text())
    print("11 named estimates, 178 R checks, 5,320 prediction rows and identical text/JSON exports verified")


if __name__ == "__main__":
  if len(sys.argv) != 4:
    raise SystemExit("usage: check_comparisons.py binary source_dir R_reference_dir")
  main(*(Path(s).resolve() for s in sys.argv[1:]))
