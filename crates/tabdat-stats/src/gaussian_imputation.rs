use std::f64::consts::TAU;

use rand_xoshiro::{
  Xoshiro256PlusPlus,
  rand_core::{RngCore, SeedableRng},
};

use super::gaussian_diagnostics::{
  GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT, GaussianImputationDiagnostics, summarize_traces,
};
use crate::{StatsError, matrix::add_compensated};

pub const GAUSSIAN_IMPUTATION_RNG: &str =
  "xoshiro256++/splitmix64/open52/box-muller/marsaglia-tsang-v1";
pub const MAX_GAUSSIAN_IMPUTATION_ROWS: usize = 10_000;
pub const MAX_GAUSSIAN_IMPUTATIONS: usize = 100;
pub const MAX_GAUSSIAN_IMPUTATION_SWEEP_OPTION: usize = 10_000;
const MAX_ROW_SWEEPS: usize = 100_000_000;

#[derive(Debug, Clone, Copy)]
pub struct GaussianImputationOptions {
  pub seed: u64,
  pub imputations: usize,
  pub burnin: usize,
  pub thin: usize,
}

#[derive(Debug)]
pub struct GaussianImputations {
  /// Each completed dataset has the input row order and the original observed values.
  pub datasets: Vec<Vec<[f64; 3]>>,
  pub complete_cases: usize,
  pub sweeps: usize,
}

type Vector = [f64; 3];
type Matrix = [[f64; 3]; 3];

struct InitialState {
  mean: Vector,
  scatter: Matrix,
  complete_cases: usize,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("Gaussian multiple imputation: {message}"))
}

pub(super) fn cholesky<const N: usize>(
  matrix: &[[f64; N]; N],
) -> Result<[[f64; N]; N], StatsError> {
  let mut lower = [[0.0; N]; N];
  for i in 0..N {
    for j in 0..=i {
      let product: f64 = (0..j).map(|k| lower[i][k] * lower[j][k]).sum();
      let pivot = matrix[i][j] - product;
      if i == j {
        if !pivot.is_finite() || pivot <= 64.0 * f64::EPSILON * matrix[i][i].abs() {
          return Err(invalid(
            "covariance has an unresolved or nonpositive Cholesky pivot",
          ));
        }
        lower[i][j] = pivot.sqrt();
      } else {
        lower[i][j] = pivot / lower[j][j];
      }
    }
  }
  Ok(lower)
}

pub(super) fn mean_and_scatter(rows: &[Vector]) -> (Vector, Matrix) {
  let mean = std::array::from_fn(|axis| {
    let anchor = rows[0][axis];
    let (mut sum, mut correction) = (0.0, 0.0);
    for row in rows {
      add_compensated(&mut sum, &mut correction, row[axis] - anchor);
    }
    anchor + sum / rows.len() as f64
  });
  let mut scatter = [[0.0; 3]; 3];
  let mut correction = [[0.0; 3]; 3];
  for row in rows {
    let residual: Vector = std::array::from_fn(|i| row[i] - mean[i]);
    for i in 0..3 {
      for j in 0..=i {
        add_compensated(
          &mut scatter[i][j],
          &mut correction[i][j],
          residual[i] * residual[j],
        );
      }
    }
  }
  let scatter = std::array::from_fn(|i| std::array::from_fn(|j| scatter[i.max(j)][i.min(j)]));
  (mean, scatter)
}

pub(crate) struct Variates {
  rng: Xoshiro256PlusPlus,
  spare: Option<f64>,
}

impl Variates {
  pub(crate) fn new(seed: u64) -> Self {
    Self {
      rng: Xoshiro256PlusPlus::seed_from_u64(seed),
      spare: None,
    }
  }

  pub(crate) fn uniform(&mut self) -> f64 {
    // A half-integer at 52 bits is exact and keeps the value strictly inside (0,1).
    ((self.rng.next_u64() >> 12) as f64 + 0.5) * (1.0 / (1_u64 << 52) as f64)
  }

  pub(crate) fn normal(&mut self) -> f64 {
    if let Some(normal) = self.spare.take() {
      return normal;
    }
    let radius = (-2.0 * self.uniform().ln()).sqrt();
    let angle = TAU * self.uniform();
    self.spare = Some(radius * angle.sin());
    radius * angle.cos()
  }

  pub(crate) fn chi_square(&mut self, df: usize) -> Result<f64, StatsError> {
    // Every Bartlett DF is at least two. The gamma shape df/2 is at least one.
    let d = 0.5 * df as f64 - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    for _ in 0..100 {
      let z = self.normal();
      let root = 1.0 + c * z;
      if root <= 0.0 {
        continue;
      }
      let v = root * root * root;
      let u = self.uniform();
      let z2 = z * z;
      if u < 1.0 - 0.0331 * z2 * z2 || u.ln() < z2 / 2.0 + d * (1.0 - v + v.ln()) {
        return Ok(2.0 * d * v);
      }
    }
    Err(invalid("chi-square sampler exhausted its rejection bound"))
  }
}

struct ConditionalPredictors {
  mean: Vector,
  y_slopes: [f64; 2],
  lower: [[f64; 2]; 2],
  other_slopes: [f64; 2],
  single_sd: [f64; 2],
}

impl ConditionalPredictors {
  fn new(mean: Vector, covariance: &Matrix) -> Result<Self, StatsError> {
    if !covariance[0][0].is_finite() || covariance[0][0] <= 0.0 {
      return Err(invalid("outcome variance is nonpositive or nonfinite"));
    }
    let y_slopes: [f64; 2] = std::array::from_fn(|i| covariance[i + 1][0] / covariance[0][0]);
    let conditional = std::array::from_fn(|i| {
      std::array::from_fn(|j| covariance[i + 1][j + 1] - y_slopes[i] * covariance[0][j + 1])
    });
    let lower = cholesky::<2>(&conditional)?;
    // When x2 is observed, Var(x1 | y, x2) is det(Var(x | y))/Var(x2 | y).
    let single_sd = [
      lower[0][0] * (lower[1][1] / conditional[1][1].sqrt()),
      lower[1][1],
    ];
    Ok(Self {
      mean,
      y_slopes,
      lower,
      other_slopes: [
        conditional[1][0] / conditional[1][1],
        conditional[1][0] / conditional[0][0],
      ],
      single_sd,
    })
  }

  fn complete(&self, y: f64, x: [Option<f64>; 2], mut draw: impl FnMut() -> f64) -> Vector {
    let Some(missing) = x.iter().position(Option::is_none) else {
      return [y, x[0].unwrap(), x[1].unwrap()];
    };
    let centered_y = y - self.mean[0];
    let prediction = [
      self.mean[1] + self.y_slopes[0] * centered_y,
      self.mean[2] + self.y_slopes[1] * centered_y,
    ];
    let other = 1 - missing;
    if let Some(observed) = x[other] {
      let mut filled = [y, observed, observed];
      filled[missing + 1] = prediction[missing]
        + self.other_slopes[missing] * (observed - prediction[other])
        + self.single_sd[missing] * draw();
      filled
    } else {
      let z = draw();
      [
        y,
        prediction[0] + self.lower[0][0] * z,
        prediction[1] + self.lower[1][0] * z + self.lower[1][1] * draw(),
      ]
    }
  }
}

fn posterior(
  center: Vector,
  scatter: &Matrix,
  bartlett: &Matrix,
  mean_noise: Vector,
  n: usize,
) -> Result<(Vector, Matrix), StatsError> {
  let lower = cholesky(scatter)?;
  // For scatter S = U' U with U upper triangular and Bartlett factor A,
  // A^-1 U is a square root of the inverse-Wishart draw. Use forward solves.
  let mut factor = [[0.0; 3]; 3];
  for column in 0..3 {
    for i in 0..3 {
      let product: f64 = (0..i).map(|j| bartlett[i][j] * factor[j][column]).sum();
      factor[i][column] = (lower[column][i] - product) / bartlett[i][i];
    }
  }
  let covariance = std::array::from_fn(|i| {
    std::array::from_fn(|j| factor.iter().map(|row| row[i] * row[j]).sum())
  });
  let n_root = (n as f64).sqrt();
  let mean = std::array::from_fn(|i| {
    let noise: f64 = factor
      .iter()
      .zip(mean_noise)
      .map(|(row, z)| row[i] * z)
      .sum();
    center[i] + noise / n_root
  });
  Ok((mean, covariance))
}

/// Joint-normal data augmentation with fully observed y and two partly observed predictors.
///
/// The chain starts from complete-case mean and sample covariance. Each sweep
/// draws missing rows conditionally, then draws covariance from IW(n-1, scatter)
/// and the mean conditionally from N(sample mean, covariance/n). The first
/// completed dataset is saved after burnin+1 sweeps and later ones thin sweeps apart.
pub fn impute_joint_gaussian(
  rows: &[[Option<f64>; 3]],
  options: GaussianImputationOptions,
) -> Result<GaussianImputations, StatsError> {
  sample_primary(rows, options, 0).map(|(imputations, _)| imputations)
}

/// Run four diagnostic streams after the standard imputation. These streams
/// use successive Xoshiro jumps from the primary seed, and draw different
/// initial parameters from the complete-case posterior.
pub fn impute_joint_gaussian_with_diagnostics(
  rows: &[[Option<f64>; 3]],
  options: GaussianImputationOptions,
  draws: usize,
) -> Result<(GaussianImputations, GaussianImputationDiagnostics), StatsError> {
  if !(100..=2000).contains(&draws) || options.burnin > MAX_GAUSSIAN_IMPUTATION_SWEEP_OPTION {
    return Err(invalid(
      "requires 100 through 2000 diagnostic draws per chain and burnin 0..10000",
    ));
  }
  let sweeps = options.burnin + draws;
  let (imputations, initial) =
    sample_primary(rows, options, GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT * sweeps)?;
  let mut stream = Xoshiro256PlusPlus::seed_from_u64(options.seed);
  let mut traces = Vec::with_capacity(GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT);
  for _ in 0..GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT {
    stream.jump();
    let mut variates = Variates {
      rng: stream.clone(),
      spare: None,
    };
    let state = draw_posterior(
      initial.mean,
      &initial.scatter,
      initial.complete_cases,
      &mut variates,
    )?;
    let mut chain = Vec::with_capacity(draws);
    run_chain(
      rows,
      state,
      sweeps,
      &mut variates,
      |iteration, _, mean, covariance| {
        if iteration > options.burnin {
          let sd = std::array::from_fn::<_, 3, _>(|i| covariance[i][i].sqrt());
          chain.push([
            mean[0],
            mean[1],
            mean[2],
            sd[0],
            sd[1],
            sd[2],
            covariance[0][1] / (sd[0] * sd[1]),
            covariance[0][2] / (sd[0] * sd[2]),
            covariance[1][2] / (sd[1] * sd[2]),
          ]);
        }
      },
    )?;
    if chain.iter().flatten().any(|value| !value.is_finite()) {
      return Err(invalid("diagnostic chain produced a nonfinite parameter"));
    }
    traces.push(chain);
  }
  let metrics = summarize_traces(&traces);
  Ok((
    imputations,
    GaussianImputationDiagnostics { traces, metrics },
  ))
}

fn sample_primary(
  rows: &[[Option<f64>; 3]],
  options: GaussianImputationOptions,
  diagnostic_sweeps: usize,
) -> Result<(GaussianImputations, InitialState), StatsError> {
  let GaussianImputationOptions {
    seed,
    imputations,
    burnin,
    thin,
  } = options;
  if !(5..=MAX_GAUSSIAN_IMPUTATION_ROWS).contains(&rows.len()) {
    return Err(invalid("requires 5 through 10000 input rows"));
  }
  if !(2..=MAX_GAUSSIAN_IMPUTATIONS).contains(&imputations)
    || burnin > MAX_GAUSSIAN_IMPUTATION_SWEEP_OPTION
    || !(1..=MAX_GAUSSIAN_IMPUTATION_SWEEP_OPTION).contains(&thin)
  {
    return Err(invalid(
      "requires 2..100 imputations, burnin 0..10000 and thin 1..10000",
    ));
  }
  let sweeps = burnin + 1 + (imputations - 1) * thin;
  if sweeps + diagnostic_sweeps > MAX_ROW_SWEEPS / rows.len() {
    return Err(invalid("requested draws exceed 100000000 row-sweeps"));
  }
  let mut complete = Vec::new();
  for row in rows {
    if row[0].is_none()
      || row
        .iter()
        .flatten()
        .any(|value| !value.is_finite() || value.abs() > 1e6)
    {
      return Err(invalid(
        "requires observed finite outcomes and finite observed predictors within ±1000000",
      ));
    }
    if let [Some(y), Some(x1), Some(x2)] = *row {
      complete.push([y, x1, x2]);
    }
  }
  let complete_cases = complete.len();
  if complete_cases < 4 {
    return Err(invalid(
      "requires at least four complete rows for initial covariance",
    ));
  }
  let (mean, scatter) = mean_and_scatter(&complete);
  let covariance = scatter.map(|row| row.map(|value| value / (complete_cases - 1) as f64));
  cholesky(&covariance)?;

  let mut variates = Variates::new(seed);
  let mut datasets = Vec::with_capacity(imputations);
  run_chain(
    rows,
    (mean, covariance),
    sweeps,
    &mut variates,
    |iteration, completed, _, _| {
      if iteration > burnin && (iteration - burnin - 1).is_multiple_of(thin) {
        datasets.push(completed.to_vec());
      }
    },
  )?;
  Ok((
    GaussianImputations {
      datasets,
      complete_cases,
      sweeps,
    },
    InitialState {
      mean,
      scatter,
      complete_cases,
    },
  ))
}

fn draw_posterior(
  center: Vector,
  scatter: &Matrix,
  size: usize,
  variates: &mut Variates,
) -> Result<(Vector, Matrix), StatsError> {
  let mut bartlett = [[0.0; 3]; 3];
  for column in 0..3 {
    bartlett[column][column] = variates.chi_square(size - 1 - column)?.sqrt();
    for row in bartlett.iter_mut().skip(column + 1) {
      row[column] = variates.normal();
    }
  }
  let noise = std::array::from_fn(|_| variates.normal());
  posterior(center, scatter, &bartlett, noise, size)
}

fn run_chain(
  rows: &[[Option<f64>; 3]],
  (mut mean, mut covariance): (Vector, Matrix),
  sweeps: usize,
  variates: &mut Variates,
  mut capture: impl FnMut(usize, &[Vector], &Vector, &Matrix),
) -> Result<(), StatsError> {
  let mut completed = Vec::with_capacity(rows.len());
  for iteration in 1..=sweeps {
    completed.clear();
    let conditional = ConditionalPredictors::new(mean, &covariance)?;
    for &[y, x1, x2] in rows {
      let row = conditional.complete(y.unwrap(), [x1, x2], || variates.normal());
      if row.iter().any(|value| !value.is_finite()) {
        return Err(invalid("conditional imputation produced a nonfinite value"));
      }
      completed.push(row);
    }
    let (center, scatter) = mean_and_scatter(&completed);
    (mean, covariance) = draw_posterior(center, &scatter, rows.len(), variates)?;
    if mean
      .iter()
      .chain(covariance.iter().flatten())
      .any(|value| !value.is_finite())
    {
      return Err(invalid("posterior step produced a nonfinite parameter"));
    }
    capture(iteration, &completed, &mean, &covariance);
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn posterior_draw_matches_r_forward_solve_and_cross_product() {
    let scatter = [[10.0, 2.0, 1.0], [2.0, 7.0, -0.5], [1.0, -0.5, 4.0]];
    let bartlett = [[3.0, 0.0, 0.0], [0.4, 2.5, 0.0], [0.7, -0.2, 1.5]];
    let (mean, covariance) =
      posterior([1.0, -0.5, 2.0], &scatter, &bartlett, [0.1, -0.2, 0.5], 8).unwrap();
    let expected_mean = [0.958260064420004, -0.5567903927815591, 2.231475272822608];
    let a = 0.03703863418621326;
    let b = -0.5044853912993252;
    let c = -0.06060307046576124;
    let expected_covariance = [
      [1.40416, a, b],
      [a, 1.033422387007819, c],
      [b, c, 1.559589467546009],
    ];
    for (actual, expected) in mean
      .into_iter()
      .chain(covariance.into_iter().flatten())
      .zip(
        expected_mean
          .into_iter()
          .chain(expected_covariance.into_iter().flatten()),
      )
    {
      assert!((actual - expected).abs() < 1e-13, "{actual} vs {expected}");
    }
  }

  #[test]
  fn diagnostic_work_limit_counts_the_primary_and_all_four_chains() {
    let rows = vec![[Some(1.0); 3]; 10_000];
    let error = impute_joint_gaussian_with_diagnostics(
      &rows,
      GaussianImputationOptions {
        seed: 1401,
        imputations: 2,
        burnin: 0,
        thin: 3_000,
      },
      2_000,
    )
    .unwrap_err();
    assert!(error.to_string().contains("100000000 row-sweeps"));
  }

  #[test]
  fn all_missingness_patterns_match_reference_at_each_saved_sweep() {
    let rows = [
      [Some(0.0), Some(0.0), Some(1.0)],
      [Some(1.0), Some(2.0), Some(0.0)],
      [Some(2.0), Some(0.0), Some(3.0)],
      [Some(3.0), Some(1.0), Some(1.0)],
      [Some(4.0), Some(3.0), Some(5.0)],
      [Some(5.0), None, Some(2.0)],
      [Some(6.0), Some(2.0), None],
      [Some(7.0), None, None],
    ];
    let options = GaussianImputationOptions {
      seed: 1401,
      imputations: 3,
      burnin: 2,
      thin: 3,
    };
    let obtained = impute_joint_gaussian(&rows, options).unwrap();
    assert_eq!(obtained.complete_cases, 5);
    assert_eq!(obtained.sweeps, 9);
    assert_eq!(obtained.datasets.len(), 3);
    // Independent Python innovations and Base R 4.6.2 conditional covariances,
    // Cholesky factors and forward solves. Missing x1 rows 6/8 then x2 rows 7/8.
    let reference = [
      [
        2.5071054674653745,
        3.3395754978631937,
        7.7714355245106645,
        6.6797412839232235,
      ],
      [
        2.819072340571514,
        2.384570204380907,
        8.465655309487346,
        8.02491017975946,
      ],
      [
        2.930569641809281,
        2.0488252732208783,
        9.595401146547811,
        10.40217537150912,
      ],
    ];
    for (dataset, expected) in obtained.datasets.iter().zip(reference) {
      for (observed, drawn) in rows.iter().zip(dataset) {
        for (value, filled) in observed.iter().zip(drawn) {
          if let Some(value) = value {
            assert_eq!(value.to_bits(), filled.to_bits());
          }
        }
      }
      let filled = [dataset[5][1], dataset[7][1], dataset[6][2], dataset[7][2]];
      for (actual, expected) in filled.into_iter().zip(expected) {
        assert!((actual - expected).abs() < 2e-12, "{actual} vs {expected}");
      }
    }
    let repeated = impute_joint_gaussian(&rows, options).unwrap();
    assert_eq!(obtained.datasets, repeated.datasets);
    let (with_diagnostics, diagnostics) =
      impute_joint_gaussian_with_diagnostics(&rows, options, 101).unwrap();
    assert_eq!(with_diagnostics.datasets, obtained.datasets);
    assert_eq!(diagnostics.traces.len(), GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT);
    assert!(diagnostics.traces.iter().all(|chain| chain.len() == 101));
    assert!(
      diagnostics
        .traces
        .windows(2)
        .all(|chains| chains[0][0] != chains[1][0])
    );
    let (_, repeated_diagnostics) =
      impute_joint_gaussian_with_diagnostics(&rows, options, 101).unwrap();
    assert_eq!(diagnostics.traces, repeated_diagnostics.traces);
    assert_eq!(diagnostics.metrics, repeated_diagnostics.metrics);
    assert!(impute_joint_gaussian_with_diagnostics(&rows, options, 99).is_err());
    let changed_seed = impute_joint_gaussian(
      &rows,
      GaussianImputationOptions {
        seed: 23,
        ..options
      },
    )
    .unwrap();
    assert_ne!(obtained.datasets, changed_seed.datasets);
  }
}
