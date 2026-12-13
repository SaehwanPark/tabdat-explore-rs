"""Compare named panel Poisson reports, independently fitted R models and MMA logs."""
import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path

from check_pooled_reports import KEYS, LOGS

PATENTS = ("poisfe", "poisre", "poisrenormal", "poispa", "poispapan")
VISITS = ("poisre", "poisfe")
FORM = {
  "poisfe": ("ConditionalPoissonResult", "conditional_fe", "fe"),
  "poisre": ("GammaPoissonResult", "shared_gamma_re", "gamma"),
  "poisrenormal": ("NormalPoissonResult", "normal_intercept_re", "normal"),
  "poispa": ("PoissonGeeResult", "exchangeable_gee", "gee"),
  "poispapan": ("PoissonGeeResult", "exchangeable_gee", "gee"),
}
MODEL_INFO = {
  "fe": ("conditional_poisson_fe", "no_common_intercept_conditioned_group_totals"),
  "gamma": ("shared_gamma_poisson_re", "population_log_mean_mean_one_gamma"),
  "normal": ("normal_random_intercept_poisson_re", "conditional_log_mean_at_zero_normal_effect"),
  "gee": ("poisson_log_exchangeable_gee", "population_log_mean"),
}
HASHES = {
  "patents": "87525a1ae9112c235326bf3197cb57dced73c6f166d84e261395a737a390fee8",
  "ascii": "e876f8ee17791881c6378de2761436e1e72e1eda84347089a9dc365ed290c85d",
  "dta": "284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3",
}


def rows(path):
  with path.open(newline="") as f:
    return list(csv.DictReader(f))


def close(value, target, label="", tol=1e-9):
  a, b = float(value), float(target)
  if label == "p_value":
    tol = abs(b)*1e-8
  if label == "log_likelihood":
    tol = 1e-8
  assert math.isfinite(a) and math.isfinite(b) and abs(a-b) <= tol, (label, a, b, tol)


def reference(model, directory, patents):
  name = model["name"]
  raw = rows(directory/"reference.csv")
  field = "field" if patents else "path"
  values = {v[field].lstrip("/"): float(v["value"]) for v in raw}
  assert len(raw) == len(values)
  coefs = model["coefficients"]
  cov = model["covariance_matrix"]
  details = model["panel_poisson"]
  checked = 0

  def compare(actual, key, label=""):
    nonlocal checked
    close(actual, values[key], label)
    checked += 1

  if not patents:
    conditional = name == "poisfe"
    for i, term in enumerate(coefs):
      base = "ln_alpha" if term["name"] == "lnalpha" else f"coefficients/{i}"
      for key in KEYS:
        compare(term[key], f"{base}/{key}", key)
      for j in range(len(coefs)):
        compare(cov[i][j], ("covariance_matrix" if conditional else "covariance")+f"/{i}/{j}")
    for key in ("zero_total_group_count", "null_conditional_log_likelihood") if conditional else (
        "zero_total_group_count", "alpha", "alpha_standard_error"):
      compare(details[key], key, "log_likelihood" if "likelihood" in key else key)
    compare(model["log_likelihood"], ("conditional_" if conditional else "")+"log_likelihood",
            "log_likelihood")
  elif name == "poisfe":
    for key, ref in zip(KEYS, ("beta", "se", "z", "p_value"), strict=True):
      compare(coefs[0][key], ref, key)
    close(cov[0][0], 1/values["information"])
    checked += 1
    compare(model["log_likelihood"], "conditional_ll", "log_likelihood")
  elif name in ("poisre", "poisrenormal"):
    gamma = name == "poisre"
    for i, label in enumerate(("intercept", "slope", "lnalpha" if gamma else "lnvariance")):
      for key, prefix in zip(KEYS, ("estimate", "se", "z", "p"), strict=True):
        compare(coefs[i][key], prefix+"_"+label, key)
      for j in range(3):
        compare(cov[i][j], "covariance_"+"abt"[min(i,j)]+"abt"[max(i,j)])
    scale = "alpha" if gamma else "sigma"
    compare(details[scale], scale)
    compare(details[scale+"_standard_error"], "se_"+scale)
    compare(model["log_likelihood"], "log_likelihood", "log_likelihood")
  else:
    prefix = "working_" if name == "poispa" else "cluster_"
    for i, label in enumerate(("intercept", "slope")):
      compare(coefs[i]["value"], label)
      compare(coefs[i]["standard_error"], prefix+"se_"+label)
      compare(coefs[i]["statistic"], prefix+"z_"+label)
      close(coefs[i]["p_value"], math.erfc(abs(values[prefix+"z_"+label])/math.sqrt(2)), "p_value")
      checked += 1
      for j in range(2):
        compare(cov[i][j], prefix+"ab"[min(i,j)]+"ab"[max(i,j)])
    compare(details["rho"], "rho")
  return checked


def cohort(work, ref, patents):
  raw = rows(work/("patents.csv" if patents else "vietnam_individual.csv"))
  # The gamma DTA program reads the original binary file independently of preparation.
  original = rows(ref/"fe"/"predictions.csv" if patents else ref/"gamma"/"source.csv")
  assert len(raw) == (1730 if patents else 27766)
  for actual, target in zip(raw, original, strict=True):
    for key in actual:
      if target[key] == "":
        assert actual[key] == ""
      else:
        close(actual[key], target[key], key, max(1,abs(float(target[key])))*1e-14)
  if not patents:
    assert [int(r["source_row"]) for r in raw if not r["pharvis"]] == [27734]
    raw = [r for r in raw if r["pharvis"]]
  return raw


def predictions(work, ref, source, patents, kind, model):
  code = {"fe": "conditional_fe", "gamma": "gamma_re", "normal": "normal_re", "gee": "poisson_gee"}[kind]
  prefix = "native_" if patents else "individual_"
  csv_name = prefix+code+"_predictions.csv"
  predictions = rows(work/csv_name)
  targets = rows(ref/kind/"predictions.csv")
  tag = ("native_" if patents else "")+("re" if kind in ("gamma", "normal") else kind)
  expected = ("fe_mean", "fe_residual") if kind == "fe" else (
    ("gee_mu", "gee_residual") if kind == "gee" else (
      ("marginal_mu", "marginal_residual") if patents else ("re_mean", "re_residual")))
  coefficients = model["coefficients"]
  ids = set(model["sample"]["retained_indices"])
  for i, (actual, target, raw) in enumerate(zip(predictions, targets, source, strict=True)):
    for k in raw:
      if raw[k] == "":
        assert actual[k] == ""
      else:
        assert float(actual[k]) == float(raw[k])
    for key in ("id", "year") if patents else ("source_row", "commune"):
      assert int(actual[key]) == int(target[key])
    assert actual["included_in_"+tag] == str(i in ids).lower()
    if kind == "fe":
      assert target["included_in_fe"].lower() == str(i in ids).lower()
    xb = sum(float(raw[c["name"]])*c["value"] for c in coefficients if c["name"] in model["predictors"])
    if model["include_intercept"]:
      xb += coefficients[0]["value"]
    close(actual[tag+"_xb"], xb, "xb")
    for suffix, key in zip(("_mean", "_residual"), expected, strict=True):
      if i not in ids:
        assert actual[tag+suffix] == "" and target[key] in ("", "NA")
      else:
        close(actual[tag+suffix], target[key], suffix, 1e-9 + 1e-10*abs(float(target[key])))
  return len(predictions)


def validate_snapshot(model, fit, source, patents):
  name = model["name"]
  _, method, kind = FORM[name]
  is_fe = kind == "fe"
  robust = name == "poispapan"
  group = "id" if patents else "commune"
  y = "pat" if patents else "pharvis"
  groups = [row[group] for row in source]
  positive = {row[group] for row in source if float(row[y]) > 0}
  keep = [i for i, g in enumerate(groups) if not is_fe or g in positive]
  retained = [groups[i] for i in keep]
  g = len(set(retained))
  assert model["sample"] == dict(total_observations=len(groups), weights=None,
                                 retained_indices=keep, cluster_groups=retained,
                                 dropped_observations=len(groups)-len(keep))
  assert model["observation_count"] == len(keep)
  assert model["panel"]["entity_variable"] == group and model["panel"]["group_count"] == g
  estimator, convention = MODEL_INFO[kind]
  assert model["estimator"] == estimator
  assert model["panel"]["time_variable"] is None
  assert model["panel"]["intercept_convention"] == convention
  assert model["predictors"] == (["logr"] if patents else
    "lnhhexp insurance sex age married illdays actdays injury illness educ".split())
  assert model["outcome"] == y and model["include_intercept"] == (not is_fe)
  assert model["estimator"] == fit["estimator"] and model["predictors"] == fit["predictors"]
  assert model["poisson_zero_count"] == sum(float(source[i][y]) == 0 for i in keep)
  assert model["poisson_count_sum"] == sum(float(source[i][y]) for i in keep)
  assert model["reference_distribution"] == "asymptotic_standard_normal"
  for key in ("inference_degrees_of_freedom", "r_squared", "df_residual", "root_mse"):
    assert model[key] is None
  assert model["cluster_variable"] == (group if robust else None)
  assert model["cluster_count"] == (g if robust else None)
  assert model["poisson_covariance_correction"] == (g/(g-1) if robust else 1.0)
  details = model["panel_poisson"]
  assert details["method"] == method
  assert details["zero_total_group_count"] == len(set(groups)-positive)
  if is_fe:
    assert details["zero_total_observation_count"] == len(groups)-len(keep)
    assert details["candidate_group_count"] == len(set(groups))
    assert details["joint_finite_observation_count"] == len(groups)
  if kind == "gee":
    selected = "sandwich" if robust else "working"
    assert model["covariance"] == fit[selected+"_covariance"]
    assert model["covariance_matrix"] == fit[selected]["covariance"]
    assert model["log_likelihood"] is None and model["log_likelihood_convention"] is None
    fitted = fit[selected]["coefficients"]
  else:
    assert model["covariance"] == fit["covariance"]
    assert model["covariance_matrix"] == fit["covariance_matrix"]
    assert model["log_likelihood_convention"] == fit["likelihood"]
    assert model["log_likelihood"] == fit[("conditional_" if is_fe else "")+"log_likelihood"]
    fitted = list(fit["coefficients"])
    if not is_fe:
      fitted.append(fit["ln_alpha" if kind == "gamma" else "ln_variance"])
  expected = (["intercept"] if not is_fe else []) + model["predictors"]
  if kind in ("normal","gamma"):
    expected.append("lnalpha" if kind == "gamma" else "lnsigma2")
  assert model["covariance_parameter_names"] == expected
  assert len(model["covariance_matrix"]) == len(expected)
  assert all(len(row) == len(expected) for row in model["covariance_matrix"])
  for k, v in details.items():
    if k != "method":
      assert v == fit[k], k
  transferred = [dict(name="intercept" if c["name"] == "_cons" else c["name"],
                      **{k:c[k] for k in KEYS}) for c in fitted]
  assert model["coefficients"] == transferred
  assert model["covariance_parameter_names"] == [c["name"] for c in transferred]
  return len(keep)


def historical(models, log, patents):
  raw = log.read_bytes()
  assert hashlib.sha256(raw).hexdigest() == LOGS["poispan" if patents else "poisclust"]
  names = [m["name"] for m in models]
  text = raw.decode("latin1").split(". estimates table "+" ".join(names)+",")[1].split("legend:")[0]
  lines = [line.split("|") for line in text.splitlines() if "|" in line]
  headers = ["poisreno~l" if name == "poisrenormal" else name for name in names]
  assert lines[0][1].split() == headers
  keys = KEYS[:3] if patents else ("value", "statistic")
  matched = blanks = 0
  conflicts = []
  block = term = ""
  for label, cells in lines[1:]:
    label = label.strip()
    if label in ("PHARVIS", "PAT", "lnalpha", "lnsig2u", "_", "Statistics"):
      block = label
      continue
    if label:
      term = {"lnalpha": "lnalpha", "lnsig2u": "lnsigma2"}.get(
        block, "intercept" if label == "_cons" else label.lower())
      pos = 0
    else:
      pos += 1
    assert len(cells) == 13*len(names)
    for i, m in enumerate(models):
      token = cells[13*i:13*(i+1)].strip()
      if block == "Statistics":
        key = term
        value = {"n":m["observation_count"], "ll":m["log_likelihood"]}.get(key)
      else:
        key = keys[pos]
        coef = {c["name"]:c for c in m["coefficients"]}
        same_block = (block == "_") == (m["name"] in ("poispa", "poispapan"))
        value = coef[term][key] if same_block and term in coef else None
      if value is None:
        assert not token, (m["name"], term, key, token)
        blanks += 1
      elif m["name"] == "poisrenormal" and key != "n":
        # The historical fit is nonstationary. Keep all printed discrepancies.
        conflicts.append((term,key,token))
      else:
        printed = Decimal(token)
        half = Decimal("0.5").scaleb(printed.as_tuple().exponent)
        assert abs(Decimal(str(value)) - printed) <= half, (m["name"], term, key, value, token)
        matched += 1
  expected = [
    ("logr","value","0.816"), ("logr","standard_error","0.000"), ("logr","statistic","."),
    ("intercept","value","1.156"), ("intercept","standard_error","0.000"), ("intercept","statistic","."),
    ("lnsigma2","value","-1.310"), ("lnsigma2","standard_error","0.000"), ("lnsigma2","statistic","."),
    ("ll","ll","-6261.982"),
  ] if patents else []
  assert conflicts == expected
  assert (matched, blanks) == ((31, 89) if patents else (46, 6)), (matched, blanks)
  return matched, blanks, len(conflicts)


def audit(work, directory, raw, log, mode):
  patents = mode == "patents"
  assert hashlib.sha256(raw.read_bytes()).hexdigest() == HASHES[mode]
  names = PATENTS if patents else VISITS
  records = [json.loads(line) for line in (work/"result.jsonl").read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in records)
  assert records[-1]["result_type"] == "EstimateTableResult"
  source = cohort(work, directory, patents)
  table = records[-1]["data"]
  models = table["models"]
  stores = [r["data"] for r in records if r["result_type"] == "EstimateStoreResult"]
  union = dict.fromkeys(c["name"] for m in models for c in m["coefficients"])
  assert table["parameter_names"] == list(union)
  observations = checked = predicted = 0
  for i, (name, model, store) in enumerate(zip(names,models,stores,strict=True)):
    result_type, _, kind = FORM[name]
    fit, = [r["data"] for r in records if r["result_type"] == result_type]
    assert model["name"] == name
    assert store == dict(name=name, estimator=model["estimator"], stored_count=i+1)
    observations += validate_snapshot(model, fit, source, patents)
    checked += reference(model, directory/kind, patents)
    if name != "poispapan":
      predicted += predictions(work, directory, source, patents, kind, model)
  matched, blanks, conflicts = historical(models,log,patents)
  print(mode, observations, "group assignments,", checked, "reference checks,", predicted,
        "prediction rows,", matched, "printed,", blanks, "blank,", conflicts, "conflicting cells")


if __name__ == "__main__":
  if not __debug__:
    raise SystemExit("run with assertions enabled")
  parser = argparse.ArgumentParser(description=__doc__)
  for key in ("work","directory","raw","log"):
    parser.add_argument(key,type=Path)
  parser.add_argument("mode",choices=HASHES)
  audit(**vars(parser.parse_args()))
