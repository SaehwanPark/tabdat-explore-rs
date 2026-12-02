//! Run Chapter 8 Poisson conditional moment tests on the author's sample.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{MAX_POISSON_MOMENT_ROWS, PoissonMomentTests, fit_poisson_moment_tests};

const USAGE: &str = "Usage: mma08_poisson_moment_tests INPUT_ASC OUTPUT_DIRECTORY";

fn load(input: &Path) -> Result<Vec<[f64; 2]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (i, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid = || format!("source row {} requires numeric y and x2", i + 1);
    let [Some(y), Some(x), None] = std::array::from_fn(|_| fields.next()) else {
      return Err(invalid().into());
    };
    source.push([
      y.parse().map_err(|_| invalid())?,
      x.parse().map_err(|_| invalid())?,
    ]);
    if source.len() > MAX_POISSON_MOMENT_ROWS {
      return Err("source exceeds 10000 rows".into());
    }
  }
  Ok(source)
}

fn writer(output: &Path, name: &str, header: &str) -> std::io::Result<BufWriter<File>> {
  let mut table = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(table, "{header}")?;
  Ok(table)
}

fn report(output: &Path, data: &[[f64; 2]], fit: &PoissonMomentTests) -> std::io::Result<()> {
  fs::create_dir(output)?;
  let mut out = writer(output, "source.csv", "source_row,y,x2")?;
  for (i, &[y, x]) in data.iter().enumerate() {
    writeln!(out, "{},{y},{x}", i + 1)?;
  }
  out.flush()?;

  let mut out = writer(
    output,
    "fit.csv",
    "observations,intercept,slope,log_likelihood,score_intercept_sum,score_slope_sum",
  )?;
  let [score0, score1] = fit.score_sum;
  writeln!(
    out,
    "{},{},{},{},{score0},{score1}",
    data.len(),
    fit.fit.coefficients[0].value,
    fit.fit.coefficients[1].value,
    fit.fit.log_likelihood
  )?;
  out.flush()?;

  let mut out = writer(
    output,
    "tests.csv",
    "case,df,with_scores,with_scores_p,without_scores,without_scores_p",
  )?;
  for (case, stats) in ["A", "B", "C", "D", "E"].into_iter().zip(&fit.tests) {
    writeln!(
      out,
      "{case},{},{},{},{},{}",
      stats.df,
      stats.with_scores,
      stats.with_scores_p,
      stats.without_scores,
      stats.without_scores_p
    )?;
  }
  out.flush()?;

  let mut out = writer(
    output,
    "moments.csv",
    "source_row,mean,score_intercept,score_slope,mean_x2_squared,variance_mean,variance_mean_x2,variance_y,variance_y_x2,information_x2_squared,cell0,cell1,cell2",
  )?;
  for (i, row) in fit.rows.iter().enumerate() {
    let [intercept, slope] = row.scores;
    write!(out, "{},{},{intercept},{slope}", i + 1, row.mean)?;
    for moment in row.moments {
      write!(out, ",{moment}")?;
    }
    writeln!(out)?;
  }
  out.flush()?;

  let mut out = writer(
    output,
    "cells.csv",
    "cell,observed,expected,pearson_contribution",
  )?;
  for (i, cell) in ["0", "1", "2", "3plus"].into_iter().enumerate() {
    writeln!(
      out,
      "{cell},{},{},{}",
      fit.observed[i], fit.expected[i], fit.pearson_contributions[i]
    )?;
  }
  out.flush()?;

  let mut out = writer(
    output,
    "pearson.csv",
    "corrected_statistic,author_statistic,author_p_value,author_observed3,author_expected3",
  )?;
  write!(out, "{},", fit.pearson_contributions.iter().sum::<f64>())?;
  if let Some((stat, p)) = fit.author_pearson {
    write!(out, "{stat},{p}")?;
  } else {
    write!(out, ",")?;
  }
  writeln!(
    out,
    ",{},{}",
    fit.author_observed_tail, fit.author_expected_tail
  )?;
  out.flush()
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
  let data = load(Path::new(input))?;
  let fitted = fit_poisson_moment_tests(&data)?;
  report(&output, &data, &fitted)?;
  println!(
    "Wrote five conditional moment tests on {} rows to {}",
    data.len(),
    output.display()
  );
  Ok(())
}
