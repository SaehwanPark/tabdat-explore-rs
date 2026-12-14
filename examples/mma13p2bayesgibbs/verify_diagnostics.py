"""Rebuild the Bayesian diagnostics from exported chains, using only the stdlib."""
from bisect import bisect_left, bisect_right
import json
import math
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
from xml.etree import ElementTree as ET


def close(x, y, tol=1e-12):
  if not math.isclose(float(x), float(y), abs_tol=tol, rel_tol=0):
    raise ValueError(f"{x} differs from {y} by more than {tol}")


def run(binary, observations, path):
  path.mkdir(parents=True)
  shutil.copyfile(observations, path / "observations.csv")
  script = Path(__file__).resolve().with_name("diagnostics.td")
  data = subprocess.check_output([binary, "--json", "-f", script], cwd=path)
  (path / "diagnostics.jsonl").write_bytes(data)
  return [json.loads(line) for line in data.splitlines()]


def panels(path, result, fit):
  assert result["result_type"] == "BayesPlotResult"
  info = result["data"]
  assert info["parameters"] == [e["name"] for e in fit["estimates"]]
  assert info["format"] == "svg" and info["constant_chain_count"] == 0
  assert info["path"] == info["kind"] + ".svg"
  root = ET.parse(path / info["path"]).getroot()
  assert root.get("data-kind") == info["kind"]
  for field in ["chains", "draws", "thin", "seed"]:
    assert int(root.get("data-" + field)) == info[field] == fit[field]
  for field in ["width", "height"]:
    assert int(root.get(field)) == info[field]
  groups = root.findall("*[@class='panel']")
  assert [g.get("data-parameter") for g in groups] == info["parameters"]
  return groups


def projection(panel):
  def attr(key):
    return float(panel.get("data-" + key))
  left, top, w, h = map(attr, ["left", "top", "width", "height"])
  x0, x1, y0, y1 = map(attr, ["x-min", "x-max", "y-min", "y-max"])
  assert x1 > x0 and y1 > y0 and w > 0 and h > 0

  def position(x, y):
    assert x0 <= x <= x1 and y0 <= y <= y1
    return left + (x - x0) * w / (x1 - x0), top + (y1 - y) * h / (y1 - y0)
  return position


def lines(panel, chains, length):
  position = projection(panel)
  paths = panel.findall("*[@class='chain']")
  assert len(paths) == chains
  series = []
  for index, path in enumerate(paths, 1):
    assert int(path.get("data-chain")) == index
    draws = list(map(float, path.get("data-values").split(",")))
    d = path.get("d")
    assert d.startswith("M") and re.fullmatch(r"M[^ML]+(?:L[^ML]+)+", d)
    coords = d[1:].split("L")
    assert len(coords) == len(draws) == length
    for i, (pair, value) in enumerate(zip(coords, draws)):
      x, y = map(float, pair.split())
      px, py = position(i, value)
      close(x, px, 1e-9)
      close(y, py, 1e-9)
    series.append(draws)
  return series


def histogram(panel, pooled, count):
  position = projection(panel)
  bars = panel.findall("*[@class='bin']")
  assert len(bars) == count
  lo, hi = min(pooled), max(pooled)
  assert hi > lo
  for i, bar in enumerate(bars):
    a = float(bar.get("data-lower"))
    b = float(bar.get("data-upper"))
    close(a, lo + i * (hi - lo) / count)
    close(b, lo + (i + 1) * (hi - lo) / count)
    # Check exact endpoint membership against the full sorted series.
    n = bisect_right(pooled, b) if i + 1 == count else bisect_left(pooled, b)
    n -= bisect_left(pooled, a)
    assert int(bar.get("data-count")) == n
    density = float(bar.get("data-density"))
    close(density, n / (len(pooled) * (b - a)))
    x, y = position(a, density)
    x2, y2 = position(b, 0)
    for name, expected in zip(["x", "y", "width", "height"], [x, y, x2 - x, y2 - y]):
      close(bar.get(name), expected, 1e-9)


def verify(path, events):
  assert len(events) == 6
  fit = events[1]["data"]
  assert (fit["outcome"], fit["predictors"], fit["observation_count"]) == ("y1", ["x1"], 1000)
  assert (fit["draws"], fit["chains"], fit["seed"]) == (2000, 4, 10101)
  assert [e["name"] for e in fit["estimates"]] == ["Intercept", "x1", "sigma"]
  trace, density, acf = [panels(path, e, fit) for e in events[3:]]
  bins = min(30, max(5, fit["chains"] * fit["draws"] // 2))
  lag = min(30, fit["draws"] - 1)
  assert events[4]["data"]["bins"] == bins and events[5]["data"]["max_lag"] == lag

  points = lags = 0
  for j, result in enumerate(fit["estimates"]):
    chains = lines(trace[j], fit["chains"], fit["draws"])
    correlations = lines(acf[j], fit["chains"], lag + 1)
    for values, actual in zip(chains, correlations):
      avg = statistics.fmean(values)
      centered = [v - avg for v in values]
      ss = math.fsum(x * x for x in centered)
      assert ss > 0
      for k, v in enumerate(actual):
        close(v, math.fsum(x * y for x, y in zip(centered, centered[k:])) / ss)
        lags += 1
    pooled = sorted(v for row in chains for v in row)
    points += len(pooled)
    histogram(density[j], pooled, bins)
    close(result["mean"], statistics.fmean(pooled))
    close(result["sd"], statistics.stdev(pooled))
    cuts = statistics.quantiles(pooled, n=40, method="inclusive")
    close(result["ci_lower"], cuts[0])
    close(result["ci_upper"], cuts[-1])
  print(f"Checked {points} draws, {lags} lag values, {bins * len(trace)} bins and all positions")


if __name__ == "__main__":
  if len(sys.argv) != 4 or not __debug__:
    raise SystemExit("usage: python3 verify_diagnostics.py BINARY observations.csv FRESH_DIRECTORY")
  exe, obs, work = map(lambda p: Path(p).resolve(), sys.argv[1:])
  work.mkdir(parents=True)
  first, second = work / "first", work / "second"
  records = run(exe, obs, first)
  verify(first, records)
  run(exe, obs, second)
  for filename in ["diagnostics.jsonl", "trace.svg", "density.svg", "autocorrelation.svg"]:
    assert (first / filename).read_bytes() == (second / filename).read_bytes()
  print("Both runs produced identical JSON and three identical SVG files")
