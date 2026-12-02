//! Chapter 8 comparison of two overlapping Poisson models.

mod support;

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use support::open_uniform;
use tabdat_stats::{
  MAX_POISSON_VUONG_ROWS, PoissonVuongComparison, fit_poisson_vuong, normal_cdf, normal_quantile,
};

const USAGE: &str = "Usage: mma08_poisson_vuong INPUT_ASC OUTPUT_DIRECTORY [SIMULATIONS]";
const SEED: u64 = 10101;
const DEFAULT_SIMULATIONS: usize = 10_000;

fn source_rows(input: &Path) -> Result<Vec<[f64; 5]>, Box<dyn Error>> {
  let mut rows = Vec::new();
  for (index, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid = || {
      format!(
        "source row {} requires exactly y x2 x3 x2sq x3sq",
        index + 1
      )
    };
    let [Some(y), Some(x2), Some(x3), Some(x2sq), Some(x3sq), None] =
      std::array::from_fn(|_| fields.next())
    else {
      return Err(invalid().into());
    };
    rows.push([
      y.parse().map_err(|_| invalid())?,
      x2.parse().map_err(|_| invalid())?,
      x3.parse().map_err(|_| invalid())?,
      x2sq.parse().map_err(|_| invalid())?,
      x3sq.parse().map_err(|_| invalid())?,
    ]);
    if rows.len() > MAX_POISSON_VUONG_ROWS {
      return Err("source exceeds 10000 rows".into());
    }
  }
  Ok(rows)
}

fn writer(output: &Path, name: &str, header: &str) -> std::io::Result<BufWriter<File>> {
  let mut table = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(table, "{header}")?;
  Ok(table)
}

fn simulate(weights: [[f64; 5]; 2], draws: usize) -> Result<Vec<[f64; 2]>, Box<dyn Error>> {
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(SEED);
  let mut result = Vec::with_capacity(draws);
  for _ in 0..draws {
    let squares: [f64; 5] =
      std::array::from_fn(|_| normal_quantile(open_uniform(&mut rng)).powi(2));
    let weighted = weights.map(|w| w.into_iter().zip(squares).map(|(a, b)| a * b).sum::<f64>());
    if weighted.iter().any(|x| !x.is_finite()) {
      return Err("weighted simulation value is nonfinite".into());
    }
    result.push(weighted);
  }
  Ok(result)
}

fn calibration(draws: &[[f64; 2]], column: usize, observed: f64) -> (usize, f64, f64) {
  let mut ordered: Vec<_> = draws.iter().map(|row| row[column]).collect();
  let tail_hits = ordered.iter().filter(|&&value| value >= observed).count();
  ordered.sort_by(f64::total_cmp);
  let rank_units = ordered.len() * 95;
  let i = rank_units.div_ceil(100) - 1;
  let critical = if rank_units.is_multiple_of(100) {
    ordered[i].midpoint(ordered[i + 1])
  } else {
    ordered[i]
  };
  (tail_hits, tail_hits as f64 / draws.len() as f64, critical)
}

fn report(
  output: &Path,
  source: &[[f64; 5]],
  result: &PoissonVuongComparison,
  draws: &[[f64; 2]],
) -> std::io::Result<()> {
  fs::create_dir(output)?;
  let mut table = writer(output, "source.csv", "source_row,y,x2,x3,x2sq,x3sq")?;
  for (i, &[y, x2, x3, x2sq, x3sq]) in source.iter().enumerate() {
    writeln!(table, "{},{y},{x2},{x3},{x2sq},{x3sq}", i + 1)?;
  }
  table.flush()?;

  let n = source.len();
  let mut table = writer(
    output,
    "models.csv",
    "model,observations,parameters,intercept,slope,quadratic,log_likelihood,aic,bic,caic",
  )?;
  for (name, fit) in ["f", "g"].into_iter().zip(&result.models) {
    let parameters = fit.coefficients.len();
    let q = parameters as f64;
    let ll = fit.log_likelihood;
    let [aic, bic, caic] =
      [2.0, (n as f64).ln(), 1.0 + (n as f64).ln()].map(|penalty| -2.0 * ll + q * penalty);
    let quadratic = fit
      .coefficients
      .get(2)
      .map_or_else(String::new, |c| c.value.to_string());
    writeln!(
      table,
      "{name},{n},{parameters},{},{},{quadratic},{ll},{aic},{bic},{caic}",
      fit.coefficients[0].value, fit.coefficients[1].value
    )?;
  }
  table.flush()?;

  let mut table = writer(
    output,
    "ratios.csv",
    "source_row,mean_f,mean_g,log_ratio,score_f0,score_f1,score_g0,score_g1,score_g2",
  )?;
  for (i, row) in result.rows.iter().enumerate() {
    let [sf0, sf1, sg0, sg1, sg2] = row.scores;
    writeln!(
      table,
      "{},{},{},{},{sf0},{sf1},{sg0},{sg1},{sg2}",
      i + 1,
      row.mean_f,
      row.mean_g,
      row.log_ratio
    )?;
  }
  table.flush()?;

  let mut table = writer(
    output,
    "weights.csv",
    "index,signed_eigenvalue,vuong_weight,author_weight",
  )?;
  for (i, (signed, unsigned)) in result
    .signed_eigenvalues
    .into_iter()
    .zip(result.author_weights)
    .enumerate()
  {
    writeln!(table, "{},{signed},{},{unsigned}", i + 1, signed.powi(2))?;
  }
  table.flush()?;

  let mut table = writer(
    output,
    "draws.csv",
    "simulation,vuong_weighted_sum,author_weighted_sum",
  )?;
  for (i, &[vuong, author]) in draws.iter().enumerate() {
    writeln!(table, "{},{vuong},{author}", i + 1)?;
  }
  table.flush()?;

  let statistic = n as f64 * result.omega_squared;
  let (hits, p, critical) = calibration(draws, 0, statistic);
  let (author_hits, author_p, author_critical) = calibration(draws, 1, statistic);
  let mut table = writer(
    output,
    "tests.csv",
    "lr,omega_squared,distinguishability_statistic,simulations,seed,vuong_tail_hits,vuong_p,vuong_critical_95,author_tail_hits,author_p,author_critical_95,normal_z,normal_p",
  )?;
  write!(
    table,
    "{},{},{statistic},{},{SEED},{hits},{p},{critical},{author_hits},{author_p},{author_critical}",
    result.lr,
    result.omega_squared,
    draws.len()
  )?;
  if statistic > critical {
    let z = result.lr / statistic.sqrt();
    writeln!(table, ",{z},{}", 2.0 * normal_cdf(-z.abs()))?;
  } else {
    writeln!(table, ",,")?;
  }
  table.flush()
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
    println!("{USAGE}");
    return Ok(());
  }
  let (input, output, draws) = match args.as_slice() {
    [input, output] => (input, output, DEFAULT_SIMULATIONS),
    [input, output, count] => (
      input,
      output,
      count.to_str().ok_or(USAGE)?.parse::<usize>()?,
    ),
    _ => return Err(USAGE.into()),
  };
  if !(2..=100_000).contains(&draws) {
    return Err("simulations must be between 2 and 100000".into());
  }
  let output = PathBuf::from(output);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }
  let source = source_rows(Path::new(input))?;
  let result = fit_poisson_vuong(&source)?;
  let sum = simulate(
    [
      result.signed_eigenvalues.map(|value| value.powi(2)),
      result.author_weights,
    ],
    draws,
  )?;
  report(&output, &source, &result, &sum)?;
  println!(
    "Wrote the overlapping Poisson comparison to {}",
    output.display()
  );
  Ok(())
}
