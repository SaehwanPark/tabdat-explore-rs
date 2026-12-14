"""Audit svy Poisson fits, diagnostics and mean predictions against R survey."""

from check_glm import check, compare_model, count, events_for, maximum, read

events = events_for("poisson")
results = ["SurveyCountResult", "LincomResult", "TestResult"]
pred = ["PredictionResult"]*4
assert [e["result_type"] for e in events] == [
  "LoadResult", "KeepResult", "GenerateResult", "GenerateResult", "GenerateResult",
  "SvysetResult", *results, *pred, *results, "SvysetResult", "DropResult", *pred, "ExportResult",
]

rows = read("poisson_predictions")
assert len(rows) == 10351
for i, key in [(6,"poisson_full"), (13,"poisson_sub")]:
  model, table, tests = compare_model(events,i,rows,key,"poisson","others","rural",3803,37191719,52)
  glm = model["glm"]
  for field in ("mean_deviance", "mean_squared_pearson"):
    check("diagnostics", glm["count"][field], tests[field])

for row, native in zip(rows, read("poisson_native"), strict=True):
  assert row["sampl"] == native["sampl"] and row["rural"] == native["rural"]
  assert len(row) == 22
  for field, value in row.items():
    if field in ("decade", "square", "others"):
      check("design", native[field], value)
    elif field not in ("sampl", "w", "rural"):
      check("predictions", native[field], value)

assert count == dict(weights=20702, coefficients=54, covariance=41, log_score=2,
                     diagnostics=4, contrast=12, wald=10, predictions=165616, design=31053)
print("Counts", dict(count))
print("Maximum scaled differences", dict(maximum))
