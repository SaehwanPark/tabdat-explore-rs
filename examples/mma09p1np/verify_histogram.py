#!/usr/bin/env python3
"""Audit the Figure 9.1 bins and SVG against the original PSID sample."""

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET


HERE = Path(__file__).resolve().parent
SOURCE_PINS = {
  "psidf3050.dat": "2f24024edd599e74305924165e981790f96badb5f03048587a1b57cb74ce8346",
  "mma09p1np.do": "fdd77b2a381aa4f62c41ea570388764b4f20a54ce0c2fd91af8a83bd8d525ae4",
  "mma09p1np.txt": "7f126f34b82db86480c3fe47e86e241c74271b650bd7e708757785ef559c01f8",
}


def close(actual, expected, label):
  actual, expected = float(actual), float(expected)
  if not math.isclose(actual, expected, rel_tol=1e-12, abs_tol=1e-12):
    raise ValueError(f"{label} differs: {actual} vs {expected}")


def check_svg(path, bins):
  chart = ET.parse(path).getroot()
  bars = [element.attrib for element in chart.iter() if element.get("class") == "histogram-bin"]
  if chart.get("data-density") != "true" or len(bars) != 20:
    raise ValueError("the SVG does not show 20 density bins")
  widest = bins[-1]["upper"] - bins[0]["lower"]
  plot_width = float(bars[-1]["x"]) + float(bars[-1]["width"]) - float(bars[0]["x"])
  heights = [float(bar["height"]) for bar in bars]
  baseline = float(bars[0]["y"]) + heights[0]
  for index, (bar, bucket) in enumerate(zip(bars, bins, strict=True)):
    if int(bar["data-bin-index"]) != index or int(bar["data-count"]) != bucket["count"]:
      raise ValueError(f"incorrect SVG metadata for bin {index}")
    for name in ("lower", "upper", "density"):
      close(bar[f"data-{name}"], bucket[name], f"SVG bin {index} {name}")
    close(float(bar["y"]) + heights[index], baseline, f"SVG bin {index} baseline")
    close(float(bar["width"]) / plot_width,
      (bucket["upper"] - bucket["lower"]) / widest, f"SVG bin {index} relative width")
    close(heights[index] / max(heights), bucket["density"] / max(b["density"] for b in bins),
      f"SVG bin {index} relative height")
  for left, right in zip(bars[:-1], bars[1:], strict=True):
    close(float(left["x"]) + float(left["width"]), right["x"], "adjacent SVG bin boundary")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("author_dir", type=Path)
  parser.add_argument("output_dir", type=Path)
  args = parser.parse_args()
  tabdat = args.tabdat.resolve()
  author = args.author_dir.resolve()
  output = args.output_dir.resolve()
  for name, expected in SOURCE_PINS.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != expected:
      raise ValueError(f"unexpected author source checksum for {name}")
  for name in ("mma09p1np.do", "mma09p1np.txt"):
    text = (author / name).read_text(encoding="latin-1")
    if not re.search(r"histogram lnhwage, bin\(20\)", text):
      raise ValueError(f"missing the historical bin specification in {name}")
  output.mkdir()
  source = author / "psidf3050.dat"
  subprocess.run([sys.executable, str(HERE / "prepare.py"), str(source), str(output / "psid.csv")],
    cwd=output, check=True)
  result = subprocess.run([str(tabdat), "--json", "-f", str(HERE / "histogram.td")],
    cwd=output, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / "native.jsonl").write_text(result.stdout)
  reports = [json.loads(line) for line in result.stdout.splitlines()]
  histogram, = [report["data"] for report in reports if report["result_type"] == "HistogramArtifactResult"]
  bins = histogram["bins"]
  if (histogram["variable"], histogram["density"], histogram["candidate_rows"],
      histogram["finite_rows"], histogram["omitted_rows"], len(bins)) != ("lnhwage", True, 177, 177, 0, 20):
    raise ValueError("histogram sample, scale or bin count changed")
  reference = output / "reference.csv"
  subprocess.run(["Rscript", str(HERE / "histogram_reference.R"), str(source), str(reference)], check=True)
  with reference.open() as stream:
    for index, (actual, expected) in enumerate(zip(bins, csv.DictReader(stream), strict=True)):
      if actual["count"] != int(expected["count"]):
        raise ValueError(f"count differs in bin {index}")
      for field in ("lower", "upper", "density"):
        close(actual[field], expected[field], f"bin {index} {field}")
  mass = sum((bucket["upper"] - bucket["lower"]) * bucket["density"] for bucket in bins)
  close(mass, 1, "integrated density")
  check_svg(output / "psid_histogram.svg", bins)
  print("PASS: original 177 wages, all 20 base-R bins, unit density area and SVG geometry")


if __name__ == "__main__":
  main()
