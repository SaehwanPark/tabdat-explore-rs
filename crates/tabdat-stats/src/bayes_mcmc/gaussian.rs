use super::*;
use crate::matrix::{QrDecomposition, qr_decompose_with_response, solve_upper_triangular};

/// Fit an independent Gaussian working likelihood. Centered slope priors
/// use the input units. Sigma has a half Student t(4) prior with the
/// population SD of the observed outcome as scale.
pub fn fit_bayes_gaussian(
  problem: &EstimationProblem,
  options: &BayesMcmcOptions,
) -> Result<BayesMcmcResult, StatsError> {
  let design = Design::new(problem, options, true)?;
  let n = design.y.len();
  let p = design.working.len();
  let sweeps = options.sweeps(p)?;
  if (sweeps * options.chains) as u64 * (p as u64).pow(3) > 300_000_000 {
    return Err(invalid("Gaussian sampler exceeds 300000000 P³ work units"));
  }
  // The reusable QR factor preserves the likelihood in p dimensions.
  // RSS(b) = RSS(OLS) + ||R b - Q'y||², avoiding cancellation at OLS.
  let qr = qr_decompose_with_response(&design.x, &design.y)?;
  let ols = solve_upper_triangular(&qr.r, &qr.qty)?;
  let minimum = sum(
    design
      .x
      .iter()
      .zip(&design.y)
      .map(|(x, y)| (y - dot(x, &ols)).powi(2)),
  );
  if !minimum.is_finite() || minimum <= 1e-24 * dot(&design.y, &design.y).max(1.) {
    return Err(invalid(
      "Gaussian sampling requires positive residual variation",
    ));
  }
  let blocked = design
    .working
    .iter()
    .all(|prior| matches!(prior, BayesPrior::Normal { .. }));
  let mut samples = Vec::with_capacity(options.chains);
  for chain in 0..options.chains {
    let mut rng = stream(options.seed, chain);
    let mut kept = Vec::with_capacity(options.draws);
    let mut b = ols.clone();
    for (value, prior) in b.iter_mut().zip(&design.working) {
      if let BayesPrior::Uniform { lower, upper } = *prior {
        *value = lower + (upper - lower) * rng.uniform();
      }
    }
    let mut variance = (minimum / (n - p) as f64) * (2. * rng.uniform() - 1.).exp();
    for i in 1..=sweeps {
      if blocked {
        b = normal_block(&qr, &design.working, variance.sqrt(), &mut rng)?;
      } else {
        coordinate_sweep(&qr, &design.working, variance, &mut b, &mut rng)?;
      }
      let rss = minimum
        + sum(
          qr.r
            .iter()
            .zip(&qr.qty)
            .map(|(row, v)| (v - dot(row, &b)).powi(2)),
        );
      // In scaled units a ~ IG(1/2,1), sigma² | a ~ IG(2,4/a).
      // Update each conditional using twice the rate over a chi-square.
      let auxiliary = (2. + 8. / variance) / rng.chi_square(5)?;
      variance = (rss + 8. / auxiliary) / rng.chi_square(n + 4)?;
      if !variance.is_finite() || variance <= 0. || !auxiliary.is_finite() || auxiliary <= 0. {
        return Err(failed("unrepresentable residual variance draw"));
      }
      if i > options.burnin && (i - options.burnin).is_multiple_of(options.thin) {
        kept.push(design.original(&b, Some(variance.sqrt()))?);
      }
    }
    samples.push(kept);
  }
  let sampler = if blocked {
    "gaussian_block_gibbs"
  } else {
    "gaussian_coordinate_gibbs"
  };
  report(problem, options, design, sampler, samples)
}

/// Factor the augmented design, leaving an upper triangular precision
/// factor R*/sigma. A single solve transforms both the conditional mean
/// and a vector of independent standard normal innovations.
fn normal_block(
  qr: &QrDecomposition,
  priors: &[BayesPrior],
  sigma: f64,
  rng: &mut Variates,
) -> Result<Vec<f64>, StatsError> {
  let p = priors.len();
  let (mut x, mut y) = (qr.r.clone(), qr.qty.clone());
  for (j, prior) in priors.iter().enumerate() {
    let BayesPrior::Normal { mean, sd } = *prior else {
      unreachable!("normal block")
    };
    let mut row = vec![0.; p];
    row[j] = sigma / sd;
    y.push(row[j] * mean);
    x.push(row);
  }
  let mut conditional = qr_decompose_with_response(&x, &y)?;
  for value in &mut conditional.qty {
    *value += sigma * rng.normal();
  }
  let b = solve_upper_triangular(&conditional.r, &conditional.qty)?;
  if b.iter().any(|v| !v.is_finite()) {
    return Err(failed("nonfinite Gaussian coefficient draw"));
  }
  Ok(b)
}

fn coordinate_sweep(
  qr: &QrDecomposition,
  priors: &[BayesPrior],
  variance: f64,
  b: &mut [f64],
  rng: &mut Variates,
) -> Result<(), StatsError> {
  for (j, prior) in priors.iter().enumerate() {
    let mut norm = sum(qr.r.iter().take(j + 1).map(|row| row[j] * row[j]));
    let mut score = sum((0..=j).map(|i| {
      let row = &qr.r[i];
      let rest = dot(&row[..j], &b[..j]) + dot(&row[j + 1..], &b[j + 1..]);
      row[j] * (qr.qty[i] - rest)
    }));
    if let BayesPrior::Normal { mean, sd } = *prior {
      let amount = variance / (sd * sd);
      score += amount * mean;
      norm += amount;
    }
    let mean = score / norm;
    let sd = (variance / norm).sqrt();
    if !mean.is_finite() || !sd.is_finite() || sd <= 0. {
      return Err(failed("unrepresentable conditional slope parameters"));
    }
    b[j] = match *prior {
      BayesPrior::Normal { .. } => mean + sd * rng.normal(),
      BayesPrior::Uniform { lower, upper } => {
        let z = truncated_standard((lower - mean) / sd, (upper - mean) / sd, rng)?;
        let value = mean + sd * z;
        if value < lower || value > upper {
          return Err(failed("truncated draw lost precision"));
        }
        value
      }
    };
    if !b[j].is_finite() {
      return Err(failed("nonfinite coefficient draw"));
    }
  }
  Ok(())
}

/// Exact rejection on a bounded interval. Reflect the left tail, then
/// use a uniform envelope for short intervals, an exponential envelope
/// in the right tail and ordinary normal draws across the origin.
fn truncated_standard(lo: f64, hi: f64, rng: &mut Variates) -> Result<f64, StatsError> {
  if !lo.is_finite() || !hi.is_finite() || lo >= hi {
    return Err(failed("invalid standardized truncation bounds"));
  }
  let (a, b, sign) = if hi < 0. {
    (-hi, -lo, -1.)
  } else {
    (lo, hi, 1.)
  };
  let mode = 0_f64.clamp(a, b);
  for _ in 0..512 {
    let z = if (b - a) * (1. + mode) <= 1. {
      let z = a + (b - a) * rng.uniform();
      if rng.uniform().ln() > -0.5 * (z - mode) * (z + mode) {
        continue;
      }
      z
    } else if a > 0. {
      let rate = 0.5 * a + 0.5 * a.hypot(2.);
      let z = a - rng.uniform().ln() / rate;
      if z > b || rng.uniform().ln() > -0.5 * (z - rate).powi(2) {
        continue;
      }
      z
    } else {
      let z = rng.normal();
      if z < a || z > b {
        continue;
      }
      z
    };
    return Ok(sign * z);
  }
  Err(failed("truncated Gaussian rejection limit reached"))
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn bounded_normal_envelopes_behave_in_both_tails_and_narrow_intervals() {
    let mut rng = Variates::new(19);
    // Independent integration of z * dnorm(z) in base R, divided by mass.
    // Six Monte Carlo SEs using R-integrated conditional SDs.
    for (lo, hi, expected, sd) in [
      (-1., 1., 0., 0.539560093754897),
      (3., 6., 3.283096553423296, 0.265618482373305),
      (-6., -3., -3.283096553423296, 0.265618482373305),
      (8., 8.001, 8.000499333292398, 0.000288674667846472),
    ] {
      let mut total = 0.;
      for _ in 0..20_000 {
        let z = truncated_standard(lo, hi, &mut rng).unwrap();
        assert!(lo <= z && z <= hi);
        total += z;
      }
      assert!((total / 20000. - expected).abs() < 6. * sd / 20000_f64.sqrt());
    }
    assert!(truncated_standard(1., 1., &mut rng).is_err());
  }
}
