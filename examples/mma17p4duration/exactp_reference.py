"""Independent exactp reference for the 40-slope full-time exit analysis.

Extract polynomial coefficients by Fourier inversion after a Bernoulli tilt.
Run with the source duration.csv and a new output directory. See exactp.md.
"""
import csv
import math
from pathlib import Path
import sys

import numpy as np
from scipy.optimize import brentq
from scipy.special import expit
from scipy.stats import chi2, norm, rankdata


TERMS = """reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose
stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa
bluecoll mining constr transp trade fire services pubadmin year85 year87 year89
midatl encen wncen southatl escen wscen mountain pacific""".split()


def moments(x, eta, d, refine):
  """log e_d(exp(eta)), mean and covariance of the selected X sum."""
  n, k = x.shape
  if n == d:
    return eta.sum(), x.sum(axis=0), np.zeros((k, k))
  a = brentq(lambda u: expit(eta+u).sum()-d, -eta.max()-40., 40.-eta.min())
  q = expit(eta+a)
  # Fix the tilt and the centering vector while differentiating. Each
  # size-d subset has the same centering offset. This limits cancellation.
  center = (q @ x)/d
  Z = x-center
  grid = 2*(n//2)+1
  if grid <= n:
    grid += 2
  if refine:
    grid = 2*grid+1
  mass = 0.
  mean = np.zeros(k)
  second = np.zeros((k, k))
  diag = np.zeros(n)
  # F(z) is a degree-n polynomial. Evaluate the complete grid in conjugate
  # pairs, in blocks. Odd order excludes the possible zero of a factor at -1.
  for start in range(0, grid//2+1, 128):
    j = np.arange(start, min(start+128, grid//2+1))
    phase = 2j*np.pi*j/grid
    z = np.exp(phase[:, None])
    f = 1-q+q*z
    w = f.prod(axis=1)*np.exp(-d*phase)*np.where(j == 0, 1., 2.)/grid
    p = q*z/f
    v = p @ Z
    mass += w.real.sum()
    mean += (w @ v).real
    # Ordinary transpose, without complex conjugation.
    second += (v.T @ (w[:, None]*v)).real
    diag += (w @ (p*(1-p))).real
  assert 0 < mass <= 1.
  mean /= mass
  V = (second + Z.T @ (diag[:, None]*Z))/mass - np.outer(mean, mean)
  logden = np.logaddexp(0., eta+a).sum()-d*a+math.log(mass)
  return logden, mean+d*center, (V+V.T)/2


def reference(source, out):
  with open(source, newline="") as f:
    data = [{key: float(v) for key, v in row.items()} for row in csv.DictReader(f)]
  for row in data:
    row["rr_ui"] = row["reprate"]*row["ui"]
    row["dr_ui"] = row["disrate"]*row["ui"]
  n, k = len(data), len(TERMS)
  assert [r["source_row"] for r in data] == list(range(1, n+1))
  t = np.array([r["spell"] for r in data])
  event = np.array([r["censor1"] for r in data])
  X = np.array([[r[s] for s in TERMS] for r in data])
  assert np.isfinite(X).all() and (t > 0).all() and np.isin(event, [0, 1]).all()
  center, scale = X.mean(axis=0), X.std(axis=0)
  Z = (X-center)/scale
  times = np.unique(t[event == 1])
  risk = [t >= u for u in times]
  fail = [(t == u) & (event == 1) for u in times]
  Y = np.array([int(r.sum()) for r in risk])
  D = np.array([int(f.sum()) for f in fail])
  null = -sum(math.log(math.comb(int(y), int(d))) for y, d in zip(Y, D))

  def evaluate(theta, refine=False):
    ll, U, I = 0., [], []
    eta = Z @ theta
    for r, f, d in zip(risk, fail, D):
      logden, mu, V = moments(Z[r], eta[r], d, refine)
      ll += eta[f].sum()-logden
      U.append(Z[f].sum(axis=0)-mu)
      I.append(V)
    return ll, np.array(U), np.array(I)

  theta = np.zeros(k)
  for iteration in range(20):
    ll, U, I = evaluate(theta)
    if iteration == 0:
      assert abs(ll-null) < 1e-9
    delta = np.linalg.solve(I.sum(axis=0), U.sum(axis=0))
    if np.max(np.abs(delta)) < 1e-12:
      break
    theta += delta
  else:
    raise RuntimeError("unconverged independent fit")
  # Verify every knot's derivatives on an independently sized grid.
  refined = evaluate(theta, True)
  for a, b in zip((ll, U, I), refined):
    np.testing.assert_allclose(a, b, rtol=1e-10, atol=1e-10)
  ll, U, I = refined
  info = I.sum(axis=0)
  assert np.max(np.abs(U.sum(axis=0))) < 1e-8
  b = theta/scale
  V = np.linalg.inv(info)/np.outer(scale, scale)
  se = np.sqrt(V.diagonal())
  z = b/se
  half = norm.ppf(.975)*se
  lr = 2*(ll-null)
  wald = theta @ info @ theta
  print(n, "rows", k, "slopes", len(times), "knots", "null", null, "ll", ll)
  ph = []
  for method, h in (
      ("identity", times), ("log", np.log(times)),
      ("rank", np.array([rankdata(t)[t == u][0] for u in times])),
      ("km", 1-np.r_[1., np.cumprod(1-D/Y)[:-1]])):
    h = h-np.average(h, weights=D)
    score = h @ U
    cross = (h[:, None, None]*I).sum(axis=0)
    W = ((h*h)[:, None, None]*I).sum(axis=0)-cross @ np.linalg.solve(info, cross)
    for name, value in zip(TERMS, score**2/W.diagonal()):
      ph.append([method, name, value, 1, chi2.sf(value, 1)])
    stat = score @ np.linalg.solve(W, score)
    ph.append([method, "GLOBAL", stat, k, chi2.sf(stat, k)])
    print(method, stat, chi2.sf(stat, k))

  knots = []
  w = np.exp(Z @ theta)
  H, KP, jump = np.zeros((3, n))
  base = prod = 0.
  for u, r, f, y, d in zip(times, risk, fail, Y, D):
    step = d/w[r].sum()
    base += step
    H[r] += w[r]*step
    jump[t == u] = w[t == u]*step
    other = w[r & ~f].sum()
    v = w[f]
    kp = brentq(lambda h: (v/np.expm1(h*v)).sum()-other,
                1e-16, d/other+1., xtol=1e-16) if other else math.inf
    KP[r] += kp*w[r]
    prod += kp
    knots.append([0, u, y, d, step, base, math.exp(-base), math.exp(-prod)])
  out.mkdir()
  def save(name, fields, rows):
    with (out/(name+".csv")).open("x", newline="") as f:
      writer = csv.writer(f, lineterminator="\n")
      writer.writerow(fields.split())
      writer.writerows(rows)
  save("model", "term b se z p lo hi "+" ".join(f"X{j+1}" for j in range(k)),
       ([TERMS[i], b[i], se[i], z[i], 2*norm.sf(abs(z[i])), b[i]-half[i],
         b[i]+half[i], *V[i]] for i in range(k)))
  save("model_summary", "n G events k null ll lr lrp wald wp",
       [[n, n, D.sum(), k, null, ll, lr, chi2.sf(lr, k), wald, chi2.sf(wald, k)]])
  save("ph", "method term chi df p", ph)
  save("means", "g term mean", zip(np.zeros(k, int), TERMS, center))
  save("knots", "g t Y D delta base S kp", knots)
  save("points", "row g xb H S kp jump martingale",
       zip(range(1, n+1), np.zeros(n, int), X @ b, H, np.exp(-H), np.exp(-KP), jump, event-H))


if __name__ == "__main__":
  reference(sys.argv[1], Path(sys.argv[2]))
