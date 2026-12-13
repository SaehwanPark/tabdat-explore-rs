#!/usr/bin/env python3
"""Audit both Table 24.4 reports and their seven-model comparison."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from check_household_bp_lm import near, rows
from check_household_mixed_report import audit as audit_mixed
from check_household_re_ml_author import rounded_match
from check_reference import audit as audit_ols

ROOT = Path(__file__).resolve().parent
LOG_HASH = '5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e'
NAMES = ['household_iid', 'household_hc1', 'household_cluster', 'pa', 'fe', 'refgls', 'remle']
TERMS = ['intercept', 'lnhhexp', 'age', 'sex', 'hhsize', 'farm', 'educ']
FE = {
  'r_squared': ('FE within R-squared', '/within_r_squared'),
  'total_sum_of_squares': ('FE within TSS', '/within_total_sum_of_squares'),
  'residual_sum_of_squares': ('FE within RSS', '/residual_sum_of_squares'),
  'root_mse': ('FE root MSE', '/root_mse'),
}
ML = {'estimate': '', 'standard_error': ' delta SE', 'estimate_se_ratio': ' / SE'}


def check_author(log, models):
  """Keep the two equation blocks and every structural blank in the fixed-width output."""
  def block(columns, pointers):
    for index in [1, 2, 3, 4, 5, 6, 0]:
      for key in ('value', 'statistic'):
        name = TERMS[index].upper() if index else '_cons'
        cells = [columns[j]['coefficients'][index][key] if j in pointers else None
                 for j in range(len(columns))]
        yield name if key == 'value' else '', cells

  def compare(marker, titles, expected):
    section = log.split(marker, 1)[1].split('legend: b/t', 1)[0]
    labels = [line.split('|', 1) for line in section.splitlines() if '|' in line]
    filled = blank = 0
    for (label, data), (key, cells) in zip(labels, [('Variable', titles), *expected], strict=True):
      assert label.strip() == key and len(data) == 13 * len(cells), (label, key, data)
      for j, value in enumerate(cells):
        token = data[13*j:13*j+13].strip()
        if key == 'Variable':
          assert value == token
        elif value is None:
          assert token == '', (key, j, token)
          blank += 1
        else:
          assert token and rounded_match(value, token), (key, j, value, token)
          filled += 1
    return filled, blank

  ols, panels = models[:3], models[3:]
  simple = [*block(ols, range(3)), ('r2', [m['r_squared'] for m in ols]),
            ('N', [m['observation_count'] for m in ols])]
  assert compare('. estimates table olsiid olshet olsclust,', ['olsiid', 'olshet', 'olsclust'], simple) == (48, 0)
  # Group headings have no numeric slots. The log reserves the fourth
  # column for a separate response equation followed by the two SD equations.
  headings = ['_', 'LNEXP12M', 'sigma_u', 'sigma_e', 'Statistics']
  mixed = [(headings[0], [None]*4), *block(panels, range(3)),
           (headings[1], [None]*4), *block(panels, [3])]
  for name in headings[2:4]:
    sd = panels[3]['linear_panel_statistics'][name]
    mixed.extend([(name, [None]*4), ('_cons', [None]*3+[sd['estimate']]),
                  ('', [None]*3+[sd['estimate_se_ratio']])])
  within = panels[1]['linear_panel_statistics']['r_squared']
  mixed.extend([(headings[4], [None]*4), ('r2', [None, within, None, None]),
                ('N', [m['observation_count'] for m in panels])])
  assert compare('. estimates table pa fe refgls remle,', NAMES[3:], mixed) == (65, 71+4*len(headings))
  print('113 populated compact entries, 71 blank data cells and five empty equation headings verified')


def check_stats(models, ref):
  for i, model in enumerate(models):
    if i not in (4, 6):
      assert 'linear_panel_statistics' not in model
    if i >= 3:
      assert model['r_squared'] is None and model['root_mse'] is None
  within = models[4]['linear_panel_statistics']
  assert within['method'] == 'within' and set(within) == {'method', *FE}
  fe = {r['path']: r['value'] for r in rows(ref/'fe/reference.csv') if r['kind'] == 'fit'}
  for name, (_, key) in FE.items():
    near(within[name], fe[key])
  near(within['r_squared'], 1-within['residual_sum_of_squares']/within['total_sum_of_squares'])
  near(within['root_mse'], math.sqrt(within['residual_sum_of_squares']/4806))
  ml = models[6]['linear_panel_statistics']
  assert ml['method'] == 'gaussian_marginal_ml' and set(ml) == {'method', 'sigma_u', 'sigma_e'}
  values = {r['path']: float(r['value']) for r in rows(ref/'re_ml/reference.csv')}
  for key in ['sigma_u', 'sigma_e']:
    sd = ml[key]
    assert set(sd) == set(ML)
    expected = math.sqrt(values[f'/{key}_squared'])
    se = values[f'/ml/variance_component_inference/{key}_squared/standard_error'] / (2*expected)
    near(sd['estimate'], expected)
    near(sd['standard_error'], se)
    near(sd['estimate_se_ratio'], expected / se)


def check_text(text, models):
  title = 'Estimate\t' + '\t'.join(NAMES) + '\n'
  _, table = text.split(title)

  def verify(label, expected):
    line, = [s for s in table.splitlines() if s.startswith(label+'\t')]
    assert line.split('\t')[1:] == ['NA' if v is None else f'{v:.6f}' for v in expected], line

  for i, term in enumerate(TERMS):
    for key, label in [('value', 'coefficient'), ('standard_error', 'standard error'), ('statistic', 'statistic')]:
      verify(term+' '+label, [m['coefficients'][i][key] for m in models])
  verify('OLS R-squared', [m['r_squared'] for m in models])
  for key, (label, _) in FE.items():
    verify(label, [None]*4 + [models[4]['linear_panel_statistics'][key], None, None])
  for name in ['sigma_u', 'sigma_e']:
    for key, suffix in ML.items():
      verify('ML ' + name + suffix, [None]*6 + [models[6]['linear_panel_statistics'][name][key]])
  assert 'N\t' + '\t'.join(['5006']*7) + '\n' in table


def combined(events):
  assert all(e['schema_version'] == 1 and 'error' not in e for e in events)
  tables = [e['data'] for e in events if e['result_type']=='EstimateTableResult']
  assert len(tables) == 3 and all(t['parameter_names'] == TERMS for t in tables)
  models = tables[2]['models']
  assert models == tables[0]['models'] + tables[1]['models']
  assert [m['name'] for m in models] == NAMES
  stores = [e['data'] for e in events if e['result_type']=='EstimateStoreResult']
  assert stores == [dict(name=m['name'], estimator=m['estimator'], stored_count=i)
                    for i,m in enumerate(models, 1)]
  assert [m['inference_degrees_of_freedom'] for m in models] == [4999,4999,193,None,4806,None,None]
  assert all([c['name'] for c in m['coefficients']] == TERMS for m in models)
  fits = [e['data'] for e in events if e['result_type']=='RegressionResult']
  for i, (model, fit) in enumerate(zip(models[:3], fits, strict=True)):
    for key in ['coefficients','covariance_matrix','covariance_parameter_names','covariance',
                'df_residual','observation_count','r_squared','root_mse','outcome','predictors']:
      assert model[key] == fit[key], key
    assert model['reference_distribution']=='student_t' and model['estimator']=='ols'
    expected = dict(models[4]['sample'])
    if i < 2:
      expected['cluster_groups'] = None
    assert model['sample'] == expected
  return models


def check(work, source, log, mode, ref):
  machine, terminal = work/'json', work/'text'
  lines = (machine/'result.json').read_text().splitlines(keepends=True)
  events = [json.loads(line) for line in lines]
  assert events[-1]['result_type'] == 'EstimateTableResult'
  models = combined(events)
  first, second = [i for i,e in enumerate(events) if e['result_type']=='LoadResult']
  assert first == 0
  with tempfile.TemporaryDirectory() as folder:
    native = Path(folder)
    for file in ['vietnam.csv', 'household_ols_predictions.csv', 'household_mixed_report_predictions.csv']:
      assert (machine/file).read_bytes() == (terminal/file).read_bytes(), file
      shutil.copyfile(machine/file, native/file)
    (native/'run.jsonl').write_text(''.join(lines[:second]))
    (native/'result.jsonl').write_text(''.join(lines[second:-1]))
    audit_ols(native, ref/'ols', source, mode)
    assert audit_mixed(native, ref, source, mode, previous_reports=3) == (5006, 194, 327)
    check_stats(models, ref)
    check_text((terminal/'result.text').read_text(), models)
    print('327 mixed model fields, 10 within/SD values and seven full columns verified')
    if mode == '--dta':
      check_author(log.read_text(encoding='latin1'), models)
      subprocess.run([sys.executable, '-B', ROOT/'check_household_re_ml_author.py',
                      source, log, ref/'re_ml', native/'result.jsonl'], check=True)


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
  with tempfile.TemporaryDirectory() as folder:
    ref = Path(folder)
    for kind in ['ols','gee','fe','re_gls','re_ml']:
      script = 'reference.R' if kind == 'ols' else f'household_{kind}_reference.R'
      options = ['--dta'] if args.dta else []
      if kind == 're_gls':
        options.append('--equal-group-between')
      subprocess.run(['Rscript', ROOT/script, args.source, ref/kind, *options], check=True)
    check(args.work, args.source, args.log, '--dta' if args.dta else '--ascii', ref)


if __name__ == '__main__':
  main()
