#!/usr/bin/env python3
"""Check NSW assignment logits, block tests, ordered rows and logged displays."""
from pathlib import Path
import re
import sys

from audit import LOG, N, TERMS, check_fit, check_rows, near, read_csv, read_pinned, records, rounds

PCT = [1,5,10,25,50,75,90,95,99]


def check_balance(b, rows, ref, name, common, *, size=N, predictors=None, initial=None):
  if predictors is None:
    predictors = TERMS[name]
  if initial is None:
    initial = 5 if name=="p02" else 200
  prefix = name + ("_support_" if common else "_full_")
  assert b["score"] == name and b["treatment"] == "treat" and b["covariates"] == predictors
  assert b["common_support"] is common and b["detail"] is False and b["alpha"] == 0.005
  assert b["initial_blocks"] == initial
  assert b["candidate_rows"] == size and b["complete_indices"] == list(range(size))
  assignments = [int(x) if (x:=r[prefix+"block"]) else None for r in rows]
  assert b["block_by_observation"] == assignments
  assert b["treated"] == 185 and b["controls"] == size-185-assignments.count(None)
  s = b["summary"]
  assert s["percentiles"] == PCT
  summary = {k:b[k] for k in ("treated_minimum","treated_maximum","final_intervals")}
  summary.update({k:s[k] for k in ("mean","variance","standard_deviation","skewness","kurtosis")})
  for key,indices in [("type_2",PCT),("smallest",range(1,5)),("largest",range(1,5))]:
    stem = "p" if key=="type_2" else key
    summary.update({f"{stem}{i}":v for i,v in zip(indices,s[key],strict=True)})
  expected = read_csv(ref/(prefix+"summary.csv"))
  assert [e["field"] for e in expected] == list(summary)
  for e in expected:
    near(summary[e["field"]],e["value"],e["field"],atol=0)
  for cut,e in zip(b["splits"],read_csv(ref/(prefix+"splits.csv")),strict=True):
    for key in ("lower","upper","midpoint","p_value"):
      near(cut[key],e[key],key,atol=0)
  actual = []
  for block in b["blocks"]:
    for var,c in zip(["score",*b["covariates"]],[block["score"],*block["covariates"]],strict=True):
      actual.append((block,var,c))
  tested = 0
  for (block,var,c),e in zip(actual,read_csv(ref/(prefix+"tests.csv")),strict=True):
    for key in ("index","controls","treated"):
      assert block[key] == int(e[key]), (key,block[key],e[key])
    for key in ("lower","upper"):
      near(block[key],e[key],key,atol=0)
    assert var == e["variable"] and c["status"] == e["status"]
    assert c["rejected"] is (bool(int(e["rejected"])) if e["rejected"] else None)
    assert c["df"] == (int(e["df"]) if e["df"] else None)
    for key in ("control_mean","treated_mean","difference","standard_error","statistic","p_value"):
      if e[key]:
        near(c[key],e[key],(prefix,block["index"],var,key),atol=1e-11)
      else:
        assert c[key] is None, (var,key)
    tested += c["status"] == "tested"
  print(f"{prefix} {len(b['blocks'])} occupied, {tested} tests, {len(actual)-tested} unavailable")


def compare_logged_fit(fit, lines, *, overrides=None):
  # Undo the optimizer's unit changes before matching the historical display.
  units = {"age_s":("age",10),"age_s2":("agesq",100),"educ_s":("educ",10),
    "educ_s2":("educsq",100),"re74_s":("re74",1e4),"re75_s":("re75",1e4),
    "re74_s2":("re74sq",1e8),"re75_s2":("re75sq",1e8),"intercept":("_cons",1)}
  if overrides:
    units.update(overrides)
  fields = ["value","standard_error","statistic","p_value","confidence_lower","confidence_upper"]
  checks = []
  for row in fit["coefficients"]:
    key = row["name"]
    term,scale = units.get(key,(key,1))
    values = re.search(r"^\s*"+term+r"\s*\|([^\n]+)",lines,re.I|re.M)[1].split()
    for field,display in zip(fields,values,strict=True):
      factor = 1 if field in ("statistic","p_value") else scale
      checks.append((term+"."+field,row[field]/factor,display))
  for key,pattern in [
      ("observation_count",r"Number of obs\s*=\s*(\S+)"),
      ("likelihood_ratio_df",r"LR chi2\((\d+)\)"),
      ("likelihood_ratio",r"LR chi2\(\d+\)\s*=\s*(\S+)"),
      ("likelihood_ratio_p_value",r"Prob > chi2\s*=\s*(\S+)"),
      ("log_likelihood",r"Log likelihood\s*=\s*(\S+)"),
      ("mcfadden_r_squared",r"Pseudo R2\s*=\s*(\S+)")]:
    checks.append((key,fit[key],re.search(pattern,lines)[1]))
  mismatches = []
  for key,value,display in checks:
    if not rounds(value,display):
      mismatches.append(key)
      print(f"  outside display {key} = {value:.12g}, logged {display}")
  print(f"Assignment logit, {len(checks)-len(mismatches)}/{len(checks)} at display precision")
  return mismatches


def check_log(b, lines, *, strict=True):
  # Use only precision actually visible in the pinned log.
  s = b["summary"]
  checks = []
  if b["common_support"]:
    low,high = re.search(r"region of common support is \[(.*?), (.*?)\]",lines).groups()
    checks.extend([(b["treated_minimum"],low),(b["treated_maximum"],high)])
  body = lines.split("Percentiles      Smallest")[1].split("*****")[0]
  quantiles = [r.split() for r in body.splitlines() if "%" in r]
  for j,(pct,r) in enumerate(zip(PCT,quantiles,strict=True)):
    assert r[0] == str(pct)+"%"
    checks.append((s["type_2"][j],r[1]))
    if j != 4:
      checks.append((s["smallest"][j] if j<4 else s["largest"][j-5],r[2]))
  for key,label in [("mean","Mean"),("standard_deviation","Std. Dev."),("variance","Variance"),
      ("skewness","Skewness"),("kurtosis","Kurtosis")]:
    checks.append((s[key],body.split(label)[1].split()[0]))
  for row in quantiles[2:4]:
    assert int(row[-1]) == b["controls"] + b["treated"]
  final = int(re.search(r"final number of blocks is (\d+)",lines)[1])
  assert final == b["blocks"][-1]["index"]
  failures = [(v.lower(),int(i)) for v,i in re.findall(r"Variable (\w+) is not balanced in block (\d+)",lines)]
  assert failures == [(name,block["index"]) for block in b["blocks"]
    for name,c in zip(b["covariates"],block["covariates"],strict=True) if c["rejected"]]
  assert ("The balancing property is satisfied" in lines) == (not failures)
  table = lines.split("of pscore  |")[1].replace(",","")
  cells = [r.replace("|"," ").split() for r in table.splitlines()[1:] if "|" in r]
  for block,(bound,n0,n1,n) in zip(b["blocks"],cells[:-1],strict=True):
    checks.append((block["lower"],bound))
    assert (int(n0),int(n1),int(n)) == (block["controls"],block["treated"],block["controls"]+block["treated"])
  assert cells[-1] == ["Total",str(b["controls"]),str(b["treated"]),str(b["controls"]+b["treated"])]
  gaps = [(i,value,display) for i,(value,display) in enumerate(checks) if not rounds(value,display)]
  if strict:
    assert not gaps, (b["score"],gaps)
    print(f"Author log matched {len(checks)-len(b['blocks'])} score values, {len(cells)-1} block rows, totals and flags")
  return gaps


def main(source,log,result,output,ref):
  rows = check_rows(source,output,ref,["p02","p99"])
  data = records(result)
  logs = read_pinned(log,LOG)
  assert [r["result_type"] for r in data] == [
    "LoadResult","IsidResult","TableResult","SqlCreateResult",
    *(["BinaryLogitResult","EstimateStoreResult","PredictionResult","PsBalanceResult","PsBalanceResult"]*2),
    "EstimateTableResult","ExportResult"]
  table = data[-2]["data"]
  assert len(table["models"]) == 2
  parts = [(297,387),(434,518),(1323,1545),(1594,1809)]
  for i,name in enumerate(("p02","p99")):
    fit = data[4+i*5]["data"]
    check_fit(name,fit,table["models"][i],ref)
    assert data[5+i*5]["data"] == {"name":"dw"+name[1:],"estimator":"logit","stored_count":i+1}
    for j,common in enumerate((True,False)):
      b = data[7+i*5+j]["data"]
      check_balance(b,rows,ref,name,common)
      start,end = parts[2*i+j]
      log_part = "\n".join(logs[start-1:end])
      check_log(b,log_part)
      if common:
        gaps = compare_logged_fit(fit,log_part)
        expected = ("_cons.standard_error _cons.confidence_upper age.confidence_upper educ.value "
          "educ.standard_error educ.confidence_lower educsq.confidence_upper nodegree.standard_error "
          "nodegree.confidence_lower black.value hisp.standard_error hisp.confidence_lower "
          "hisp.confidence_upper re74sq.confidence_lower u74.standard_error u74.confidence_lower "
          "u74.confidence_upper u75.standard_error u74hisp.value u74hisp.confidence_upper"
          if name=="p02" else "educ.standard_error educ.confidence_lower")
        assert gaps == expected.split(), gaps


if __name__ == "__main__":
  if len(sys.argv)!=6:
    raise SystemExit("usage: check_score_balance.py nswpsid.da1 mma25p2matching.txt result.jsonl nsw_scores.csv reference")
  main(*map(Path,sys.argv[1:]))
