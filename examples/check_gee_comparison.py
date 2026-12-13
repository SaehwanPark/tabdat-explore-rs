"""Audit the two patents GEE fits, four stored columns, diagnostics and source log."""
import argparse
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re

from check_mixed_poisson_reports import HASHES, KEYS, LOGS, close, rows

NAMES = ["poisgee", "poisgeepan", "nls", "nlspan"]
LABELS = ["intercept", "slope"]
COEF_KEYS = [*KEYS, "confidence_lower", "confidence_upper"]


def fit_check(fit, models, source, ref, gaussian):
  values = {r["field"]: float(r["value"]) for r in rows(ref/"reference.csv")}
  n = len(source)
  g = len({r["id"] for r in source})
  assert n == fit["observation_count"] == values["observations"] == 5*g
  assert g == fit["group_count"] == values["firms"]
  assert fit["entity_variable"] == "id" and fit["predictors"] == ["logr"]
  assert fit["sample"] == {"total_observations":n, "dropped_observations":0}
  if gaussian:
    assert fit["estimator"] == "gaussian_log_independent_gee"
    assert fit["normalized_score"] <= 1e-13 and fit["relative_full_gauss_newton_step"] <= 1e-13
    assert fit["correlation"] == "fixed_identity"
    close(fit["phi"], values["rss"]/n)
  else:
    assert fit["working_scale"] == 1
    close(fit["rho"], values["rho"])
  checked = 1
  for model, key, prefix in zip(models, ["working","sandwich"], ["working","cluster"], strict=True):
    robust = key == "sandwich"
    adjustment = g/(g-1) if robust else 1.0
    assert model["observation_count"] == n and model["outcome"] == "pat"
    assert model["estimator"] == fit["estimator"] and model["predictors"] == ["logr"]
    assert model["covariance_parameter_names"] == ["intercept","logr"]
    assert model["panel"] == dict(entity_variable="id",time_variable=None,
                                   group_count=g,intercept_convention="population_log_mean")
    assert model["sample"] == dict(total_observations=n,dropped_observations=0,
      retained_indices=list(range(n)),weights=None,cluster_groups=[r["id"] for r in source])
    assert model["cluster_variable"] == ("id" if robust else None)
    assert model["cluster_count"] == (g if robust else None)
    assert model["reference_distribution"] == "asymptotic_standard_normal"
    for field in ("log_likelihood","r_squared","root_mse","df_residual","inference_degrees_of_freedom"):
      assert model[field] is None
    if gaussian:
      assert model["gaussian_log_gee"] == dict(working_scale=fit["phi"],covariance_correction=adjustment)
      assert fit[key+"_correction"] == adjustment
    else:
      assert model["panel_poisson"]["rho"] == fit["rho"]
      assert model["poisson_covariance_correction"] == adjustment
    assert model["covariance"] == fit[key+"_covariance"]
    block = fit[key]
    assert model["covariance_matrix"] == block["covariance"]
    assert len(model["coefficients"]) == len(block["coefficients"]) == len(block["covariance"]) == 2
    for i, label in enumerate(LABELS):
      c = block["coefficients"][i]
      assert c["name"] == ["_cons","logr"][i]
      assert model["coefficients"][i] == dict(name=["intercept","logr"][i], **{k:c[k] for k in KEYS})
      z = values[f"{prefix}_z_{label}"]
      expected = [values[label], values[f"{prefix}_se_{label}"], z, math.erfc(abs(z)/math.sqrt(2)),
                  values[f"{prefix}_lo_{label}"], values[f"{prefix}_hi_{label}"]]
      for field, target in zip(COEF_KEYS, expected, strict=True):
        close(c[field], target, field)
        checked += 1
      for j in range(2):
        close(block["covariance"][i][j],values[prefix+"_"+"ab"[min(i,j)]+"ab"[max(i,j)]])
        checked += 1
    w = values[prefix+"_z_slope"]**2
    assert block["wald_df"] == 1
    close(block["wald_statistic"], w, "Wald", 1e-9*(1+w))
    close(block["wald_p_value"], math.erfc(math.sqrt(w/2)), "p_value")
    checked += 2
  return checked


def predictions(work, source, refs, diag):
  output = rows(work/"gee_comparison_predictions.csv")
  first = rows(work/"native_poisson_gee_predictions.csv")
  targets = [rows(refs/tag/"predictions.csv") for tag in ("gee","nls")]
  errors = [[],[],[]]
  for row, a, b, raw, prior in zip(output, *targets, source, first, strict=True):
    assert {k:row[k] for k in prior} == prior
    assert row["included_in_native_gee"] == "true"
    for field in raw:
      if raw[field] == "":
        assert row[field] == ""
      else:
        assert float(row[field]) == float(raw[field])
    for key in ("id","year","logr","pat"):
      assert float(raw[key]) == float(a[key]) == float(b[key])
    for i, (tag, target, prefix) in enumerate([("gee",a,"native"), ("nls",b,"gaussian")]):
      mu = float(target[tag+"_mu"])
      residual = float(target[tag+"_residual"])
      for field, value in [("mean",mu),("xb",math.log(mu)),("residual",residual)]:
        close(row[prefix+"_gee_"+field],value,field,1e-9+1e-10*abs(value))
      errors[i].append(residual**2)
    errors[2].append(abs(float(a["gee_mu"])-float(b["nls_mu"])))
  n = len(output)
  assert diag["headers"] == ["firm_years","firms","poisson_in_sample_rmse","gaussian_in_sample_rmse",
                             "mean_absolute_prediction_difference"]
  row, = diag["rows"]
  assert row[:2] == [n,n//5]
  for i, col in enumerate(errors):
    avg = math.fsum(col)/n
    close(row[2+i],math.sqrt(avg) if i < 2 else avg)
  return n


def rounded(value, token):
  d = Decimal(token)
  return abs(Decimal(str(value)) - d) <= Decimal("0.5").scaleb(d.as_tuple().exponent)


def historical(models, fits, log):
  raw = log.read_bytes()
  assert hashlib.sha256(raw).hexdigest() == LOGS["poispan"]
  text = raw.decode("latin1")
  block = text.split(". estimates table "+" ".join(NAMES)+",")[1].split("legend:")[0]
  entries = [line.split("|") for line in block.splitlines() if "|" in line]
  assert entries[0][1].split() == NAMES
  assert [e[0].strip() for e in entries[1:]] == [
    "LOGR","","","_cons","","","N","ll","r2","tss","rss","mss","rmse","df_r"]
  for i, (_, line) in enumerate(entries[1:]):
    assert len(line) == 52
    for j, model in enumerate(models):
      token = line[13*j:13*(j+1)].strip()
      if i < 6:
        assert rounded(model["coefficients"][1-i//3][KEYS[i%3]],token)
      elif i == 6:
        assert rounded(model["observation_count"],token)
      else:
        assert token == ""

  # Preserve conflicts with the higher-precision source, including intervals.
  blocks = text.split(". xtgee PAT LOGR $xextra, corr(")[1:5]
  assert len(blocks) == 4
  mismatches = []
  checked = 0
  for i, (name, section) in enumerate(zip(NAMES, blocks, strict=True)):
    section = section.split(". estimates store "+name)[0]
    assert section.startswith("independent)" if i>=2 else "exchangeable)")
    fit = fits[i//2]
    inference = fit["sandwich" if i%2 else "working"]
    def check(field, actual, token):
      nonlocal checked
      checked += 1
      if not rounded(actual,token):
        mismatches.append((name,field,token))
    for token, field, value in [
        (r"Number of obs\s+=\s+(\S+)","N",fit["observation_count"]),
        (r"Number of groups\s+=\s+(\S+)","G",fit["group_count"]),
        (r"Scale parameter:\s+(\S+)","scale",fit["phi" if i>=2 else "working_scale"]),
        (r"Wald chi2\(1\)\s+=\s+(\S+)","Wald",inference["wald_statistic"]),
        (r"Prob > chi2\s+=\s+(\S+)","p",inference["wald_p_value"])]:
      check(field,value,re.search(token,section)[1])
    for j, label in enumerate(("_cons","LOGR")):
      tokens = re.search(r"^\s*"+label+r" \|([^\n]+)",section,re.M)[1].split()
      for field, token in zip(COEF_KEYS,tokens,strict=True):
        check(label+"."+field,inference["coefficients"][j][field],token)
  print("28 compact values, 28 blanks,",checked,"detailed positions, differences",mismatches)
  assert checked == 68 and mismatches == [
    ("poisgee","Wald","16317.27"),
    ("poisgee","LOGR.value",".5595302"),
    ("poisgee","LOGR.confidence_upper",".5681153"),
    ("poisgeepan","LOGR.value",".5595302"),
    ("poisgeepan","LOGR.confidence_lower",".4955499"),
    ("poisgeepan","LOGR.confidence_upper",".6235104"),
    ("nls","_cons.confidence_lower","2.421997"),
  ]


def audit(work, refs, source, log):
  if source:
    assert hashlib.sha256(source.read_bytes()).hexdigest() == HASHES["patents"]
  raw = rows(work/"patents.csv")
  assert len(raw) == (1730 if source else 60)
  records = [json.loads(line) for line in (work/"result.json").read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in records)
  assert records[-1]["result_type"] == "EstimateTableResult"
  models = records[-1]["data"]["models"]
  assert [m["name"] for m in models] == NAMES
  assert records[-1]["data"]["parameter_names"] == ["intercept","logr"]
  fits = [r["data"] for r in records if r["result_type"] in ("PoissonGeeResult","GaussianLogGeeResult")]
  assert len(fits) == 2
  checked = fit_check(fits[0],models[:2],raw,refs/"gee",False)
  checked += fit_check(fits[1],models[2:],raw,refs/"nls",True)
  diag, = [r["data"] for r in records if "gaussian_in_sample_rmse" in r["data"].get("headers",[])]
  n = predictions(work,raw,refs,diag)
  print(n,"paired predictions,",4*n,"assignments,",checked,"fit checks, 3 diagnostics")
  if log:
    historical(models, fits, log)


if __name__ == "__main__":
  if not __debug__:
    raise SystemExit("run with assertions enabled")
  parser = argparse.ArgumentParser(description=__doc__)
  for key in ("work","refs"):
    parser.add_argument(key, type=Path)
  parser.add_argument("--source",type=Path)
  parser.add_argument("--log",type=Path)
  args = parser.parse_args()
  if bool(args.source) != bool(args.log):
    parser.error("provide both --source and --log for original data")
  audit(**vars(args))
