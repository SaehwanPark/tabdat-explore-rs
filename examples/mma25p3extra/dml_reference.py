"""Independent development reference for the partial-linear cross-fit."""
import csv
from pathlib import Path
import sys

import numpy as np
from sklearn.linear_model import Lasso
from sklearn.model_selection import KFold
import statsmodels.api as sm


# Use the original sklearn stopping setting only for the migration audit.
TOL = 1e-4 if "--legacy" in sys.argv[2:] else 1e-13


def save(path, rows):
  with Path(path).open("x", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


def fit(x,y,d,folds,seed,alpha,constant):
  split = KFold(n_splits=folds, shuffle=True, random_state=seed)
  fold = np.zeros(len(y),dtype=int)
  pred = np.empty((len(y),2))
  for k,(train,test) in enumerate(split.split(x),1):
    fold[test] = k
    for j,z in enumerate([y,d]):
      learner = Lasso(alpha=alpha,fit_intercept=constant,tol=TOL,max_iter=10000)
      learner.fit(x[train],z[train])
      assert learner.n_iter_<10000
      pred[test,j] = learner.predict(x[test])
  assert np.all(fold>0)
  ry = y-pred[:,0]
  rd = d-pred[:,1]
  clipped = np.clip(pred[:,1],0,1)
  stage = sm.OLS(ry,rd).fit()
  rows = []
  for robust,model in [(0,stage),(1,stage.get_robustcov_results(cov_type="HC1"))]:
    assert model.use_t and model.df_resid==len(y)-1
    lo,hi = model.conf_int(alpha=0.05)[0]
    rows.append(dict(seed=seed,folds=folds,alpha=alpha,constant=int(constant),robust=robust,
      value=model.params[0],standard_error=model.bse[0],statistic=model.tvalues[0],
      p_value=model.pvalues[0],lci=lo,uci=hi,
      outcome_rmse=np.sqrt(np.mean(ry**2)),treatment_rmse=np.sqrt(np.mean(rd**2)),
      raw_min=pred[:,1].min(),raw_max=pred[:,1].max(),raw_mean=pred[:,1].mean(),
      clipped_min=clipped.min(),clipped_max=clipped.max(),clipped_mean=clipped.mean(),
      outside=int(np.sum(pred[:,1]!=clipped))))
  return rows, [dict(fold=f,y_hat=a,d_hat=b) for f,(a,b) in zip(fold,pred,strict=True)]


def fixture():
  rng = np.random.default_rng(2025)
  x = rng.normal(size=(137,3))
  x[:,2] += 0.8*x[:,1]
  d = rng.binomial(1,1/(1+np.exp(-0.4-1.5*x[:,0]+0.8*x[:,1])))
  y = 2.3+1.2*d+2.8*x[:,0]-x[:,1]+rng.normal(size=len(x))*(1+abs(x[:,2]))
  save("input.csv",[dict(y=a,d=b,x1=c[0],x2=c[1],x3=c[2]) for a,b,c in zip(y,d,x,strict=True)])
  records = []
  for prefix,k,seed,alpha,constant in [("intercept",5,19751,0.04,True),
      ("origin",3,4294967295,0.1,False)]:
    report,held = fit(x,y,d,k,seed,alpha,constant)
    save(f"{prefix}.csv",held)
    records.extend(report)
  save("reference.csv",records)


def experiment(directory):
  import pandas as pd
  frames = [pd.read_stata(Path(directory)/f"nswre74_{arm}.dta",convert_categoricals=False)
    for arm in ["control","treated"]]
  assert [len(f) for f in frames]==[260,185]
  data = pd.concat(frames,ignore_index=True)
  d = data.treat.to_numpy(dtype=float)
  assert np.all(d[:260]==0) and np.all(d[260:]==1)
  y = data.re78.to_numpy(dtype=float)/1000
  x = data[["age","edu","black","hisp","married","nodegree","re74","re75"]].to_numpy(dtype=float)
  x /= [10,10,1,1,1,1,1000,1000]
  records = []
  for seed,alpha in [(42,0.01),(2025,0.01),(42,0.05)]:
    report,held = fit(x,y,d,5,seed,alpha,True)
    records.extend(report)
    save(f"held_{seed}_{alpha}.csv",held)
  save("reference.csv",records)


if __name__=="__main__":
  if sys.argv[1]=="--fixture":
    fixture()
  else:
    experiment(sys.argv[1])
