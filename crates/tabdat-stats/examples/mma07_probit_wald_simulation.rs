//! Finite-sample size and power of the Chapter 7 probit Wald test.

mod support;
#[path = "support/wald_power.rs"]
mod wald_power;

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use support::open_uniform;
use tabdat_stats::{EstimationProblem, fit_binary_probit, normal_quantile};

const USAGE: &str = "Usage: mma07_probit_wald_simulation OUTPUT_DIRECTORY [REPLICATES ROWS SEED]";
const DEFAULT_REPLICATES: usize = 10_000;
const DEFAULT_ROWS: usize = 40;
const DEFAULT_SEED: u64 = 10101;

#[derive(Clone, Copy)]
struct Fit {
  intercept: f64,
  slope: f64,
  se: f64,
  wald: f64,
}

enum Outcome {
  Fitted(Fit),
  Constant,
  Separated,
}

impl Outcome {
  fn status(&self) -> &str {
    match self {
      Self::Fitted(_) => "ok",
      Self::Constant => "constant",
      Self::Separated => "separated",
    }
  }
}

struct Replication {
  x: Vec<f64>,
  y: Vec<u8>,
  events: usize,
  outcome: Outcome,
}

struct Scenario {
  name: &'static str,
  true_slope: f64,
  attempts: Vec<Replication>,
  failed_at: Option<usize>,
}

impl Scenario {
  fn fitted(&self) -> impl Iterator<Item = Fit> + Clone + '_ {
    self
      .attempts
      .iter()
      .filter_map(|attempt| match attempt.outcome {
        Outcome::Fitted(fit) => Some(fit),
        _ => None,
      })
  }
}

fn fit_sample(x: &[f64], y: &[u8], events: usize) -> Result<Outcome, Box<dyn Error>> {
  if events == 0 || events == x.len() {
    return Ok(Outcome::Constant);
  }

  let mut lower = [f64::INFINITY; 2];
  let mut upper = [f64::NEG_INFINITY; 2];
  for (&value, &outcome) in x.iter().zip(y) {
    let i = usize::from(outcome);
    lower[i] = lower[i].min(value);
    upper[i] = upper[i].max(value);
  }
  if upper[0] <= lower[1] || upper[1] <= lower[0] {
    return Ok(Outcome::Separated);
  }

  let problem = EstimationProblem::new(
    "y",
    vec!["x".into()],
    y.iter().copied().map(f64::from).collect(),
    x.iter().map(|&value| vec![value]).collect(),
  )?;
  let result = fit_binary_probit(&problem)?;
  let intercept = result.coefficients[0].value;
  let slope = result.coefficients[1].value;
  let se = result.coefficients[1].standard_error;
  let wald = (slope - 1.0) / se;
  if se <= 0.0
    || [intercept, slope, se, wald]
      .iter()
      .any(|value| !value.is_finite())
  {
    return Err("probit fit has no finite Wald statistic".into());
  }
  Ok(Outcome::Fitted(Fit {
    intercept,
    slope,
    se,
    wald,
  }))
}

fn simulate(
  name: &'static str,
  true_slope: f64,
  strict: bool,
  rows: usize,
  replicates: usize,
  rng: &mut Xoshiro256PlusPlus,
) -> Result<Scenario, Box<dyn Error>> {
  let mut attempts = Vec::with_capacity(replicates);
  let mut failed_at = None;
  for replication in 1..=replicates {
    // The companion program generates all regressors before all latent errors.
    let x: Vec<_> = (0..rows)
      .map(|_| normal_quantile(open_uniform(rng)))
      .collect();
    let y: Vec<_> = x
      .iter()
      .map(|&value| {
        let error = normal_quantile(open_uniform(rng));
        u8::from(true_slope * value + error > 0.0)
      })
      .collect();
    let events = y.iter().copied().map(usize::from).sum();
    let outcome =
      fit_sample(&x, &y, events).map_err(|e| format!("{name} replication {replication}: {e}"))?;
    let stop = strict && !matches!(outcome, Outcome::Fitted(_));
    attempts.push(Replication {
      x,
      y,
      events,
      outcome,
    });
    if stop {
      failed_at = Some(replication);
      break;
    }
  }
  Ok(Scenario {
    name,
    true_slope,
    attempts,
    failed_at,
  })
}

fn moments(values: impl Iterator<Item = f64> + Clone, n: usize) -> (f64, f64) {
  let mean = values.clone().sum::<f64>() / n as f64;
  let variance = values.map(|value| (value - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
  (mean, variance.sqrt())
}

fn percentile(values: &[f64], units: usize) -> f64 {
  let rank = values.len() * units;
  let position = rank.div_ceil(10_000) - 1;
  if rank.is_multiple_of(10_000) {
    values[position].midpoint(values[position + 1])
  } else {
    values[position]
  }
}

fn writer(output: &Path, name: &str, header: &str) -> std::io::Result<BufWriter<File>> {
  let mut table = BufWriter::new(File::create_new(output.join(name))?);
  writeln!(table, "{header}")?;
  Ok(table)
}

fn write_attempts(
  output: &Path,
  scenarios: &[Scenario; 3],
  rows: usize,
  requested: usize,
  seed: u64,
) -> std::io::Result<()> {
  let mut run = writer(
    output,
    "run.csv",
    "stage,true_slope,rows,requested,attempted,usable,constant,separated,failed_at,seed",
  )?;
  let mut samples = writer(output, "samples.csv", "stage,replication,source_row,x,y")?;
  let mut replicates = writer(
    output,
    "replicates.csv",
    "stage,replication,events,outcome_mean,outcome_variance,status,intercept,slope,se,wald",
  )?;
  for scenario in scenarios {
    let name = scenario.name;
    let usable = scenario.fitted().count();
    let constant = scenario
      .attempts
      .iter()
      .filter(|a| matches!(a.outcome, Outcome::Constant))
      .count();
    let separated = scenario.attempts.len() - usable - constant;
    let failed_at = scenario
      .failed_at
      .map_or_else(String::new, |v| v.to_string());
    writeln!(
      run,
      "{name},{},{rows},{requested},{},{usable},{constant},{separated},{failed_at},{seed}",
      scenario.true_slope,
      scenario.attempts.len()
    )?;
    for (index, attempt) in scenario.attempts.iter().enumerate() {
      let replication = index + 1;
      let mean = attempt.events as f64 / rows as f64;
      let variance = mean * (1.0 - mean) * rows as f64 / (rows - 1) as f64;
      write!(
        replicates,
        "{name},{replication},{},{mean},{variance},{}",
        attempt.events,
        attempt.outcome.status()
      )?;
      match attempt.outcome {
        Outcome::Fitted(fit) => writeln!(
          replicates,
          ",{},{},{},{}",
          fit.intercept, fit.slope, fit.se, fit.wald
        )?,
        _ => writeln!(replicates, ",,,,")?,
      }
      for (row, (&x, &y)) in attempt.x.iter().zip(&attempt.y).enumerate() {
        writeln!(samples, "{name},{replication},{},{x},{y}", row + 1)?;
      }
    }
  }
  run.flush()?;
  samples.flush()?;
  replicates.flush()
}

fn write_summaries(
  output: &Path,
  scenarios: &[Scenario; 3],
  usable: [usize; 2],
) -> std::io::Result<()> {
  let mut summary = writer(
    output,
    "summary.csv",
    "stage,mean_slope,sd_slope,mean_se,mean_wald,sd_wald",
  )?;
  for (scenario, n) in scenarios.iter().zip(usable) {
    let (mean_slope, sd_slope) = moments(scenario.fitted().map(|fit| fit.slope), n);
    let mean_se = scenario.fitted().map(|fit| fit.se).sum::<f64>() / n as f64;
    let (mean_wald, sd_wald) = moments(scenario.fitted().map(|fit| fit.wald), n);
    writeln!(
      summary,
      "{},{mean_slope},{sd_slope},{mean_se},{mean_wald},{sd_wald}",
      scenario.name
    )?;
  }
  summary.flush()?;

  let mut signed: Vec<_> = scenarios[0].fitted().map(|fit| fit.wald).collect();
  let mut absolute: Vec<_> = signed.iter().map(|v| v.abs()).collect();
  signed.sort_by(f64::total_cmp);
  absolute.sort_by(f64::total_cmp);
  let mut quantiles = writer(output, "quantiles.csv", "distribution,probability,quantile")?;
  for (name, values, probabilities) in [
    ("signed", signed.as_slice(), &[250, 9750, 9950][..]),
    (
      "absolute",
      absolute.as_slice(),
      &[80, 90, 95, 99, 8000, 9000, 9500, 9900][..],
    ),
  ] {
    for &units in probabilities {
      writeln!(
        quantiles,
        "{name},{},{}",
        units as f64 / 10_000.0,
        percentile(values, units)
      )?;
    }
  }
  quantiles.flush()?;

  let mean_null_se = scenarios[0].fitted().map(|fit| fit.se).sum::<f64>() / usable[0] as f64;
  // The companion program uses half the squared slope shift divided by mean(SE)^2.
  let ncp = 0.5 / mean_null_se.powi(2);
  let mut rejection = writer(
    output,
    "rejection.csv",
    "alpha,critical_z,null_rejections,actual_size,actual_size_mcse,alternative_rejections,actual_power,actual_power_mcse,asymptotic_ncp,asymptotic_power,author_rule_size,author_rule_power",
  )?;
  for alpha in [0.01, 0.05, 0.10, 0.20] {
    let critical_z = -normal_quantile(alpha / 2.0);
    let counts: [usize; 2] = std::array::from_fn(|i| {
      scenarios[i]
        .fitted()
        .filter(|fit| fit.wald.abs() > critical_z)
        .count()
    });
    let [size, power] = std::array::from_fn(|i| counts[i] as f64 / usable[i] as f64);
    let [size_mcse, power_mcse] = std::array::from_fn(|i| {
      let rate = [size, power][i];
      (rate * (1.0 - rate) / usable[i] as f64).sqrt()
    });
    let asymptotic_power = wald_power::power(critical_z, ncp);
    // Stata compares missing pivots above finite cutoffs in the author program.
    let [author_rule_size, author_rule_power] = std::array::from_fn(|i| {
      let attempted = scenarios[i].attempts.len();
      (counts[i] + attempted - usable[i]) as f64 / attempted as f64
    });
    writeln!(
      rejection,
      "{alpha},{critical_z},{},{size},{size_mcse},{},{power},{power_mcse},{ncp},{asymptotic_power},{author_rule_size},{author_rule_power}",
      counts[0], counts[1]
    )?;
  }
  rejection.flush()
}

fn main() -> Result<(), Box<dyn Error>> {
  let args: Vec<_> = env::args_os().skip(1).collect();
  if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
    println!("{USAGE}");
    return Ok(());
  }
  let (output, replicates, rows, seed) = match args.as_slice() {
    [output] => (output, DEFAULT_REPLICATES, DEFAULT_ROWS, DEFAULT_SEED),
    [output, replicates, rows, seed] => (
      output,
      replicates.to_str().ok_or(USAGE)?.parse::<usize>()?,
      rows.to_str().ok_or(USAGE)?.parse::<usize>()?,
      seed.to_str().ok_or(USAGE)?.parse::<u64>()?,
    ),
    _ => return Err(USAGE.into()),
  };
  if !(4..=500).contains(&rows)
    || !(2..=20_000).contains(&replicates)
    || 3 * rows * replicates > 1_500_000
  {
    return Err(
      "requires 4 through 500 rows, 2 through 20000 replicates and at most 1500000 scenario rows"
        .into(),
    );
  }
  let output = PathBuf::from(output);
  if output.try_exists()? {
    return Err(format!("output directory already exists: {}", output.display()).into());
  }
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let scenarios = [
    simulate("null", 1.0, false, rows, replicates, &mut rng)?,
    simulate("alternative", 2.0, false, rows, replicates, &mut rng)?,
    simulate("postfile_null", 1.0, true, rows, replicates, &mut rng)?,
  ];
  let usable: [usize; 2] = std::array::from_fn(|i| scenarios[i].fitted().count());
  if usable.into_iter().any(|n| n < 2) {
    return Err("each principal scenario requires at least two usable probit fits".into());
  }

  fs::create_dir(&output)?;
  write_attempts(&output, &scenarios, rows, replicates, seed)?;
  write_summaries(&output, &scenarios, usable)?;
  println!(
    "Usable probit fits: {} null, {} alternative",
    usable[0], usable[1]
  );
  println!("Wrote Monte Carlo reports to {}", output.display());
  Ok(())
}
