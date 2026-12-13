"""Check the MMA visit histogram and every SVG coordinate against expanded R data."""
import hashlib
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from check_individual_descriptives import audit_source
from check_individual_distributions import LOG_SHA
from check_reference import rows


def close(value, expected, tolerance=2e-13):
  assert math.isfinite(float(value)) and abs(float(value)-float(expected)) <= tolerance, (
    value, expected, tolerance)


def audit(work, ref, raw, mode, log=None):
  source = audit_source(work, ref, raw, mode)
  keep = [v for v in source if v["pharvis"] != ""]
  ids = [r["source_row"] for r in rows(ref/"members.csv") if r["variable"] == "pharvis"]
  assert ids == [v["source_row"] for v in keep]
  n = len(keep)
  levels = {int(v["pharvis"]) for v in keep}
  records = [json.loads(line) for line in (work/"result.jsonl").read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in records)
  assert records[2]["result_type"] == "TableResult"
  assert records[2]["data"]["rows"] == [[len(source), n, len(levels)]]
  assert records[-1]["result_type"] == "HistogramArtifactResult"
  result = records[-1]["data"]
  assert result["path"] == "pharmacy_visits.svg" and result["format"] == "svg"
  assert result["variable"] == "pharvis" and (result["width"], result["height"]) == (900, 560)
  assert result["density"] is True and result["discrete"] is True
  assert result["candidate_rows"] == len(source) and result["finite_rows"] == n
  assert result["omitted_rows"] == len(source)-n
  bins, curve = rows(ref/"visit_bins.csv"), rows(ref/"visit_curve.csv")
  low, high = min(levels)-0.5, max(levels)+0.5
  assert len(bins) == high-low
  fit = result["kernel_density"]
  assert fit["kernel"] == "epanechnikov"
  bandwidth = float(curve[0]["bandwidth"])
  assert bandwidth > 0
  close(fit["bandwidth"], bandwidth)
  svg = ET.parse(work/result["path"]).getroot()
  assert svg.get("viewBox") == "0 0 900 560" and svg.get("data-density") == "true"
  assert int(svg.get("data-bin-count")) == len(bins)
  assert "pharmacy visits" in "".join(svg.itertext())
  bars = svg.findall(".//*[@class='histogram-bin']")
  hints = svg.findall(".//*[@class='histogram-level']")
  line, = svg.findall(".//*[@class='histogram-kdensity']")
  assert line.get("data-kernel") == "epanechnikov"
  close(line.get("data-bandwidth"), bandwidth)
  maximum = max(float(r["density"]) for r in bins+curve)

  def x(value):
    return 85 + 790*(float(value)-low)/(high-low)

  def y(density):
    return 490 - 425*float(density)/maximum

  for i, (row, target, bar, hint) in enumerate(zip(result["bins"], bins, bars, hints, strict=True)):
    assert int(bar.get("data-bin-index")) == i
    for key in ("lower", "upper", "count"):
      assert row[key] == float(target[key]) == float(bar.get("data-"+key))
    assert row["lower"] == low+i and row["upper"] == low+i+1
    close(row["density"], target["density"])
    close(bar.get("data-density"), target["density"])
    for element in (bar, hint):
      close(element.get("x"), x(low+i), 1e-9)
      close(element.get("width"), x(low+i+1)-x(low+i), 1e-9)
    close(bar.get("y"), y(target["density"]), 1e-9)
    close(bar.get("height"), 490-y(target["density"]), 1e-9)
    assert hint.get("y") == "65" and hint.get("height") == "425"
    assert f"Value {min(levels)+i} · Count {row['count']} · {row['density']*100:.4f}%" == "".join(hint.itertext())
  assert sum(b["count"] for b in result["bins"]) == n
  close(sum(b["density"]*(b["upper"]-b["lower"]) for b in result["bins"]), 1)
  for point, target, pair in zip(fit["points"], curve, line.get("points").split(), strict=True):
    px, py = pair.split(",")
    assert point["density"] >= 0 and float(target["bandwidth"]) == bandwidth
    close(point["x"], target["x"])
    close(point["density"], target["density"])
    close(px, x(target["x"]), 1e-9)
    close(py, y(target["density"]), 1e-9)
  if mode in ("--dta", "--ascii"):
    assert (len(source), n, len(levels), low, high) == (27766, 27765, 22, -0.5, 30.5)
    assert result["bins"][0]["count"] == 20668 and len(curve) == 993
    assert hashlib.sha256(log.read_bytes()).hexdigest() == LOG_SHA
    section = log.read_text(encoding="latin1").split(". hist PHARVIS, discrete kdensity")[1]
    assert section.strip().startswith("(start=0, width=1)")
  return n, len(bins), len(curve)


if __name__ == "__main__":
  if not __debug__ or len(sys.argv) not in (5, 6):
    raise SystemExit("usage: check_individual_histogram.py work ref raw --ascii|--dta|--csv [log]")
  mode = sys.argv[4]
  if mode != "--csv" and len(sys.argv) != 6:
    raise SystemExit("provide the pinned companion log for original source modes")
  values = audit(*map(Path, sys.argv[1:4]), mode, Path(sys.argv[5]) if len(sys.argv) == 6 else None)
  print(mode, *values, "visits, bins and curve vertices verified against R and SVG geometry")
