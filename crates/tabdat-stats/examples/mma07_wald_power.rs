//! Asymptotic power of the Chapter 7 one-degree-of-freedom Wald test.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use tabdat_stats::{normal_cdf, normal_quantile};

const USAGE: &str = "Usage: mma07_wald_power OUTPUT_DIRECTORY";
const LEVELS: [f64; 3] = [0.01, 0.05, 0.10];

fn power(critical_z: f64, noncentrality: f64) -> f64 {
  // The noncentral chi-square variate with one df is a shifted normal squared.
  let shift = noncentrality.sqrt();
  normal_cdf(shift - critical_z) + normal_cdf(-shift - critical_z)
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  let [directory] = args.as_slice() else {
    return Err(USAGE.into());
  };
  if directory == "--help" || directory == "-h" {
    println!("{USAGE}");
    return Ok(());
  }
  let output = PathBuf::from(directory);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }

  let critical_z = LEVELS.map(|alpha| -normal_quantile(alpha / 2.0));
  fs::create_dir(&output)?;
  let mut critical = BufWriter::new(File::create_new(output.join("critical.csv"))?);
  writeln!(critical, "alpha,critical_value")?;
  for (alpha, quantile) in LEVELS.into_iter().zip(critical_z) {
    writeln!(critical, "{alpha},{}", quantile * quantile)?;
  }
  critical.flush()?;

  let mut curves = BufWriter::new(File::create_new(output.join("power.csv"))?);
  writeln!(curves, "noncentrality,power01,power05,power10")?;
  for index in 0..=200 {
    let noncentrality = f64::from(index) / 10.0;
    let [p01, p05, p10] = critical_z.map(|q| power(q, noncentrality));
    writeln!(curves, "{noncentrality},{p01},{p05},{p10}")?;
  }
  curves.flush()?;
  println!("Wrote 201 Wald power grid points to {}", output.display());
  Ok(())
}
