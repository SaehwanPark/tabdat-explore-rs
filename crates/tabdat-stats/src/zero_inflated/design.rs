use super::*;
use crate::matrix::qr_decompose_with_response;
use std::collections::BTreeSet;

pub(super) struct Design {
  pub rows: Vec<Vec<f64>>,
  pub y: Vec<usize>,
  pub factorial: Vec<f64>,
  pub intercept: bool,
  pub nb: bool,
  pub hurdle: bool,
  // [0, k) is the count equation, [k, end) is the logit gate, followed
  // by a single unit loading for log alpha in NB2.
  pub k: usize,
  pub end: usize,
  pub axes: Vec<usize>,
  pub transform: Vec<Vec<f64>>,
}

impl Design {
  pub(super) fn new(
    problem: &EstimationProblem,
    split: usize,
    law: ZeroInflatedLaw,
    hurdle: bool,
  ) -> Result<Self, StatsError> {
    problem.validate()?;
    let n = problem.observation_count();
    let names = &problem.predictor_names;
    let intercept = problem.include_intercept;
    let c = usize::from(intercept);
    let nb = law == ZeroInflatedLaw::Nb2;
    let end = names.len() + 2 * c;
    let p = end + usize::from(nb);
    if split == 0 || split >= names.len() {
      return Err(invalid("both equations require predictors"));
    }
    let k = split + c;
    if p > 40 || n <= p || n > 100_000 || n * p * p > 25_000_000 {
      return Err(invalid("requires N>P, N<=100000, P<=40 and N*P²<=25000000"));
    }
    if problem.weights.is_some() || problem.sample.as_ref().is_some_and(|s| s.weights.is_some()) {
      return Err(invalid("weights are unsupported"));
    }
    for block in [&names[..split], &names[split..]] {
      if block.iter().collect::<BTreeSet<_>>().len() != block.len()
        || (intercept && block.contains(&problem.intercept_name))
      {
        return Err(invalid("duplicate parameter name within an equation"));
      }
    }
    let mut y = Vec::with_capacity(n);
    for &v in &problem.response {
      if !(0.0..=MAX_NB2_COUNT).contains(&v) || v.fract() != 0.0 {
        return Err(invalid("counts must be exact integers in 0..100000"));
      }
      y.push(v as usize);
    }
    if !y.contains(&0) || y.iter().all(|&v| v == 0) {
      return Err(invalid("requires zero and positive counts"));
    }
    if hurdle && y.iter().all(|&v| v <= 1) {
      return Err(invalid("hurdle model requires positive counts above one"));
    }
    let mut factorial = vec![0.0; *y.iter().max().unwrap() + 1];
    let (mut log, mut correction) = (0.0, 0.0);
    for (i, value) in factorial.iter_mut().enumerate().skip(1) {
      add_compensated(&mut log, &mut correction, (i as f64).ln());
      *value = log;
    }
    let mut rows: Vec<Vec<f64>> = problem
      .design_matrix
      .iter()
      .map(|row| {
        let mut x = Vec::with_capacity(p);
        x.extend(intercept.then_some(1.0));
        x.extend_from_slice(&row[..split]);
        x.extend(intercept.then_some(1.0));
        x.extend_from_slice(&row[split..]);
        x.extend(nb.then_some(1.0));
        x
      })
      .collect();
    // Scale each equation separately. The same regressor can legitimately
    // enter both. Transform the entire covariance back, including cross terms.
    let mut transform = vec![vec![0.0; p]; p];
    for (start, stop) in [(0, k), (k, end)] {
      // The truncated regression is identified from positive responses
      // only. Zero rows must not set its numerical scale or establish rank.
      let indices = (0..n)
        .filter(|&i| !hurdle || start != 0 || y[i] != 0)
        .collect::<Vec<_>>();
      let size = indices.len() as f64;
      if indices.len() < stop - start {
        return Err(invalid("too few observations in a count equation"));
      }

      if intercept {
        transform[start][start] = 1.0;
      }
      for j in start + c..stop {
        let center = if intercept {
          sum(indices.iter().map(|&i| rows[i][j] / size))
        } else {
          0.0
        };
        let max = indices
          .iter()
          .map(|&i| (rows[i][j] - center).abs())
          .fold(0.0, f64::max);
        if max == 0.0 || !max.is_finite() {
          return Err(invalid("rank-deficient or unrepresentable equation"));
        }
        let scale = max
          * (sum(
            indices
              .iter()
              .map(|&i| ((rows[i][j] - center) / max).powi(2)),
          ) / size)
            .sqrt();
        if scale <= 0.0 || !scale.recip().is_finite() || !scale.is_finite() {
          return Err(invalid("invalid equation scale"));
        }
        for row in &mut rows {
          row[j] = (row[j] - center) / scale;
        }
        transform[j][j] = scale.recip();
        if intercept {
          transform[start][j] = -center / scale;
        }
      }
      let matrix = indices
        .iter()
        .map(|&i| rows[i][start..stop].to_vec())
        .collect::<Vec<_>>();
      let response = indices
        .iter()
        .map(|&i| problem.response[i])
        .collect::<Vec<_>>();
      qr_decompose_with_response(&matrix, &response)
        .map_err(|_| invalid("each equation requires a full-rank design"))?;
    }
    if nb {
      transform[end][end] = 1.0;
    }
    let axes = (0..p)
      .map(|j| usize::from(j >= k) + usize::from(j >= end))
      .collect();
    Ok(Self {
      rows,
      y,
      factorial,
      intercept,
      nb,
      hurdle,
      k,
      end,
      axes,
      transform,
    })
  }

  pub(super) fn indexes(&self, row: &[f64], b: &[f64]) -> (f64, f64) {
    (
      dot(&row[..self.k], &b[..self.k]),
      dot(&row[self.k..self.end], &b[self.k..self.end]),
    )
  }

  pub(super) fn null_likelihood(&self) -> Option<f64> {
    if !self.intercept {
      return None;
    }
    let axes = if self.nb { vec![0, 1, 2] } else { vec![0, 1] };
    let null = Design {
      y: self.y.clone(),
      factorial: self.factorial.clone(),
      intercept: true,
      nb: self.nb,
      hurdle: self.hurdle,
      k: 1,
      end: 2,
      rows: vec![vec![1.0; axes.len()]; self.y.len()],
      axes,
      transform: Vec::new(),
    };
    null.maximize().map(|fit| fit.ll)
  }
}
