use std::collections::BTreeMap;
use tabdat_stats::{EstimationProblem, EstimationSample, fit_panel_logit};

fn rows(csv: &str) -> Vec<Vec<f64>> {
  csv
    .lines()
    .skip(1)
    .map(|l| l.split(',').map(|s| s.parse().unwrap()).collect())
    .collect()
}

fn sample(data: &[Vec<f64>]) -> EstimationProblem {
  let n = data.len();
  let keys = data.iter().map(|r| r[0].to_string()).collect();
  let sample =
    EstimationSample::new((0..n).map(|i| i * 2).collect(), 2 * n, n, None, Some(keys)).unwrap();
  EstimationProblem::new(
    "y",
    vec!["x".into(), "w".into()],
    data.iter().map(|r| r[2]).collect(),
    data.iter().map(|r| r[3..].to_vec()).collect(),
  )
  .unwrap()
  .with_intercept(false)
  .with_sample(sample)
}

fn close(x: f64, y: f64) {
  // R CSV has 15 digits. Allow for two independent Newton stopping rules
  // and the normal tail implementation, well below the reported precision.
  assert!((x - y).abs() < 2e-9 * (1. + y.abs()), "{x} != {y}");
}

const INPUT: &str = include_str!("fixtures/panel_logit/inputs.csv");

#[test]
fn exact_survival_and_enumerated_subsets_match_on_interleaved_panel() {
  let data = rows(INPUT);
  let problem = sample(&data);
  let reference = rows(include_str!("fixtures/panel_logit/reference.csv"));
  let predictions = rows(include_str!("fixtures/panel_logit/predictions.csv"));
  let mut totals = BTreeMap::new();
  for row in &data {
    let (n, m) = totals.entry(row[0] as i32).or_insert((0, 0));
    *n += 1;
    *m += row[2] as usize;
  }
  let kept = data
    .iter()
    .enumerate()
    .filter(|(_, r)| {
      let (n, m) = totals[&(r[0] as i32)];
      m > 0 && m < n
    })
    .map(|(i, _)| 2 * i)
    .collect::<Vec<_>>();
  for robust in [false, true] {
    let fit = fit_panel_logit(&problem, "id", "t", robust).unwrap();
    assert_eq!(fit.sample.retained_indices, kept);
    assert_eq!(fit.sample.dropped_observations, 274);
    assert_eq!(fit.all_zero_groups + fit.all_one_groups, 14);
    assert!(fit.max_abs_scaled_newton_step <= 1e-10 && fit.max_abs_scaled_score <= 1e-10);
    close(
      fit.covariance_multiplier,
      if robust { 40. / 39. } else { 1. },
    );
    let mut actual = vec![
      fit.complete_observations as f64,
      fit.observation_count as f64,
      fit.complete_groups as f64,
      fit.group_count as f64,
      fit.event_count as f64,
      fit.log_likelihood,
      fit.null_log_likelihood,
    ];
    for c in &fit.coefficients {
      actual.extend([
        c.value,
        c.standard_error,
        c.statistic.unwrap(),
        c.p_value.unwrap(),
        c.confidence_lower.unwrap(),
        c.confidence_upper.unwrap(),
      ]);
    }
    actual.extend(fit.covariance_matrix.iter().flatten());
    assert_eq!(actual.len(), reference.len());
    for (value, r) in actual.into_iter().zip(&reference) {
      close(value, r[usize::from(robust)]);
    }
    let pr = fit.probabilities(&problem).unwrap();
    assert_eq!(pr.len(), predictions.len());
    for (i, r) in predictions.iter().enumerate() {
      close(fit.index(&problem.design_matrix[i]).unwrap(), r[0]);
      close(pr[i], r[1]);
      close(problem.response[i] - pr[i], r[2]);
      if r[1] == 0. || r[1] == 1. {
        assert_eq!(pr[i], r[1]);
      }
    }
  }
}

#[test]
fn reordering_unit_offsets_rescaling_and_complement_preserve_likelihood() {
  let mut data = rows(INPUT);
  let base = sample(&data);
  let a = fit_panel_logit(&base, "id", "t", true).unwrap();
  data.reverse();
  for r in &mut data {
    r[2] = 1. - r[2];
    r[3] = (r[3] + r[0] * 17.) * 1e-9;
    r[4] *= 1e8;
  }
  let changed = sample(&data);
  let b = fit_panel_logit(&changed, "id", "t", true).unwrap();
  close(a.log_likelihood, b.log_likelihood);
  for (i, factor) in [1e-9, 1e8].into_iter().enumerate() {
    close(a.coefficients[i].value, -factor * b.coefficients[i].value);
    close(
      a.coefficients[i].standard_error,
      factor * b.coefficients[i].standard_error,
    );
  }
  for (p, q) in a
    .probabilities(&base)
    .unwrap()
    .iter()
    .zip(b.probabilities(&changed).unwrap().into_iter().rev())
  {
    close(p + q, 1.);
  }
}

fn pairs() -> EstimationProblem {
  let sample = EstimationSample::new(
    (0..6).collect(),
    6,
    0,
    None,
    Some(["a", "b", "c", "a", "b", "c"].map(String::from).to_vec()),
  )
  .unwrap();
  EstimationProblem::new(
    "y",
    vec!["x".into()],
    vec![0., 0., 1., 1., 1., 0.],
    vec![vec![0.], vec![0.], vec![0.], vec![1.], vec![1.], vec![1.]],
  )
  .unwrap()
  .with_intercept(false)
  .with_sample(sample)
}

#[test]
fn analytic_matched_pairs_and_tiny_inclusion_tails() {
  let mut problem = pairs();
  let fit = fit_panel_logit(&problem, "id", "t", false).unwrap();
  close(fit.coefficients[0].value, 2.0_f64.ln());
  close(fit.covariance_matrix[0][0], 1.5);
  problem.design_matrix[3][0] = 80.;
  let probabilities = fit.probabilities(&problem).unwrap();
  close(probabilities[0] * 2.0_f64.powi(80), 1.);
  close(probabilities[1], 1. / 3.);
  assert!(fit.index(&[]).is_err());
  problem.predictor_names[0] = "other".into();
  assert!(fit.probabilities(&problem).is_err());
}

#[test]
fn separation_rank_and_invalid_samples_are_rejected() {
  let fails = |p: &EstimationProblem| assert!(fit_panel_logit(p, "id", "t", false).is_err());
  let mut p = pairs();
  p.response = vec![0., 0., 0., 1., 1., 1.];
  fails(&p);
  p.design_matrix[5][0] = 0.;
  fails(&p);
  p.response.fill(1.);
  fails(&p);
  let mut p = pairs();
  p.design_matrix.fill(vec![5.]);
  fails(&p);
  let mut p = sample(&rows(INPUT));
  for row in &mut p.design_matrix {
    row[1] = row[0] * 3.;
  }
  fails(&p);
  let mut p = pairs();
  p.sample.as_mut().unwrap().retained_indices[0] = 5;
  fails(&p);
  p.sample = None;
  fails(&p);
  fails(&pairs().with_weights(vec![1.; 6]));
  fails(&pairs().with_intercept(true));
  let mut p = pairs();
  p.response[0] = 0.5;
  fails(&p);
  let mut p = pairs();
  p.sample
    .as_mut()
    .unwrap()
    .cluster_groups
    .as_mut()
    .unwrap()
    .fill("same".into());
  assert!(fit_panel_logit(&p, "id", "t", true).is_err());
}

#[test]
fn reject_excessive_recursion_before_allocation() {
  let n = 5000;
  let sample =
    EstimationSample::new((0..n).collect(), n, 0, None, Some(vec!["single".into(); n])).unwrap();
  let p = EstimationProblem::new(
    "y",
    vec!["x".into()],
    (0..n).map(|i| (i % 2) as f64).collect(),
    vec![vec![0.]; n],
  )
  .unwrap()
  .with_intercept(false)
  .with_sample(sample);
  assert!(
    fit_panel_logit(&p, "id", "t", false)
      .unwrap_err()
      .to_string()
      .contains("work limit")
  );
}

#[test]
fn extreme_predictions_keep_contrasts_among_the_competing_rows() {
  let mut p = pairs();
  let fit = fit_panel_logit(&p, "id", "t", false).unwrap();
  p.sample
    .as_mut()
    .unwrap()
    .cluster_groups
    .as_mut()
    .unwrap()
    .fill("all".into());
  p.design_matrix = vec![
    vec![-1e25],
    vec![1e25],
    vec![0.],
    vec![1.],
    vec![-1e24],
    vec![-1e23],
  ];
  p.response = vec![0., 1., 0., 1., 0., 0.];
  let probabilities = fit.probabilities(&p).unwrap();
  for (value, expected) in probabilities.iter().zip([0., 1., 1. / 3., 2. / 3., 0., 0.]) {
    close(*value, expected);
  }
  p.response = vec![1.; 6];
  p.design_matrix[0][0] = f64::MAX;
  p.design_matrix[1][0] = -f64::MAX;
  assert_eq!(fit.probabilities(&p).unwrap(), p.response);
}
