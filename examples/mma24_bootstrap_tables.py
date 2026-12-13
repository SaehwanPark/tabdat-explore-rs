"""Checks shared by the two MMA Chapter 24 bootstrap display audits."""
from decimal import Decimal
import math
import re

HEADER = 'Original estimate / bootstrap SE (descriptive ratios only)\n'


def interval(token):
  value = Decimal(token)
  half = Decimal('0.5').scaleb(value.as_tuple().exponent)
  return value - half, value + half


def audit_log(text, matrices, repetitions):
  """Propagate each printed input's half-last-place rounding interval."""
  assert re.findall(r'^\. global breps (?:= )?(\d+)$', text, re.M) == [str(repetitions)]
  remaining = text
  for matrix, names in matrices:
    table, remaining = remaining.split(f'. matrix {matrix} = ', 1)
    stats = re.findall(r'^[ \t]*(b_\w+)\s*\|\s+(\d+)\s+(\S+)\s+\S+\s+(\S+)', table, re.M)
    rows = remaining.split(f'{matrix}[{len(names)},1]\n', 1)[1].split('\n\n', 1)[0].splitlines()
    assert len(stats) == len(names) and len(rows) == len(names) + 1 and rows[0].strip() == 'r1'
    for (key, reps, estimate, se), row, name in zip(stats, rows[1:], names, strict=True):
      label, ratio = row.split()
      special = {'intercept': 'cons', '_cons': 'cons', 'lnalpha': '1cons'}
      assert key == label == 'b_' + special.get(name, name.upper()) and reps == str(repetitions)
      assert re.fullmatch(r'-?\d+\.\d{2}', ratio)
      assert min(interval(se)) > 0
      corners = [b / s for b in interval(estimate) for s in interval(se)]
      lower, upper = interval(ratio)
      assert min(corners) <= upper and max(corners) >= lower, (matrix, label, corners, ratio)
    print(f'{matrix}: {len(names)} compatible printed ratios, B={repetitions}')


def verify_ratios(report, block, names, diagonal, slopes):
  rows = report['estimate_se_ratios']
  order = list(range(slopes))
  if len(names) > slopes:
    order = [*range(1, slopes + 1), 0, *range(slopes + 1, len(names))]
  assert len(rows) == len(report['coefficients']) == len(diagonal) == len(names)
  lines = block.splitlines()
  assert len(lines) > len(names) and '\t' not in lines[len(names)]
  maximum = 0
  for i, name, row, line in zip(order, names, rows, lines[:len(names)], strict=True):
    point = report['coefficients'][i]
    ref = diagonal[i]
    assert set(row) == {'name', 'coefficient_index', 'ratio'}
    assert type(row['coefficient_index']) is int and row['coefficient_index'] == i
    assert name == point['name'] == row['name'] == ref['parameter']
    assert int(ref['parameter_index']) == i + 1
    label, number = line.split('\t')
    assert label == name and type(row['ratio']) in (int, float)
    assert point['standard_error'] > 0 and float(ref['standard_error']) > 0
    expected = float(ref['estimate']) / float(ref['standard_error'])
    native = point['estimate'] / point['standard_error']
    assert math.isfinite(native) and float(number) == row['ratio'] == native
    delta = abs(expected - native)
    assert math.isfinite(expected) and delta <= 1e-8 * max(1, abs(expected)), (name, native, expected)
    maximum = max(maximum, delta)
  return maximum
