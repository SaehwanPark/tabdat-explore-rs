#!/usr/bin/env python3
"""Independent pointwise bounds and vector measurements for six MMA figures."""
import bisect
import csv
import hashlib
import json
import math
from pathlib import Path
import statistics
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'mma09p1np'))
from check_lowess import check_svg


RAW = {
  'psidf3050.dat': '2f24024edd599e74305924165e981790f96badb5f03048587a1b57cb74ce8346',
  'MOM.dat': '2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77',
  'patr7079.asc': '87525a1ae9112c235326bf3197cb57dced73c6f166d84e261395a737a390fee8',
}
# Original script export, sensitivity export stem, predictor, outcome, N,
# companion filename, SHA-256 and expected distinct line endpoint counts.
FIGURES = [
  ('psid_lowess','education','educatn','lnhwage',177,'ch9ksm1',
   'bad430e5d5cdf386d49381ce173b84d7f1a6da4ba29068aed4115dbdc957ca6c',[81,49,324]),
  ('pooled_figure','pooled','lnwg','lnhr',5320,'ch21pantot',
   '5d69dfd2d39e1991bea376d6bfc741741b268206522c1db90ed8f21163c31c79',[253]),
  ('between_figure','between','mean_lnwg','mean_lnhr',532,'ch21panbe',
   'a4c4d377453115ded8f443545140581c29d18f977d45291dfad18d8b8ec6fd5b',[269]),
  ('within_figure','within','within_lnwg','within_lnhr',5320,'ch21panfe',
   '8c2f8b6b5b78d94c3fc3ce5dba7527f0849a4415b6fb4a2c665e18d18ca264b6',[284]),
  ('fd_figure','fd','dlnwg','dlnhr',4788,'ch21panfd',
   '0291edee54c51b1b4676870699b58666266240282ce417bd63144abff6cd9f60',[195]),
  ('figure_data','patents','logr','lpat',1730,'ch23fig1',
   'aea4333e5379929f01c0ab76b0196caf8c9fb8df1c1ec7258992bcd319c934b6',[593]),
]


def checked(path, digest):
  data = path.read_bytes()
  if hashlib.sha256(data).hexdigest() != digest:
    raise ValueError(f'unexpected source {path}')
  return data


def local_range(x, y, i, k):
  """Use the local intercept's linear weights, including their signs."""
  a, b = max(0, i-k), min(len(x), i+k+1)
  radius = max(x[i]-x[a], x[b-1]-x[i])
  if not radius:
    weights = [1/(b-a)]*(b-a)
  else:
    z = [(v-x[i])/radius for v in x[a:b]]
    w = [(1-(abs(u)/1.0001)**3)**3 for u in z]
    s0 = math.fsum(w)
    s1 = math.sumprod(w,z)
    s2 = math.sumprod(w,[u*u for u in z])
    det = s0*s2-s1*s1
    assert det > 0
    weights = [v*(s2-s1*u)/det for v,u in zip(w,z)]
  point = math.sumprod(weights,y[a:b])
  lo = hi = point
  # At a cut boundary any subset of the tied group of the right size
  # can be selected. All its selected responses have the same weight.
  for value in {x[a],x[b-1]}:
    first = bisect.bisect_left(x,value)
    end = bisect.bisect_right(x,value)
    left, right = max(first,a), min(end,b)
    m = right-left
    if end-first == m:
      continue
    group = sorted(y[first:end])
    original = math.fsum(y[left:right])
    delta = [weights[left-a]*(math.fsum(part)-original) for part in (group[:m],group[-m:])]
    lo += min(delta)
    hi += max(delta)
  return point,lo,hi


def pointwise(x, low, high):
  start = 0
  while start < len(x):
    end = bisect.bisect_right(x,x[start])
    yield from [(min(low[start:end]),max(high[start:end]))]*(end-start)
    start = end


def axes(ticks):
  values, locations = zip(*ticks)
  slope, offset = statistics.linear_regression(values,locations)
  assert max(abs(slope*x+offset-y) for x,y in ticks) < 1
  return lambda x: slope*x+offset


def vector_data(data):
  """Only parse the six pinned placeable WMFs. Do not render any records."""
  assert data[:4] == b'\xd7\xcd\xc6\x9a'
  i = 40  # Placeable header and 9-word standard header
  x_ticks, y_ticks, marks, pens = [], [], [], []
  while i < len(data):
    size, op = struct.unpack_from('<IH',data,i)
    assert size >= 3 and i+2*size <= len(data)
    payload = data[i+6:i+2*size]
    i += size*2
    if op == 0x0521:  # TEXTOUT, numeric axes at the two known label baselines
      length, = struct.unpack_from('<H',payload)
      y, x = struct.unpack('<hh',payload[-4:])
      try:
        value = float(payload[2:2+length])
      except ValueError:
        continue
      if y == 1013:
        x_ticks.append((value,x))
      elif x <= 187:
        y_ticks.append((value,y))
    elif op == 0x0418:  # ELLIPSE
      bottom, right, top, left = struct.unpack('<hhhh',payload)
      marks.append(((right+left)/2,(top+bottom)/2))
    elif op == 0x02fa:  # CREATEPENINDIRECT
      pens.append([])
    elif op == 0x0214:  # MOVETO
      current = struct.unpack('<hh',payload)[::-1]
    elif op == 0x0213:  # LINETO
      target = struct.unpack('<hh',payload)[::-1]
      pens[-1].append((current,target))
      current = target
  # The final circle is the legend. Long stroke groups are the smoothers
  # in plot order. Axes, legend and dashed OLS groups are shorter.
  curves = [{pt for pair in pen for pt in pair} for pen in pens if len(pen)>100]
  return axes(x_ticks),axes(y_ticks),marks[:-1],curves


def misses(strokes, grid, low, high, tol=1.5):
  """Intersect each quantized endpoint box with the connected line or range."""
  def edges(values,a,b):
    ys = values[a:b]
    for j,t in ((a,px-tol),(b,px+tol)):
      if 0<j<len(grid) and grid[j] != grid[j-1]:
        fraction = (t-grid[j-1])/(grid[j]-grid[j-1])
        if 0<=fraction<=1:
          ys.append(values[j-1]*(1-fraction)+values[j]*fraction)
    return ys

  count = 0
  for px,py in strokes:
    a, b = bisect.bisect_left(grid,px-tol), bisect.bisect_right(grid,px+tol)
    bottom, top = edges(low,a,b), edges(high,a,b)
    if not bottom or min(bottom)>py+tol or max(top)<py-tol:
      count += 1
  return count


def check_curve(rows, xkey, ykey, tag, meta, strokes, tx, ty, education):
  span = int(tag)/10
  n = len(rows)
  k = math.floor((n*span-.5)/2)
  cols = ['fit'+tag,'lo'+tag,'hi'+tag]
  assert meta['target_variable']==cols[0] and meta['bandwidth']==span
  assert meta['half_window']==k and meta['observation_count']==n
  assert meta['sample']['retained_indices']==list(range(n))
  assert meta['sample']['dropped_observations']==0 and meta['sample']['total_observations']==n
  assert meta['outcome']==ykey and meta['predictor']==xkey
  assert meta['tie_bounds']=={
    'lower':cols[1], 'upper':cols[2], 'confidence_interval':False,
    'scope':'pointwise_at_each_predictor_over_all_tied_orders_and_ranks'}
  x = [float(r[xkey]) for r in rows]
  y = [float(r[ykey]) for r in rows]
  point,rank_lo,rank_hi = zip(*(local_range(x,y,i,k) for i in range(n)))
  low, high = zip(*pointwise(x,rank_lo,rank_hi))
  error = 0.
  for i,row in enumerate(rows):
    fit,lo,hi = (float(row[key]) for key in cols)
    assert lo<=fit<=hi and all(map(math.isfinite,(lo,hi)))
    previous = 'lowess_'+tag if education else 'figure_lowess'
    assert fit==float(row[previous])
    error = max(error,abs(point[i]-fit),abs(low[i]-lo),abs(high[i]-hi))
  assert error<1e-9, (tag,error)
  # WMF logical y increases downwards. Check both pre- and post-plot ties.
  grid = list(map(tx,x))
  def outside(a,b):
    return misses(strokes,grid,list(map(ty,b)),list(map(ty,a)))
  gaps = (outside(point,point),outside(rank_lo,rank_hi),outside(low,high))
  expected = {'08':(4,0,0),'04':(14,0,0),'01':(145,17,0)}[tag] if education else (0,0,0)
  assert gaps==expected, (tag,gaps)
  width = max(h-l for h,l in zip(high,low))
  print(f'  span {span}  width {width:.9f}  max error {error:.2g}  '
        f'unmatched endpoints {gaps} of {len(strokes)}',flush=True)


def fits(name):
  report = [json.loads(line) for line in Path(name+'.jsonl').read_text().splitlines()]
  assert all(r['schema_version']==1 and 'error' not in r for r in report)
  return [r['data'] for r in report if r['result_type']=='LowessResult']


def load(name):
  with open(name+'.csv',newline='',encoding='utf-8') as f:
    return list(csv.DictReader(f))


def main(directory):
  for filename,digest in RAW.items():
    checked(directory/filename,digest)
  models = fits('education')+fits('panel')
  assert len(models)==8
  for source,name,xkey,ykey,n,prefix,digest,counts in FIGURES:
    edu = name=='education'
    data = load(name+'_ties')
    original = load(source)
    assert len(data)==len(original)==n
    keys = list(original[0])[:-3] if edu else list(original[0])
    for row,old in zip(data,original):
      assert all(row[key]==old[key] for key in keys)
      if edu:
        row.update({key:old[key] for key in list(old)[-3:]})
    if edu:
      assert check_svg('education_ties.svg',data,['fit01','lo01','hi01'])==(531,177)
    tx,ty,marks,paths = vector_data(checked(directory/(prefix+'.wmf'),digest))
    assert len(marks)==n and list(map(len,paths))==counts
    error = max(max(abs(tx(float(row[xkey]))-u),abs(ty(float(row[ykey]))-v))
                for row,(u,v) in zip(data,marks))
    assert error<=1.5, (name,error)
    print(name,n,'ordered marks, largest coordinate gap',round(error,5),flush=True)
    data.sort(key=lambda row:float(row[xkey]))
    for tag,strokes in zip(['08','04','01'],paths):
      check_curve(data,xkey,ykey,tag,models.pop(0),strokes,tx,ty,edu)
  assert not models


if __name__=='__main__':
  if not __debug__ or len(sys.argv)!=2:
    sys.exit('Run with assertions enabled and the original data and WMF directory')
  main(Path(sys.argv[1]))
