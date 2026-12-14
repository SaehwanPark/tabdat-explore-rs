"""Check person-clustered pointwise limits for the original MMA 20.5 design."""
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path


def read(name):
  with open(name + ".csv", encoding="utf-8", newline="") as f:
    return list(csv.DictReader(f))


count, maximum = Counter(), Counter()


def check(category, actual, expected):
  actual, expected = float(actual), float(expected)
  diff = abs(actual-expected)/(1+abs(expected))
  assert math.isfinite(actual) and diff < 2e-10, (category, actual, expected)
  maximum[category] = max(maximum[category], diff)
  count[category] += 1


for file, digest in [
    ("mma20p1count.asc","c8b1eee8ae1f637f4d4e4c6aa6b2dcbf2b8aa98f276b9369adcb4f02a528c58a"),
    ("randdata.dta","8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628")]:
  assert hashlib.sha256(Path(file).read_bytes()).hexdigest() == digest
events = [json.loads(line) for line in Path("count_means.jsonl").read_text().splitlines()]
assert all(event.get("error") is None and event["schema_version"] == 1 for event in events)
post = ["TestResult"] + ["PredictionResult"]*4
assert [event["result_type"] for event in events] == [
  "LoadResult","IsidResult","IsidResult","IsidResult","PoissonResult",*post,
  "NbregResult",*post,"ExportResult",
]
native = read("count_means")
assert len(native) == 20186
ids = ["prepared_row","original_row","person_id","study_year"]
for family, pos, p in [("poisson",4,18),("nb2",10,19)]:
  fit = events[pos]["data"]
  reference = read(family+"_mean_ref")
  source = read(family+"_predictions")
  groups = [r["person_id"] for r in source]
  names = list(source[0])[5:22]
  assert fit["estimator"] == family and fit["predictors"] == names and fit["outcome"] == "MDU"
  assert fit["sample"] == dict(retained_indices=list(range(20186)),total_observations=20186,
                               dropped_observations=0,weights=None,cluster_groups=groups)
  assert fit["cluster"]["group_count"] == len(set(groups)) == 5908
  assert fit["cluster"]["finite_sample_multiplier"] == 5908/5907
  assert fit["reference_distribution"] == "asymptotic_standard_normal"
  assert fit["count_sum"] == 57746 and fit["zero_count"] == 6308
  assert fit["df_residual"] == 20186-p
  assert len(fit["covariance_matrix"]) == p
  assert fit["covariance_parameter_names"] == ["intercept",*names]+(["lnalpha"] if p==19 else [])
  beta, v = {}, {}
  for r in read(family+"_ref"):
    i, j = int(r["i"]), int(r["j"])
    if r["quantity"] == "covariance":
      v[i,j] = float(r["value"])
      check("covariance",fit["covariance_matrix"][i][j],r["value"])
    if r["quantity"] == "coefficient_value":
      beta[i] = float(r["value"])
      check("coefficients",fit["coefficients"][i]["value"],r["value"])
  joint = events[pos+1]["data"]
  assert joint["is_chi2"] and joint["df"] == 2
  a, b = beta[1], beta[2]
  w = (a*a*v[2,2] - 2*a*b*v[1,2] + b*b*v[1,1]) / (v[1,1]*v[2,2]-v[1,2]**2)
  check("wald",joint["statistic"],w)
  assert math.isclose(joint["p_value"],math.exp(-w/2),rel_tol=1e-9)
  for index,(raw, expected, row) in enumerate(zip(source,reference,native,strict=True),1):
    assert int(row["prepared_row"]) == index
    for field in ids:
      assert row[field] == expected[field] == raw[field]
    assert row["MDU"] == raw["MDU"]
    for field in names:
      check("predictors",row[field],raw[field])
    for field in ("xb","mu"):
      target = family+"_"+field
      for suffix, ref_suffix in [("",""),("_se","_se"),("_lower","_lo"),("_upper","_hi")]:
        check(family,row[target+suffix],expected[field+ref_suffix])
      assert float(row[target+"_lower"]) <= float(row[target]) <= float(row[target+"_upper"])
    assert float(row[family+"_mu_lower"])>0

assert count == dict(wald=2,coefficients=36,covariance=685,predictors=686324,poisson=161488,nb2=161488)
print("Checked",dict(count))
print("Maximum scaled differences",dict(maximum))
