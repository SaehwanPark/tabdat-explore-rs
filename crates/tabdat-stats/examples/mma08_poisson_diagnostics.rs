//! Fit both Chapter 8 Poisson models and report their diagnostics.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{
  CountProbabilityLaw, CountResidualKind, EstimationProblem, PoissonResult,
  count_diagnostic_residual, fit_poisson,
};

const USAGE: &str = "Usage: mma08_poisson_diagnostics INPUT_ASC OUTPUT_DIRECTORY";
const RESIDUAL_NAMES: [&str; 3] = ["raw", "pearson", "deviance"];

struct ResidualRow {
  mean: f64,
  residuals: [f64; 3],
}

struct Diagnostics {
  name: &'static str,
  fit: PoissonResult,
  rows: Vec<ResidualRow>,
  /// Total, explained, residual, weighted total, weighted residual.
  mean_squares: [f64; 5],
  saturated_likelihood: f64,
  r_squared: [Option<f64>; 6],
}

fn load(input: &Path) -> Result<Vec<[f64; 3]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (i, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid = || format!("source row {} requires exactly y x2 x3", i + 1);
    let [Some(y), Some(x2), Some(x3), None] = std::array::from_fn(|_| fields.next()) else {
      return Err(invalid().into());
    };
    let row = [y.parse::<f64>()?, x2.parse()?, x3.parse()?];
    if row.iter().any(|value| !value.is_finite()) {
      return Err(invalid().into());
    }
    source.push(row);
    if source.len() > 10_000 {
      return Err("source exceeds 10000 observations".into());
    }
  }
  if source.len() < 4 {
    return Err("source requires at least four observations".into());
  }
  Ok(source)
}

fn mean(values: &[f64]) -> f64 {
  values.iter().sum::<f64>() / values.len() as f64
}

fn ratio(numerator: f64, denominator: f64) -> Option<f64> {
  let value = numerator / denominator;
  (denominator != 0.0 && value.is_finite()).then_some(value)
}

fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
  let (x_bar, y_bar) = (mean(x), mean(y));
  let [xx, yy, xy] = x.iter().zip(y).fold([0.0; 3], |[xx, yy, xy], (&x, &y)| {
    let x = x - x_bar;
    let y = y - y_bar;
    [xx + x * x, yy + y * y, xy + x * y]
  });
  ratio(xy, xx.sqrt() * yy.sqrt()).map(|value| value.clamp(-1.0, 1.0))
}

fn diagnostics(source: &[[f64; 3]], quadratic: bool) -> Result<Diagnostics, Box<dyn Error>> {
  let response: Vec<_> = source.iter().map(|row| row[0]).collect();
  let mut names = vec!["x3".into()];
  if quadratic {
    names.push("x3sq".into());
  }
  let x = source
    .iter()
    .map(|row| {
      let x3 = row[2];
      if quadratic {
        vec![x3, x3 * x3]
      } else {
        vec![x3]
      }
    })
    .collect();
  let fit = fit_poisson(
    &EstimationProblem::new("y", names, response.clone(), x)?,
    false,
  )?;
  let y_bar = mean(&response);
  let mut squares = [0.0; 5];
  let mut rows = Vec::with_capacity(source.len());
  for (i, (&y, &mean)) in response.iter().zip(&fit.fitted_means).enumerate() {
    let residual =
      |kind| count_diagnostic_residual(CountProbabilityLaw::Poisson, y as i128, mean, kind);
    let raw = y - mean;
    let pearson = residual(CountResidualKind::Pearson)?
      .ok_or_else(|| format!("row {} has no representable Pearson residual", i + 1))?;
    let deviance = residual(CountResidualKind::Deviance)?
      .ok_or_else(|| format!("row {} has no representable deviance residual", i + 1))?;
    let tss = (y - y_bar).powi(2);
    let explained = (mean - y_bar).powi(2);
    for (total, value) in
      squares
        .iter_mut()
        .zip([tss, explained, raw.powi(2), tss / mean, pearson.powi(2)])
    {
      *total += value;
    }
    rows.push(ResidualRow {
      mean,
      residuals: [raw, pearson, deviance],
    });
  }
  if squares.iter().any(|value| !value.is_finite()) {
    return Err("a model sum of squares lies outside the numerical range".into());
  }

  let [tss, explained, rss, weighted_total, weighted_residual] = squares;
  let likelihood_gain = fit.log_likelihood - fit.null_log_likelihood;
  let half_deviance = 0.5 * fit.residual_deviance;
  let saturated_likelihood = fit.log_likelihood + half_deviance;
  let r_squared = [
    ratio(rss, tss).map(|value| 1.0 - value),
    ratio(explained, tss),
    correlation(&response, &fit.fitted_means).map(|value| value.powi(2)),
    ratio(weighted_residual, weighted_total).map(|value| 1.0 - value),
    ratio(likelihood_gain, likelihood_gain + half_deviance),
    ratio(fit.log_likelihood, fit.null_log_likelihood).map(|value| 1.0 - value),
  ];
  Ok(Diagnostics {
    name: if quadratic { "quadratic" } else { "linear" },
    fit,
    rows,
    mean_squares: squares.map(|value| value / source.len() as f64),
    saturated_likelihood,
    r_squared,
  })
}

fn writer(output: &Path, name: &str, header: &str) -> std::io::Result<BufWriter<File>> {
  let mut file = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(file, "{header}")?;
  Ok(file)
}

fn optional(value: Option<f64>) -> String {
  value.map_or_else(String::new, |value| value.to_string())
}

fn report(output: &Path, source: &[[f64; 3]], models: &[Diagnostics; 2]) -> std::io::Result<()> {
  fs::create_dir(output)?;
  let mut file = writer(output, "source.csv", "source_row,y,x2,x3")?;
  for (i, &[y, x2, x3]) in source.iter().enumerate() {
    writeln!(file, "{},{y},{x2},{x3}", i + 1)?;
  }
  file.flush()?;

  let mut fits = writer(
    output,
    "fits.csv",
    "model,observations,parameters,residual_df,intercept,slope,quadratic,total_ss_mean,explained_ss_mean,residual_ss_mean,weighted_total_ss_mean,weighted_residual_ss_mean,author_regression_se,residual_rmse_df,null_log_likelihood,fit_log_likelihood,saturated_log_likelihood,r2_residual,r2_explained,r2_correlation,r2_weighted,r2_deviance,r2_mcfadden",
  )?;
  let mut rows = writer(
    output,
    "residuals.csv",
    "model,source_row,mean,raw,pearson,deviance",
  )?;
  let mut summary = writer(
    output,
    "residual_summary.csv",
    "model,residual,observations,mean,sd,min,max",
  )?;
  let mut correlations = writer(
    output,
    "residual_correlations.csv",
    "model,first,second,correlation",
  )?;
  let n = source.len();
  for diagnostics in models {
    let model = diagnostics.name;
    let fit = &diagnostics.fit;
    let df = fit.df_residual;
    let quadratic = optional(fit.coefficients.get(2).map(|coef| coef.value));
    write!(
      fits,
      "{model},{n},{},{df},{},{},{quadratic}",
      fit.coefficients.len(),
      fit.coefficients[0].value,
      fit.coefficients[1].value
    )?;
    for value in diagnostics.mean_squares {
      write!(fits, ",{value}")?;
    }
    let rss_mean = diagnostics.mean_squares[2];
    let author_se = (rss_mean / df as f64).sqrt();
    let rmse = (rss_mean * n as f64 / df as f64).sqrt();
    write!(
      fits,
      ",{author_se},{rmse},{},{},{}",
      fit.null_log_likelihood, fit.log_likelihood, diagnostics.saturated_likelihood
    )?;
    for value in diagnostics.r_squared {
      write!(fits, ",{}", optional(value))?;
    }
    writeln!(fits)?;

    let mut series = std::array::from_fn::<_, 3, _>(|_| Vec::with_capacity(n));
    for (i, row) in diagnostics.rows.iter().enumerate() {
      let [raw, pearson, deviance] = row.residuals;
      writeln!(
        rows,
        "{model},{},{},{raw},{pearson},{deviance}",
        i + 1,
        row.mean
      )?;
      for (values, value) in series.iter_mut().zip(row.residuals) {
        values.push(value);
      }
    }
    for (name, values) in RESIDUAL_NAMES.into_iter().zip(&series) {
      let average = mean(values);
      let sd = (values
        .iter()
        .map(|value| (value - average).powi(2))
        .sum::<f64>()
        / (n - 1) as f64)
        .sqrt();
      let min = values.iter().copied().fold(f64::INFINITY, f64::min);
      let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
      writeln!(summary, "{model},{name},{n},{average},{sd},{min},{max}")?;
    }
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
      writeln!(
        correlations,
        "{model},{},{},{}",
        RESIDUAL_NAMES[i],
        RESIDUAL_NAMES[j],
        optional(correlation(&series[i], &series[j]))
      )?;
    }
  }
  fits.flush()?;
  rows.flush()?;
  summary.flush()?;
  correlations.flush()
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
    println!("{USAGE}");
    return Ok(());
  }
  let [input, output] = args.as_slice() else {
    return Err(USAGE.into());
  };
  let output = PathBuf::from(output);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }
  let source = load(Path::new(input))?;
  let models = [diagnostics(&source, false)?, diagnostics(&source, true)?];
  report(&output, &source, &models)?;
  println!(
    "Wrote diagnostics for both Poisson models to {}",
    output.display()
  );
  Ok(())
}
