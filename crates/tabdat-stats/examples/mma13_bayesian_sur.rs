//! Reproducible two-equation SUR workflow for the Table 13.3 companion settings.

mod support;

use std::env;
use std::error::Error;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use support::open_uniform;
use tabdat_stats::{
  BAYESIAN_SUR_PRIOR_PRECISION_DF, BayesianSurOptions, BayesianSurRow, normal_quantile,
  sample_bayesian_sur,
};

const PARAMETERS: [&str; 7] = [
  "beta1_intercept",
  "beta1_slope",
  "beta2_intercept",
  "beta2_slope",
  "sigma11",
  "sigma12",
  "sigma22",
];
const LAGS: usize = 20;
const USAGE: &str = "Usage: mma13_bayesian_sur OUTPUT_DIRECTORY [ROWS BURN RETAINED TAU SEED]\n       mma13_bayesian_sur --sensitivity OUTPUT_DIRECTORY";
const SUMMARY_HEADER: &str = "segment,parameter,count,mean,sd,mean_over_sd";
const ACF_HEADER: &str = "parameter,lag,value";

fn parse<T: FromStr>(value: &OsStr, name: &str) -> Result<T, Box<dyn Error>> {
  value
    .to_str()
    .and_then(|value| value.parse().ok())
    .ok_or_else(|| format!("invalid {name}").into())
}

fn generated_observations(count: usize, seed: u64) -> Vec<BayesianSurRow> {
  let mut x1 = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut x2 = Xoshiro256PlusPlus::seed_from_u64(seed.wrapping_add(10_000));
  let mut errors = Xoshiro256PlusPlus::seed_from_u64(seed.wrapping_add(20_000));
  let error_scale = 0.75_f64.sqrt();
  let normal = |rng: &mut Xoshiro256PlusPlus| normal_quantile(open_uniform(rng));
  (0..count)
    .map(|_| {
      let x1 = normal(&mut x1);
      let x2 = normal(&mut x2);
      let e1 = normal(&mut errors);
      let e2 = -0.5 * e1 + error_scale * normal(&mut errors);
      BayesianSurRow {
        x1,
        x2,
        y1: 1.0 + x1 + e1,
        y2: 1.0 + x2 + e2,
      }
    })
    .collect()
}

#[derive(Clone, Copy)]
struct Summary {
  mean: f64,
  sd: f64,
  mean_over_sd: f64,
  sum_squares: f64,
}

fn summarize(draws: &[[f64; 7]]) -> Result<[Summary; 7], Box<dyn Error>> {
  let result = std::array::from_fn(|index| {
    let mean = draws.iter().map(|row| row[index]).sum::<f64>() / draws.len() as f64;
    let sum_squares = draws
      .iter()
      .map(|row| (row[index] - mean).powi(2))
      .sum::<f64>();
    let sd = (sum_squares / (draws.len() - 1) as f64).sqrt();
    Summary {
      mean,
      sd,
      mean_over_sd: mean / sd,
      sum_squares,
    }
  });
  if result
    .iter()
    .any(|s| !s.mean_over_sd.is_finite() || !s.sum_squares.is_finite())
  {
    return Err("posterior summary is nonrepresentable".into());
  }
  Ok(result)
}

fn autocorrelation(draws: &[[f64; 7]], summaries: &[Summary; 7]) -> [[f64; LAGS]; 7] {
  std::array::from_fn(|index| {
    let Summary {
      mean, sum_squares, ..
    } = summaries[index];
    std::array::from_fn(|lag| {
      draws
        .iter()
        .zip(&draws[lag..])
        .map(|(first, second)| (first[index] - mean) * (second[index] - mean))
        .sum::<f64>()
        / sum_squares
    })
  })
}

fn write_diagnostics(
  draws: &[[f64; 7]],
  prefix: &str,
  summary_file: &mut impl Write,
  acf_file: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
  let last_half = &draws[draws.len() / 2..];
  let all_summary = summarize(draws)?;
  let last_half_summary = summarize(last_half)?;
  let acf = autocorrelation(draws, &all_summary);
  if acf.iter().flatten().any(|value| !value.is_finite()) {
    return Err("posterior autocorrelation is nonrepresentable".into());
  }
  for (segment, count, summaries) in [
    ("all", draws.len(), all_summary),
    ("last_half", last_half.len(), last_half_summary),
  ] {
    for (
      name,
      Summary {
        mean,
        sd,
        mean_over_sd,
        ..
      },
    ) in PARAMETERS.iter().zip(summaries)
    {
      writeln!(
        summary_file,
        "{prefix}{segment},{name},{count},{mean},{sd},{mean_over_sd}"
      )?;
    }
  }
  for (name, values) in PARAMETERS.iter().zip(acf) {
    for (lag, value) in values.iter().enumerate() {
      writeln!(acf_file, "{prefix}{name},{lag},{value}")?;
    }
  }
  Ok(())
}

fn sensitivity(directory: &Path) -> Result<(), Box<dyn Error>> {
  if directory.try_exists()? {
    return Err(format!("output directory already exists: {}", directory.display()).into());
  }
  let mut summaries = Vec::new();
  let mut correlations = Vec::new();
  let header = "n,burn,retained,tau,seed,prior_df";
  writeln!(summaries, "{header},{SUMMARY_HEADER}")?;
  writeln!(correlations, "{header},{ACF_HEADER}")?;
  let burn = 5000;
  let seed = 10101;
  for n in [1000, 10_000] {
    let observations = generated_observations(n, seed);
    for prior_variance in [10., 1., 0.1] {
      // The first half of each retained chain is the shorter run with the
      // same seed. Recompute its own full and last-half summary and ACF.
      let chain = sample_bayesian_sur(
        &observations,
        BayesianSurOptions {
          burn,
          seed,
          prior_variance,
          retained: 100_000,
        },
      )?;
      for retained in [50_000, 100_000] {
        let prefix = format!(
          "{n},{burn},{retained},{prior_variance},{seed},{BAYESIAN_SUR_PRIOR_PRECISION_DF},"
        );
        write_diagnostics(
          &chain[..retained],
          &prefix,
          &mut summaries,
          &mut correlations,
        )?;
      }
    }
  }
  fs::create_dir(directory)?;
  File::create_new(directory.join("sensitivity.csv"))?.write_all(&summaries)?;
  File::create_new(directory.join("autocorrelation.csv"))?.write_all(&correlations)?;
  println!("Wrote 12 SUR settings to {}", directory.display());
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  let arguments: Vec<_> = env::args_os().skip(1).collect();
  let (output, parameters) = arguments.split_first().ok_or(USAGE)?;
  if output == "--sensitivity" {
    let [directory] = parameters else {
      return Err(USAGE.into());
    };
    return sensitivity(Path::new(directory));
  }
  if output == "--help" || output == "-h" {
    println!("{USAGE}\nDefaults: 1000 5000 50000 10 10101");
    return Ok(());
  }
  let (count, burn, retained, tau, seed) = match parameters {
    [] => (1000, 5000, 50_000, 10.0, 10101),
    [count, burn, retained, tau, seed] => (
      parse(count, "ROWS")?,
      parse(burn, "BURN")?,
      parse(retained, "RETAINED")?,
      parse(tau, "TAU")?,
      parse(seed, "SEED")?,
    ),
    _ => return Err(USAGE.into()),
  };
  if !(1..=10_000).contains(&count) {
    return Err("ROWS must be in 1..=10000".into());
  }
  let directory = PathBuf::from(output);
  if directory.try_exists()? {
    return Err(format!("output directory already exists: {}", directory.display()).into());
  }

  let observations = generated_observations(count, seed);
  let options = BayesianSurOptions {
    prior_variance: tau,
    burn,
    retained,
    seed,
  };
  let draws = sample_bayesian_sur(&observations, options)?;
  let mut summary_rows = Vec::new();
  let mut acf_rows = Vec::new();
  write_diagnostics(&draws, "", &mut summary_rows, &mut acf_rows)?;

  fs::create_dir(&directory)?;
  let create = |name| File::create_new(directory.join(name)).map(BufWriter::new);
  let mut run_file = create("run.csv")?;
  writeln!(run_file, "observations,burn,retained,tau,seed,prior_df")?;
  writeln!(
    run_file,
    "{count},{burn},{retained},{tau},{seed},{BAYESIAN_SUR_PRIOR_PRECISION_DF}"
  )?;
  run_file.flush()?;

  let mut observation_file = create("observations.csv")?;
  writeln!(observation_file, "row,x1,x2,y1,y2")?;
  for (index, observation) in observations.iter().enumerate() {
    let BayesianSurRow { x1, x2, y1, y2 } = observation;
    writeln!(observation_file, "{},{x1},{x2},{y1},{y2}", index + 1)?;
  }
  observation_file.flush()?;

  let mut draw_file = create("draws.csv")?;
  writeln!(draw_file, "draw,{}", PARAMETERS.join(","))?;
  for (index, [b10, b11, b20, b21, s11, s12, s22]) in draws.iter().enumerate() {
    writeln!(
      draw_file,
      "{},{b10},{b11},{b20},{b21},{s11},{s12},{s22}",
      index + 1
    )?;
  }
  draw_file.flush()?;

  let mut summary_file = create("summary.csv")?;
  writeln!(summary_file, "{SUMMARY_HEADER}")?;
  summary_file.write_all(&summary_rows)?;
  summary_file.flush()?;

  let mut acf_file = create("autocorrelation.csv")?;
  writeln!(acf_file, "{ACF_HEADER}")?;
  acf_file.write_all(&acf_rows)?;
  acf_file.flush()?;
  println!(
    "Wrote {retained} posterior draws to {}",
    directory.display()
  );
  Ok(())
}
