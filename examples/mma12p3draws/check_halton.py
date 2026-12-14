#!/usr/bin/env python3
"""Check the two-dimensional normal draw comparison against independent sequences."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

import numpy as np
import scipy
from scipy.special import ndtri
from scipy.stats import qmc

from verify_draws import HERE, pixel, rows


FILES = ["normal_draws.csv", "coverage.csv", *(f"figure_12_1_panel{i}.svg" for i in range(1, 5))]


def reference(first, seed):
  # SciPy indexes the origin at zero.
  halton = qmc.Halton(d=2, scramble=False)
  halton.fast_forward(first)
  quasi = halton.random(100)
  modulus = 2147483647
  # Jump directly to each state, independent of the recursive SQL evaluation.
  sequence = [seed * pow(16807, k, modulus) % modulus / modulus for k in range(1, 601)]
  pseudo = np.array(sequence).reshape(3, 100, 2)
  return (pseudo[0], quasi, pseudo[1], pseudo[2])


def check_raster(path):
  raw = path.read_bytes()
  if sha256(raw).hexdigest() != "a4567b8d0cc5716f9adb048cc18525c881b0298d7c5814f1d1212be345c17cf5":
    raise ValueError("expected the second 454 by 369 PPM on printed page 411")
  image = np.frombuffer(raw.split(b"\n", 3)[3], dtype=np.uint8).reshape(369, 454, 3)[:, :, 0]
  z = ndtri(qmc.Halton(d=2, scramble=False).random(121)[1:])
  x = np.rint(242 + 51.25 * z[:, 1]).astype(int)
  y = np.rint(167 - 38.875 * z[:, 0]).astype(int)
  # Require a majority of dark pixels in a five-pixel square. A thin axis
  # alone is insufficient. Check the omitted points and the next one too.
  counts = np.array([np.sum(image[j-2:j+3, i-2:i+3] < 150) for i, j in zip(x, y, strict=True)])
  np.testing.assert_array_equal(np.flatnonzero(counts >= 13) + 1, np.arange(20, 120))
  print(f"Panel 2 raster matches indices 20 through 119. "
        f"Inside minimum {min(counts[19:119])}, outside maximum {max(counts[119], *counts[:19])}.")


def check_svg(path, z, span):
  root = ET.parse(path).getroot()
  attrs = root.attrib
  np.testing.assert_allclose([float(attrs[f"data-{key}"]) for key in ("x-min", "x-max", "y-min", "y-max")],
                             np.array([-1, 1, -1, 1]) * 1.1 * span, rtol=0, atol=2e-15)
  marks = [e.attrib for e in root.iter() if e.get("class") == "scatter-point"]
  np.testing.assert_array_equal([int(m["data-row-index"]) for m in marks], np.arange(100))
  coords = [[float(m[key]) for key in ("data-y", "data-x", "data-display-y")] for m in marks]
  np.testing.assert_allclose(coords, z[:, [0, 1, 0]], rtol=0, atol=5e-13)
  actual = [[float(m["cx"]), float(m["cy"])] for m in marks]
  np.testing.assert_allclose(actual, [pixel(root, x, y) for y, x in z], rtol=0, atol=1e-10)
  lines = [e.attrib for e in root.iter() if e.get("class") == "line-series"]
  for line, name, endpoints in zip(lines, ("horizontal", "vertical"),
                                   ([[-span, 0], [span, 0]], [[0, -span], [0, span]]), strict=True):
    if line["data-variable"] != name:
      raise ValueError(f"{path}: incorrect line order")
    xs, ys = [np.fromstring(line[f"data-{axis}-values"], sep=",") for axis in ("x", "y")]
    np.testing.assert_array_equal([[xs[0], ys[0]], [xs[-1], ys[-1]]], endpoints)
    if np.any(ys if name == "horizontal" else xs):
      raise ValueError(f"{path}: reference line has moved")


def check(directory, first, seed):
  source = rows(directory / FILES[0])
  summary = rows(directory / FILES[1])
  if len(source) != 400 or len(summary) != 4:
    raise ValueError("unexpected sample or summary size")
  uniforms = reference(first, seed)
  span = max(4, np.ceil(np.abs(ndtri(uniforms)).max()))
  errors = []
  for panel, (u, row, start) in enumerate(zip(uniforms, summary, [1, first, 101, 201], strict=True), 1):
    group = source[(panel - 1) * 100:panel * 100]
    method = "halton" if panel == 2 else "pseudo"
    for i, r in enumerate(group):
      if (r["method"], int(r["panel"]), int(r["i"]), r["seed"], int(r["draw_index"])) != (
        method, panel, i+1, "" if panel == 2 else str(seed), start+i
      ):
        raise ValueError(f"incorrect panel {panel} or draw index {i+1}")
    for fields, expected, tol in [(("u1", "u2"), u, 6e-16), (("z1", "z2"), ndtri(u), 5e-13)]:
      actual = np.array([[float(r[key]) for key in fields] for r in group])
      np.testing.assert_allclose(actual, expected, rtol=0, atol=tol)
      errors.append(np.abs(actual-expected).max())
    z = ndtri(u)
    cells = np.histogram2d(u[:, 0], u[:, 1], bins=10, range=[[0, 1], [0, 1]])[0]
    if (int(row["panel"]), row["method"], int(row["n"]), int(row["empty_cells"]),
        int(row["max_occupancy"])) != (panel, method, 100, np.sum(cells == 0), cells.max()):
      raise ValueError(f"incorrect coverage for panel {panel}")
    fields = ("mean_z1", "mean_z2", "sd_z1", "sd_z2", "correlation", "centered_discrepancy")
    actual = [float(row[key]) for key in fields]
    expected = [*z.mean(axis=0), *z.std(axis=0, ddof=1), np.corrcoef(z.T)[0, 1],
                qmc.discrepancy(u, method="CD")]
    np.testing.assert_allclose(actual, expected, rtol=0, atol=2e-13)
    errors.append(np.abs(np.subtract(actual, expected)).max())
    check_svg(directory / FILES[panel+1], z, span)
  print(f"Index {first}, seed {seed}. Max errors for uniforms, normals and summaries "
        + ", ".join(f"{v:.3g}" for v in np.max(np.array(errors).reshape(4, 3), axis=0)))


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("fresh_directory", type=Path)
  parser.add_argument("--panel", type=Path, help="optional PPM from the 2005 print panel")
  args = parser.parse_args()
  print(f"NumPy {np.__version__} and SciPy {scipy.__version__}")
  if args.panel:
    check_raster(args.panel)
  args.fresh_directory.mkdir()
  for first, seed in [(20, 12345), (21, 12345), (1, 1), (1000000, 2147483646)]:
    work = args.fresh_directory / str(first)
    work.mkdir()
    data = f"first_index,seed\n{first},{seed}\n"
    if first == 20 and data != (HERE / "halton_design.csv").read_text():
      raise ValueError("shipped design changed")
    for mode in ("json", "text"):
      directory = work / mode
      directory.mkdir()
      (directory / "halton_design.csv").write_text(data)
      result = subprocess.run([args.binary.resolve(), "--" + mode, "-f", HERE / "halton.td"],
                              cwd=directory, check=True, text=True, capture_output=True)
      if mode == "json":
        events = [json.loads(line) for line in result.stdout.splitlines()]
        plots = [e["data"] for e in events if e["result_type"] == "PlotArtifactResult"]
        if [p["path"] for p in plots] != FILES[2:] or any(
          p["scatter"]["point_count"] != 100 or p["candidate_rows"] != 104 for p in plots
        ):
          raise ValueError("plot metadata mismatch")
    for name in FILES:
      if (work / "json" / name).read_bytes() != (work / "text" / name).read_bytes():
        raise ValueError(f"inconsistent {name} across modes")
    check(work / "json", first, seed)


if __name__ == "__main__":
  main()
