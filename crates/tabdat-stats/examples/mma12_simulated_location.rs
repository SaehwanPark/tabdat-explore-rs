//! Run maximum simulated likelihood and simulated moments on the Chapter 12 data.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{MAX_SIMULATED_LOCATION_ROWS, fit_simulated_location};

const USAGE: &str = "Usage: mma12_simulated_location INPUT_ASC OUTPUT_DIRECTORY [SIMULATIONS]";
const SEED: u64 = 10101;
const DEFAULT_SIMULATIONS: usize = 100;

fn load_source(path: &Path) -> Result<Vec<[f64; 3]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (index, line) in BufReader::new(File::open(path)?).lines().enumerate() {
    let line = line?;
    let mut words = line.split_ascii_whitespace();
    let columns = [words.next(), words.next(), words.next()];
    let [Some(u), Some(e), Some(y)] = columns else {
      return Err(format!("source row {} requires the columns u e y", index + 1).into());
    };
    if words.next().is_some() {
      return Err(format!("source row {} requires exactly three columns", index + 1).into());
    }
    let mut row = [0.0; 3];
    for (output, token) in row.iter_mut().zip([u, e, y]) {
      *output = token
        .parse::<f64>()
        .map_err(|_| format!("invalid number in source row {}", index + 1))?;
      if !output.is_finite() {
        return Err(format!("non-finite number in source row {}", index + 1).into());
      }
    }
    source.push(row);
    if source.len() > MAX_SIMULATED_LOCATION_ROWS {
      return Err(format!("source exceeds {MAX_SIMULATED_LOCATION_ROWS} rows").into());
    }
  }
  Ok(source)
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
    println!("{USAGE}");
    return Ok(());
  }
  let (input, output, simulations) = match args.as_slice() {
    [input, output] => (input, output, DEFAULT_SIMULATIONS),
    [input, output, count] => (
      input,
      output,
      count.to_str().ok_or(USAGE)?.parse::<usize>()?,
    ),
    _ => return Err(USAGE.into()),
  };
  let output = PathBuf::from(output);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }
  let source = load_source(Path::new(input))?;
  let responses: Vec<_> = source.iter().map(|row| row[2]).collect();
  let fit = fit_simulated_location(&responses, simulations, SEED)?;

  fs::create_dir(&output)?;
  let mut fit_csv = BufWriter::new(File::create_new(output.join("fit.csv"))?);
  writeln!(
    fit_csv,
    "observations,simulations,seed,msl_theta,msl_log_likelihood,msl_score,msl_information,msl_se,msl_objective_gap,msm_theta,msm_row_se,msm_author_se"
  )?;
  writeln!(
    fit_csv,
    "{},{simulations},{SEED},{},{},{},{},{},{},{},{},{}",
    source.len(),
    fit.msl_theta,
    fit.msl_log_likelihood,
    fit.msl_score,
    fit.msl_information,
    fit.msl_se,
    fit.msl_objective_gap,
    fit.msm_theta,
    fit.msm_row_se,
    fit.msm_author_se,
  )?;
  fit_csv.flush()?;

  let mut rows = BufWriter::new(File::create_new(output.join("rows.csv"))?);
  writeln!(
    rows,
    "source_row,u,e,y,msl_log_density,msl_score,msm_gumbel_mean,msm_normal_mean,msm_moment"
  )?;
  for (index, ([u, e, y], row)) in source.iter().zip(&fit.rows).enumerate() {
    writeln!(
      rows,
      "{},{u},{e},{y},{},{},{},{},{}",
      index + 1,
      row.msl_log_density,
      row.msl_score,
      row.msm_gumbel_mean,
      row.msm_normal_mean,
      row.msm_moment,
    )?;
  }
  rows.flush()?;
  println!(
    "MSL theta = {:.8}, observed-information SE = {:.8}",
    fit.msl_theta, fit.msl_se
  );
  println!(
    "MSM theta = {:.8}, across-row SE = {:.8}",
    fit.msm_theta, fit.msm_row_se
  );
  println!(
    "Wrote Chapter 12 simulated estimators to {}",
    output.display()
  );
  Ok(())
}
