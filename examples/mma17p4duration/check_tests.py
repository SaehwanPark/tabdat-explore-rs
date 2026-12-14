"""Audit the 3,343-worker rank tests using independent R references."""
import csv
from hashlib import sha256
import json
from pathlib import Path


def rows(name):
  with open(name+".csv", newline="", encoding="utf-8") as f:
    return list(csv.DictReader(f))


errors = []
tails = []


def close(x, y):
  error = abs(x-y)/(1+abs(y))
  assert error <= 1e-12, (x, y)
  errors.append(error)


digest = sha256(Path("duration.csv").read_bytes().replace(b"\r\n", b"\n")).hexdigest()
assert digest == "637ef0cf2ae7432e7cbec4de84280ce7cf9ef060a55ba9c7cee6c9e49c7e91f3"
workers = rows("duration")
assert len(workers) == 3343
ref = rows("tests_ref")
log = [json.loads(s) for s in Path("tests.json").read_text().splitlines()]
assert len(log) == 11 and len(ref) == 16
for i, event in enumerate(log[3:]):
  assert event["result_type"] == "StsTestResult"
  d = event["data"]
  s = d["statistics"]
  assert d["summary"]["sample"]["retained_indices"] == list(range(3343))
  assert d["summary"]["failure_count"] == 1073 and d["summary"]["subject_count"] == 3343
  assert d["summary"]["time_at_risk"] == 20887
  assert d["by"] == "ui" and d["strata"] == ("female" if i >= 4 else None)
  assert d["stratum_keys"] == (["0", "1"] if i >= 4 else [])
  assert len(d["groups"]) == 2 and s["df"] == 1
  for j, g in enumerate(d["groups"]):
    v = ref[2*i+j]
    key = g["label"]
    sample = [row for row in workers if row["ui"] == key]
    assert key == str(j) == v["group"]
    assert s["method"] == v["method"]
    assert s["strata_count"] == int(v["strata"])
    assert s["failure_times"] == int(v["times"])
    assert s["informative_times"] == int(v["informative"])
    assert len(sample) == g["subjects"] == g["intervals"] == int(v["n"])
    assert s["observed"][j] == int(v["observed"]) == sum(int(x["censor1"]) for x in sample)
    for field in ("expected", "score"):
      close(s[field][j], float(v[field]))
    for k in range(2):
      close(s["covariance"][j][k], float(v["X"+str(k+1)]))
  close(s["chi_square"], float(v["chi"]))
  error = abs(s["p_value"]/float(v["p"])-1)
  assert error <= 1e-11, (s["p_value"], v["p"])
  tails.append(error)
  print(s["method"], s["strata_count"], s["chi_square"], s["p_value"])
print(len(errors), "finite fields, max scaled error", max(errors))
print(len(tails), "upper tails, max relative error", max(tails))
