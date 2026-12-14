"""Audit svy binary fits, domain membership and prediction against R and Stata."""

from check_glm import check, compare_model, count, events_for, maximum, read


def printed(actual, text):
  half = 0.5 * 10**(-len(text.split(".")[1]))
  assert abs(actual-float(text)) <= half, (actual, text)
  count["printed"] += 1


# Stata SVY estimation example 2, pp. 8-9. Keep precision as printed.
stata = {
  "logit_full": (["368.33","0.0000"], {
    "height": ".9657022 .0051511 -6.54 0.000 .9552534 .9762654",
    "weight": "1.053023 .0026902 20.22 0.000 1.047551 1.058524",
    "age": "1.050059 .0019761 25.96 0.000 1.046037 1.054097",
    "female": ".6272129 .0368195 -7.95 0.000 .5564402 .706987",
    "intercept": ".716868 .6106878 -0.39 0.699 .1261491 4.073749",
  }),
  "logit_sub": (["227.53","0.0000"], {
    "height": ".9630557 .0074892 -4.84 0.000 .9479018 .9784518",
    "weight": "1.053197 .003579 15.25 0.000 1.045923 1.060522",
    "age": "1.066112 .0034457 19.81 0.000 1.059107 1.073163",
    "intercept": ".3372393 .4045108 -0.91 0.372 .029208 3.893807",
  }),
}

events = events_for("binary")
results = ["SurveyBinaryResult", "LincomResult", "TestResult"]
pred = ["PredictionResult"]*4
assert [e["result_type"] for e in events] == [
  "LoadResult", "KeepResult", "SvysetResult", *((results+pred)*3),
  *results, "SvysetResult", "DropResult", *pred, "ExportResult",
]

rows = read("binary_predictions")
assert len(rows) == 10351
for pos, key in enumerate(["logit_full", "logit_sub", "probit_full", "probit_sub"]):
  i = 3+7*pos
  estimator = "logistic" if key.startswith("logit") else "probit"
  model, table, tests = compare_model(events,i,rows,key,estimator,"highbp","female",5436,60998033,62)
  glm = model["glm"]
  assert "count" not in glm
  if estimator == "logistic":
    for j,(b,row) in enumerate(zip(model["coefficients"], table, strict=True)):
      o = glm["odds_ratios"][j]
      assert o["name"] == b["name"]
      for native, field in [("value", "odds"), ("standard_error", "odds_se"),
                            ("lower", "odds_lower"), ("upper", "odds_upper")]:
        check("odds", o[native], row[field])
      values = [o["value"], o["standard_error"], b["statistic"], b["p_value"], o["lower"], o["upper"]]
      for actual, text in zip(values, stata[key][1][b["name"]].split(), strict=True):
        printed(actual, text)
    slope = glm["slope_test"]
    printed(slope["f_statistic"], stata[key][0][0])
    printed(slope["p_value"], stata[key][0][1])

for row, native in zip(rows, read("binary_native"), strict=True):
  assert row["sampl"] == native["sampl"] and row["female"] == native["female"]
  assert len(row) == 35
  for field, value in row.items():
    if field not in ("sampl", "w", "female"):
      check("predictions", native[field], value)

assert count == dict(weights=41404, coefficients=108, covariance=82, log_score=4,
                     odds=36, contrast=24, wald=20, predictions=331232, printed=58)
print("Counts", dict(count))
print("Maximum scaled differences", dict(maximum))
