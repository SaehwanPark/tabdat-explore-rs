//! Plain-text, tab-separated score table. Use round-trip precision so
//! candidates with close MSEs remain distinguishable in the saved file.
use std::fmt::Write;
use tabdat_stats::RegularizedCvResult;

pub fn tuning_report(result: &RegularizedCvResult) -> String {
  let fit = &result.fit;
  let mut out = format!(
    "Tuning Report for {}\nOutcome: {}\nPredictors: {}\nCV Folds: {}\nInclude Intercept: {}\nObservations: {}\n",
    result.estimator.name(),
    fit.outcome,
    fit.predictors.join(" "),
    result.cv,
    fit.include_intercept,
    fit.observation_count
  );
  writeln!(out, "Shuffle: PCG64, seed {}", result.seed).unwrap();
  writeln!(out, "Validation sizes: {:?}", result.fold_sizes).unwrap();
  writeln!(out, "Selected Alpha: {:.6}", fit.alpha).unwrap();
  if let Some(ratio) = fit.l1_ratio {
    writeln!(out, "Selected L1 Ratio: {ratio}").unwrap();
  }
  writeln!(
    out,
    "Validation uses equal fold weights. First minimum wins."
  )
  .unwrap();
  out.push_str("\nGrid Search Results:\nAlpha\tL1 Ratio\tMean MSE (across folds)");
  for fold in 1..=result.cv {
    write!(out, "\tFold {fold}").unwrap();
  }
  out.push_str("\tChoice\n");
  for (i, item) in result.grid.iter().enumerate() {
    let ratio = item
      .l1_ratio
      .map(|v| v.to_string())
      .unwrap_or_else(|| "NA".to_string());
    write!(out, "{}\t{ratio}\t{}", item.alpha, item.mean_mse).unwrap();
    for value in &item.fold_mse {
      write!(out, "\t{value}").unwrap();
    }
    out.push_str(if i == result.selected_index {
      "\t(Selected)\n"
    } else {
      "\t-\n"
    });
  }
  out.push_str("\nFull-sample refit\nTerm\tCoefficient\n");
  for c in &fit.coefficients {
    writeln!(out, "{}\t{}", c.name, c.value).unwrap();
  }
  out
}
