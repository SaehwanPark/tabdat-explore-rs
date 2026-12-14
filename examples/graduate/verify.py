"""Validate a graduate lab run using independent R calculations on shared draws."""

import csv
import json
import math
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
if not __debug__:
  raise SystemExit("Run without -O to enable checks")
if len(sys.argv) != 2:
  raise SystemExit("Usage: python3 verify.py /path/to/lab-output")
native = Path(sys.argv[1]).resolve()
positions = {"ols":5, "iv":12, "first":14, "ar":15, "set":16, "median":27, "boot":29,
             "logit":30, "logit_ame":31, "gof":32, "poisson":34, "poisson_ame":35,
             "dispersion":36, "fe":47}
errors = []


def compare(a, b, key):
  x, y = float(a), float(b)
  scaled = abs(x-y) / max(abs(y), 1)
  assert math.isfinite(x) and math.isfinite(y) and scaled <= 1e-9, (key, a, b)
  errors.append(scaled)


def read(file):
  with file.open(encoding="utf-8", newline="") as f:
    return list(csv.DictReader(f))


def write_indices(path):
  # Replay the project's documented Xoshiro256++ rejection stream in Python.
  generator = runpy.run_path(str(HERE.parent / "mma07p4boot/verify_bootstrap.py"))
  stream = generator["Xoshiro256PlusPlus"](10001)
  max_word = (1 << 64) - 1
  zone = max_word - max_word % 158

  def pick():
    while True:
      word = stream.next_u64()
      if word < zone:
        return 1 + word % 158

  with path.open("x", newline="") as f:
    writer = csv.writer(f)
    for _ in range(199):
      writer.writerow([pick() for _ in range(158)])


def check_svg():
  svg = ET.parse(native / "training.svg").getroot()
  chart, = [n for n in svg.iter() if "data-plot-left" in n.attrib]
  lines = [n for n in svg.iter() if n.get("class") == "line-series"]
  assert [node.get("data-variable") for node in lines] == ["ordinary", "instrumented"]
  grid = read(native / "profiles.csv")
  left, top, width, height = (
    float(chart.get("data-plot-" + key)) for key in ("left", "top", "width", "height"))
  xmin, xmax, ymin, ymax = (
    float(chart.get("data-" + key)) for key in ("x-min", "x-max", "y-min", "y-max"))
  for node in lines:
    indices = [int(i) for i in node.get("data-row-indices").split(",")]
    assert indices == list(range(41))
    points = node.get("d").removeprefix("M").split("L")
    assert len(points) == 41
    for point, row in zip(points, grid):
      x, y = map(float, point.split())
      u, v = float(row["training"]), float(row[node.get("data-variable")])
      assert abs(x - (left + width * (u-xmin)/(xmax-xmin))) < 1e-8
      assert abs(y - (top + height * (ymax-v)/(ymax-ymin))) < 1e-8


def check_frames(ref):
  missing = 0
  identifiers = {"worker", "year", "replicate", "observation_count", "coefficient_index", "term"}
  for name, count in [("entry_predictions", 160), ("panel_predictions", 640),
                      ("profiles", 41), ("draws", 199*6)]:
    a, b = (read(folder / f"{name}.csv") for folder in (native, ref))
    assert len(a) == len(b) == count and list(a[0]) == list(b[0])
    for i, (x, y) in enumerate(zip(a, b)):
      for field, expected in y.items():
        if field in identifiers or expected == "":
          assert x[field] == expected, (name, i, field)
          missing += expected == ""
        else:
          compare(x[field], expected, (name, i, field))
  assert missing == 12


def verify(ref):
  assert (native / "workers.csv").read_bytes() == (HERE / "workers.csv").read_bytes()
  write_indices(ref / "rows.csv")
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(native / "workers.csv"), str(ref)],
                 check=True)
  with (native / "results.jsonl").open(encoding="utf-8") as f:
    events = [json.loads(line) for line in f]
  assert len(events) == 55
  results = [event["data"] for event in events]
  # Compare each current fit and the committed controls to a fresh R run.
  reference = read(ref / "reference.csv")
  saved = read(HERE / "controls.csv")
  assert len(saved) == len(reference) == 207
  for control, actual in zip(reference, saved):
    path = control["path"]
    assert path == actual["path"]
    model, *keys = path.split("/")
    value = results[positions[model]]
    for key in keys:
      value = value[int(key)] if key.isdigit() else value[key]
    compare(value, control["value"], path)
    compare(actual["value"], control["value"], path)
  reports = results[52]["models"]
  assert [m["name"] for m in reports] == ["ols", "iv", "within"]
  assert reports[:2] == results[18]["models"]
  for model, dropped in [("first", (6,42)), ("logit", (42,56)), ("poisson", (42,71))]:
    sample = results[positions[model]]["sample"]
    assert sample["retained_indices"] == [i for i in range(160) if i not in dropped]
  assert reports[0]["sample"] == reports[1]["sample"] == results[14]["sample"]
  panel = reports[2]["sample"]
  retained = [i for i in range(640) if i not in (24,390)]
  assert panel["retained_indices"] == retained
  groups = panel["cluster_groups"]
  ids = [i//4 for i in retained]
  assert len(groups) == 638 and len(set(groups)) == len(set(zip(ids,groups))) == 160
  check_frames(ref)
  check_svg()
  print(f"55 results, {len(errors)} numeric checks, 12 missing cells, 82 SVG points, "
        f"maximum scaled error {max(errors):.3g}")


with tempfile.TemporaryDirectory() as tmp:
  verify(Path(tmp))
