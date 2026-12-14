"""Verify current-row summaries against R and two original March 2005 logs."""
from decimal import Decimal
import csv
import hashlib
import json
import math
from pathlib import Path


def read(name):
  with open(name+".csv", encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


errors = []
printed = []


def check(x, y, exact=True):
  if y == "NA":
    assert x is None
    errors.append(0.)
  else:
    err = abs(x-float(y))/(1.+abs(float(y)))
    assert math.isfinite(err) and err <= (0. if exact else 1e-12), (x, y)
    errors.append(err)


def rounded(values, line):
  fields = line.replace("|", " ").split()[-len(values):]
  for value, text in zip(values, fields, strict=True):
    y = Decimal(text)
    limit = 0. if "." not in text else .5 * 10**y.as_tuple().exponent + 1e-12
    assert abs(value-float(y)) <= limit, (line, value)
    printed.append(text)


refs = {r["sample"]: r for r in read("quartiles")}
per_subject = read("per_subject")
assert len(refs) == 5 and len(per_subject) == 15
for name, prefix, digest in [
    ("art", "mma17p2kmextra", "bae7c6334c103c25a69a66f35cc99633c4e2f15aaedceb011be4755348853f80"),
    ("emp", "mma17p4duration", "740148da116e657c71d8eb378eecfaf6b557f2e1b12376f49a7d3e8222934141"),
    ("heart", "heart-cox", None)]:
  log = [json.loads(s) for s in Path(prefix+".release.json").read_text().splitlines()]
  assert len(log) == 5 and all(r["schema_version"] == 1 and "error" not in r for r in log)
  events = {e["result_type"]: e["data"] for e in log}
  a, d = events["StsumResult"], events["StdescribeResult"]
  assert a["summary"] == d["summary"] == events["StsetResult"]["summary"]
  assert a["summary"]["sample"]["retained_indices"] == list(range(int(refs[name]["intervals"])))
  v = a["total"]
  assert v["group"] is None
  assert [g["group"] for g in a["groups"]] == (["0", "1"] if name == "emp" else [])
  for g in [v] + a["groups"]:
    ref = refs[name if g["group"] is None else "ui"+g["group"]]
    for k in ("subjects", "intervals", "failures", "time_at_risk", "incidence_rate", "p25", "p50", "p75"):
      check(g[k], ref[k], exact=k!="incidence_rate")
  p = d["per_subject"]
  assert p["gap_time_if_gap"] is None and p["subjects_with_gaps"] == p["total_gap_time"] == 0
  columns = ("mean", "minimum", "median", "maximum")
  for ref in per_subject:
    if ref["sample"] == name:
      for k in columns:
        check(p[ref["key"]][k], ref[k], exact=k!="mean")

  if digest is None:
    continue
  author = Path(prefix+".txt")
  assert hashlib.sha256(author.read_bytes()).hexdigest() == digest
  text = author.read_text()
  if name == "art":
    total = next(line for line in text.split(". stsum\n")[1].splitlines()
                 if line.strip().startswith("total |"))
    rounded([v[k] for k in ("time_at_risk", "incidence_rate", "subjects", "p25", "p50", "p75")], total)
  desc = text.split(". stdes\n")[1].splitlines()

  def output(label, key, total):
    cells = [] if total is None else [total]
    if key is not None:
      cells += [p[key][k] for k in columns]
    rounded(cells, next(line for line in desc if line.strip().startswith(label)))

  output("no. of subjects", None, v["subjects"])
  output("no. of records", "records", v["intervals"])
  output("(first) entry time", "first_entry", None)
  output("(final) exit time", "final_exit", None)
  output("subjects with gap", None, p["subjects_with_gaps"])
  output("time on gap", None, p["total_gap_time"])
  output("time at risk", "time_at_risk", v["time_at_risk"])
  output("failures", "failures", v["failures"])
assert len(errors) == 100 and len(printed) == 58
print(f"Matched {len(printed)} printed cells and {len(errors)} R comparisons, "
      f"maximum scaled error {max(errors):.3g}")
