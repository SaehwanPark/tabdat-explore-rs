"""Audit calibrated slope limits and all rendered coordinates with independent R output."""
import json
import math
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

from check_sandwich import read


def audit(events, ref):
  stream = [json.loads(line) for line in events.read_text().splitlines()]
  assert all("error" not in item and item["schema_version"] == 1 for item in stream)
  plots = [item["data"] for item in stream if item["result_type"] == "QuantileSlopePlotResult"]
  real = plots[0]["analysis"]["outcome"] == "lnmed"
  names = ["iid", "matched", "cluster"] if real else ["iid", "cluster", "pointwise"]
  counts = [int(r["n"]) for r in read(ref / "counts.csv")]
  b = 200 if real else 80
  assert len(counts) == b
  assert (min(counts), max(counts)) == ((4846, 5179) if real else (93, 108))
  numbers = vertices = 0
  max_error = 0.

  def close(x, y, screen=False):
    nonlocal numbers, max_error
    error = abs(float(x) - float(y))
    assert math.isfinite(error) and error <= (1e-8 if screen else 1e-10), (x, y, error)
    if not screen:
      max_error = max(max_error, error)
      numbers += 1

  for name, result in zip(names, plots, strict=True):
    joint = name != "pointwise"
    cluster = name in ("cluster", "pointwise")
    tag = "cluster" if cluster else name
    expected = read(ref / f"{tag}.csv")
    rows = [{k: float(v) for k, v in row.items()} for row in expected]
    q = len(rows)
    assert q == ((19 if name == "iid" else 7) if real else 3)
    n = 5006 if real else (100 if cluster else 101)
    source = 5999 if real else 103
    a = result["analysis"]
    unit = "whole_cluster" if cluster else "iid"
    assert a["estimator"] == f"{unit}_pairs_bootstrap_quantile_slope_bands"
    assert a["covariance_convention"] == f"common_{unit}_pairs_b_minus_1"
    assert a["simultaneous_coverage"] is joint and a["confidence_level"] == 95
    assert a["sample"] == {"total_observations": source, "dropped_observations": source - n}
    assert a["observation_count"] == n and a["replications"] == b
    assert a["seed"] == ("10101" if real else "918273")
    assert a["coefficient"] == ("lntotal" if real else "z")
    assert a["quantiles"] == [r["quantile"] for r in rows]
    if cluster:
      assert a["cluster_variable"] == ("commune" if real else "group")
      assert a["cluster_count"] == len(a["cluster_sizes"]) == (194 if real else 20)
      assert sum(a["cluster_sizes"]) == n
      assert a["replicate_observation_counts"] == counts
    else:
      assert "cluster_variable" not in a and "replicate_observation_counts" not in a
    if joint:
      assert a["band_method"] == "simultaneous_grid_sup_t_type1"
      assert a["reference_distribution"] == "bootstrap_max_absolute_standardized_deviation"
      assert a["coverage_scope"] == "one_slope_on_requested_grid"
      assert a["critical_value_rank"] == (190 if real else 76)
      assert a["approximate_inference"] is True
      critical = rows[0]["critical_value"]
    else:
      assert a["band_method"] == "pointwise_normal_fixed_1.96"
      assert "critical_value_rank" not in a
      critical = 1.96
      for r in rows:
        r["lower"] = r["estimate"] - critical * r["standard_error"]
        r["upper"] = r["estimate"] + critical * r["standard_error"]
    ols = rows[0]["ols_coefficient"]
    close(a["ols_coefficient"], ols)
    close(a["critical_value"], critical)
    for point, row in zip(a["points"], rows, strict=True):
      for key in ("quantile", "estimate", "standard_error", "lower", "upper"):
        close(point[key], row[key])

    root = ET.parse(events.parent / f"{name}.svg").getroot()
    assert root.get("data-point-count") == str(q)
    assert root.get("data-band-method") == a["band_method"]
    assert root.get("data-simultaneous-coverage") == str(joint).lower()
    close(root.get("data-critical-value"), critical)
    xs = a["quantiles"]
    axis = root.findall(".//*[@class='grid-quantile']")
    assert [float(v.text) for v in axis] == xs
    low = min(ols, min(r["lower"] for r in rows))
    high = max(ols, max(r["upper"] for r in rows))

    def px(t):
      return 90 + 730 * ((t - xs[0]) / (xs[-1] - xs[0]) + .05) / 1.1

    def py(v):
      return 75 + 400 * ((high - v) / (high - low) + .05) / 1.1

    paths = root.findall(".//*[@class='quantile-slope-series']")
    series = ["upper_95_band", "quantile_slope", "lower_95_band", "ols_slope"]
    for path, key, label in zip(paths, ["upper", "estimate", "lower", "ols"], series, strict=True):
      assert path.get("data-series") == label
      pairs = [(r["quantile"], r[key]) for r in rows] if key != "ols" else [(xs[0], ols), (xs[-1], ols)]
      coords = re.findall(r"[ML]([^ML\s]+)\s+([^ML\s]+)", path.get("d"))
      for (x, y), (t, value) in zip(coords, pairs, strict=True):
        close(x, px(t), True)
        close(y, py(value), True)
        vertices += 1
    dots = root.findall(".//*[@class='grid-estimate']")
    intervals = root.findall(".//*[@class='grid-interval']")
    for dot, line, row in zip(dots, intervals, rows if joint else [], strict=True):
      x = px(row["quantile"])
      close(dot.get("cx"), x, True)
      close(dot.get("cy"), py(row["estimate"]), True)
      a1, a2, a3 = re.fullmatch(r"M(\S+) ([^V]+)V(\S+)", line.get("d")).groups()
      close(a1, x, True)
      close(a2, py(row["upper"]), True)
      close(a3, py(row["lower"]), True)
      vertices += 3
  print(f"{numbers} comparisons, {vertices} SVG vertices, {b} group draw sizes. "
        f"Max absolute error {max_error:.3g}")


if __name__ == "__main__":
  audit(*map(Path, sys.argv[1:]))
