//! Corrected Cameron–Trivedi Table 26.1 data-generating process.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

mod support;

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use support::open_uniform;
use tabdat_stats::{EstimationProblem, fit_binary_logit, normal_quantile};

const RATIOS: [f64; 6] = [0.0, 0.04, 0.25, 1.0, 4.0, 9.0];
const TRUE_INTERCEPT: f64 = 1.0;
const TRUE_SLOPE: f64 = 2.0;
const LATENT_VARIANCE: f64 = 1.0 / 12.0;
const USAGE: &str = "Usage: mma26_measurement_error OUTPUT_DIRECTORY [ROWS REPLICATIONS SEED]";

struct Options {
  output: PathBuf,
  rows: usize,
  replications: usize,
  seed: u64,
}

impl Options {
  fn read() -> Result<Self, Box<dyn Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let (output, parameters) = arguments.split_first().ok_or(USAGE)?;
    let (rows, replications, seed) = match parameters {
      [] => (1000, 1000, 10101),
      [rows, replications, seed] => (
        rows.to_str().ok_or("ROWS must be an integer")?.parse()?,
        replications
          .to_str()
          .ok_or("REPLICATIONS must be an integer")?
          .parse()?,
        seed
          .to_str()
          .ok_or("SEED must be an unsigned integer")?
          .parse()?,
      ),
      _ => return Err(USAGE.into()),
    };
    if !(3..=10_000).contains(&rows)
      || !(2..=1000).contains(&replications)
      || rows * replications > 1_000_000
    {
      return Err(
        "require 3–10,000 rows, 2–1,000 replications, and at most 1,000,000 rows across replications".into(),
      );
    }
    let output = PathBuf::from(output);
    if output.try_exists()? {
      return Err(format!("output directory already exists: {}", output.display()).into());
    }
    Ok(Self {
      output,
      rows,
      replications,
      seed,
    })
  }
}

#[derive(Clone, Copy)]
struct Fit {
  intercept: f64,
  slope: f64,
  log_likelihood: f64,
}

struct Replication {
  events: usize,
  fits: [Fit; RATIOS.len()],
}

struct Simulation {
  results: Vec<Replication>,
  first_sample: Vec<(f64, [f64; 6])>,
}

fn simulate(options: &Options) -> Result<Simulation, Box<dyn Error>> {
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(options.seed);
  let mut results = Vec::with_capacity(options.replications);
  let mut first_sample = Vec::with_capacity(options.rows);
  for replicate in 1..=options.replications {
    let mut latent = Vec::with_capacity(options.rows);
    let mut normal = Vec::with_capacity(options.rows);
    let mut response = Vec::with_capacity(options.rows);
    for _ in 0..options.rows {
      let x = open_uniform(&mut rng);
      let disturbance = normal_quantile(open_uniform(&mut rng));
      let u = open_uniform(&mut rng);
      let logistic_error = u.ln() - (-u).ln_1p();
      let event = TRUE_INTERCEPT + TRUE_SLOPE * x + logistic_error > 0.0;
      latent.push(x);
      normal.push(disturbance);
      response.push(f64::from(u8::from(event)));
    }
    let events = response.iter().filter(|event| **event == 1.0).count();
    if events == 0 || events == options.rows {
      return Err(format!("replication {replicate} has a constant binary response").into());
    }
    if replicate == 1 {
      for i in 0..options.rows {
        let measurements = RATIOS.map(|r| latent[i] + (r * LATENT_VARIANCE).sqrt() * normal[i]);
        first_sample.push((response[i], measurements));
      }
    }
    let mut fits = Vec::with_capacity(RATIOS.len());
    for ratio in RATIOS {
      let measurement_sd = (ratio * LATENT_VARIANCE).sqrt();
      let design = latent
        .iter()
        .zip(&normal)
        .map(|(&x, &error)| vec![x + measurement_sd * error])
        .collect();
      let problem = EstimationProblem::new(
        "event",
        vec!["measured_predictor".into()],
        response.clone(),
        design,
      )?;
      let fit = fit_binary_logit(&problem).map_err(|error| {
        format!("replication {replicate}, noise-to-signal ratio {ratio}: {error}")
      })?;
      fits.push(Fit {
        intercept: fit.coefficients[0].value,
        slope: fit.coefficients[1].value,
        log_likelihood: fit.log_likelihood,
      });
    }
    results.push(Replication {
      events,
      fits: fits.try_into().map_err(|_| "incomplete replication")?,
    });
  }
  Ok(Simulation {
    results,
    first_sample,
  })
}

fn moments(values: impl Iterator<Item = f64> + Clone, count: usize) -> (f64, f64, f64) {
  let mean = values.clone().sum::<f64>() / count as f64;
  let sd = (values.map(|value| (value - mean).powi(2)).sum::<f64>() / (count - 1) as f64).sqrt();
  (mean, sd, sd / (count as f64).sqrt())
}

fn write_reports(options: &Options, simulation: &Simulation) -> Result<(), Box<dyn Error>> {
  let results = &simulation.results;
  fs::create_dir(&options.output)?;
  let mut fits = BufWriter::new(File::create_new(options.output.join("replicates.csv"))?);
  writeln!(
    fits,
    "replicate,noise_signal_ratio,observations,events,intercept,slope,log_likelihood"
  )?;
  for (replicate, result) in results.iter().enumerate() {
    for (ratio, fit) in RATIOS.iter().zip(&result.fits) {
      writeln!(
        fits,
        "{},{ratio},{},{},{},{},{}",
        replicate + 1,
        options.rows,
        result.events,
        fit.intercept,
        fit.slope,
        fit.log_likelihood
      )?;
    }
  }
  fits.flush()?;

  let mut summary = BufWriter::new(File::create_new(options.output.join("summary.csv"))?);
  writeln!(
    summary,
    concat!(
      "noise_signal_ratio,observations,replications,seed,mean_intercept,intercept_sd,intercept_mcse,",
      "mean_slope,slope_sd,slope_mcse,slope_to_true,mean_paired_slope_change,paired_slope_change_mcse"
    )
  )?;
  for (index, ratio) in RATIOS.iter().enumerate() {
    let (intercept, intercept_sd, intercept_mcse) = moments(
      results.iter().map(|run| run.fits[index].intercept),
      results.len(),
    );
    let (slope, slope_sd, slope_mcse) = moments(
      results.iter().map(|run| run.fits[index].slope),
      results.len(),
    );
    let (change, _, change_mcse) = moments(
      results
        .iter()
        .map(|run| run.fits[index].slope - run.fits[0].slope),
      results.len(),
    );
    let attenuation = slope / TRUE_SLOPE;
    writeln!(
      summary,
      "{ratio},{},{},{},{intercept},{intercept_sd},{intercept_mcse},{slope},{slope_sd},{slope_mcse},{attenuation},{change},{change_mcse}",
      options.rows, options.replications, options.seed
    )?;
  }
  summary.flush()?;

  // Expose the same first replication at all ratios for the correction
  // example, without consuming extra draws or fitting a different sample.
  let mut rows = BufWriter::new(File::create_new(
    options.output.join("first_replicate.csv"),
  )?);
  writeln!(rows, "id,event,w0,w004,w025,w1,w4,w9")?;
  for (i, (event, measurements)) in simulation.first_sample.iter().enumerate() {
    write!(rows, "{},{event}", i + 1)?;
    for w in measurements {
      write!(rows, ",{w}")?;
    }
    writeln!(rows)?;
  }
  rows.flush()?;
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  if env::args_os()
    .nth(1)
    .is_some_and(|argument| argument == "--help" || argument == "-h")
  {
    println!("{USAGE}\nDefaults: 1,000 rows, 1,000 replications, seed 10101.");
    return Ok(());
  }
  let options = Options::read()?;
  let simulation = simulate(&options)?;
  write_reports(&options, &simulation)?;
  println!(
    "Wrote {} logit fits to {}",
    simulation.results.len() * RATIOS.len(),
    options.output.display()
  );
  Ok(())
}
