"""Verify MMA 17 strike and worker plots against raw durations and R survfit."""
import csv
from hashlib import sha256
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ns = "{http://www.w3.org/2000/svg}"
errors, pixels = [], []


def rows(name, digest=None):
  p = Path(name + ".csv")
  if digest is not None:
    assert sha256(p.read_bytes().replace(b"\r\n", b"\n")).hexdigest() == digest
  with p.open(newline="", encoding="utf-8") as f:
    return list(csv.DictReader(f))


def check(x, y):
  if y == "NA":
    assert x is None
  else:
    delta = abs(x-float(y))/(1+abs(float(y)))
    assert delta <= 1e-12, (x, y)
    errors.append(delta)


def steps(ref, key, start, scale):
  # Build successive horizontal runs from the independent post-exit levels.
  times = [0] + [float(x["time"]) for x in ref]
  values = [start] + [x[key] for x in ref]
  assert "NA" not in values[:-1]
  return [(201 + 765*t/scale[0], 456 - 333*float(y)/scale[1])
          for j, y in enumerate(values) if y != "NA" for t in times[j:j+2]]


def geometry(element, expected):
  points = element.attrib["points"].split()
  for xy, ref in zip(points, expected, strict=True):
    for actual, y in zip(xy.split(","), ref, strict=True):
      delta = abs(float(actual)-y)
      assert delta <= 5.01e-6, (actual, y)
      pixels.append(delta)


def graph(event, sample, ref, fname, ticks, ymax, groups):
  assert event["result_type"] == "StsGraphResult"
  data = event["data"]
  ci = len(groups) == 1
  km = "survival" in fname
  assert data["format"] == "svg" and data["path"] == fname and data["confidence"] == ci
  assert data["times"] == ticks
  check(data["y_max"], ymax)
  est = data["estimates"]
  assert est["curve"] == ("survival" if km else "cumulative_hazard")
  assert est["level"] == 95 and est["by"] == (None if ci else "ui")
  summary = est["summary"]
  assert summary["sample"]["retained_indices"] == list(range(len(sample)))
  assert summary["subject_count"] == len(sample)
  assert summary["failure_count"] == sum(int(x.get("censor1", 1)) for x in sample)
  assert summary["latest_exit"] == ticks[-1]
  root = ET.parse(fname).getroot()
  assert root.attrib["viewBox"] == f"0 0 1024 {578+30*len(groups)}"
  assert root.find(ns+"title").text == data["title"]
  labels = [node.text for node in root.iter(ns+"text")]
  assert data["xtitle"] in labels and data["ytitle"] in labels
  for tick in ticks:
    assert str(tick) in labels
  nodes = [node for node in root.iter() if "class" in node.attrib]
  fields = ["surv", "sesurv", "lbsurv", "ubsurv"] if km else [
      "cumhaz", "secumhaz", "lbcumhaz", "ubcumhaz"]
  for i, (key, group, table) in enumerate(zip(groups, data["groups"], est["tables"], strict=True)):
    label = "All subjects" if key == "all" else "ui = " + key
    assert group["origin"] == 0 and group["label"] == label
    assert table["group"] == (None if key == "all" else key)
    x = [float(row["spell"] if "spell" in row else row["dur"])
         for row in sample if key == "all" or row["ui"] == key]
    assert table["intervals"] == len(x)
    counts = [sum(t >= tick for t in x) for tick in ticks]
    assert group["at_risk"] == counts
    times = [v for v in ref if v["group"] == key]
    for p, v in zip(table["rows"], times, strict=True):
      for k in ("time", "at_risk", "failures", "censored"):
        assert p[k] == int(v[k])
      for k, field in zip(("value", "standard_error", "lower", "upper"), fields, strict=True):
        check(p[k], v[field])
    parts = [n for n in nodes if n.attrib["data-index"] == str(i)]
    risk = [n for n in parts if n.attrib["class"] == "risk"]
    for n, count, t in zip(risk, counts, ticks, strict=True):
      assert int(n.text) == count
      check(float(n.attrib["x"]), 201+765*t/ticks[-1])
      assert int(n.attrib["y"]) == 585 + i*30
    curves = {n.attrib["class"]: n for n in parts if n.attrib["class"] != "risk"}
    assert len(curves) == (4 if ci else 1)
    color = ["#006c70", "#b54b21"][i]
    assert curves["estimate"].find(ns+"title").text == label
    assert curves["estimate"].attrib["stroke"] == color
    assert curves["estimate"].attrib["stroke-dasharray"] == ["none", "9 4"][i]
    axes = ticks[-1], ymax
    geometry(curves["estimate"], steps(times, fields[0], int(km), axes))
    if ci:
      lower, upper = (steps(times, field, int(km), axes) for field in fields[2:])
      geometry(curves["lower"], lower)
      geometry(curves["upper"], upper)
      geometry(curves["confidence"], lower+upper[::-1])
      assert curves["confidence"].attrib["fill"] == color
  assert len(nodes) == len(groups)*(len(ticks)+(4 if ci else 1))


def events(name, count):
  log = [json.loads(s) for s in Path(name+"_graphs.json").read_text().splitlines()]
  assert len(log) == count+3
  return log[3:]


workers = rows("duration", "637ef0cf2ae7432e7cbec4de84280ce7cf9ef060a55ba9c7cee6c9e49c7e91f3")
strikes = rows("strikes", "b43adc9c617dd21a19b3128f85e2a5d92cbcb843bd5d5d7c6a7e2cdd2c4d5266")
for sample, n in ((workers, 3343), (strikes, 566)):
  assert [int(d["source_row"]) for d in sample] == list(range(1, n+1))
ref = rows("tables_ref")
for event, name, ymax in zip(events("duration", 4),
    ("survival", "survival_ui", "hazard", "hazard_ui"), (1, 1, 1.4, 1.4), strict=True):
  graph(event, workers, ref, name+".svg", [0, 7, 14, 21, 28], ymax,
        ["0", "1"] if name.endswith("_ui") else ["all"])

# The strike reference also contains exp(-H). Only k is the KM estimate.
strike_ref = [dict(group="all", time=p["t"], at_risk=p["risk"], failures=p["d"],
                   censored="0", surv=p["k"], sesurv=p["kse"], lbsurv=p["kl"],
                   ubsurv=p["ku"], cumhaz=p["h"], secumhaz=p["hse"],
                   lbcumhaz=p["hl"], ubcumhaz=p["hu"]) for p in rows("strikes_ref")]
for event, name, ymax in zip(events("strikes", 2), ("survival", "hazard"), (1, 10), strict=True):
  graph(event, strikes, strike_ref, f"strikes_{name}.svg", [0, 47, 94, 141, 188, 235],
        ymax, ["all"])
print("6 SVGs and JSON, 446 curve rows, 42 risk cells")
print(len(pixels)//2, "vertices, maximum pixel error", max(pixels))
print(len(errors), "finite numeric comparisons, maximum scaled error", max(errors))
