#!/usr/bin/env python3
"""Reconcile the three Chapter 24 displays with their own bootstrap streams."""
import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
LOG_HASH = 'b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e'
HEADER = 'Original estimate / bootstrap SE (descriptive ratios only)\n'
SLOPES = 'lnhhexp insurance sex age married illdays actdays injury illness educ'.split()
MODELS = [
  ('pooled', 'tpois', 'ClusterBootstrapPoissonResult', [*SLOPES, 'intercept']),
  ('conditional_fe', 'tpoisfe', 'ConditionalPoissonBootstrapResult', SLOPES),
  ('gamma_re', 'tpoisre', 'GammaPoissonBootstrapResult', [*SLOPES, '_cons', 'lnalpha']),
]


def interval(token):
  value = Decimal(token)
  half = Decimal('0.5').scaleb(value.as_tuple().exponent)
  return value - half, value + half


def audit_log(text):
  """Propagate each printed input's half-last-place rounding interval."""
  assert '. global breps 50\n' in text
  remaining = text
  for _, matrix, _, names in MODELS:
    table, remaining = remaining.split(f'. matrix {matrix} = ', 1)
    stats = re.findall(r'^[ \t]*(b_\w+)\s*\|\s+(\d+)\s+(\S+)\s+\S+\s+(\S+)', table, re.M)
    rows = remaining.split(f'{matrix}[{len(names)},1]\n', 1)[1].split('\n\n', 1)[0].splitlines()
    assert len(stats) == len(names) and len(rows) == len(names) + 1 and rows[0].strip() == 'r1'
    for (key, reps, estimate, se), row, name in zip(stats, rows[1:], names, strict=True):
      label, ratio = row.split()
      special = {'intercept': 'cons', '_cons': 'cons', 'lnalpha': '1cons'}
      assert key == label == 'b_' + special.get(name, name.upper()) and reps == '50'
      assert re.fullmatch(r'-?\d+\.\d{2}', ratio)
      assert min(interval(se)) > 0
      corners = [b / s for b in interval(estimate) for s in interval(se)]
      lower, upper = interval(ratio)
      assert min(corners) <= upper and max(corners) >= lower, (matrix, label, corners, ratio)
    print(f'{matrix}: {len(names)} compatible printed ratios, B=50')


def split_reports(lines):
  chunks = []
  for line in lines:
    event = json.loads(line)
    assert event['schema_version'] == 1 and 'error' not in event
    if event['result_type'] == 'LoadResult':
      chunks.append([])
    assert chunks
    chunks[-1].append((line, event))
  assert len(chunks) == len(MODELS)
  return chunks


def verify_ratios(report, block, names, diagonal):
  rows = report['estimate_se_ratios']
  order = [*range(1, 11), 0, *range(11, len(names))] if len(names) > 10 else list(range(10))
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


def check(work, raw, options, refit):
  machine, terminal = work / 'json', work / 'text'
  source = 'vietnam_individual.csv'
  assert (machine / source).read_bytes() == (terminal / source).read_bytes()
  blocks = (terminal / 'result.text').read_text().split(HEADER)[1:]
  chunks = split_reports((machine / 'result.json').read_text().splitlines())
  for model, block, chunk in zip(MODELS, blocks, chunks, strict=True):
    kind, _, result, names = model
    stem = 'individual_' + kind + '_bootstrap'
    predictions = stem + '_predictions.csv'
    assert (machine / predictions).read_bytes() == (terminal / predictions).read_bytes()
    assert chunk[-1][1]['result_type'] == 'ExportResult'
    reports = [e for _, e in chunk if 'Bootstrap' in e['result_type']]
    assert [e['result_type'] for e in reports] == [result]
    with tempfile.TemporaryDirectory() as directory:
      native = Path(directory)
      for name in [source, predictions]:
        shutil.copyfile(machine / name, native / name)
      (native / 'result.jsonl').write_text(''.join(line + '\n' for line, _ in chunk))
      audit = [sys.executable, '-B', ROOT / f'check_{stem}.py']
      reference = work / kind / 'reference'
      if refit:
        draws = native / 'draws.csv'
        reference = native / 'reference'
        subprocess.run([*audit, 'oracle', native, raw, draws, *options], check=True)
        subprocess.run(['Rscript', ROOT / f'{stem}_reference.R', raw, draws, reference, *options],
                       check=True)
      subprocess.run([*audit, 'check', native, reference, raw, *options], check=True)
      with (reference / 'summary.csv').open(newline='') as f:
        diagonal = [r for r in csv.DictReader(f) if r['parameter_index'] == r['covariance_index']]
      error = verify_ratios(reports[0]['data'], block, names, diagonal)
      print(f'{kind}: {len(names)} terminal and JSON ratios, B=500, max R difference {error:.3g}')


def main():
  if not __debug__:
    raise SystemExit('Run with Python assertions enabled')
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument('work', type=Path)
  parser.add_argument('raw', type=Path)
  parser.add_argument('log', type=Path)
  parser.add_argument('--dta', action='store_true')
  parser.add_argument('--refit', action='store_true', help='Regenerate independent R fits in temporary storage')
  args = parser.parse_args()
  assert hashlib.sha256(args.log.read_bytes()).hexdigest() == LOG_HASH
  audit_log(args.log.read_text(encoding='latin1'))
  check(args.work, args.raw, ['--dta'] if args.dta else [], args.refit)


if __name__ == '__main__':
  main()
