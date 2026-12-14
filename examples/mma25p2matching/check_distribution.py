#!/usr/bin/env python3
"""Check each assignment, both selections and the printed six-interval comparison."""
from pathlib import Path
import sys

from audit import LOG, N, SOURCE, TERMS, check_fit, near, read_csv, read_pinned, records, rounds
from check_score_balance import check_balance, check_log

PRINTED = [(9,960,969),(10,56,66),(14,33,47),(24,22,46),(33,7,40),(95,8,103)]


def check_locations(output,ref,treatment,support,cells):
  rows = read_csv(output)
  expected = read_csv(ref/"locations.csv")
  assert len(rows) == len(expected) == N*8
  assert list(rows[0]) == list(expected[0])
  assert support["headers"] == ("model min_treated max_treated min_control max_control "
    "treated controls intersection_treated intersection_controls").split()
  assert cells["headers"] == "model printed_block treated controls total".split()
  totals = []
  matches = []
  for i,(model,*fields) in enumerate(support["rows"]):
    group = expected[i*N:(i+1)*N]
    assert model == group[0]["model"]
    for j,(a,e) in enumerate(zip(rows[i*N:(i+1)*N],group,strict=True)):
      assert a["model"] == e["model"] == model
      assert a["source_row"] == e["source_row"] == str(j+1)
      assert a["treat"] == e["treat"] == treatment[j]
      near(float(a["score"]),e["score"],(model,j),atol=0)
      for key in ("in_range","in_both"):
        assert a[key] == e[key].lower(), (model,j,key)
      assert a["printed_block"] == e["printed_block"], (model,j)
    for arm,limits in zip(("1","0"),(fields[:2],fields[2:4]),strict=True):
      scores = [float(r["score"]) for r in group if r["treat"]==arm]
      for value,endpoint in zip(limits,(min(scores),max(scores)),strict=True):
        near(value,endpoint,(model,arm),atol=0)
    assert fields[4:] == [sum(r[key]=="TRUE" and r["treat"]==arm for r in group)
      for key in ("in_range","in_both") for arm in ("1","0")]
    counts = []
    for block in range(1,7):
      t = [r["treat"] for r in group if r["printed_block"]==str(block)]
      counts.append((t.count("1"),t.count("0"),len(t)))
      totals.append([model,block,*counts[-1]])
    if counts==PRINTED and rounds(fields[0],"0.000364"):
      matches.append(model)
  assert len(support["rows"]) == 8 and cells["rows"] == totals
  assert matches == ["dw02"]
  print(f"{len(rows):,} keyed scores, both support flags and printed blocks, "
    "32 endpoints, 48 rows. Only dw02 reproduces all six rows and the printed minimum.")


def main(source,log,result,output,ref):
  treatment = [str(int(float(s.split()[0]))) for s in read_pinned(source,SOURCE) if s.strip()]
  logs = read_pinned(log,LOG)
  data = records(result)
  assert [r["result_type"] for r in data] == [
    "LoadResult","IsidResult","TableResult","SqlCreateResult","TableResult","SqlCreateResult",
    *(["BinaryLogitResult","EstimateStoreResult","PredictionResult","PsBalanceResult"]*8),
    "EstimateTableResult","SqlCreateResult","IsidResult","ExportResult","TableResult","TableResult"]
  assert data[2]["data"] == data[4]["data"] == {"headers":["observations"],"rows":[[N]]}
  assert data[-4]["data"] == dict(variables=["model","source_row"],missok=False,
    missing_key_rows=0,total_rows=N*8,unique_groups=N*8)
  assert data[-3]["data"]["path"] == "nsw_distribution.csv"
  rows = read_csv(ref/"rows.csv")
  assert len(rows) == len(treatment) == N
  spec = {**TERMS,"p99cross":[*TERMS["p99"],"re74_re75"]}
  designs = {}
  for name in ("p02","p02extra","p99","p99cross"):
    designs[name] = spec[name]
    designs[name+"raw"] = [v+"_source" if v.startswith("u7") else v for v in spec[name]]
  models = data[-6]["data"]["models"]
  for i,((name,variables),stored) in enumerate(zip(designs.items(),models,strict=True)):
    fit,save,pred,b = [r["data"] for r in data[6+4*i:10+4*i]]
    check_fit(name,fit,stored,ref,predictors=variables)
    assert save == dict(name="dw"+name[1:],estimator="logit",stored_count=i+1)
    assert pred["dataset"]["columns"][-1]["name"] == name and pred["dataset"]["row_count"]==N
    check_balance(b,rows,ref,name,True,predictors=variables,initial=5)
    if name=="p02":
      check_log(b,"\n".join(logs[296:387]))
      assert [(r["treated"],r["controls"]) for r in b["blocks"]] == [r[:2] for r in PRINTED]
    if name=="p99":
      assert rounds(b["treated_minimum"],"0.0006526") and b["controls"]==1146
      assert [r["lower"] for r in b["blocks"][1:]] == [0.05,0.1,0.2,0.4,0.6,0.8]
  check_locations(output,ref,treatment,data[-2]["data"],data[-1]["data"])


if __name__=="__main__":
  if len(sys.argv)!=6:
    raise SystemExit("expected nswpsid.da1 mma25p2matching.txt results.jsonl nsw_distribution.csv reference")
  main(*map(Path,sys.argv[1:]))
