//! Chapter 7 bootstrap confidence intervals and tests on the original probit sample.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{
  MAX_PROBIT_BOOTSTRAP_ROWS, ProbitPairsBootstrap, bootstrap_probit_pairs, normal_quantile,
};

const USAGE: &str = "Usage: mma07_probit_bootstrap INPUT_ASC OUTPUT_DIRECTORY [REPLICATIONS]";
const SEED: u64 = 10105;
const DEFAULT_REPLICATIONS: usize = 999;

fn load_source(input: &Path) -> Result<Vec<[f64; 2]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (index, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid = || {
      format!(
        "source row {} requires exactly two numeric fields: y x",
        index + 1
      )
    };
    let [Some(y), Some(x), None] = std::array::from_fn(|_| fields.next()) else {
      return Err(invalid().into());
    };
    source.push([
      y.parse().map_err(|_| invalid())?,
      x.parse().map_err(|_| invalid())?,
    ]);
    if source.len() > MAX_PROBIT_BOOTSTRAP_ROWS {
      return Err(format!("source exceeds {MAX_PROBIT_BOOTSTRAP_ROWS} rows").into());
    }
  }
  Ok(source)
}

fn writer(output: &Path, name: &str, header: &str) -> std::io::Result<BufWriter<File>> {
  let mut table = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(table, "{header}")?;
  Ok(table)
}

fn report(
  output: &Path,
  source: &[[f64; 2]],
  result: &ProbitPairsBootstrap,
) -> std::io::Result<()> {
  fs::create_dir(output)?;

  let mut run = writer(output, "run.csv", "observations,replications,seed")?;
  writeln!(run, "{},{},{SEED}", source.len(), result.draws.len())?;
  run.flush()?;

  let mut sample = writer(output, "source.csv", "source_row,y,x")?;
  for (i, &[y, x]) in source.iter().enumerate() {
    writeln!(sample, "{},{y},{x}", i + 1)?;
  }
  sample.flush()?;

  let [intercept, slope, slope_se] = result.baseline;
  let mut baseline = writer(output, "baseline.csv", "intercept,slope,slope_se")?;
  writeln!(baseline, "{intercept},{slope},{slope_se}")?;
  baseline.flush()?;

  let mut indices = writer(output, "draws.csv", "replication,position,source_row")?;
  let mut replicates = writer(
    output,
    "replicates.csv",
    "replication,intercept,slope,slope_se,pivot",
  )?;
  for (i, draw) in result.draws.iter().enumerate() {
    let [intercept, slope, slope_se] = draw.estimates;
    writeln!(
      replicates,
      "{},{intercept},{slope},{slope_se},{}",
      i + 1,
      draw.pivot
    )?;
    for (position, index) in draw.indices.iter().enumerate() {
      writeln!(indices, "{},{},{}", i + 1, position + 1, index + 1)?;
    }
  }
  indices.flush()?;
  replicates.flush()?;

  let mut jackknife = writer(
    output,
    "jackknife.csv",
    "omitted_row,intercept,slope,slope_se",
  )?;
  for (i, &[intercept, slope, slope_se]) in result.jackknife.iter().enumerate() {
    writeln!(jackknife, "{},{intercept},{slope},{slope_se}", i + 1)?;
  }
  jackknife.flush()?;

  let mut intervals = writer(
    output,
    "intervals.csv",
    "parameter,estimate,bootstrap_mean,bootstrap_se,bias,bias_correction,acceleration,normal_lower,normal_upper,percentile_lower,percentile_upper,bc_probability_lower,bc_probability_upper,bc_lower,bc_upper,bca_probability_lower,bca_probability_upper,bca_lower,bca_upper",
  )?;
  for (name, interval) in ["intercept", "slope", "slope_se"]
    .into_iter()
    .zip(&result.intervals)
  {
    write!(
      intervals,
      "{name},{},{},{},{},{},{}",
      interval.estimate,
      interval.bootstrap_mean,
      interval.bootstrap_se,
      interval.bootstrap_mean - interval.estimate,
      interval.bias_correction,
      interval.acceleration
    )?;
    for endpoints in [
      interval.normal,
      interval.percentile,
      interval.bc_probabilities,
      interval.bc,
      interval.bca_probabilities,
      interval.bca,
    ] {
      write!(intervals, ",{},{}", endpoints[0], endpoints[1])?;
    }
    writeln!(intervals)?;
  }
  intervals.flush()?;

  let [lower_critical, upper_critical] = result.pivot_critical;
  let boot_wald = (slope - 1.0) / result.intervals[1].bootstrap_se;
  let model_wald = (slope - 1.0) / slope_se;
  let lower = slope - upper_critical * slope_se;
  let upper = slope - lower_critical * slope_se;
  let reject_boot_wald = boot_wald.abs() > normal_quantile(0.975);
  let reject_percentile_t = model_wald < lower_critical || model_wald > upper_critical;
  let mut tests = writer(
    output,
    "bootstrap_t.csv",
    "null_slope,boot_wald,model_wald,lower_critical,upper_critical,lower,upper,reject_boot_wald,reject_percentile_t",
  )?;
  writeln!(
    tests,
    "1,{boot_wald},{model_wald},{lower_critical},{upper_critical},{lower},{upper},{reject_boot_wald},{reject_percentile_t}"
  )?;
  tests.flush()
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
    println!("{USAGE}");
    return Ok(());
  }
  let (input, output, replications) = match args.as_slice() {
    [input, output] => (input, output, DEFAULT_REPLICATIONS),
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
  let result = bootstrap_probit_pairs(&source, replications, SEED)?;
  report(&output, &source, &result)?;
  println!(
    "Probit slope = {:.8}, bootstrap SE = {:.8}",
    result.baseline[1], result.intervals[1].bootstrap_se
  );
  println!(
    "Wrote {} bootstrap draws to {}",
    result.draws.len(),
    output.display()
  );
  Ok(())
}
