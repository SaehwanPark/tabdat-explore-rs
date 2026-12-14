"""Audit the two MMA stset examples against regenerated R references."""
import csv
import json
import math
from pathlib import Path


def rows(name):
  with open(name + ".csv", encoding="utf-8", newline="") as f:
    return list(csv.DictReader(f))


def audit(strikes):
  if strikes:
    script, output, original = "mma17p1km", "declared_strikes", "strikes"
    n, failed, days, knots, time = 566, 566, 24691, 141, "dur"
    reference = {int(r["t"]): r for r in rows("strikes_ref")}
    fields = "k kl ku kse h hl hu hse".split()
    risk, events = "risk", "d"
  else:
    script, output, original = "mma17p2kmextra", "declared", "censored"
    n, failed, days, knots, time = 80, 40, 3170, 5, "duration"
    reference = {int(r["time"]): r for r in rows("reference")}
    fields = [f + s for f in ("survival", "cumhaz")
              for s in ("", "_lower", "_upper", "_se")]
    risk, events = "at_risk", "events"
  log = [json.loads(line) for line in Path(script + ".json").read_text().splitlines()]
  assert all(e["schema_version"] == 1 and "error" not in e for e in log)
  assert log[2]["result_type"] == "StsetResult"
  d = log[2]["data"]
  assert d["declaration"] == dict(time_variable=time, entry_variable=None,
    failure_variable=None if strikes else "failed", id_variable=None)
  s = d["summary"]
  assert s["subject_count"] == s["observation_count"] == n
  assert s["failure_count"] == failed and s["time_at_risk"] == days
  assert s["distinct_failure_times"] == knots
  assert s["multiple_record_subjects"] == s["gap_count"] == s["earliest_entry"] == 0
  assert s["latest_exit"] == max(reference)
  assert s["sample"]["retained_indices"] == list(range(n))
  assert log[3]["result_type"] == "CoxResult"
  cox = log[3]["data"]
  assert cox["sample"] == s["sample"] and cox.get("all_failures", False) == strikes
  assert len(cox["baseline"]) == knots
  assert [b["time"] for b in cox["baseline"]] == sorted(
    t for t, r in reference.items() if int(r[events]) > 0)
  for b in cox["baseline"]:
    ref = reference[b["time"]]
    assert b["event_count"] == int(ref[events]) and b["risk_count"] == int(ref[risk])

  errors = []

  def check(x, y):
    if y in ("", "NA"):
      assert x == "", (x, y)
      errors.append(0.)
      return
    err = abs(float(x) - float(y)) / (1 + abs(float(y)))
    assert math.isfinite(err) and err < 1e-10, (len(errors), x, y)
    errors.append(err)

  source, scores = rows(original), rows(output)
  assert len(source) == len(scores) == n
  columns = "km km_lower km_upper km_se na na_lower na_upper na_se".split()
  for i, (r, row) in enumerate(zip(source, scores), 1):
    assert int(row["source_row"]) == i
    assert all(float(r[k]) == float(row[k]) for k in r)
    ref = reference[int(r[time])]
    for col, field in zip(columns, fields, strict=True):
      check(row[col], ref[field])
    check(row["m"], int(r.get("failed", 1)) - float(ref[fields[4]]))
  assert len(errors) == 9 * n
  if strikes:
    assert log[-1]["result_type"] == "WeibullResult"
    w = log[-1]["data"]
    assert w["failure_count"] == n and w["all_failures"] and w["sample"] == s["sample"]
    assert w["covariance_parameter_names"] == ["intercept", "gdp", "lnshape"]
    actual = [w["log_likelihood"], *[c["value"] for c in w["coefficients"]],
              w["shape"]["log_value"], *[x for row in w["covariance_matrix"] for x in row]]
    reference = Path("strikes_weibull.txt").read_text().splitlines()
    assert len(reference) == 13
    for x, y in zip(actual, reference, strict=True):
      check(x, y)
  print(f"{script} matched {n} spells and {knots} risk sets, {len(errors)} fields, "
        f"maximum scaled error {max(errors):.3g}")


if __name__ == "__main__":
  audit(False)
  audit(True)
