//! Fit and report the Chapter 7 Poisson likelihood-based tests.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use tabdat_stats::{
  MAX_POISSON_LIKELIHOOD_TEST_ROWS, PoissonLikelihoodTests, fit_poisson_likelihood_tests,
};

const USAGE: &str = "Usage: mma07_poisson_likelihood_tests INPUT_ASC OUTPUT_DIRECTORY";

fn read_source(input: &Path) -> Result<Vec<[f64; 4]>, Box<dyn Error>> {
  let mut source = Vec::new();
  for (index, line) in BufReader::new(File::open(input)?).lines().enumerate() {
    let line = line?;
    let mut fields = line.split_ascii_whitespace();
    let invalid = || {
      format!(
        "source row {} requires exactly four numeric fields: y x2 x3 x4",
        index + 1
      )
    };
    let [Some(y), Some(x2), Some(x3), Some(x4), None] = std::array::from_fn(|_| fields.next())
    else {
      return Err(invalid().into());
    };
    source.push([
      y.parse().map_err(|_| invalid())?,
      x2.parse().map_err(|_| invalid())?,
      x3.parse().map_err(|_| invalid())?,
      x4.parse().map_err(|_| invalid())?,
    ]);
    if source.len() > MAX_POISSON_LIKELIHOOD_TEST_ROWS {
      return Err(format!("source exceeds {MAX_POISSON_LIKELIHOOD_TEST_ROWS} rows").into());
    }
  }
  Ok(source)
}

fn report(
  output: &Path,
  source: &[[f64; 4]],
  result: &PoissonLikelihoodTests,
) -> Result<(), Box<dyn Error>> {
  fs::create_dir(output)?;

  let mut file = BufWriter::new(File::create_new(output.join("source.csv"))?);
  writeln!(file, "source_row,y,x2,x3,x4")?;
  for (index, &[y, x2, x3, x4]) in source.iter().enumerate() {
    writeln!(file, "{},{y},{x2},{x3},{x4}", index + 1)?;
  }
  file.flush()?;

  let mut file = BufWriter::new(File::create_new(output.join("fits.csv"))?);
  writeln!(file, "model,observations,log_likelihood,intercept,b2,b3,b4")?;
  for (model, fit) in ["full", "A", "B", "C"].into_iter().zip(&result.fits) {
    let [intercept, b2, b3, b4] = fit.coefficients;
    writeln!(
      file,
      "{model},{},{},{intercept},{b2},{b3},{b4}",
      source.len(),
      fit.log_likelihood
    )?;
  }
  file.flush()?;

  let mut file = BufWriter::new(File::create_new(output.join("tests.csv"))?);
  writeln!(
    file,
    "case,df,wald,wald_p,likelihood_ratio,likelihood_ratio_p,score_information,score_information_p,score_opg,score_opg_p"
  )?;
  for (case, tests) in ["A", "B", "C", "D"].into_iter().zip(&result.tests) {
    write!(file, "{case},{}", tests.df)?;
    for test in [
      tests.wald,
      tests.likelihood_ratio,
      tests.score_information,
      tests.score_opg,
    ] {
      write!(file, ",{},{}", test.statistic, test.p_value)?;
    }
    writeln!(file)?;
  }
  file.flush()?;

  let mut file = BufWriter::new(File::create_new(output.join("restricted_rows.csv"))?);
  writeln!(
    file,
    "case,source_row,mean,score_intercept,score_x2,score_x3,score_x4"
  )?;
  for (case, rows) in ["A", "B", "C"].into_iter().zip(&result.restricted_rows) {
    for (index, row) in rows.iter().enumerate() {
      let [s0, s2, s3, s4] = row.score;
      writeln!(
        file,
        "{case},{},{},{s0},{s2},{s3},{s4}",
        index + 1,
        row.mean
      )?;
    }
  }
  file.flush()?;

  let mut file = BufWriter::new(File::create_new(output.join("covariance.csv"))?);
  writeln!(file, "parameter,intercept,x2,x3,x4")?;
  for (name, &[v0, v2, v3, v4]) in ["intercept", "x2", "x3", "x4"]
    .into_iter()
    .zip(&result.covariance)
  {
    writeln!(file, "{name},{v0},{v2},{v3},{v4}")?;
  }
  file.flush()?;
  Ok(())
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
  let rows = read_source(Path::new(input))?;
  let result = fit_poisson_likelihood_tests(&rows)?;
  report(&output, &rows, &result)?;
  println!(
    "Wrote four restriction tests on {} observations to {}",
    rows.len(),
    output.display()
  );
  Ok(())
}
