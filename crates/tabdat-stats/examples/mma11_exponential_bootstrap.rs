//! Exponential regression and studentized pairs bootstrap for Chapter 11.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{
  ExponentialExpectedTimeBootstrap, MAX_EXPONENTIAL_BOOTSTRAP_ROWS,
  bootstrap_exponential_expected_time,
};

const USAGE: &str = "Usage: mma11_exponential_bootstrap INPUT_ASC OUTPUT_DIRECTORY [REPLICATIONS]";
const SEED: u64 = 20001;
const DEFAULT_REPLICATIONS: usize = 999;

fn read_source(input: &Path) -> Result<Vec<[f64; 3]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (row, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid_row = || {
      format!(
        "source row {} requires a positive duration and numeric x and z",
        row + 1
      )
    };
    let [Some(duration), Some(x), Some(z), None] = std::array::from_fn(|_| fields.next()) else {
      return Err(invalid_row().into());
    };
    source.push([
      duration.parse().map_err(|_| invalid_row())?,
      x.parse().map_err(|_| invalid_row())?,
      z.parse().map_err(|_| invalid_row())?,
    ]);
    if source.len() > MAX_EXPONENTIAL_BOOTSTRAP_ROWS {
      return Err(format!("source exceeds {MAX_EXPONENTIAL_BOOTSTRAP_ROWS} rows").into());
    }
  }
  Ok(source)
}

fn write_csv(
  output: &Path,
  name: &str,
  header: &str,
  write_rows: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
  let mut table = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(table, "{header}")?;
  write_rows(&mut table)?;
  table.flush()
}

fn percentile(values: &[f64], thousandths: usize) -> f64 {
  let rank = values.len() * thousandths;
  let position = rank.div_ceil(1000) - 1;
  if rank.is_multiple_of(1000) {
    values[position].midpoint(values[position + 1])
  } else {
    values[position]
  }
}

fn moments(values: &[f64]) -> (f64, f64) {
  let mean = values.iter().sum::<f64>() / values.len() as f64;
  let sd = (values
    .iter()
    .map(|value| (value - mean).powi(2))
    .sum::<f64>()
    / (values.len() - 1) as f64)
    .sqrt();
  (mean, sd)
}

fn write_distribution(
  table: &mut BufWriter<File>,
  name: &str,
  values: &[f64],
) -> std::io::Result<()> {
  let (mean, sd) = moments(values);
  write!(table, "{name},{mean},{sd},{}", values[0])?;
  for q in [10, 50, 100, 250, 500, 750, 900, 950, 990] {
    write!(table, ",{}", percentile(values, q))?;
  }
  writeln!(
    table,
    ",{},{},{}",
    values[values.len() - 1],
    percentile(values, 25),
    percentile(values, 975)
  )
}

fn report(
  output: &Path,
  source: &[[f64; 3]],
  bootstrap: ExponentialExpectedTimeBootstrap,
) -> Result<(), Box<dyn Error>> {
  let fit = bootstrap.fitted;
  let draws = bootstrap.draws;
  let mut coeff_z: Vec<_> = draws.iter().map(|draw| draw.coefficients[1]).collect();
  let mut pivot_z: Vec<_> = draws.iter().map(|draw| draw.pivots[1]).collect();
  let mut abs_pivot: Vec<_> = pivot_z.iter().map(|value| value.abs()).collect();
  for series in [&mut coeff_z, &mut pivot_z, &mut abs_pivot] {
    series.sort_by(f64::total_cmp);
  }
  let (mean, bootstrap_se) = moments(&coeff_z);
  let original = fit.coefficients[1];
  let original_se = fit.standard_errors[1];
  let q_lo = percentile(&pivot_z, 25);
  let q_hi = percentile(&pivot_z, 975);
  if !bootstrap_se.is_finite() || bootstrap_se <= 0.0 {
    return Err(
      "the bootstrap coefficient has no positive finite sample standard deviation".into(),
    );
  }

  fs::create_dir(output)?;
  write_csv(output, "source.csv", "source_row,duration,x,z", |table| {
    for (i, [duration, x, z]) in source.iter().enumerate() {
      writeln!(table, "{},{duration},{x},{z}", i + 1)?;
    }
    Ok(())
  })?;
  write_csv(
    output,
    "baseline.csv",
    "parameter,estimate,standard_error",
    |table| {
      for (i, name) in ["x", "z", "intercept"].into_iter().enumerate() {
        writeln!(
          table,
          "{name},{},{}",
          fit.coefficients[i], fit.standard_errors[i]
        )?;
      }
      Ok(())
    },
  )?;
  write_csv(
    output,
    "run.csv",
    "observations,replications,seed,normalized_log_likelihood,duration_log_likelihood",
    |table| {
      writeln!(
        table,
        "{},{},{SEED},{},{}",
        source.len(),
        draws.len(),
        fit.normalized_log_likelihood,
        fit.duration_log_likelihood
      )
    },
  )?;
  write_csv(
    output,
    "draws.csv",
    "replication,position,source_row",
    |table| {
      for (i, draw) in draws.iter().enumerate() {
        for (j, source) in draw.indices.iter().enumerate() {
          writeln!(table, "{},{},{}", i + 1, j + 1, source + 1)?;
        }
      }
      Ok(())
    },
  )?;
  write_csv(
    output,
    "replicates.csv",
    "replication,bx,bz,se_x,se_z,t_x,t_z",
    |table| {
      for (i, draw) in draws.iter().enumerate() {
        let [bx, bz] = draw.coefficients;
        let [se_x, se_z] = draw.standard_errors;
        let [t_x, t_z] = draw.pivots;
        writeln!(table, "{},{bx},{bz},{se_x},{se_z},{t_x},{t_z}", i + 1)?;
      }
      Ok(())
    },
  )?;
  write_csv(
    output,
    "table.csv",
    "quantity,mean,sd,min,p01,p05,p10,p25,p50,p75,p90,p95,p99,max,p025,p975",
    |table| {
      write_distribution(table, "coefficient_z", &coeff_z)?;
      write_distribution(table, "pivot_z", &pivot_z)
    },
  )?;
  write_csv(
    output,
    "intervals.csv",
    "bootstrap_se,bias,wald,t_observed,t_abs_cutoff,percentile_lower,percentile_upper,bootstrap_t_lower,bootstrap_t_upper,author_plus_lower,author_plus_upper",
    |table| {
      writeln!(
        table,
        "{bootstrap_se},{},{},{},{},{},{},{},{},{},{}",
        mean - original,
        original / bootstrap_se,
        original / original_se,
        percentile(&abs_pivot, 950),
        percentile(&coeff_z, 25),
        percentile(&coeff_z, 975),
        original - q_hi * original_se,
        original - q_lo * original_se,
        original + q_lo * original_se,
        original + q_hi * original_se
      )
    },
  )?;
  println!("Log expected-time z coefficient = {original:.8}, bootstrap SE = {bootstrap_se:.8}");
  println!(
    "Wrote {} bootstrap draws to {}",
    draws.len(),
    output.display()
  );
  Ok(())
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
  let rows = read_source(Path::new(input))?;
  let bootstrap = bootstrap_exponential_expected_time(&rows, replications, SEED)?;
  report(&output, &rows, bootstrap)
}
