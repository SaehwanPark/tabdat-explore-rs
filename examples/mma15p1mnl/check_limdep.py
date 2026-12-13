"""Original LIMDEP fishing data and print audit with an independent R reference."""
import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
SHA256 = {
  "Nldata.asc": "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22",
  "mma15p3mnl.lim": "f0078729de563595bf240364a35d7caeac42fcfb31e8d013ca528b259b166a75",
  "mma15p3mnl.out": "701d9522fe300d9eb3c35b86206e5d3fae63230c107d2b5c3443fb0cc17aca0b",
}
INFERENCE = ("value", "standard_error", "statistic", "p_value",
             "confidence_lower", "confidence_upper")


def require(ok, context):
  if not ok:
    raise ValueError(context)


def close(a, b, tolerance=1e-9):
  require(math.isfinite(a) and abs(a-float(b)) <= tolerance, (a, b, tolerance))


def rounded(value, token):
  return abs(value-float(token)) <= .5 * 10**Decimal(token).as_tuple().exponent


def read_csv(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def check_models(work, fits, margins):
  refs = read_csv(work/"R_quantities.csv")
  atmeans = {(int(r["category"]), r["name"]):r for r in read_csv(work/"R_limdep.csv")}
  require(len(refs)==107 and len(atmeans)==8, "R reference shape")
  for i,(fit,margin) in enumerate(zip(fits, margins, strict=True)):
    names = ["one","ydiv1000"] if i else ["ydiv1000"]
    require(fit["outcome"]=="modenew" and fit["include_intercept"]==(i==0), "mean design")
    require(fit["category_counts"]==[134,178,418,452] and fit["sample"]["retained_indices"]==list(range(1182))
            and fit["sample"]["total_observations"]==1182 and fit["sample"]["dropped_observations"]==0,
            "candidate row identity")
    require(fit["converged"] and fit["max_abs_scaled_newton_step"]<=1e-10
            and fit["max_abs_scaled_score"]<=1e-10, "convergence")
    for result in (fit,margin):
      require(result["base_outcome"]==0 and result["category_levels"]==[0,1,2,3]
              and result["observation_count"]==1182 and result["predictors"]==names
              and result["covariance"]=="model_based_joint_fisher_information"
              and result["covariance_correction"]==1 and result["confidence_level"]==95
              and result["reference_distribution"]=="asymptotic_standard_normal", "MNL inference")
    require([(c["category"],c["name"]) for c in fit["coefficients"]]==[
      (k,name) for k in (1,2,3) for name in (("one" if i else "intercept"),"ydiv1000")
    ], "coefficient order")
    require(fit["null_model"]==("equal_probabilities_all_coefficients_zero" if i else
            "intercept_only_estimated_category_shares") and fit["likelihood_ratio_df"]==(6 if i else 3),
            "different LR hypotheses")
    for row in refs:
      key,a,b = row["quantity"],int(row["i"]),int(row["j"])
      if key.startswith("coefficient_"):
        value = fit["coefficients"][a][key.removeprefix("coefficient_")]
      elif key=="covariance":
        value = fit["covariance_matrix"][a][b]
      elif key=="category_count":
        value = fit["category_counts"][a]
      elif key.startswith("effect_") or (i and key not in ("log_likelihood","observation_count")):
        continue
      else:
        value = fit[key]
      expected = float(row["value"])
      close(value,expected,abs(expected)*1e-8 if key.endswith("p_value") else 1e-9)
    require(margin["uncertainty"]=="conditional_on_predictor_means_delta_method"
            and margin["sample"]=="retained_estimation_design", "evaluation cohort")
    require([(c["category"],c["name"]) for c in margin["effects"]]==
            [(k,name) for k in range(4) for name in names], "effect order")
    for c in margin["effects"]:
      ref = atmeans[c["category"],c["name"]]
      close(margin["probabilities_at_means"][c["category"]],ref["probability"],1e-12)
      for key in INFERENCE:
        expected = float(ref[key])
        close(c[key],expected,abs(expected)*1e-8 if key=="p_value" else 1e-9)
  return atmeans


def check_rows(work, source, log):
  raw = (source/"Nldata.asc").read_text().split()
  actual = read_csv(work/"limdep_predictions.csv")
  expected = read_csv(work/"R_predictions.csv")
  require(len(raw)==1182*16 and len(actual)==1182, "row count")
  counts = [[0]*5 for _ in range(5)]
  for i,(row,ref) in enumerate(zip(actual, expected, strict=True)):
    require(int(row["source_row"])==int(ref["source_row"])==i+1,"source order")
    for j,name in enumerate(list(ref)[1:17]):
      require(float(row[name])==float(raw[16*i+j]),(i,name))
    category = int(float(row["mode"]))-1
    require(float(row["modenew"])==category and float(row["one"])==1, "recoding")
    close(float(row["ydiv1000"]),ref["ydiv1000"],1e-12)
    p = [float(ref[f"p{k+1}"]) for k in range(4)]
    for k in range(4):
      close(float(row[f"p{k}"]),p[k],1e-12)
    pred = max(range(4),key=p.__getitem__)
    require(int(row["predicted"])==pred, "highest probability")
    for a in (category,4):
      for b in (pred,4):
        counts[a][b] += 1
  printed = [[int(x) for x in m] for m in re.findall(
    r"^\s*(?:[0-3]|Total)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s*\|\s*(\d+)\s*$",log,re.M)]
  table = read_csv(work/"limdep_classification.csv")
  require([int(r["actual_or_total"]) for r in table]==list(range(5)), "table row labels")
  require(counts==printed==[[int(v) for v in list(r.values())[1:]] for r in table],
          "classification counts or totals")


def check_log(log, summary, fit, margin, refs, iterations):
  all_vars = [line.split() for line in log.split("Descriptive Statistics")[1].split("Page   2")[0]
              .splitlines() if line.strip().endswith(" 1182")]
  require(len(all_vars)==16, "descriptive rows")
  for tokens,row in zip(all_vars,summary["rows"],strict=True):
    require(tokens[0].lower()==row["variable"] and int(tokens[-1])==row["count"],"summary order or N")
    for key,token in zip(("mean","std_dev","minimum","maximum"),tokens[1:-1],strict=True):
      require(rounded(row[key],token),(key,row[key],token))
  mle, partial = log.split("Maximum Likelihood Estimates")[1].split("Partial derivatives")
  fields = ("observation_count","log_likelihood","null_log_likelihood","likelihood_ratio",
            "likelihood_ratio_df","likelihood_ratio_p_value")
  labels = ("Number of observations","Log likelihood function","Restricted log likelihood",
            "Chi-squared","Degrees of freedom","Significance level")
  for key,label in zip(fields,labels,strict=True):
    require(rounded(fit[key],mle.split(label)[1].split()[0]),(key,fit[key]))
  probs = re.findall(r"[0-3]= (\.\d+)",partial)
  require(len(probs)==4 and all(rounded(p,s) for p,s in
          zip(margin["probabilities_at_means"],probs,strict=True)), "at-means probabilities")
  def rows(block):
    return [line.split() for line in block.splitlines()
            if line.strip().startswith(("Constant ","YDIV1000 "))]
  require(len(iterations)==6 and int(mle.split("Iterations completed")[1].split()[0])==5,
          "historical iteration design")
  starts = log.split("OLS start values")[1].split("Normal exit")[0]
  for tokens,ref in zip(rows(starts),iterations,strict=True):
    require(rounded(float(ref["start"]),tokens[1]), "OLS starting value")
  discrepancies = []
  for block,values in ((mle,fit["coefficients"]),(partial,margin["effects"])):
    for i,(tokens,c) in enumerate(zip(rows(block),values,strict=True)):
      expected = "YDIV1000" if c["name"]=="ydiv1000" else "Constant"
      require(tokens[0]==expected, "print order")
      if expected=="YDIV1000":
        require(rounded(margin["predictor_means"][-1],tokens[-1]),"income units")
      # Preserve last-digit discrepancies in the historical output separately
      # from the independent full-precision checks.
      if not rounded(c["value"],tokens[1]):
        discrepancies.append((c["category"],c["name"],c["value"]-float(tokens[1])))
      if block==mle:
        require(rounded(float(iterations[i]["historical"]),tokens[1])
                and rounded(float(iterations[i]["se"]),tokens[2]), "four-update coefficient or SE")
        for key,token in zip(INFERENCE[1:4],tokens[2:5],strict=True):
          require(rounded(c[key],token),(key,c[key],token))
      else:
        ref = refs[c["category"],c["name"]]
        require(rounded(float(ref["historical"]),tokens[1]), "four-update effect")
        require(not rounded(c["standard_error"],tokens[2]), "expected historical SE discrepancy")
        for key,token in zip(("reversed_se","reversed_z","reversed_p"),tokens[2:5],strict=True):
          require(rounded(float(ref[key]),token),(key,ref[key],token))
  require(len(discrepancies)==13, "expected 13 last-digit differences")
  print(len(discrepancies),"point differences beyond display rounding at convergence.",
        "Largest absolute difference",max(abs(row[2]) for row in discrepancies))
  print("Six OLS starts and four Newton updates reproduce the six coefficients and eight effects.")


def run(binary, source, work):
  for name,digest in SHA256.items():
    require(hashlib.sha256((source/name).read_bytes()).hexdigest()==digest,name)
  log = (source/"mma15p3mnl.out").read_bytes().replace(b"\0",b"").decode("latin1")
  def execute(cmd, out):
    with (work/out).open("x") as stream:
      subprocess.run(cmd,cwd=work,stdout=stream,check=True)
  execute(["awk","-f",HERE.parent/"mma14p1binary/nldata_to_csv.awk",source/"Nldata.asc"],"Nldata.csv")
  execute(["Rscript",HERE/"reference_mlogit.R","Nldata.csv","R_predictions.csv"],"R_quantities.csv")
  subprocess.run(["Rscript",HERE/"reference_limdep.R"],cwd=work,check=True)
  execute([binary,"--json","-f",HERE/"limdep.td"],"results.jsonl")
  rows = [json.loads(line) for line in (work/"results.jsonl").read_text().splitlines()]
  require(all(r["schema_version"]==1 and "error" not in r for r in rows),"script result")
  def outputs(kind):
    return [r["data"] for r in rows if r["result_type"]==kind]
  summary, = outputs("SummarizeResult")
  fits = outputs("MultinomialLogitResult")
  margins = outputs("MultinomialEffectsAtMeansResult")
  require(len(fits)==len(margins)==2,"two encodings")
  refs = check_models(work,fits,margins)
  check_rows(work,source,log)
  check_log(log,summary,fits[0],margins[1],refs,read_csv(work/"R_iterations.csv"))
  print("1182 people, 16 variables, two joint covariance checks, 4728 probabilities,"
        " 25 classification cells and eight historical effect SE discrepancies")


if __name__=="__main__":
  parser=argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary",type=Path)
  parser.add_argument("source",type=Path)
  args=parser.parse_args()
  with tempfile.TemporaryDirectory() as tmp:
    run(args.binary.resolve(),args.source.resolve(),Path(tmp))
