"""Compare Tables 17.6 and 17.7 and the curves underlying Figures 17.3–17.6."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re


def rows(name):
  with open(name + ".csv", newline="", encoding="utf-8") as f:
    return list(csv.DictReader(f))


errors = []


def check(x, y):
  err = abs(float(x)-float(y))/(1+abs(float(y)))
  assert math.isfinite(err) and err <= 1e-12, (x, y)
  errors.append(err)


def printed(x, text):
  # At most half a printed unit. Integer-valued counts are checked exactly.
  y = Decimal(text)
  assert abs(float(x)-float(y)) <= 0.5 * 10**y.as_tuple().exponent + 1e-12, (x, text)


for filename, digest in (
    ("mma17p4duration.do", "d8a395acb36d44d59308b3af510766a42b1f912ad0d52147abb1ef1b9a421e46"),
    ("mma17p4duration.txt", "740148da116e657c71d8eb378eecfaf6b557f2e1b12376f49a7d3e8222934141"),
    ("ema1996.dta", "98ba2e5e033b4d2423a5fe1c8c0218e3aaf1898c63c4ab5a89910edda5427a29")):
  assert hashlib.sha256(Path(filename).read_bytes()).hexdigest() == digest
log = Path("mma17p4duration.txt").read_text()
author = log.split(". sum spell censor1 censor2 censor3 censor4 ui reprate disrate tenure logwage")[1]
stats = [line.split() for line in author.split(". sts list")[0].splitlines()
         if re.match(r"^\s*\w+\s*\|\s*3343\s+", line)]
curves = [line.split() for line in author.splitlines()
          if re.fullmatch(r"\s*\d+(?:\s+\d+){3}(?:\s+\d+\.\d+){4}\s*", line)]
assert len(stats) == 10 and len(curves) == 56
events = [json.loads(line) for line in Path("duration_tables.json").read_text().splitlines()]
assert all(e["schema_version"] == 1 and "error" not in e for e in events)
assert [e["result_type"] for e in events] == (
  ["LoadResult", "IsidResult", "TableResult", "StsetResult", "SummarizeResult"] +
  ["StsListResult"]*4 + ["StsGenerateResult"]*8 + ["ExportResult"])
s = events[3]["data"]["summary"]
assert s["subject_count"] == 3343 and s["failure_count"] == 1073 and s["time_at_risk"] == 20887
assert s["sample"]["retained_indices"] == list(range(3343))
for v, ref, line in zip(events[4]["data"]["rows"], rows("summary_ref"), stats, strict=True):
  assert v["variable"] == ref["variable"] == line[0]
  assert v["count"] == int(ref["count"]) == int(line[2]) == 3343
  for key, text in zip(["mean", "std_dev", "minimum", "maximum"], line[3:], strict=True):
    check(v[key], ref[key])
    printed(v[key], text)

reference = {(r["group"], int(r["time"])): r for r in rows("tables_ref")}
assert len(reference) == 82
for j, e in enumerate(events[5:9]):
  d = e["data"]
  assert d["level"] == 95 and d["summary"] == s
  assert d["curve"] == ["survival", "cumulative_hazard"][j%2]
  assert [g["group"] for g in d["tables"]] == ([None] if j < 2 else ["0", "1"])
  for group in d["tables"]:
    key = group["group"] or "all"
    assert group["intervals"] == {"0":1495, "1":1848, "all":3343}[key]
    assert [p["time"] for p in group["rows"]] == sorted(t for k, t in reference if k == key)
    for i, row in enumerate(group["rows"]):
      r = reference[key, row["time"]]
      counts = [row[k] for k in ("time", "at_risk", "failures", "censored")]
      assert counts[1:] == [int(r[k]) for k in ("at_risk", "failures", "censored")]
      assert row["continued"] == 0
      check(row["hazard_increment"], counts[2]/counts[1])
      est = [row[k] for k in ("value", "standard_error", "lower", "upper")]
      name = ["surv", "cumhaz"][j%2]
      for v, prefix in zip(est, ("", "se", "lb", "ub"), strict=True):
        check(v, r[prefix+name])
      if key == "all":
        line = curves[28*j+i]
        assert counts == list(map(int, line[:4]))
        for v, text in zip(est, line[4:], strict=True):
          printed(v, text)
data = rows("duration")
scores = rows("duration_tables")
assert len(data) == len(scores) == 3343
assert sum(sum(int(row["censor"+str(j)]) for j in range(1,5)) == 0 for row in data) == 102
for i, (r, v) in enumerate(zip(data, scores, strict=True), 1):
  assert int(v["source_row"]) == i and all(float(x)==float(v[name]) for name, x in r.items())
  t = int(r["spell"])
  for name in ("surv", "lbsurv", "ubsurv", "cumhaz", "lbcumhaz", "ubcumhaz"):
    check(v[name], reference["all", t][name])
  for name in ("surv", "cumhaz"):
    check(v[name+"_ui"], reference[r["ui"], t][name])
assert len(errors) == 40 + 164*5 + 3343*8
print(f"Matched 498 printed fields, 164 table rows, 26,744 generated fields, "
      f"{len(data)*len(data[0]):,} input cells. Maximum scaled error {max(errors):.3g}")
