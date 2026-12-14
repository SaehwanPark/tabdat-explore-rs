#!/usr/bin/env python3
"""Independently solve the 72-instrument systems from the original decimal levels."""
from decimal import Decimal as D, getcontext
from hashlib import sha256
import json
from pathlib import Path
import sys

if len(sys.argv) != 3 or not __debug__:
  raise SystemExit("usage: python3 stacked_precision.py MOMprecise.dat json-directory")
source, output = map(Path, sys.argv[1:])
assert sha256(source.read_bytes()).hexdigest() == "332c875eaa00ecc08a16c75424e4c56aa3fcf13c6ee5049768ed3d08a2bfef9c"
getcontext().prec = 60

def dot(a,b):
  return sum(x*y for x,y in zip(a,b))

def solve(a,b):
  """Gaussian elimination with partial pivoting and one right-hand side."""
  n = len(a)
  rows = [list(row)+[value] for row,value in zip(a,b)]
  for j in range(n):
    p = max(range(j,n), key=lambda i: abs(rows[i][j]))
    rows[j],rows[p] = rows[p],rows[j]
    for i in range(j+1,n):
      if rows[i][j]:
        f = rows[i][j]/rows[j][j]
        for k in range(j+1,n+1):
          rows[i][k] -= f*rows[j][k]
  x = [D(0)]*n
  for j in reversed(range(n)):
    x[j] = (rows[j][-1]-dot(rows[j][j+1:n],x[j+1:]))/rows[j][j]
  return x

def gram(rows):
  cols = list(zip(*rows))
  a = [[D(0)]*len(cols) for _ in cols]
  for i,v in enumerate(cols):
    for j in range(i+1):
      a[i][j] = a[j][i] = dot(v,cols[j])
  return a

def results(file, kind):
  records = [json.loads(s,parse_float=D) for s in (output/file).read_text().splitlines()]
  return [r["data"] for r in records if r["result_type"] == kind+"Result"]

# Each year contributes one nonzero nine-column block per worker.
raw = list(map(D,source.read_text().split()))
assert len(raw) == 5320*8
data = [raw[i:i+8] for i in range(0,len(raw),8)]
x, z = [], []
for person in range(532):
  panel = data[10*person:10*(person+1)]
  assert all(row[6:] == [person+1,1979+t] for t,row in enumerate(panel))
  for t in range(2,10):
    x.append([panel[t][j]-panel[t-1][j] for j in range(6)])
    z.append([panel[t-lag][j] for lag in (1,2) for j in (3,4,2,5)] + [panel[t-2][1]])
n, l = len(x), 72
y, *changes = list(zip(*x))
zz = [[D(0)]*l for _ in range(l)]
for t in range(8):
  for j,row in enumerate(gram(z[t::8])):
    zz[t*9+j][t*9:t*9+9] = row

def scores(u):
  return [[v*u[i+t] for t in range(8) for v in z[i+t]] for i in range(0,n,8)]

def sums(u):
  return list(map(sum,zip(*scores(u))))

# Moment equations A'W(b-A beta)=0. Solve directly in the original units.
a = list(map(sums,changes))
b = sums(y)
def gmm(s):
  wa = [solve(s,col) for col in a]
  info = [[dot(left,right) for left in a] for right in wa]
  beta = solve(info,[dot(col,b) for col in wa])
  u = [r[0]-dot(r[1:],beta) for r in x]
  return beta,u,info,wa

_, u1, _, _ = gmm(zz)
s1 = gram(scores(u1))
beta, u2, info, wa = gmm(s1)
final = scores(u2)
s2 = gram(final)
m = list(map(sum,zip(*final)))
fixed_j, updated_j = (dot(m,solve(s,m)) for s in (s1,s2))
# Only the information matrix changes for the author's SE.
updated_info = [[dot(col,row) for col in a] for row in (solve(s2,v) for v in a)]
fixed_v = gram([solve(info,[dot(col,score) for col in wa]) for score in final])
updated_v = [solve(updated_info,[D(i==j) for i in range(5)]) for j in range(5)]
gmm_fit = results("hours.jsonl","ClusterGmm")[1]
errors = {}
def compare(key,actual,expected,bound):
  delta = abs(actual-expected)
  assert delta < D(bound), (key,delta,expected)
  errors[key] = max(errors.get(key,0),delta)

for i,row in enumerate(gmm_fit["coefficients"]):
  compare("beta",row["value"],beta[i],"1e-10")
  for j in range(5):
    compare("fixed V",gmm_fit["fixed_weight_sandwich_covariance"][i][j],fixed_v[i][j],"1e-10")
    compare("updated V",gmm_fit["author_updated_inverse_information_covariance"][i][j],updated_v[i][j],"1e-10")
compare("fixed J",gmm_fit["fixed_weight_j"],fixed_j,"1e-9")
compare("updated J",gmm_fit["author_updated_j"],updated_j,"1e-9")
print("Stacked GMM objectives", fixed_j, updated_j)
print("Maximum absolute errors", {k:format(v,".3g") for k,v in errors.items()})

# Centering Z removes the auxiliary intercept. With Q = Zc'Zc, theta = Q^-1 Zc'y
# and M the clustered score cross-product, Wald = (Q theta)' M^-1 (Q theta)/CR1.
zbar = [v/n for v in sums([D(1)]*n)]
q = [[zz[i][j]-n*zbar[i]*zbar[j] for j in range(l)] for i in range(l)]
correction = D(532)/531*(n-1)/(n-l-1)
tests = results("wage.jsonl","Test")[:1]+results("other.jsonl","Test")
assert len(tests)==5
for name,dep,test,tol in zip(["dlnwg","dkids","dageh","dagesq","ddisab"],changes,tests,
    ["2e-8","3e-8","1e-8","3e-6","2e-7"]):
  total_y = sum(dep)
  rhs = [v-c*total_y for v,c in zip(sums(dep),zbar)]
  slopes = solve(q,rhs)
  intercept = total_y/n-dot(zbar,slopes)
  u = [dep[i]-intercept-dot(z[i],slopes[9*(i%8):9*(i%8+1)]) for i in range(n)]
  groups = scores(u)
  for i,row in enumerate(groups):
    total = sum(u[8*i:8*i+8])
    groups[i] = [v-c*total for v,c in zip(row,zbar)]
  f = dot(rhs,solve(gram(groups),rhs))/l/correction
  print(name, f, "absolute difference", abs(test["statistic"]-f))
  compare(name,test["statistic"],f,tol)
