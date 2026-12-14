"""Generate exact rational checks for the truncated-power definition."""
from fractions import Fraction as Q
from pathlib import Path


def basis(x, knots):
  k = list(map(Q, knots))
  a, b = k[-2:]
  cube = lambda t: max(Q(x) - t, 0)**3
  return [Q(x)] + [
    (cube(c) - ((b - c)*cube(a) - (a - c)*cube(b))/(b - a))/(b - k[0])**2
    for c in k[:-2]
  ]


cases = [
  ([-4, 1, 3], [-8, -4, -3, 0, 1, 2, 3, 4, 10**7, 10**300]),
  ([8, 10, 12, 14, 16], list(range(3, 19))),
  ([-4, -3, -2, 0, 1, 5, 9], [Q(i, 2) for i in range(-12, 22)]),
  ([0, 2, 5, 7, 13, 14], [0, 1, 5, Q(11,2), 12, 13, Q(27,2), 14, 15, 10**150]),
  # A nonuniform binary64 grid whose coordinate cubes overflow.
  ([i*2**450 for i in [0, 1, 3, 7]], [i*2**449 for i in [-1, 0, 1, 6, 9, 14, 25]]),
  # Cubing a distance first would underflow.
  ([Q(i, 2**500) for i in [-4, -1, 3, 5]],
   [Q(i, 2**500) for i in [-7, -4, -2, 0, 2, 3, 4, 5, 10]]),
  # Squaring a normalized distance first would underflow. Exercise all
  # three polynomial segments and a distant right tail.
  ([-2**760, 0, 2**200, 2**201], [2**199, 2**200, 3*2**199, 2**201, 2**1000]),
  ([-2**700, 0, Q(1, 2**500), 2**699], [2**698, 2**699, 2**1000]),
  # Finite coordinates whose difference overflows beyond the upper knot.
  ([-3*2**1022, -3*2**1022+2**1015, -2**1023], [2**1023]),
]
values = lambda numbers: " ".join(format(float(v), ".17g") for v in numbers)
with Path("basis.csv").open("w", encoding="ascii") as out:
  print("knots,x,basis", file=out)
  for knots, points in cases:
    for x in points:
      print(values(knots), values([x]), values(basis(x, knots)), sep=",", file=out)
