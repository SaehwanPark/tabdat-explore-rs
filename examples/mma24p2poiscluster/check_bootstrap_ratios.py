#!/usr/bin/env python3
"""Reconcile the three Chapter 24 displays with their own bootstrap streams."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent))
from mma24_bootstrap_tables import HEADER, audit_log, verify_ratios

LOG_HASH = 'b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e'
SLOPES = 'lnhhexp insurance sex age married illdays actdays injury illness educ'.split()
MODELS = [
  ('pooled', 'tpois', 'ClusterBootstrapPoissonResult', [*SLOPES, 'intercept']),
  ('conditional_fe', 'tpoisfe', 'ConditionalPoissonBootstrapResult', SLOPES),
  ('gamma_re', 'tpoisre', 'GammaPoissonBootstrapResult', [*SLOPES, '_cons', 'lnalpha']),
]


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
      error = verify_ratios(reports[0]['data'], block, names, diagonal, len(SLOPES))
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
  audit_log(args.log.read_text(encoding='latin1'), [(m[1], m[3]) for m in MODELS], 50)
  check(args.work, args.raw, ['--dta'] if args.dta else [], args.refit)


if __name__ == '__main__':
  main()
