#!/usr/bin/env python3
"""Check Table 22.2 against independently prepared R rows, fits and weights."""
import csv
import hashlib
import json
import math
import re
from pathlib import Path
import sys

if len(sys.argv) != 3 or not __debug__:
  raise SystemExit("usage: python3 check_hours.py source-directory work-directory")
source, root = map(Path, sys.argv[1:])
for name, expected in {
  "MOMprecise.dat": "332c875eaa00ecc08a16c75424e4c56aa3fcf13c6ee5049768ed3d08a2bfef9c",
  "mma22p1pangmm.do": "b9f83dc3f15c73208309bbedecf32af25d41813f71dc2a347fcb556d1b8a324f",
  "mma22p1pangmm.txt": "b08023e6f98fa4ec27af1f000fd1755bee7ffef41d02ed7adca3374a7aabf6c6",
}.items():
  assert hashlib.sha256((source/name).read_bytes()).hexdigest() == expected, name

def read(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))

def results(name):
  return [e["data"] for e in events if e["result_type"] == name + "Result"]

def ref(spec, file):
  return read(root/"ref"/spec/(file+".csv"))

def near(value, expected, tag="linear"):
  a, b = float(value), float(expected)
  limit = 1e-9 if tag == "gmm72" else 1e-10
  assert math.isfinite(a) and math.isfinite(b) and abs(a-b) <= limit*(1+abs(b)), (tag,a,b)
  errors[tag] = max(errors.get(tag, 0), abs(a-b))

def matrix(actual, spec, file):
  expected = ref(spec, file)
  assert len(actual) == len(expected) == 5
  for row, values in zip(actual, expected):
    assert len(row) == len(values) == 5
    for a, b in zip(row, values.values()):
      near(a, b, spec)

def rmse(spec):
  col = {"ols":"fd_ols_residual", "base":"panel_iv_residual",
         "stacked":"panel_iv_residual"}.get(spec, "gmm_residual")
  return math.sqrt(math.fsum(float(r[col])**2 for r in ref(spec, "design"))/4251)

def check_fit(fit, clustered):
  assert fit["outcome"] == "dlnhr" and fit["include_intercept"] is False
  assert fit["predictors"] == fit["covariance_parameter_names"] == terms
  assert fit["observation_count"] == 4256 and len(fit["coefficients"]) == 5
  assert fit["sample"] == dict(total_observations=4256, dropped_observations=0,
    retained_indices=list(range(4256)), weights=None, cluster_groups=people if clustered else None)
  assert fit["cluster_count"] == (532 if clustered else None)
  assert fit["cluster_variable"] == ("id" if clustered else None)

errors = {}
out = root/"json"
for name in ("stacked_iv_design.csv", "hours.csv"):
  assert (out/name).read_bytes() == (root/"text"/name).read_bytes()
events = [json.loads(line) for line in (out/"hours.jsonl").read_text().splitlines()]
assert all(e["schema_version"] == 1 and "error" not in e for e in events)
terms = ["dlnwg","dkids","dageh","dagesq","ddisab"]
base = "kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2".split()
stacked = [f"z{j}y{i}" for i in range(1,9) for j in range(1,10)]
people = [str(i) for i in range(1,533) for _ in range(8)]
design, expected = read(out/"stacked_iv_design.csv"), ref("stacked","design")
assert len(design) == len(expected) == 4256
for i, (row, target) in enumerate(zip(design,expected)):
  assert len(row) == 91 and row.keys() == target.keys()
  assert float(row["id"]) == int(people[i]) and float(row["year"]) == 1981 + i%8
  for field, value in row.items():
    near(value, target[field], "design")
del design, expected

# Nine retained fits include every term, structural RMSE and all 225 covariance entries.
tables = results("EstimateTable")
assert [t["coefficient_table"]["row_count"] for t in tables] == [30,15]
stored = [m for t in tables for m in t["models"]]
assert len(stored) == 9
target = {}
for i, (spec, prefix, l) in enumerate([("ols","ols",5), ("base","base",9), ("stacked","many",72)]):
  coef = ref(spec,"coefficients")
  wage = coef[0]
  se = []
  for j, (file, suffix, mode) in enumerate([("classical","d","nonrobust"),
      ("hc1","h","robust"), ("cluster","c","cluster(id)")]):
    fit = stored[i*3+j]
    check_fit(fit, j==2)
    assert fit["name"] == prefix+"_"+suffix and fit["covariance"] == mode
    assert fit["estimator"] == ("ols" if i==0 else "2sls")
    if i:
      assert fit["linear_specification"] == dict(kind="2sls", endogenous=terms,
        exogenous=[], instruments=base if i==1 else stacked)
    assert fit["reference_distribution"] == "student_t" and fit["df_residual"] == 4251
    assert fit["inference_degrees_of_freedom"] == (531 if j==2 else 4251)
    matrix(fit["covariance_matrix"], spec, file)
    stats = ref(spec,"hc1_terms") if i and j==1 else coef
    assert len(stats) == 5
    for var, c, r in zip(terms,fit["coefficients"],stats):
      assert c["name"] == r["name"] == var
      near(c["value"], r["beta"], spec)
      near(c["standard_error"], r[file], spec)
      near(c["p_value"], r[file+"_p"], spec)
    se.append(float(stats[0][file]))
  root_mse = rmse(spec)
  for fit in stored[i*3:i*3+3]:
    near(fit["root_mse"], root_mse, spec)
  target[spec] = ["OLS" if i==0 else "2SLS",4256,532,float(wage["beta"]),*reversed(se),root_mse,l]+[None]*6

# Independent moment systems for both sets of instruments and both covariance conventions.
fits, paired, tests = results("ClusterGmm"), results("GmmComparison"), results("HansenJ")
assert len(fits) == len(paired) == len(tests) == 2
for spec, instruments, f, pair, test in zip(["gmm9","gmm72"], [base,stacked], fits, paired, tests):
  l = len(instruments)
  check_fit(f, True)
  assert f["instruments"] == instruments and f["covariance_correction"] == 1
  assert f["reference_distribution"] == "asymptotic_standard_normal"
  assert pair["coefficient_table"]["row_count"] == len(pair["coefficients"]) == 5
  for key in ["outcome","cluster_variable","cluster_count","observation_count"]:
    assert pair[key] == f[key]
  assert pair["instrument_count"] == test["instrument_count"] == l
  assert pair["overidentification_df"] == test["degrees_of_freedom"] == f["overidentification_df"] == l-5
  for kind, key in [("fixed","fixed_weight_sandwich_covariance"),
                    ("updated","author_updated_inverse_information_covariance")]:
    matrix(f[key], spec, kind+"_covariance")
  coef = ref(spec,"coefficients")
  assert len(coef) == 5
  for var, c, row, r in zip(terms,f["coefficients"],pair["coefficients"],coef):
    assert c["name"] == row["term"] == r["name"] == var
    for key, other in [("value","beta"), ("standard_error","fixed_se"),
                       ("author_updated_standard_error","updated_se"), ("p_value","p_value"),
                       ("confidence_lower","confidence_lower"), ("confidence_upper","confidence_upper")]:
      near(c[key], r[other], spec)
    assert row["estimate"] == c["value"]
    assert row["fixed_weight_standard_error"] == c["standard_error"]
    assert row["author_updated_standard_error"] == c["author_updated_standard_error"]
  diag, = ref(spec, "diagnostics")
  for field, other in [("fixed_weight_j","fixed_j"), ("fixed_weight_j_p_value","fixed_p"),
                       ("author_updated_j","updated_j"), ("author_updated_j_p_value","updated_p")]:
    assert pair[field] == f[field]
    near(pair[field], diag[other], spec)
  assert test["statistic"] == pair["fixed_weight_j"] and test["p_value"] == pair["fixed_weight_j_p_value"]
  root_mse = rmse(spec)
  near(pair["root_mse"], root_mse, spec)
  wage = coef[0]
  target[spec] = ["2SGMM",4256,532,float(wage["beta"]),float(wage["updated_se"]),None,None,
    root_mse,l,float(diag["updated_j"]),l-5,float(diag["updated_p"]),float(wage["fixed_se"]),
    float(diag["fixed_j"]),float(diag["fixed_p"])]

# panelgmm also prints a pilot with uncorrected cluster scores. The main
# 2SLS table uses CR1, so remove its variance multiplier for this check only.
log = (source/"mma22p1pangmm.txt").read_text()
assert re.findall(r"(?m)^ +rmse +\| +([0-9.]+)",log) == ["0.295","0.296","0.307"]
blocks = re.findall(r"(?ms)^b(2SLS|2SGMM)\[5,1\](.*?^r5 +[^\n]+)",log)
assert [k for k,_ in blocks] == ["2SLS","2SGMM"]*2
for (kind,block),fit,spec in zip(blocks,[stored[5],fits[0],stored[8],fits[1]],
    ["base","gmm9","stacked","gmm72"]):
  logged = list(map(float,re.findall(r"(?m)^ *\w+ +(-?\.\d+)",block)))
  assert len(logged) == 10
  col = "standard_error" if kind=="2SLS" else "author_updated_standard_error"
  factor = math.sqrt(532/531*4255/4251) if kind=="2SLS" else 1
  actual = [row["value"] for row in fit["coefficients"]]+[row[col]/factor for row in fit["coefficients"]]
  assert [round(x,3) for x in actual] == [round(x,3) for x in logged]
  assert round(target[spec][7],3) == round(float(re.search(r"rmse = (\.\d+)",block)[1]),3)
logged_tests = re.findall(r"(?m)^ Over-identifying restrictions test ([.0-9]+) dof (\d+) p-value ([.0-9]+)",log)
assert len(logged_tests) == 2
for (j,df,p),f in zip(logged_tests,fits):
  assert round(float(j),2) == round(f["author_updated_j"],2)
  assert int(df) == f["overidentification_df"]
  assert round(float(p),3) == round(f["author_updated_j_p_value"],3)

# The 37 numeric and 13 empty positions on p. 755. Additional columns document
# the number of clusters and the alternative fixed-weight estimands.
printed = [
  [.112,.096,.079,.023,.283,5,None,None,None,4256],
  [.209,.374,.423,.389,.296,9,None,None,None,4256],
  [.547,.327,None,None,.307,9,5.45,4,.244,4256],
  [.543,.209,.226,.169,.307,72,None,None,None,4256],
  [.330,.110,None,None,.298,72,69.51,67,.393,4256],
]
labels = "method n people beta panel_se hc1_se default_se rmse instruments updated_j df updated_p fixed_se fixed_j fixed_p".split()
rows = read(out/"hours.csv")
final = results("Table")[-1]
assert list(rows[0]) == final["headers"] == labels
lines = (root/"text"/"hours.txt").read_text().splitlines()
start = lines.index("\t".join(labels))+1
terminal = list(csv.reader(lines[start:start+5], delimiter="\t"))
assert len(rows) == len(final["rows"]) == len(terminal) == 5
differences = []
for i, spec in enumerate(["ols","base","gmm9","stacked","gmm72"]):
  row = final["rows"][i]
  assert len(row) == len(labels) == len(terminal[i])
  for j, expected in enumerate(target[spec]):
    csv_value, text = rows[i][labels[j]], terminal[i][j]
    if expected is None:
      assert row[j] is None and csv_value == "" and text == "NA"
    elif j == 0:
      assert row[j] == csv_value == text == expected
    else:
      assert row[j] == float(csv_value) == float(text)
      near(row[j], expected, spec)
  for j, book in zip([3,4,5,6,7,8,9,10,11,1],printed[i]):
    if book is None:
      assert row[j] is None
    elif round(row[j], 2 if j==9 else 3) != book:
      differences.append((spec,labels[j]))
assert differences == [("ols","rmse"),("gmm9","panel_se")], differences
print("4,256 design rows, nine OLS/2SLS reports and both GMM weight conventions match R.")
print("35/37 printed numbers and 13/13 blanks match.", differences)
print("Maximum absolute differences", {k:format(v,".3g") for k,v in errors.items()})
