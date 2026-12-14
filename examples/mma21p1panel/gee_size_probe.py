#!/usr/bin/env python3
"""Explore one historical sampling hypothesis. Never used by the native estimator."""
from collections import Counter
import csv
from decimal import Decimal
from math import comb
from pathlib import Path
import sys

G = 532
B = 500


def kiss32(seed):
  # Stata Functions Reference Manual, release 14, pp. 75–76.
  assert 0<=seed<1<<31
  x,y,z,w = seed,521288629,362436069,2262615
  mask = (1<<32)-1
  skip = 0 if seed==123456789 else 100
  while True:
    x = (69069*x+1234567)&mask
    y ^= (y<<13)&mask
    y ^= y>>17
    y ^= (y<<5)&mask
    z = 65184*(z&65535)+(z>>16)
    w = 63663*(w&65535)+(w>>16)
    value = (x+y+z+(w<<16))&mask
    if skip:
      skip -= 1
    elif value:
      yield value


def probability(g,limit):
  # Number of length-k assignments after adding each possible recipient.
  # For a new recipient of r copies, choose its r ordered positions.
  counts = [1]+[0]*g
  for _ in range(g):
    counts = [sum(comb(k,r)*counts[k-r] for r in range(min(limit,k)+1))
              for k in range(g+1)]
  return Decimal(counts[g])/Decimal(g**g)


def samples(tie_breaks):
  u = kiss32(10001)
  for _ in range(B):
    draw = [(next(u)*G)>>32 for _ in range(G)]
    if tie_breaks:
      # A second block of G uniforms can break sorting ties. Preserve the
      # counts and deliberately make no claim about historical row ordering.
      for _ in range(G):
        next(u)
    yield draw


def main(path):
  assert probability(2,1)==Decimal("0.5")
  assert probability(3,3)==1
  p = probability(G,4)
  print(f"At most four copies: probability {p:.10f}, expected {B*p:.4f}, SD {(B*p*(1-p)).sqrt():.4f}")
  with path.open("x",newline="") as f:
    writer = csv.writer(f)
    writer.writerow(["uniform_blocks","replicate","max_copies","indices"])
    for blocks in (1,2):
      maxima = Counter()
      for i,draw in enumerate(samples(blocks==2),1):
        assert len(draw)==G and min(draw)>=0 and max(draw)<G
        highest = max(Counter(draw).values())
        maxima[highest] += 1
        writer.writerow([blocks,i,highest,":".join(map(str,draw))])
      print(f"{blocks} blocks, frequency by maximum copies {dict(sorted(maxima.items()))}")
      assert sum(n for k,n in maxima.items() if k<=4)==(65 if blocks==1 else 72)


if __name__=="__main__":
  if len(sys.argv)!=2:
    raise SystemExit("usage: gee_size_probe.py fresh_draws.csv")
  main(Path(sys.argv[1]))
