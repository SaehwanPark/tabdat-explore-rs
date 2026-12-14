"""Reconcile the authors' spell-weighted comparisons, R knots and SVG geometry."""

import csv
import hashlib
import json
import math
import re
import statistics
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

count = Counter()
maximum = Counter()


def check(key, a, b, tol=3e-13):
  count[key] += 1
  if b == "NA":
    assert a in ("", None), (key, a)
    return
  a, b = float(a), float(b)
  error = abs(a - b)
  assert math.isfinite(a) and math.isfinite(b) and error <= tol * (1 + abs(b)), (key, a, b)
  maximum[key] = max(maximum[key], error)


def read(path, n):
  with open(path, encoding="utf-8", newline="") as stream:
    rows = list(csv.DictReader(stream))
  assert len(rows) == n
  return rows


for path, digest in [
  ("strkdur.asc", "cf5ed7b73d0c08c5295493720bc2b8d2f271ad752b922acfc893f6fc4a3f8059"),
  ("mma17p1km.do", "4e27dde09e230f369f8fb17f7e7b459ce63e39a40153431e58900700767c253f"),
  ("mma17p1km.txt", "e0621037ec861ad4cf891e8bce77263e6f9aaa9413e60b3412b1edea4e115d50"),
]:
  assert hashlib.sha256(Path(path).read_bytes()).hexdigest() == digest, path
events = [json.loads(line) for line in Path("native.jsonl").read_text().splitlines()]
assert len(events) == 25 and not any(e.get("error") for e in events)
assert events[2]["data"]["rows"] == [[566, 24691, 1, 235]]
fit = events[4]["data"]
assert fit["predictors"] == [] and not fit["robust"] and fit["failure_count"] == 566
assert fit["likelihood_ratio_df"] == 0 and fit["likelihood_ratio_p_value"] is None
check("likelihood", fit["log_likelihood"], Path("strikes_loglik.txt").read_text())
ref = read("strikes_ref.csv", 141)
lookup = {r["t"]: r for r in ref}
for r, b, k in zip(ref, fit["baseline"], fit["kp_baseline"], strict=True):
  for name, key in [("time", "t"), ("risk_count", "risk"), ("event_count", "d"),
                    ("increment", "jump"), ("cumulative_hazard", "h"), ("survival", "s")]:
    check("baseline", b[name], r[key])
  check("baseline", k["time"], r["t"])
  check("baseline", k["survival"], r["k"])
  assert (k["log_negative_log_survival"] is None) == (r["k"] == "0")

data = read("strikes_baseline.csv", 566)
raw = [line.split() for line in Path("strkdur.asc").read_text().splitlines() if line.strip()]
mapping = dict(zip(
  "at_risk failures km na jump cox_km km_se cox_km_lower cox_km_upper cox_h h_se "
  "cox_h_lower cox_h_upper cox_jump exp_survival exp_se exp_survival_lower exp_survival_upper".split(),
  "risk d k h jump k kse kl ku h hse hl hu jump s sse sl su".split(), strict=True))
for i, ((dur, gdp), row) in enumerate(zip(raw, data, strict=True), 1):
  assert set(row) == {"source_row", "dur", "gdp", "failed", *mapping}
  for name, val in zip(["source_row", "dur", "gdp", "failed"], [i, dur, gdp, 1], strict=True):
    check("source", row[name], val, 0)
  for name, key in mapping.items():
    check("spell", row[name], lookup[row["dur"]][key])

log = Path("mma17p1km.txt").read_text().split("Cox regression -- Breslow method for ties")[-1]
assert abs(float(re.search(r"Log likelihood\s*=\s*(\S+)", log)[1])-fit["log_likelihood"]) < .0005
stats = events[13]["data"]["rows"]
for summary, (name, key) in zip(stats, [
  ("km", "k"), ("cox_km", "k"), ("na", "h"), ("cox_h", "h"),
  ("jump", "jump"), ("cox_jump", "jump"), ("exp_survival", "s"),
], strict=True):
  x = [float(lookup[v["dur"]][key]) for v in data]
  assert summary["variable"] == name
  for quantity, expected in zip(["count", "mean", "std_dev", "minimum", "maximum"],
      [len(x), statistics.mean(x), statistics.stdev(x), min(x), max(x)], strict=True):
    check("summary", summary[quantity], expected)
for row, author in zip(stats[:6],
    ["surv", "coxbasesurv", "cumhaz", "coxbasecum~z", "haz", "coxbasehaz"], strict=True):
  printed = re.search(r"^\s*" + re.escape(author) + r"\s*\|(.+)$", log, re.M)[1].split()
  for val, name in zip(printed, ["count", "mean", "std_dev", "minimum", "maximum"], strict=True):
    tol = 0 if "." not in val else 0.5 * 10 ** -len(val.split(".")[1])
    assert abs(row[name]-float(val)) <= tol + 5e-14, (row, name, val)
    count["printed"] += 1
for pair, event in zip(["surv coxbasesurv", "cumhaz coxbasecumhaz", "haz coxbasehaz"],
    events[14:17], strict=True):
  body = log.split(". corr " + pair)[1].split("\n. ")[0]
  assert "(obs=566)" in body and re.search(r"\|\s*1\.0000\s+1\.0000", body)
  assert event["data"]["eligible_rows"] == 566
  check("correlation", event["data"]["matrix"][0][1], 1)

grid = [dict(dur=0, phase=0, h=0, lo=0, hi=0)]
for r in ref:
  grid.append({**grid[-1], "dur": r["t"], "phase": 0})
  grid.append(dict(dur=r["t"], phase=1, h=r["h"], lo=r["hl"], hi=r["hu"]))
for vertex, r in zip(read("strikes_na_limits.csv", 283), grid, strict=True):
  for key in r:
    check("steps", vertex[key], r[key])
svg = ET.parse("strikes_na_limits.svg").getroot()
meta = svg.attrib
x0, x1, y0, y1 = [float(meta[f"data-{k}"]) for k in ("x-min", "x-max", "y-min", "y-max")]
width, height, left, top = [float(meta[f"data-plot-{k}"]) for k in ("width", "height", "left", "top")]
keys = []
for path in svg.iter():
  if path.get("class") != "line-series":
    continue
  key = path.get("data-variable")
  keys.append(key)
  assert list(map(int, path.get("data-row-indices").split(","))) == list(range(283))
  points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
  for row, (px, py) in zip(grid, points, strict=True):
    check("pixels", px, left + width * (float(row["dur"])-x0)/(x1-x0), 2e-10)
    check("pixels", py, top + height * (y1-float(row[key]))/(y1-y0), 2e-10)
assert keys == ["h", "lo", "hi"]
assert count["pixels"] == 1698 and count["spell"] == 10188
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}" if key != "printed" else f"printed: {count[key]}")
