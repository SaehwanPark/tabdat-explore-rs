#!/usr/bin/env python3
"""Validate the household bootstrap displays, their model inputs and all exports."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent))
from mma24_bootstrap_tables import HEADER, audit_log, verify_ratios

LOG_HASH = '5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e'
SLOPES = 'lnhhexp age sex hhsize farm educ'.split()
OLS = ['intercept', *SLOPES]
PANEL = ['_cons', *SLOPES]


def rows(path):
  with path.open(newline='') as f:
    return list(csv.DictReader(f))


def split_results(lines):
  events = [json.loads(line) for line in lines]
  assert all(e['schema_version'] == 1 and 'error' not in e for e in events)
  first = 0
  parts = []
  for kind in ['ols', 'fe', 're']:
    output = f'household_{kind}_bootstrap_predictions.csv'
    last, = [i for i, e in enumerate(events) if e['result_type'] == 'ExportResult'
             and e['data']['path'] == output]
    assert first < last and events[first]['result_type'] == 'LoadResult'
    parts.append(lines[first:last+1])
    first = last + 1
  tail = events[first:]
  assert [e['result_type'] for e in tail] == ['ActivateResult', 'TableResult'] * 2
  return parts, tail


def verify_panel(kind, activation, display, text, native, reference):
  stem = f'household_{kind}_bootstrap_summary'
  assert activation['data']['table_name'] == stem
  headers = ['parameter', f't{kind}_estimate_over_se']
  assert display['headers'] == headers
  _, block = text.split('\t'.join(headers) + '\n')
  block = block.splitlines()
  assert block[7] == '(7 rows shown)'
  actual = rows(native / (stem + '.csv'))
  expected = rows(reference / 'summary.csv')
  assert len(actual) == len(expected) == 49
  maximum = 0
  for name, i, row, line in zip([*SLOPES, '_cons'], [1, 2, 3, 4, 5, 6, 0],
                                display['rows'], block[:7], strict=True):
    a, b = actual[8*i], expected[8*i]
    for item in [a, b]:
      assert item['parameter'] == item['covariance_parameter'] == name
      assert int(item['parameter_index']) == int(item['covariance_index']) == i + 1
      assert float(item['standard_error']) > 0
    label, value = line.split('\t')
    assert len(row) == 2 and row[0] == name == json.loads(label)
    assert type(row[1]) in (int, float) and math.isfinite(row[1])
    assert row[1] == float(value) == float(a['estimate']) / float(a['standard_error'])
    ratio = float(b['estimate']) / float(b['standard_error'])
    difference = abs(row[1] - ratio)
    assert math.isfinite(ratio) and difference <= 1e-8 * max(1, abs(ratio)), (kind, name, row, ratio)
    maximum = max(maximum, difference)
  return maximum


def verify_ols(lines, text, reference):
  report, = [e['data'] for e in map(json.loads, lines) if e['result_type'] == 'ClusterBootstrapOlsResult']
  _, block = text.split(HEADER)
  quantities = {row['path']: row['value'] for row in rows(reference / 'reference.csv')}
  diagonal = [
    dict(parameter=name, parameter_index=i + 1,
         estimate=quantities[f'/coefficients/{i}/estimate'],
         standard_error=quantities[f'/coefficients/{i}/standard_error'])
    for i, name in enumerate(OLS)
  ]
  return verify_ratios(report, block, [*SLOPES, 'intercept'], diagonal, len(SLOPES))


def check(work, source, dta):
  machine, terminal = work / 'json', work / 'text'
  assert (machine / 'vietnam.csv').read_bytes() == (terminal / 'vietnam.csv').read_bytes()
  text = (terminal / 'result.text').read_text()
  chunks, tail = split_results((machine / 'result.json').read_text().splitlines())
  options = ['--dta'] if dta else []
  for kind, lines in zip(['ols', 'fe', 're'], chunks, strict=True):
    stem = f'household_{kind}_bootstrap'
    with tempfile.TemporaryDirectory() as directory:
      native = Path(directory)
      reference = native / 'reference'
      (native / 'result.jsonl').write_text(''.join(line + '\n' for line in lines))
      shutil.copyfile(machine / 'vietnam.csv', native / 'vietnam.csv')
      outputs = ['predictions'] if kind == 'ols' else ['predictions', 'draws', 'summary', 'fits']
      for output in outputs:
        file = stem + '_' + output + '.csv'
        assert (machine / file).read_bytes() == (terminal / file).read_bytes(), file
        shutil.copyfile(machine / file, native / file)
      draws = [] if kind == 'ols' else [native / (stem + '_draws.csv')]
      extra = ['--precise'] if dta and kind == 'ols' else []
      subprocess.run(['Rscript', ROOT / (stem + '_reference.R'), source, *draws, reference,
                      *options, *extra], check=True)
      subprocess.run([sys.executable, '-B', ROOT / ('check_' + stem + '.py'), native,
                      reference, source, *options], check=True)
      if kind == 'ols':
        error = verify_ols(lines, text, reference)
      else:
        i = 0 if kind == 'fe' else 2
        error = verify_panel(kind, tail[i], tail[i+1]['data'], text, native, reference)
      print(f'{kind}: 7 ratios checked in JSON and terminal, maximum R difference {error:.3g}')


def main():
  if not __debug__:
    raise SystemExit('Run with Python assertions enabled')
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument('work', type=Path)
  parser.add_argument('source', type=Path)
  parser.add_argument('log', type=Path)
  parser.add_argument('--dta', action='store_true')
  args = parser.parse_args()
  assert hashlib.sha256(args.log.read_bytes()).hexdigest() == LOG_HASH
  matrices = [('tols', [*SLOPES, 'intercept']), ('tfe', [*SLOPES, '_cons']), ('tre', [*SLOPES, '_cons'])]
  audit_log(args.log.read_text(encoding='latin1'), matrices, 500)
  check(args.work, args.source, args.dta)


if __name__ == '__main__':
  main()
