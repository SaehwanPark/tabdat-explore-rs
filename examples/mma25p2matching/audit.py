"""Checks shared by the NSW/PSID score and matching examples (development only)."""
import csv
import hashlib
import json
import math
from decimal import Decimal

if not __debug__:
  raise SystemExit("Run the audit without Python optimization")

SOURCE = "810f6dbfbe0ffbcc52676946c330f49d4d8bf5cafc06980e912ca945ac7f4e44"
LOG = "a7e8be17ca1b8d539d54a08cc33b53e3972b111001781e31489e1e3505cbc546"
N = 2675
RAW = "treat age educ black hisp marr re74 re75 re78 u74_source u75_source".split()
DERIVED = "age_s age_s2 educ_s educ_s2 nodegree re74_s re75_s re74_s2 re75_s2 u74 u75 u74hisp u74black".split()
BASE = "age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2".split()
TERMS = {"p02": BASE + ["u74","u75","u74hisp"], "p99": BASE + ["re75_s2","u74black"]}
TERMS["p02extra"] = TERMS["p02"] + ["re75_s2"]


def read_pinned(path, digest):
  raw = path.read_bytes()
  assert hashlib.sha256(raw).hexdigest() == digest, path
  return raw.decode("latin-1").splitlines()


def read_csv(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def records(path):
  result = [json.loads(s) for s in path.read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in result)
  return result


def near(value, expected, key, *, atol=1e-10, rtol=1e-9):
  assert type(value) in (float, int), (key, value)
  ref = float(expected)
  assert math.isfinite(value) and math.isfinite(ref), (key, value, ref)
  assert abs(value-ref) <= atol+rtol*abs(ref), (key, value, ref)


def rounds(value, printed):
  x = Decimal(printed)
  return abs(Decimal(str(value))-x) <= Decimal(5).scaleb(x.as_tuple().exponent-1)


def check_rows(source, output, ref, models, *, extra=()):
  raw = [line.split() for line in read_pinned(source,SOURCE) if line.strip()]
  actual = read_csv(output)
  expected = read_csv(ref/"rows.csv")
  assert len(raw) == len(actual) == len(expected) == N
  assert list(actual[0]) == ["source_row", *RAW, *DERIVED, *extra, *models]
  worst = 0.
  for i,(row,a,e) in enumerate(zip(raw,actual,expected,strict=True),1):
    assert a["source_row"] == e["source_row"] == str(i)
    for col,x in zip(RAW,row,strict=True):
      assert float(a[col]) == float(e[col]) == float(x), (i,col)
    for col in (*DERIVED,*extra):
      near(float(a[col]),e[col],(i,col),atol=1e-14,rtol=1e-13)
    for col in models:
      near(float(a[col]),e[col],(i,col),atol=0)
      worst = max(worst,abs(float(a[col])/float(e[col])-1))
  print(f"{N} source and design rows, {N*len(models)} scores, largest relative error {worst:.3g}")
  return expected


def check_fit(name, fit, stored, ref, *, size=N, predictors=None, snapshot=None, intercept=True):
  if predictors is None:
    predictors = TERMS[name]
  if snapshot is None:
    snapshot = "dw"+name[1:]
  terms = ["intercept", *predictors] if intercept else predictors
  assert fit["outcome"] == "treat" and fit["predictors"] == predictors
  assert fit["converged"] and fit["include_intercept"] is intercept and fit["estimator"] == "logit"
  assert fit["covariance"] == "model_based_fisher_information" and fit["cluster"] is None
  assert fit["reference_distribution"] == "asymptotic_standard_normal"
  assert fit["confidence_level"] == 95 and fit["likelihood_ratio_reference_distribution"] == "asymptotic_chi_square"
  assert fit["sample"] == dict(cluster_groups=None, dropped_observations=0,
    retained_indices=list(range(size)), total_observations=size, weights=None)
  scalars, = read_csv(ref/f"{name}_fit.csv")
  for key, expected in scalars.items():
    if key in ("observation_count","event_count","likelihood_ratio_df"):
      assert fit[key] == int(expected)
    else:
      near(fit[key],expected,key,atol=0 if key.endswith("p_value") else 1e-10)
  assert stored["name"] == snapshot and stored["log_likelihood_convention"] == "bernoulli"
  assert stored["covariance_parameter_names"] == terms and stored["inference_degrees_of_freedom"] is None
  for key in ("observation_count","event_count","estimator","covariance","covariance_matrix",
      "outcome","predictors","sample","log_likelihood","mcfadden_r_squared","reference_distribution","include_intercept"):
    assert stored[key] == fit[key], key
  coef = read_csv(ref/f"{name}_coefficients.csv")
  cov = read_csv(ref/f"{name}_covariance.csv")
  for term,c,e,s,m,row in zip(terms,fit["coefficients"],coef,stored["coefficients"],
      fit["covariance_matrix"],cov,strict=True):
    assert term == c["name"] == e["name"] == row["term"]
    assert s == {k:v for k,v in c.items() if not k.startswith("confidence_")}
    for key in ("value","standard_error","statistic","p_value","confidence_lower","confidence_upper"):
      near(c[key],e[key],(term,key),atol=0 if key=="p_value" else 1e-10)
    for column,x in zip(terms,m,strict=True):
      near(x,row[column],(term,column))
  print(f"{name} fit and snapshot, {len(terms)} coefficient rows, {len(terms)**2} covariance cells")
