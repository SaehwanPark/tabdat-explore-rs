"""Audit a fresh summaries.td run against R survey and the manual's subpopulation example."""

import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path


def read(name):
  with open(name + "_ref.csv", newline="", encoding="utf-8") as stream:
    return list(csv.DictReader(stream))


count = Counter()
maximum = Counter()


def check(key, value, reference):
  reference = float(reference)
  diff = abs(value-reference)/(1+abs(reference))
  assert math.isfinite(value) and diff <= 3e-11, (key, value, reference)
  count[key] += 1
  maximum[key] = max(maximum[key], diff)


digest = "979f1f605655901d93159f8baf1a4eaaaeb5073a5a51acf5e52b10224f942b00"
assert hashlib.sha256(Path("nhanes2d.dta").read_bytes()).hexdigest() == digest
events = [json.loads(row) for row in Path("native.jsonl").read_text().splitlines()]
assert len(events) == 8 and not any(e.get("error") for e in events)
assert [e["result_type"] for e in events] == ["LoadResult"] + ["SvysetResult"]*2 + ["SvyResult"]*5
assert events[1] == events[2]
design = {"psu": "psu", "strata": "strata", "weight": "finalwgt"}
assert events[1]["data"]["design"] == design
assert events[1]["data"]["summary"] == {
  "observation_count": 10351, "population_size": 117157513, "strata": 31, "psus": 62,
  "design_df": 31, "min_psus_per_stratum": 2, "max_psus_per_stratum": 2,
}
rows = read("design")
assert len(rows) == 10351
for event, (name, mode, sub) in zip(events[3:], [
    ("means", "mean", False), ("totals", "total", False),
    ("women", "mean", True), ("rate", "mean", True), ("number", "total", True)], strict=True):
  out = event["data"]
  ref = read(name)
  assert out["statistic"] == mode and out["design"] == design
  assert out["variables"] == [r["name"] for r in ref]
  assert out["subpopulation"] == ("female" if sub else None)
  assert out["ci_distribution"] == "student_t" and out["ci_level"] == 95
  assert out["variance"] == "taylor_linearized_with_replacement"
  assert out["estimation_state"] == "unchanged"
  sample = out["sample"]
  idx = [i for i, r in enumerate(rows) if not (
    name in ("rate", "number") and r["female"] == "1" and r["missing"] == "1")]
  members = [i for i in idx if not sub or rows[i]["female"] == "1"]
  assert sample["total_observations"] == len(rows)
  assert sample["dropped_observations"] == len(rows)-len(idx)
  assert sample["retained_indices"] == idx
  assert sample["weights"] == [int(rows[i]["finalwgt"]) for i in idx]
  assert out["domain_indices"] == (members if sub else None)
  assert out["domain_psus"] == len({(rows[i]["strata"], rows[i]["psu"]) for i in members}) == 62
  assert out["domain_count"] == len(members) == int(ref[0]["domain_n"])
  assert out["domain_size"] == sum(int(rows[i]["finalwgt"]) for i in members) == int(ref[0]["domain_size"])
  summary = out["summary"]
  assert summary["observation_count"] == len(idx) == int(ref[0]["n"])
  assert summary["population_size"] == int(ref[0]["population"])
  assert summary["strata"] == summary["design_df"] == int(ref[0]["df"]) == 31
  assert summary["psus"] == 62
  count["weights"] += len(idx)
  count["domain_indices"] += len(members) if sub else 0
  for key, field in [("estimates", "estimate"), ("standard_errors", "se"),
                     ("lower", "lower"), ("upper", "upper")]:
    for value, target in zip(out[key], ref, strict=True):
      check("inference", value, target[field])
  for actual, target in zip(out["covariance_matrix"], ref, strict=True):
    for a, b in zip(actual, list(target.values())[10:], strict=True):
      check("covariance", a, b)
  if name == "rate":
    # Stata Survey Data Reference Manual, Subpopulation estimation, example 1.
    for key, printed in [("estimates", .0193276), ("standard_errors", .0017021),
                         ("lower", .0158562), ("upper", .0227991)]:
      assert abs(out[key][0]-printed) <= 5e-8
      count["printed"] += 1
assert count == dict(weights=51751, domain_indices=16304, inference=44, covariance=31, printed=4)
print(dict(count))
print("Max errors scaled by 1 + absolute reference:", dict(maximum))
