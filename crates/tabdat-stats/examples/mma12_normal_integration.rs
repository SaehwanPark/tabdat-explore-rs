//! Midpoint and Monte Carlo integration for the Chapter 12 standard-normal example.

mod support;

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use support::open_uniform;
use tabdat_stats::{normal_pdf, normal_quantile};

const LOWER: f64 = -5.0;
const UPPER: f64 = 5.0;
const POINTS: [usize; 3] = [20, 200, 2000];
const DRAWS: [usize; 9] = [10, 25, 50, 100, 500, 1000, 1000, 100_000, 1_000_000];
const SEED: u64 = 10101;
const USAGE: &str = "Usage: mma12_normal_integration OUTPUT_DIRECTORY";

fn transformed(x: f64) -> f64 {
  (-x.exp()).exp()
}

fn midpoint(points: usize) -> f64 {
  let step = (UPPER - LOWER) / points as f64;
  // Pair the symmetric grid. The odd integrand x*phi(x) has an exact zero sum.
  let weighted_sum: f64 = (0..points / 2)
    .map(|index| {
      let x = (index as f64 + 0.5) * step;
      normal_pdf(x) * (transformed(x) + transformed(-x))
    })
    .sum();
  step * weighted_sum
}

#[derive(Default)]
struct Moments {
  count: usize,
  means: [f64; 2],
  squares: [f64; 2],
  cross: f64,
}

impl Moments {
  fn add(&mut self, x: f64, y: f64) {
    self.count += 1;
    let delta = [x - self.means[0], y - self.means[1]];
    for (i, value) in [x, y].into_iter().enumerate() {
      self.means[i] += delta[i] / self.count as f64;
      self.squares[i] += delta[i] * (value - self.means[i]);
    }
    self.cross += delta[0] * (y - self.means[1]);
  }

  fn uncertainty(&self) -> ([f64; 2], f64) {
    let df = (self.count - 1) as f64;
    let mcse = self
      .squares
      .map(|sum| (sum / df / self.count as f64).sqrt());
    (mcse, self.cross / df)
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let arguments: Vec<_> = env::args_os().skip(1).collect();
  let [output] = arguments.as_slice() else {
    return Err(USAGE.into());
  };
  if output == "--help" || output == "-h" {
    println!("{USAGE}");
    return Ok(());
  }
  let output = PathBuf::from(output);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }
  fs::create_dir(&output)?;

  let mut deterministic = BufWriter::new(File::create_new(output.join("midpoint.csv"))?);
  writeln!(
    deterministic,
    "points,lower,upper,mean_x,mean_exp_neg_exp_x"
  )?;
  for points in POINTS {
    writeln!(
      deterministic,
      "{points},{LOWER},{UPPER},0,{}",
      midpoint(points)
    )?;
  }
  deterministic.flush()?;

  let mut monte_carlo = BufWriter::new(File::create_new(output.join("monte_carlo.csv"))?);
  writeln!(
    monte_carlo,
    "run,draws,seed,mean_x,mean_exp_neg_exp_x,mcse_x,mcse_exp_neg_exp_x,covariance"
  )?;
  let mut stream = Xoshiro256PlusPlus::seed_from_u64(SEED);
  let mut moments = Moments::default();
  for (run, draws) in DRAWS.into_iter().enumerate() {
    // Restarting the same seed in the author program reproduces each prefix.
    for _ in moments.count..draws {
      let x = normal_quantile(open_uniform(&mut stream));
      moments.add(x, transformed(x));
    }
    let [mean_x, mean_transformed] = moments.means;
    let ([mcse_x, mcse_transformed], covariance) = moments.uncertainty();
    writeln!(
      monte_carlo,
      "{},{draws},{SEED},{mean_x},{mean_transformed},{mcse_x},{mcse_transformed},{covariance}",
      run + 1,
    )?;
  }
  monte_carlo.flush()?;
  println!(
    "Wrote Chapter 12 integration results to {}",
    output.display()
  );
  Ok(())
}
