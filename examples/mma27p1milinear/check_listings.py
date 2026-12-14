"""Check the case-1 MIANALYZE listings at the precision of the supplied fits."""

from decimal import Decimal
from hashlib import sha256
from itertools import combinations
import re


LISTINGS = {
  "linear1": ("mma27p2milinear", "0d0633bf3758205423cd909fb20a6b05c6c19ed729eca35e05ad7ce379ef7074"),
  "logit1": ("mma27p4milogit", "81b86bcfc2ed7a88a538113a7030688d240aecec5a3802c998149d3d0ae5c288"),
}


def half(value):
  return Decimal(5).scaleb(value.as_tuple().exponent - 1)


def compatible(value, bounds, label):
  printed = Decimal(value)
  lo, hi = bounds
  if printed + half(printed) < lo or printed - half(printed) > hi:
    raise ValueError(f"{label}: {printed} outside rounding bounds {bounds}")


def check_listing(directory, case, native):
  """Compare a closed set of SAS summaries and report signed native differences."""
  stem, digest = LISTINGS[case]
  path = directory / f"{stem}.lst"
  content = path.read_bytes()
  if sha256(content).hexdigest() != digest:
    raise ValueError(f"{path}: author SHA-256 mismatch")
  fits, mi = content.decode("ascii").split("The MIANALYZE Procedure")
  variance, effects, _ = mi.split("Multiple Imputation Parameter Estimates")
  for row in native:
    if int(row["spacing"]) != 1000:
      continue
    name = row["parameter"]
    prefix = rf"(?im)^[ \t]*{name}[ \t]+"
    pairs = re.findall(prefix + r"1\s+(-?\d+\.\d+)\s+(\d+\.\d+)", fits)
    if len(pairs) != 10:
      raise ValueError(f"{path}: expected ten fits for {name}")
    estimates = [Decimal(q) for q, _ in pairs]
    errors = [Decimal(s) for _, s in pairs]
    # Sum of squared pairwise differences divided by m*(m-1)
    # equals the sample variance. Bound each difference before squaring.
    differences = [(abs(a - b), half(a) + half(b)) for a, b in combinations(estimates, 2)]
    mean, within, between, total = [], [], [], []
    for sign in (-1, 1):
      mean.append(sum(q + sign * half(q) for q in estimates) / 10)
      w = sum((s + sign * half(s))**2 for s in errors) / 10
      b = sum(max(0, distance + sign * radius)**2 for distance, radius in differences) / 90
      within.append(w)
      between.append(b)
      total.append(w + Decimal("1.1") * b)
    v, = re.findall(prefix + r"(.+)", variance)
    p, = re.findall(prefix + r"(.+)", effects)
    qbar, se, _, _, _, minimum, maximum = p.split()
    b, w, t = v.split()[:3]
    for field, value, bounds in (
      ("mean", qbar, mean), ("SE", se, [x.sqrt() for x in total]),
      ("between", b, between), ("within", w, within), ("total", t, total),
      ("minimum", minimum, [min(q + s * half(q) for q in estimates) for s in (-1, 1)]),
      ("maximum", maximum, [max(q + s * half(q) for q in estimates) for s in (-1, 1)]),
    ):
      compatible(value, bounds, f"{case} {name} {field}")
    print(f"{case} {name} native minus SAS at 1000 "
          f"coefficient {float(row['estimate']) - float(qbar):+.6f} "
          f"SE {float(row['standard_error']) - float(se):+.6f}")
