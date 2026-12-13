#!/usr/bin/env python3
"""Audit the manual panel program against independent fits and pinned printed cells."""
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from check_comparisons import ROOT, SOURCE, PANEL, STATS, near, audit_text
from check_native_between import LOG, read_csv, audit as audit_between, author as author_between

PROGRAM = "0d02574be8958fbb7c67f41e488da9eb5c5d221d48acb106ce926f2f6c4e97f7"
DESIGNS = {"fe":"md", "regls":"reglsd", "remle":"remled"}
TABLES = [[k+suffix for suffix in ("xtreg","byols","het","panel")] for k in DESIGNS]
LEVELS = ["id","year","lnhr","lnwg","avelnhr","avelnwg","_est_bebyols","_est_behet",
          "mdlnhr","mdlnwg","reglsdlnhr","reglsdlnwg","remledlnhr","remledlnwg"]
DIAGNOSTICS = ["lamdaregls","lamdaremle","Hnonrobust","Hrobust"]
TOTALS = ["design","overall_tss","tss","rss","mss","auxiliary_rmse","auxiliary_log_likelihood",
          "auxiliary_fit_df","cluster_inference_df"]


def printed(value, token):
  return abs(value-float(token)) <= 0.5 * 10**Decimal(token).as_tuple().exponent


def summaries(results, ref, log):
  single = read_csv(ref/"summary_float32.csv")
  full = read_csv(ref/"summary_float64.csv")
  assert len(full)==len(single)==43
  misses = []
  for group, result, section in zip(("source","wide","long"), results,
                                    log.split(". summarize\n")[1:], strict=True):
    labels = [line.split("|") for line in section.split("\n. ",1)[0].splitlines() if "|" in line][1:]
    expected = [r for r in full if r["block"]==group]
    storage = [r for r in single if r["block"]==group]
    if group=="long":
      assert [r["variable"] for r in expected]==LEVELS
    for actual, row, low, (label,line) in zip(result["rows"],expected,storage,labels,strict=True):
      assert actual["variable"]==row["variable"]==low["variable"]==label.strip()
      for key, token in zip(("count","mean","std_dev","minimum","maximum"),line.split(),strict=True):
        near(actual[key],float(row[key]),key)
        if not printed(actual[key],token):
          misses.append((label.strip(),key))
        assert printed(float(low[key]),token), (key,label,token,low)
  assert misses==[("lnhr1986","std_dev"),("mdlnhr","mean"),("mdlnwg","mean")], misses


def compare_design(model, basis, suffix):
  name = basis+suffix
  assert model["name"]==name
  native = suffix=="xtreg"
  fe = native and basis=="fe"
  cluster = suffix=="panel"
  prefix = "" if native else DESIGNS["regls" if name=="remlehet" else basis]
  term = prefix+"lnwg"
  assert model["outcome"]==prefix+"lnhr" and model["predictors"]==[term]
  assert model["include_intercept"] is True
  assert [c["name"] for c in model["coefficients"]]==model["covariance_parameter_names"]==["intercept",term]
  assert [len(r) for r in model["covariance_matrix"]]==[2,2]
  cov = {"byols":"nonrobust","het":"robust","panel":"cluster(id)"}
  assert (model["estimator"],model["covariance"])==(PANEL[basis+"iid"] if native else ("ols",cov[suffix]))
  assert model["cluster_variable"]==("id" if cluster else None)
  assert model["cluster_count"]==(532 if cluster else None)
  groups = [str(i//10+1) for i in range(5320)] if native or cluster else None
  assert model["observation_count"]==5320
  assert model["sample"]==dict(total_observations=5320,retained_indices=list(range(5320)),
                               dropped_observations=0,cluster_groups=groups,weights=None)
  expected = None
  if native:
    expected = dict(entity_variable="id",time_variable="year",group_count=532,
                    intercept_convention="observation_weighted_zero_effects" if fe else "population_mean_intercept")
  assert model.get("panel")==expected
  normal = native and not fe
  assert model["df_residual"]==(4787 if fe else 5318)
  assert model["reference_distribution"]==("asymptotic_standard_normal" if normal else "student_t")
  assert model["inference_degrees_of_freedom"]==(None if normal else 531 if cluster else model["df_residual"])
  if native:
    assert model["r_squared"] is None and model["root_mse"] is None
    if basis=="remle":
      assert model["log_likelihood_convention"]=="gaussian_random_intercept_marginal_ml_full_constants"
      assert model["linear_panel_statistics"]["method"]=="gaussian_marginal_ml"
    else:
      assert model["log_likelihood"] is model["log_likelihood_convention"] is None
      if fe:
        assert model["linear_panel_statistics"]["method"]=="within"
  else:
    assert model["log_likelihood_convention"]=="gaussian_working_model_ml_variance_rss_over_n"
    if basis=="fe":
      assert abs(model["coefficients"][0]["value"]) < 1e-12
      if cluster:
        assert abs(model["coefficients"][0]["standard_error"]) < 1e-12
  if not fe and name!="remlextreg":
    assert "linear_panel_statistics" not in model


def statistics(m, totals):
  name = m["name"]
  if name in ("reglsxtreg","remlextreg"):
    return [5320,m["log_likelihood"]]+[None]*6
  key = "regls" if name=="remlehet" else next(k for k in DESIGNS if name.startswith(k))
  s = totals[key]
  fe = name=="fextreg"
  fit = m["linear_panel_statistics"] if fe else m
  near(fit["r_squared"],s["mss"]/s["tss"],"r2")
  if fe:
    near(fit["total_sum_of_squares"],s["tss"],"within")
    near(fit["residual_sum_of_squares"],s["rss"],"rss")
  else:
    near(m["log_likelihood"],s["auxiliary_log_likelihood"],"working likelihood")
    near(m["root_mse"],s["auxiliary_rmse"],"auxiliary rmse")
  return [5320,s["auxiliary_log_likelihood"],fit["r_squared"],s["overall_tss"] if fe else None,
          s["rss"],s["mss"],fit["root_mse"],m["inference_degrees_of_freedom"]]


def historical(log, models, totals, single):
  filled = blanks = 0
  differences = []
  for names in TABLES:
    text = log.split(". estimates table "+" ".join(names)+",",1)[1].split("legend: b/se",1)[0]
    lines = [line.split("|") for line in text.splitlines() if "|" in line]
    empty = [None]*4
    rows = [("Variable",names)]

    def term(label, pos, selected):
      for field in ("value","standard_error"):
        cells = [models[k]["coefficients"][pos][field] if i in selected else None for i,k in enumerate(names)]
        rows.append((label if field=="value" else "",cells))

    if names==TABLES[-1]:
      rows.append(("lnhr",empty))
      term("lnwg",1,[0])
      term("_cons",0,[0])
      for key in ("sigma_u","sigma_e"):
        sd = models[names[0]]["linear_panel_statistics"][key]
        rows += [(key,empty),("_cons",[sd["estimate"]]+[None]*3),("",[sd["standard_error"]]+[None]*3)]
      rows.append(("_",empty))
      term("remledlnwg",1,[1,3])
      term("reglsdlnwg",1,[2])
      term("_cons",0,[1,2,3])
      rows.append(("Statistics",empty))
    else:
      term("lnwg",1,[0])
      term("mdlnwg" if names==TABLES[0] else "reglsdlnwg",1,[1,2,3])
      term("_cons",0,range(4))
    stats = [statistics(models[k],totals) for k in names]
    rows.extend((key,[s[i] for s in stats]) for i,key in enumerate(STATS))
    for (source,line),(key,values) in zip(lines,rows,strict=True):
      assert source.strip()==key and len(line)==52
      for i,v in enumerate(values):
        token = line[13*i:13*(i+1)].strip()
        if key=="Variable":
          assert token==v
        elif v is None:
          assert not token
          blanks += int(values is not empty)
        else:
          filled += 1
          if f"{v:.3f}"!=token:
            differences.append((names[i],key,token))
  assert differences==[("remlextreg","ll","-266.912")], differences
  assert f"{float(single['ml_ll']):.3f}"=="-266.912"
  assert (filled,blanks)==(126,74),(filled,blanks)


def audit(events, text, work, ref, log):
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  def data(kind):
    return [e["data"] for e in events if e["result_type"]==kind]

  first, second = [i for i,e in enumerate(events) if e["result_type"]=="ExportResult"]
  assert events[first]["data"]["path"]=="panel_native_between.csv"
  assert events[second]["data"]["path"]=="MOM2.csv"
  _, reports, means = audit_between(events[:first+1],ref/"between","mom")
  author_between(log,reports[0]["models"],events[first-1]["data"]["rows"][0])
  for i,(a,b) in enumerate(zip(read_csv(work/"panel_native_between.csv"),means,strict=True),1):
    assert float(a["id"])==i and int(a["model_rows"])==10
    for key,field in zip(("avelnhr","avelnwg","mean_native_xb","mean_native_e","mean_ols_xb","mean_ols_e"),
                         ("lnhr","lnwg","xb","residual","xb","residual"),strict=True):
      near(float(a[key]),float(b[field]),key)

  rows = read_csv(work/"MOM2.csv")
  assert len(rows)==5320
  schema, = data("DescribeResult")
  assert schema["dataset"]["row_count"]==5320
  assert [c["name"] for c in schema["dataset"]["columns"]]==list(rows[0])
  for i,(actual,reference) in enumerate(zip(rows,read_csv(ref/"rows.csv"),strict=True)):
    assert list(actual)==list(reference) and len(actual)==17 and None not in actual
    assert int(actual["source_row"])==i+1 and float(actual["id"])==i//10+1 and float(actual["year"])==1979+i%10
    for k,v in actual.items():
      if k in ("source_row","id","year","lnhr","lnwg","_est_bebyols","_est_behet"):
        assert float(v)==float(reference[k])
      else:
        assert abs(float(v)-float(reference[k]))<2e-11,(i,k,v,reference[k])
  summaries(data("SummarizeResult"),ref,log)

  reports = data("EstimateTableResult")[2:]
  models = {}
  for table,basis,names in zip(reports,DESIGNS,TABLES,strict=True):
    expected = ["intercept","lnwg",DESIGNS[basis]+"lnwg"]
    assert table["parameter_names"]==expected+(["reglsdlnwg"] if basis=="remle" else [])
    for model,name in zip(table["models"],names,strict=True):
      compare_design(model,basis,name[len(basis):])
      models[name] = model
  assert models["remlehet"]==dict(models["reglshet"],name="remlehet")
  for names in TABLES:
    refs = []
    for name in names:
      m = models[name]
      df = m["inference_degrees_of_freedom"]
      refs.append(m["reference_distribution"] if df is None else f"student_t({df})")
    block = text.split("Estimate\t"+"\t".join(names)+"\n",1)[1].split("Statistics use each model",1)[0]
    assert "Coefficient reference\t"+"\t".join(refs)+"\n" in block
    assert "Outcome\t"+"\t".join(models[name]["outcome"] for name in names)+"\n" in block
  audit_text(text,reports,TABLES)
  for note in ("remlehet uses GLS theta","Centered auxiliary intercept equals zero",
               "HC1 treats rows as independent","the squared t statistic"):
    assert note in text and any(note in str(t["rows"]) for t in data("TableResult"))

  table, diag = data("TableResult")[-2:]
  totals = {}
  assert table["headers"]==TOTALS and diag["headers"]==DIAGNOSTICS
  for label,basis,line in zip(("FE","GLS","ML"),DESIGNS,table["rows"],strict=True):
    assert line[0]==label and (line[1] is None)==(label!="FE") and line[-2:]==[5318,531]
    totals[basis]=dict(zip(TOTALS,line,strict=True))
  line, = diag["rows"]
  values = dict(zip(DIAGNOSTICS,line,strict=True))
  assert "\t".join(DIAGNOSTICS)+"\n"+"\t".join(map(str,line))+"\n" in text
  precise, single = read_csv(ref/"diagnostics.csv")
  misses = []
  for k,v in values.items():
    near(v,float(precise[k]),k)
    token = log.rsplit(". di "+k,1)[1].splitlines()[1].strip()
    if not printed(v,token):
      misses.append(k)
    assert printed(float(single[k]),token)
  assert misses==DIAGNOSTICS[:3], misses
  for k,fit in zip(DIAGNOSTICS[:2],data("RandomEffectsResult"),strict=True):
    assert values[k]==fit["theta"] and all(float(r[k])==fit["theta"] for r in rows)
    near(values[k],1-(fit["sigma_e_squared"]/(fit["sigma_e_squared"]+10*fit["sigma_u_squared"]))**0.5,k)
  for k,name,fit,test,df in zip(DIAGNOSTICS[2:],("iid","cluster"),data("RegressionResult")[-2:],
                                data("TestResult")[2:],(5317,531),strict=True):
    models[name] = fit
    models[name+"_test"] = test
    assert fit["outcome"]=="reglsdlnhr" and fit["predictors"]==["reglsdlnwg","mdlnwg"]
    assert fit["sample"]==dict(total_observations=5320,dropped_observations=0)
    assert fit["observation_count"]==5320 and fit["include_intercept"] and fit["df_residual"]==5317
    assert fit["covariance"]==("nonrobust" if df==5317 else "cluster(id)")
    assert fit["covariance_parameter_names"]==[b["name"] for b in fit["coefficients"]]==["intercept",*fit["predictors"]]
    assert [len(r) for r in fit["covariance_matrix"]]==[3,3,3]
    assert test["constraints"]==["mdlnwg = 0"] and test["is_chi2"] is False
    assert test["df"]==1 and test["df_residual"]==df
    near(test["statistic"],values[k],k)
    near(fit["coefficients"][2]["statistic"]**2,values[k],k)
  fields = read_csv(ref/"fields.csv")
  assert len(fields)==len({(r["name"],r["path"]) for r in fields})==236
  references = models | totals
  for r in fields:
    v = references[r["name"]]
    for k in r["path"].split("/"):
      v = v[int(k)] if isinstance(v,list) else v[k]
    near(v,float(r["value"]),r["name"]+"/"+r["path"])
  historical(log,models,totals,single)


def main(binary, source, ref):
  raw = source/"MOM.dat"
  output = source/"mma21p2panmanual.txt"
  for path,digest in ((raw,SOURCE),(output,LOG),(source/"mma21p2panmanual.do",PROGRAM)):
    assert hashlib.sha256(path.read_bytes()).hexdigest()==digest,path
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      subprocess.run(["sh",ROOT/"prepare.sh",raw,work/"MOM.csv"],check=True)
      before = (work/"MOM.csv").read_bytes()
      result = subprocess.check_output([binary,"--"+mode,"-f",ROOT/"manual_comparisons.td"],cwd=work,text=True)
      assert before==(work/"MOM.csv").read_bytes()
      if mode=="text":
        text = result
        continue
      for name in ("MOM.csv","MOM2.csv","panel_native_between.csv"):
        assert (base/"text"/name).read_bytes()==(work/name).read_bytes()
      audit(list(map(json.loads,result.splitlines())),text,work,ref,output.read_text())
  print("74 Between and 236 additional fit/test fields, 5,320 x 17 prepared cells and 43 summaries verified")
  print("Four tables agree on 158/159 numbers and 83 blanks. 212/215 summary fields and 1/4 diagnostics agree.")
  print("Separate binary32 calculation reconciles the remaining seven printed values.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_manual_comparisons.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
