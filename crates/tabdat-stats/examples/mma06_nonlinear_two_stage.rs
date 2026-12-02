#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{
  CovarianceType, EstimationProblem, InstrumentalVariablesProblem, IvOptions, LeastSquaresOptions,
  LeastSquaresResult, StatsError, fit_least_squares_with_options, fit_two_stage_least_squares,
};

const CLASSICAL: CovarianceType = CovarianceType::NonRobust;
const USAGE: &str = "usage: mma06_nonlinear_two_stage INPUT.asc NEW_OUTPUT_DIRECTORY";

fn read_source(path: &Path) -> Result<Vec<[f64; 7]>, Box<dyn Error>> {
  fs::read_to_string(path)?
    .lines()
    .enumerate()
    .map(|(index, line)| {
      let fields = line
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("row {}: {error}", index + 1))?;
      let row: [f64; 7] = fields
        .try_into()
        .map_err(|_: Vec<f64>| format!("row {}: expected seven columns", index + 1))?;
      if row.iter().any(|value| !value.is_finite()) {
        return Err(format!("row {}: expected finite values", index + 1).into());
      }
      Ok(row)
    })
    .collect()
}

fn design(values: &[f64]) -> Vec<Vec<f64>> {
  values.iter().map(|&value| vec![value]).collect()
}

fn ols(
  outcome: &str,
  response: &[f64],
  regressor: &str,
  predictor: &[f64],
  covariance_type: CovarianceType,
) -> Result<LeastSquaresResult, StatsError> {
  let problem = EstimationProblem::new(
    outcome,
    vec![regressor.into()],
    response.to_vec(),
    design(predictor),
  )?
  .with_intercept(false);
  fit_least_squares_with_options(&problem, &LeastSquaresOptions { covariance_type })
}

fn iv(
  response: &[f64],
  squared: &[f64],
  instrument: &[f64],
  name: &str,
) -> Result<LeastSquaresResult, StatsError> {
  let problem = InstrumentalVariablesProblem {
    outcome: "y".into(),
    exogenous_names: vec![],
    endogenous_names: vec!["xsq".into()],
    instrument_names: vec![name.into()],
    response: response.to_vec(),
    exogenous: vec![vec![]; response.len()],
    endogenous: design(squared),
    instruments: design(instrument),
    include_intercept: false,
    sample: None,
  };
  Ok(fit_two_stage_least_squares(&problem, &IvOptions::default())?.regression)
}

fn sum_squares(values: &[f64]) -> f64 {
  values.iter().map(|value| value.powi(2)).sum()
}

fn centered_squares(values: &[f64]) -> f64 {
  let mean = values.iter().sum::<f64>() / values.len() as f64;
  values.iter().map(|value| (value - mean).powi(2)).sum()
}

fn correlation_squared(observed: &[f64], regressor: &[f64], beta: f64) -> Option<f64> {
  let n = observed.len() as f64;
  let observed_mean = observed.iter().sum::<f64>() / n;
  let regressor_mean = regressor.iter().sum::<f64>() / n;
  let cross: f64 = observed
    .iter()
    .zip(regressor)
    .map(|(y, x)| (y - observed_mean) * (x - regressor_mean))
    .sum();
  let scale = centered_squares(observed).sqrt() * centered_squares(regressor).sqrt();
  (beta != 0.0 && scale > 0.0).then(|| (cross / scale).clamp(-1.0, 1.0).powi(2))
}

struct Fit<'a> {
  case: &'static str,
  outcome: &'static str,
  instrument: &'static str,
  actual: &'a [f64],
  result: LeastSquaresResult,
}

fn field(value: Option<f64>) -> String {
  value.map_or_else(String::new, |value| format!("{value:.16e}"))
}

fn csv(path: &Path, name: &str, header: &str) -> io::Result<BufWriter<File>> {
  let mut output = BufWriter::new(File::create(path.join(name))?);
  writeln!(output, "{header}")?;
  Ok(output)
}

fn write_report(
  path: &Path,
  source: &[[f64; 7]],
  fits: &[Fit<'_>],
  diagnostics: &[(&str, Option<f64>)],
) -> io::Result<()> {
  fs::create_dir(path)?;
  let mut source_csv = csv(path, "source.csv", "source_row,y,x,xsq,z,zsq,u,v")?;
  for (index, [y, x, xsq, z, zsq, u, v]) in source.iter().enumerate() {
    writeln!(source_csv, "{},{y},{x},{xsq},{z},{zsq},{u},{v}", index + 1)?;
  }

  let mut fit_csv = csv(
    path,
    "fits.csv",
    "case,outcome,regressor,instrument,covariance,n,df,beta,se,t,p,rss,r2_uncentered,r2_centered",
  )?;
  let mut fitted_csv = csv(path, "fitted.csv", "case,source_row,actual,fitted,residual")?;
  for fit in fits {
    let result = &fit.result;
    let coefficient = &result.coefficients[0];
    let stats = &result.fit_statistics;
    let rss = sum_squares(&result.residuals);
    let centered = centered_squares(fit.actual);
    let covariance = if result.covariance.covariance_type == CovarianceType::RobustHc1 {
      "hc1"
    } else {
      "classical"
    };
    writeln!(
      fit_csv,
      "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
      fit.case,
      fit.outcome,
      coefficient.name,
      fit.instrument,
      covariance,
      stats.observation_count,
      stats.degrees_of_freedom,
      coefficient.value,
      field(coefficient.standard_error),
      field(coefficient.statistic),
      field(coefficient.p_value),
      rss,
      field(stats.r_squared),
      field((centered > 0.0).then(|| 1.0 - rss / centered)),
    )?;
    for (index, ((actual, fitted), residual)) in fit
      .actual
      .iter()
      .zip(&result.fitted_values)
      .zip(&result.residuals)
      .enumerate()
    {
      writeln!(
        fitted_csv,
        "{},{},{actual},{fitted},{residual}",
        fit.case,
        index + 1
      )?;
    }
  }
  let mut diagnostics_csv = csv(path, "diagnostics.csv", "metric,value")?;
  for &(metric, value) in diagnostics {
    writeln!(diagnostics_csv, "{metric},{}", field(value))?;
  }
  source_csv.flush()?;
  fit_csv.flush()?;
  fitted_csv.flush()?;
  diagnostics_csv.flush()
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
  let source = read_source(Path::new(input))?;
  let [y, x, xsq, z, zsq]: [Vec<f64>; 5] =
    std::array::from_fn(|column| source.iter().map(|row| row[column]).collect());
  let first_x = ols("x", &x, "z", &z, CLASSICAL)?;
  let first_xsq = ols("xsq", &xsq, "z", &z, CLASSICAL)?;
  let first_xsq_zsq = ols("xsq", &xsq, "zsq", &zsq, CLASSICAL)?;
  let xhat_sq: Vec<_> = first_x
    .fitted_values
    .iter()
    .map(|value| value.powi(2))
    .collect();
  let plugin = ols("y", &y, "xhat_sq", &xhat_sq, CLASSICAL)?;
  let projected = ols("y", &y, "xsqhat", &first_xsq.fitted_values, CLASSICAL)?;
  let iv_z = iv(&y, &xsq, &z, "z")?;
  let iv_zsq = iv(&y, &xsq, &zsq, "zsq")?;
  let iv_limdep_se = |fit: &LeastSquaresResult, projected: &[f64]| {
    (sum_squares(&fit.residuals) / y.len() as f64 / sum_squares(projected)).sqrt()
  };
  let plugin_beta = plugin.coefficients[0].value;
  let diagnostics = [
    (
      "iv_z_limdep_se",
      Some(iv_limdep_se(&iv_z, &first_xsq.fitted_values)),
    ),
    (
      "iv_zsq_limdep_se",
      Some(iv_limdep_se(&iv_zsq, &first_xsq_zsq.fitted_values)),
    ),
    (
      "plugin_author_x_corr_sq",
      correlation_squared(&y, &x, plugin_beta),
    ),
    (
      "plugin_structural_xsq_corr_sq",
      correlation_squared(&y, &xsq, plugin_beta),
    ),
  ];
  let fits = [
    ("ols", "y", "", &y, ols("y", &y, "xsq", &xsq, CLASSICAL)?),
    (
      "ols_hc1",
      "y",
      "",
      &y,
      ols("y", &y, "xsq", &xsq, CovarianceType::RobustHc1)?,
    ),
    ("iv_z", "y", "z", &y, iv_z),
    ("iv_zsq", "y", "zsq", &y, iv_zsq),
    ("first_x", "x", "", &x, first_x),
    ("first_xsq", "xsq", "", &xsq, first_xsq),
    ("plugin_squared_fit", "y", "", &y, plugin),
    ("projected_xsq", "y", "", &y, projected),
  ]
  .map(|(case, outcome, instrument, actual, result)| Fit {
    case,
    outcome,
    instrument,
    actual,
    result,
  });
  write_report(&output, &source, &fits, &diagnostics)?;
  println!(
    "Wrote {} source rows and {} fits to {}",
    source.len(),
    fits.len(),
    output.display()
  );
  Ok(())
}
