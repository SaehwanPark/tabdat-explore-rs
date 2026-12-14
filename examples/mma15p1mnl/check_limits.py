"""Run the optional R audit in a fresh directory after the JSON replay."""
import csv
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

if not __debug__ or len(sys.argv) != 2:
  raise SystemExit("Usage: python3 check_limits.py path/to/results (without -O)")
work = Path(sys.argv[1]).resolve()
here = Path(__file__).resolve().parent
errors = []
relative = []


def read(path):
  with path.open(newline="", encoding="utf8") as src:
    return list(csv.DictReader(src))


def close(value, expected, key, positive=False):
  x, y = float(value), float(expected)
  assert math.isfinite(x) and math.isfinite(y), (key, x, y)
  diff = abs(x-y) / max(1, abs(y))
  assert diff <= 1e-9, (key, x, y, diff)
  errors.append(diff)
  if positive:
    assert x > 0 and y > 0 and abs(x/y-1) <= 1e-9, (key, x, y)
    relative.append(abs(x/y-1))


def verify(ref):
  original = (work / "Nldata.asc").read_bytes()
  assert hashlib.sha256(original).hexdigest() == (
    "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22")
  raw = list(map(float, original.split()))
  rows = read(work / "Nldata.csv")
  people = read(work / "person_limits.csv")
  choices = read(work / "choice_limits.csv")
  changed = read(work / "charter_limits.csv")
  assert len(raw) == 1182*16 and len(people) == len(rows) == 1182
  assert len(choices) == len(changed) == 4728
  fields = ("mode price crate dbeach dpier dprivate dcharter pbeach ppier pprivate "
            "pcharter qbeach qpier qprivate qcharter income").split()
  for i, (row, exported) in enumerate(zip(rows, people)):
    assert row["source_row"] == exported["source_row"] == str(i+1)
    for name, x in zip(fields, raw[16*i:16*i+16]):
      assert float(row[name]) == float(exported[name]) == x, (name, i)
    assert float(exported["ydiv1000"]) == float(row["income"])/1000
  events = [json.loads(s) for s in (work / "results.jsonl").read_text().splitlines()]
  assert len(events) == 43 and all(e["schema_version"] == 1 and "error" not in e for e in events)
  models = {key: events[i]["data"] for key, i in
            (("mnl", 5), ("encoded", 26), ("attributes", 29), ("combined", 32))}
  encoded = ["dummy2", "dummy3", "dummy4", "d2y", "d3y", "d4y"]
  for key, names in [("mnl", ["ydiv1000"]), ("encoded", encoded),
                     ("attributes", ["p","q"]), ("combined", ["p","q"]+encoded)]:
    fit = models[key]
    n = 1182 if key == "mnl" else 4728
    assert fit["sample"]["retained_indices"] == list(range(n))
    assert fit["observation_count"] == n and fit["predictors"] == names
    assert fit["covariance_correction"] == 1
    if key == "mnl":
      assert fit["base_outcome"] == 1 and fit["category_levels"] == [1,2,3,4]
      assert [(c["category"],c["name"]) for c in fit["coefficients"]] == [
        (j, name) for j in (2,3,4) for name in ("intercept","ydiv1000")]
    else:
      assert fit["choice_set_count"] == 1182 and fit["alternative_levels"] == [1,2,3,4]
      assert fit["covariance_parameter_names"] == [c["name"] for c in fit["coefficients"]] == names

  subprocess.run(["Rscript", str(here / "reference_limits.R"), str(work / "Nldata.csv"),
                  str(ref)], check=True)
  for item in read(ref / "fits.csv"):
    fit = models[item["model"]]
    key = item["key"]
    values = fit[key]
    if key == "coefficients":
      values = [c["value"] for c in values]
    elif key == "covariance_matrix":
      values = [v for row in values for v in row]
    else:
      values = [values]
    close(values[int(item["i"])-1], item["value"], (item["model"], key, item["i"]))
  assert len(errors) == 166
  controls = {name: read(ref / (name+".csv")) for name in ("encoded","attributes","combined","revised")}
  assert all(len(a) == 4728 for a in controls.values())
  for i, (row, shift) in enumerate(zip(choices, changed)):
    name = ("beach","pier","private","charter")[i%4]
    j = str(i%4+1)
    person = people[i//4]
    assert row["alternative"] == shift["alternative"] == j
    assert row["id"] == shift["id"] == person["source_row"]
    assert float(row["chosen"]) == float(person["d"+name]) == (int(j) == float(person["mode"]))
    assert float(row["p"]) == float(person["p"+name]) and float(row["q"]) == float(person["q"+name])
    income = float(person["ydiv1000"])
    for k in ("2","3","4"):
      assert float(row["dummy"+k]) == (j == k) and float(row["d"+k+"y"]) == income*(j == k)
    assert row["combined"] == shift["combined"]
    for model, frame in controls.items():
      r = frame[i]
      assert r["id"] == row["id"] and r["alternative"] == j
      native = shift if model == "revised" else row
      assert 0 <= float(native[model+"_lower"]) <= float(native[model]) <= float(native[model+"_upper"]) <= 1
      for suffix, field in (("", "probability"), ("_se","se"), ("_lower","lower"), ("_upper","upper")):
        close(native[model+suffix], r[field], (i,model,field), True)
        if model == "encoded":
          wide = "ps"+j if field == "se" else "mnl"+j+suffix
          close(person[wide], r[field], (i,wide), True)
      if model == "encoded":
        for col, field in (("xb"+j,"xb"), ("xs"+j,"xs"), ("xb"+j+"_lower","xlo"), ("xb"+j+"_upper","xhi")):
          close(person[col],r[field],(i,col))
          if j == "1":
            assert float(person[col]) == 0
  shifts = events[-1]["data"]["rows"]
  assert len(shifts) == 4
  for j, row in enumerate(shifts):
    assert row[0] == j+1
    old, new = [math.fsum(float(r["probability"]) for r in controls[model][j::4])/1182
                for model in ("combined","revised")]
    for x, y in zip(row[1:], (old,new,100*(new-old))):
      close(x,y,("average",j))
  print(f"{len(errors)} checked, max scaled error {max(errors):.3g}, "
        f"{len(relative)} positive values, max relative error {max(relative):.3g}")


with tempfile.TemporaryDirectory() as tmp:
  verify(Path(tmp))
