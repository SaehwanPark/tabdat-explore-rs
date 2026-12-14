//! Whole-row IID resampling for descriptive matching comparisons.
//! Nearest, radius and kernel share one assignment refit in each draw.
//! Stratification carries the original score and final block ID on each copy.
use super::{MatchMethod, Matching, finite, invalid, match_with_grid, moments};
use crate::bootstrap::{BOOTSTRAP_RNG, draw_index, percentile};
use crate::propensity::{Balance, partition};
use crate::{EstimationProblem, StatsError, fit_binary_logit};
use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};

pub const MAX_ROWS: usize = 20_000;
pub const MAX_PREDICTORS: usize = 16;
const MAX_CANDIDATES: u64 = 3_000_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BootstrapPlan {
  pub methods: Vec<MatchMethod>,
  pub common_support: bool,
  pub replications: usize,
  pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchingBootstrap {
  pub seed: u64,
  pub rng: String,
  pub replications: usize,
  pub common_support: bool,
  pub original_logit: Assignment,
  pub original_scores: Vec<f64>,
  pub original_blocks: Option<Vec<usize>>,
  pub comparisons: Vec<Comparison>,
  pub draws: Vec<Draw>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
  /// Intercept first, followed by the requested predictor order.
  pub coefficients: Vec<f64>,
  pub log_likelihood: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
  pub method: MatchMethod,
  pub fixed_scores_and_blocks: bool,
  pub original: Measurement,
  pub equal_treated: Spread,
  pub pair_frequency: Option<Spread>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draw {
  /// Zero-based complete-case indices in draw order, including repeats.
  pub indices: Vec<usize>,
  pub refitted_logit: Option<Assignment>,
  /// Aligned with comparisons, in method order.
  pub measurements: Vec<Measurement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
  pub selected_treated: usize,
  pub selected_controls: usize,
  pub matched_treated: usize,
  pub matched_controls: usize,
  pub pairs: usize,
  pub equal_treated: f64,
  pub pair_frequency: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spread {
  pub mean: f64,
  pub bias: f64,
  pub sample_sd: f64,
  pub original_over_sd: Option<f64>,
  pub p025: f64,
  pub p975: f64,
}

impl From<Matching> for Measurement {
  fn from(m: Matching) -> Self {
    Self {
      selected_treated: m.selected_treated,
      selected_controls: m.selected_controls,
      matched_treated: m.matched_treated,
      matched_controls: m.matched_controls,
      pairs: m.pairs,
      equal_treated: m.equal_treated.difference,
      pair_frequency: m.pair_frequency.map(|c| c.difference),
    }
  }
}

fn spread(original: f64, mut values: Vec<f64>) -> Result<Spread, StatsError> {
  let indices = (0..values.len()).collect::<Vec<_>>();
  let (mean, sd) = moments(&indices, &values)?;
  let sd = sd.expect("at least two draws");
  values.sort_by(f64::total_cmp);
  if sd == 0. && values.first() != values.last() {
    return Err(invalid("replication spread underflow, rescale the outcome"));
  }
  Ok(Spread {
    mean,
    bias: finite(mean - original)?,
    sample_sd: sd,
    original_over_sd: (sd > 0.).then(|| finite(original / sd)).transpose()?,
    p025: finite(percentile(&values, 0.025))?,
    p975: finite(percentile(&values, 0.975))?,
  })
}

fn fit(
  treated: &[bool],
  columns: &[Vec<f64>],
  indices: &[usize],
) -> Result<(Assignment, Vec<f64>), StatsError> {
  let x = indices
    .iter()
    .map(|&i| columns.iter().map(|c| c[i]).collect())
    .collect();
  let y = treated.iter().copied().map(f64::from).collect();
  let names = (0..columns.len()).map(|j| format!("x{j}")).collect();
  let problem = EstimationProblem::new("treated", names, y, x)?.with_intercept(true);
  let model = fit_binary_logit(&problem)?;
  Ok((
    Assignment {
      coefficients: model.coefficients.iter().map(|c| c.value).collect(),
      log_likelihood: model.log_likelihood,
      iterations: model.iterations,
      max_abs_scaled_score: model.max_abs_scaled_score,
      max_abs_scaled_newton_step: model.max_abs_scaled_newton_step,
    },
    model.fitted_probabilities,
  ))
}

impl BootstrapPlan {
  fn validate(&self, n: usize, k: usize) -> Result<(), StatsError> {
    if !(2..=500).contains(&self.replications) || !(1..=8).contains(&self.methods.len()) {
      return Err(invalid("requires 2..500 replications and 1..8 methods"));
    }
    if !(1..=MAX_PREDICTORS).contains(&k) || n == 0 || n > MAX_ROWS {
      return Err(invalid("requires 1..16 predictors and 1..20000 rows"));
    }
    let rows = n as u64 * (self.replications + 1) as u64;
    if rows > 4_000_000 || rows * (k + 1).pow(2) as u64 > 1_000_000_000 {
      return Err(invalid(
        "exceeds 4000000 sampled rows or 1000000000 logit work units including original",
      ));
    }
    let mut radii = 0;
    for (i, m) in self.methods.iter().enumerate() {
      if matches!(
        m,
        MatchMethod::NearestFirst | MatchMethod::RadiusWithNearestFallback { .. }
      ) {
        return Err(invalid(
          "this matching rule requires psmatch with supplied scores",
        ));
      }
      let radius = matches!(m, MatchMethod::Radius { .. });
      radii += usize::from(radius);
      if radii > 5
        || self.methods[..i].iter().any(|prev| {
          m == prev || (!radius && std::mem::discriminant(prev) == std::mem::discriminant(m))
        })
      {
        return Err(invalid(
          "choose each method once and at most five distinct radii",
        ));
      }
    }
    Ok(())
  }
}

fn account_pairs(t: &[bool], count: usize, budget: &mut u64) -> Result<(), StatsError> {
  let nt = t.iter().filter(|&&x| x).count();
  let cost = (nt as u64) * (t.len() - nt) as u64 * count as u64;
  *budget = budget
    .checked_sub(cost)
    .ok_or_else(|| invalid("exceeds 3000000000 pre-support pairs across methods and samples"))?;
  Ok(())
}

fn gather<T: Copy>(values: &[T], indices: &[usize]) -> Vec<T> {
  indices.iter().map(|&i| values[i]).collect()
}

struct FixedStrata<'a> {
  grid: &'a Balance,
  scores: &'a [f64],
}

impl FixedStrata<'_> {
  fn on_draw(&self, indices: &[usize]) -> (Vec<f64>, Balance) {
    // Only the partition geometry and the original ID on each copy are
    // retained. Counts, arm summaries and eligibility are rebuilt in matching.
    let mut grid = self.grid.clone();
    grid.block_by_observation = gather(&self.grid.block_by_observation, indices);
    (gather(self.scores, indices), grid)
  }
}

fn measure(
  t: &[bool],
  y: &[f64],
  methods: &[MatchMethod],
  common_support: bool,
  refitted: Option<&[f64]>,
  mut fixed: Option<(Vec<f64>, Balance)>,
) -> Result<Vec<Measurement>, StatsError> {
  let mut measurements = Vec::with_capacity(methods.len());
  for &method in methods {
    let m = if matches!(method, MatchMethod::Strata { .. }) {
      let (scores, grid) = fixed.take().expect("one full-sample partition");
      match_with_grid(t, &scores, y, method, common_support, Some(grid))
    } else {
      match_with_grid(
        t,
        refitted.expect("refit for non-strata methods"),
        y,
        method,
        common_support,
        None,
      )
    };
    measurements.push(m.map_err(|e| invalid(&format!("{method:?}: {e}")))?.into());
  }
  Ok(measurements)
}

/// Compare original and IID pairs-resampled descriptive matching contrasts.
/// The columns are predictor-major. A failure aborts the entire report.
pub fn bootstrap_matching(
  treated: &[bool],
  outcomes: &[f64],
  columns: &[Vec<f64>],
  plan: &BootstrapPlan,
) -> Result<MatchingBootstrap, StatsError> {
  let n = treated.len();
  plan.validate(n, columns.len())?;
  if outcomes.len() != n
    || columns.iter().any(|c| c.len() != n)
    || outcomes
      .iter()
      .chain(columns.iter().flatten())
      .any(|x| !x.is_finite())
  {
    return Err(invalid("expected aligned finite outcomes and predictors"));
  }
  let mut budget = MAX_CANDIDATES;
  account_pairs(treated, plan.methods.len(), &mut budget)?;
  let full = (0..n).collect::<Vec<_>>();
  let (original_logit, original_scores) = fit(treated, columns, &full)?;
  let mut grid = None;
  let mut refit = false;
  for &m in &plan.methods {
    if let MatchMethod::Strata {
      initial_blocks,
      alpha,
    } = m
    {
      grid = Some(partition(
        treated,
        &original_scores,
        &[],
        initial_blocks,
        alpha,
        false,
      )?);
    } else {
      refit = true;
    }
  }
  let fixed = grid.as_ref().map(|grid| FixedStrata {
    grid,
    scores: &original_scores,
  });
  let original_blocks = grid.as_ref().map(|g| {
    g.block_by_observation
      .iter()
      .map(|id| id.expect("full sample"))
      .collect()
  });
  let observed = measure(
    treated,
    outcomes,
    &plan.methods,
    plan.common_support,
    Some(&original_scores),
    fixed.as_ref().map(|f| f.on_draw(&full)),
  )?;
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(plan.seed);
  let mut draws = Vec::with_capacity(plan.replications);
  for b in 1..=plan.replications {
    let indices = (0..n).map(|_| draw_index(&mut rng, n)).collect::<Vec<_>>();
    let t = gather(treated, &indices);
    let y = gather(outcomes, &indices);
    let failure = |e: StatsError| invalid(&format!("replication {b}: {e}"));
    account_pairs(&t, plan.methods.len(), &mut budget).map_err(failure)?;
    let estimate = refit
      .then(|| fit(&t, columns, &indices))
      .transpose()
      .map_err(failure)?;
    let measurements = measure(
      &t,
      &y,
      &plan.methods,
      plan.common_support,
      estimate.as_ref().map(|(_, p)| p.as_slice()),
      fixed.as_ref().map(|f| f.on_draw(&indices)),
    )
    .map_err(failure)?;
    draws.push(Draw {
      indices,
      refitted_logit: estimate.map(|(logit, _)| logit),
      measurements,
    });
  }
  let mut comparisons = Vec::new();
  for (j, original) in observed.into_iter().enumerate() {
    let method = plan.methods[j];
    let measurements = draws.iter().map(|d| &d.measurements[j]);
    let equal_treated = spread(
      original.equal_treated,
      measurements.clone().map(|m| m.equal_treated).collect(),
    )?;
    let pair_frequency = original
      .pair_frequency
      .map(|obs| {
        spread(
          obs,
          measurements
            .map(|m| m.pair_frequency.expect("radius"))
            .collect(),
        )
      })
      .transpose()?;
    comparisons.push(Comparison {
      method,
      fixed_scores_and_blocks: matches!(method, MatchMethod::Strata { .. }),
      original,
      equal_treated,
      pair_frequency,
    });
  }
  Ok(MatchingBootstrap {
    seed: plan.seed,
    rng: BOOTSTRAP_RNG.into(),
    replications: plan.replications,
    common_support: plan.common_support,
    original_logit,
    original_scores,
    original_blocks,
    comparisons,
    draws,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use MatchMethod::*;

  const FIXED: MatchMethod = Strata {
    initial_blocks: 2,
    alpha: 0.005,
  };

  fn run(
    n: usize,
    methods: Vec<MatchMethod>,
    seed: u64,
    replications: usize,
  ) -> Result<MatchingBootstrap, StatsError> {
    let x: Vec<_> = (0..n).map(|i| (2 * i / n) as f64).collect();
    let t: Vec<_> = (0..n)
      .map(|i| i % (n / 2) < n / 8 + (n / 4) * (2 * i / n))
      .collect();
    let y: Vec<_> = (0..n)
      .map(|i| (i % 7) as f64 + 6. * x[i] + f64::from(t[i]) * (5. + 3. * x[i]))
      .collect();
    bootstrap_matching(
      &t,
      &y,
      &[x],
      &BootstrapPlan {
        methods,
        common_support: true,
        replications,
        seed,
      },
    )
  }

  fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} vs {b}");
  }

  #[test]
  fn shares_draws_and_matches_two_binomial_groups() {
    // Independent group proportions give the exact MLE. Draw 2 has
    // 4/29 and 26/35 treated, so only same-group links survive radius .58.
    let r = Radius { radius: 0.58 };
    let k = Kernel { bandwidth: 0.3 };
    let all = run(64, vec![Nearest, r, k, FIXED], 42, 6).unwrap();
    close(all.original_logit.coefficients[0], -3_f64.ln());
    close(all.original_logit.coefficients[1], 9_f64.ln());
    close(all.comparisons[0].original.equal_treated, 7.65625);
    close(all.comparisons[2].original.equal_treated, 9.391412268404618);
    assert_eq!(all.comparisons[1].original.pairs, 1024);
    assert_eq!(&all.draws[0].indices[..6], &[31, 17, 12, 56, 51, 61]);
    let d = &all.draws[1];
    let b = &d.refitted_logit.as_ref().unwrap().coefficients;
    close(b[0], (4_f64 / 25.).ln());
    close(b[1], (26_f64 / 9.).ln() - b[0]);
    assert_eq!(d.measurements[1].pairs, 334);
    assert_eq!(d.measurements[1].selected_treated, 30);
    close(d.measurements[1].equal_treated, 8.477037037037036);
    close(d.measurements[1].pair_frequency.unwrap(), 9.126546906187624);
    close(d.measurements[2].equal_treated, 9.357645518459258);
    let s = all.comparisons[1].pair_frequency.as_ref().unwrap();
    close(s.mean, 10.138409013973757);
    close(s.bias, s.mean - 10.53125);
    close(s.sample_sd, 1.3039604333347299);
    close(s.p025, 8.519866946269406);
    close(s.p975, 11.607537972085385);
    close(s.original_over_sd.unwrap(), 8.076357020333456);
    for (j, &m) in [Nearest, r, k, FIXED].iter().enumerate() {
      let single = run(64, vec![m], 42, 6).unwrap();
      assert_eq!(single.comparisons[0], all.comparisons[j]);
      for (a, b) in all.draws.iter().zip(&single.draws) {
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.measurements[j], b.measurements[0]);
        assert_eq!(b.refitted_logit.is_none(), m == FIXED);
      }
    }
  }

  #[test]
  fn fixed_grid_reselects_support_without_requiring_an_identified_refit() {
    let a = run(8, vec![FIXED], 0, 2).unwrap();
    assert_eq!(a.original_blocks.unwrap(), [1, 1, 1, 1, 2, 2, 2, 2]);
    assert_eq!(a.draws[0].indices, [7, 7, 4, 2, 2, 2, 6, 1]);
    let m = &a.draws[0].measurements[0];
    assert_eq!(
      (m.selected_treated, m.selected_controls, m.pairs),
      (2, 2, 4)
    );
    assert_eq!(a.draws[1].measurements[0].selected_controls, 4);
    let e = run(8, vec![FIXED, Nearest], 0, 2).unwrap_err().to_string();
    assert!(e.contains("replication 1:"), "{e}");
    let e = run(8, vec![Nearest], 1, 2).unwrap_err().to_string();
    assert!(e.contains("replication 2:"), "{e}");
  }

  #[test]
  fn refuses_invalid_designs_and_fails_before_unbounded_draws() {
    assert!(run(64, vec![], 0, 2).is_err());
    assert!(
      run(
        64,
        vec![MatchMethod::RadiusWithNearestFallback {
          radius: 0.1,
          ties: super::super::NearestTies::All
        }],
        0,
        2
      )
      .unwrap_err()
      .to_string()
      .contains("requires psmatch")
    );
    assert!(run(64, vec![MatchMethod::NearestFirst], 0, 2).is_err());
    assert!(run(64, vec![FIXED, FIXED], 0, 2).is_err());
    assert!(run(64, vec![Radius { radius: 0.2 }; 2], 0, 2).is_err());
    assert!(run(64, vec![Kernel { bandwidth: 0. }], 0, 2).is_err());
    assert!(run(64, vec![Nearest], 0, 501).is_err());
    let p = BootstrapPlan {
      methods: vec![Nearest],
      seed: 42,
      replications: 200,
      common_support: false,
    };
    assert!(p.validate(20000, 1).is_err());
    assert!(p.validate(19000, 16).is_err());
    assert!(p.validate(16177, 14).is_ok());
    let mut budget = 3;
    assert!(account_pairs(&[true, true, false, false], 1, &mut budget).is_err());
    assert!(bootstrap_matching(&[true, false], &[1., 0.], &[vec![0.]], &p).is_err());
    assert!(bootstrap_matching(&[true, false], &[1., f64::NAN], &[vec![1., 0.]], &p).is_err());
    assert_eq!(spread(5., vec![3., 3.]).unwrap().original_over_sd, None);
  }
}
