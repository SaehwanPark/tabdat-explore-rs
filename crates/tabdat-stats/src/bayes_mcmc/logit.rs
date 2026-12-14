use super::*;
use crate::nb2::softplus;

/// A random left/right split is essential when stepping out is bounded.
/// Neal (2003), Slice Sampling, figures 3 and 5.
const STEPS: usize = 64;
const MAX_SHRINK: usize = 512;
const LOGIT_WORK: u64 = 400_000_000;

struct Conditional<'a> {
  /// Row pairs give the signed logit as offset + coefficient * direction.
  rows: &'a [(f64, f64)],
  prior: BayesPrior,
  remaining: &'a mut u64,
}

impl Conditional<'_> {
  fn log_density(&mut self, value: f64) -> Result<f64, StatsError> {
    if !value.is_finite() {
      return Err(failed("nonfinite slice proposal"));
    }
    let penalty = match self.prior {
      BayesPrior::Normal { mean, sd } => 0.5 * ((value - mean) / sd).powi(2),
      BayesPrior::Uniform { lower, upper } => {
        if value < lower || value > upper {
          return Ok(f64::NEG_INFINITY);
        }
        0.
      }
    };
    *self.remaining = self
      .remaining
      .checked_sub(self.rows.len() as u64)
      .ok_or_else(|| failed("logit sampler exhausted its likelihood evaluation budget"))?;
    let cost = penalty
      + sum(self.rows.iter().map(|&(offset, x)| {
        let signed = offset + value * x;
        if signed.is_finite() {
          softplus(signed)
        } else {
          f64::NAN
        }
      }));
    if !cost.is_finite() {
      return Err(failed("nonfinite logit posterior density"));
    }
    Ok(-cost)
  }

  fn draw(&mut self, current: f64, width: f64, rng: &mut Variates) -> Result<f64, StatsError> {
    let logp = self.log_density(current)?;
    let level = logp + rng.uniform().ln();
    if !level.is_finite() || level >= logp {
      return Err(failed("logit slice height lost precision"));
    }
    let mut lower = current - width * rng.uniform();
    let mut upper = lower + width;
    let left = (STEPS as f64 * rng.uniform()) as usize;
    for _ in 0..left {
      if self.log_density(lower)? <= level {
        break;
      }
      lower -= width;
    }
    for _ in 0..(STEPS - 1 - left) {
      if self.log_density(upper)? <= level {
        break;
      }
      upper += width;
    }
    // Rejected proposals shrink the interval toward the original point.
    // At a hard prior boundary out-of-support proposals have zero density.
    for _ in 0..MAX_SHRINK {
      if !(lower <= current && current <= upper && lower < upper) {
        return Err(failed("logit slice bracket lost precision"));
      }
      let v = lower + (upper - lower) * rng.uniform();
      if self.log_density(v)? >= level {
        return Ok(v);
      }
      if v < current {
        lower = v;
      } else {
        upper = v;
      }
    }
    Err(failed("logit slice shrinkage limit reached"))
  }
}

fn width(design: &Design, j: usize) -> Result<f64, StatsError> {
  // Twice the conditional SD at the maximum logit curvature p(1-p)=1/4.
  // These widths depend only on the design and prior, never on chain history.
  let norm = sum(design.x.iter().map(|row| row[j] * row[j])).sqrt();
  let width = match design.working[j] {
    BayesPrior::Normal { sd, .. } => 4. / norm.hypot(2. / sd),
    BayesPrior::Uniform { lower, upper } => (4. / norm).min(upper - lower),
  };
  if !width.is_finite() || width <= 0. {
    return Err(invalid("unrepresentable slice width"));
  }
  Ok(width)
}

/// Bernoulli logit with proper independent normal or uniform priors.
/// The conditional updates include no asymptotic normal approximation.
pub fn fit_bayes_logit(
  problem: &EstimationProblem,
  options: &BayesMcmcOptions,
) -> Result<BayesMcmcResult, StatsError> {
  let mut design = Design::new(problem, options, false)?;
  let p = design.working.len();
  let sweeps = options.sweeps(p)?;
  let n = design.y.len();
  let updates = (sweeps * options.chains) as u64 * n as u64 * p as u64;
  if updates > 40_000_000 || updates * p as u64 > LOGIT_WORK {
    return Err(invalid("logit sampler exceeds the design work limit"));
  }
  for (row, &y) in design.x.iter_mut().zip(&design.y) {
    if y == 1. {
      // With this sign the negative log likelihood is softplus(X b)
      // for each row, avoiding cancellation at fitted probabilities near 1.
      for x in row {
        *x = -*x;
      }
    } else if y != 0. {
      return Err(invalid("logit requires binary responses coded as 0 or 1"));
    }
  }
  let widths = (0..p)
    .map(|j| width(&design, j))
    .collect::<Result<Vec<_>, _>>()?;
  let mut remaining = LOGIT_WORK;
  let mut rows = Vec::with_capacity(n);
  let mut samples = Vec::with_capacity(options.chains);
  for chain in 0..options.chains {
    let mut rng = stream(options.seed, chain);
    let mut b = design
      .working
      .iter()
      .map(|prior| match *prior {
        BayesPrior::Normal { mean, sd } => mean + sd * rng.normal(),
        BayesPrior::Uniform { lower, upper } => lower + (upper - lower) * rng.uniform(),
      })
      .collect::<Vec<_>>();
    let mut draws = Vec::with_capacity(options.draws);
    for i in 1..=sweeps {
      for (j, &w) in widths.iter().enumerate() {
        // Recompute offsets from the other coordinates to avoid drift
        // from incrementally updating an index over many sweeps.
        rows.clear();
        rows.extend(design.x.iter().map(|row| {
          let other = dot(&row[..j], &b[..j]) + dot(&row[j + 1..], &b[j + 1..]);
          (other, row[j])
        }));
        let mut conditional = Conditional {
          rows: &rows,
          prior: design.working[j],
          remaining: &mut remaining,
        };
        b[j] = conditional.draw(b[j], w, &mut rng)?;
      }
      if i > options.burnin && (i - options.burnin).is_multiple_of(options.thin) {
        draws.push(design.original(&b, None)?);
      }
    }
    samples.push(draws);
  }
  report(problem, options, design, "bernoulli_logit_slice", samples)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn capped_brackets_preserve_uniform_mass_and_detailed_balance() {
    // A flat conditional 4 times as wide as the largest bracket forces
    // capped stepping out. Each trial starts independently at stationarity.
    // Equal-width bins have equal mass and each ordered pair of bins has
    // equal forward and reverse transition probability (Neal 2003, Fig. 3).
    let mut rng = Variates::new(987);
    let mut remaining = 10_000_000;
    let mut conditional = Conditional {
      prior: BayesPrior::Uniform {
        lower: 0.,
        upper: 256.,
      },
      rows: &[(0., 0.)],
      remaining: &mut remaining,
    };
    let mut transitions = [[0_u32; 16]; 16];
    let mut mass = [0_u32; 16];
    for _ in 0..65_536 {
      let old = 256. * rng.uniform();
      let new = conditional.draw(old, 1., &mut rng).unwrap();
      assert!((0.0..256.).contains(&new) && (old - new).abs() <= 64.);
      let i = (old / 16.) as usize;
      let j = (new / 16.) as usize;
      transitions[i][j] += 1;
      mass[j] += 1;
    }
    for (i, &count) in mass.iter().enumerate() {
      let se = (4096_f64 * 15. / 16.).sqrt();
      assert!((f64::from(count) - 4096.).abs() < 6. * se, "bin {i}");
      for (j, row) in transitions.iter().enumerate().take(i) {
        let a = transitions[i][j];
        let b = row[i];
        // Conditional on the pair total, direction is a fair coin.
        assert!(
          f64::from(a.abs_diff(b)) <= 6. * f64::from(a + b).sqrt(),
          "{i} {j}"
        );
      }
    }
  }

  #[test]
  fn slice_log_density_preserves_both_tails_support_and_work_limits() {
    let mut work = 3;
    let pairs = [(-1000., -1.), (1000., 1.), (0., 1.)];
    let mut target = Conditional {
      rows: &pairs,
      prior: BayesPrior::Uniform {
        lower: -1.,
        upper: 1.,
      },
      remaining: &mut work,
    };
    assert_eq!(target.log_density(2.).unwrap(), f64::NEG_INFINITY);
    assert_eq!(target.log_density(0.).unwrap(), -1000. - 2_f64.ln());
    assert!(target.log_density(0.).is_err());
    assert_eq!(work, 0);
  }
}
