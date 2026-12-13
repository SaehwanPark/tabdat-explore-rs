use tabdat_stats::{EstimationProblem, EstimationSample, fit_gaussian_log_gee};

const DATA: &str = include_str!("fixtures/gaussian_log_gee/input.csv");
const TARGETS: &str = include_str!("fixtures/gaussian_log_gee/reference.txt");
const PREDICTIONS: &str = include_str!("fixtures/gaussian_log_gee/predictions.csv");

fn signed_problem() -> EstimationProblem {
  let (mut rows, mut keys, mut y, mut x) = (vec![], vec![], vec![], vec![]);
  for (i, line) in DATA.lines().skip(1).enumerate() {
    let cells = line.split(',').collect::<Vec<_>>();
    if !cells.contains(&"") {
      rows.push(i);
      keys.push(cells[0].to_owned());
      y.push(cells[1].parse().unwrap());
      x.push(cells[2..].iter().map(|v| v.parse().unwrap()).collect());
    }
  }
  let sample = EstimationSample::new(rows, 39, 4, None, Some(keys)).unwrap();
  EstimationProblem::new("y", vec!["x".into(), "z".into()], y, x)
    .unwrap()
    .with_sample(sample)
    .with_intercept_name("_cons")
}

fn close(a: f64, b: f64) {
  assert!((a - b).abs() < 1e-10 * (1.0 + b.abs()), "{a} vs {b}");
}

#[test]
fn unbalanced_signed_log_gee_matches_independent_r_scores_and_both_wald_tests() {
  let problem = signed_problem();
  let result = fit_gaussian_log_gee(&problem, "id").unwrap();
  let r = result.fit;
  assert_eq!(r.sample, problem.sample.unwrap());
  assert_eq!(r.observation_count, 35);
  assert_eq!(r.minimum_group_size, 1);
  assert_eq!(r.maximum_group_size, 5);
  assert_eq!(r.group_count, 13);
  assert_eq!(result.sandwich_correction, 13.0 / 12.0);
  assert!(r.max_abs_scaled_score <= 1e-13 && result.relative_full_gauss_newton_step <= 1e-13);
  for (i, line) in PREDICTIONS.lines().skip(1).enumerate() {
    let cells = line.split(',').collect::<Vec<_>>();
    assert_eq!(
      r.sample.retained_indices[i],
      cells[0].parse::<usize>().unwrap()
    );
    assert_eq!(r.sample.cluster_groups.as_ref().unwrap()[i], cells[1]);
    close(r.fitted_means[i], cells[2].parse().unwrap());
    close(
      problem.response[i] - r.fitted_means[i],
      cells[3].parse().unwrap(),
    );
  }
  let mut values = vec![r.phi];
  values.extend(r.working.coefficients.iter().map(|c| c.value));
  for inference in [&r.working, &r.sandwich] {
    let c = &inference.coefficients;
    assert!(c.iter().map(|c| c.name.as_str()).eq(["_cons", "x", "z"]));
    assert!(
      c.iter()
        .map(|c| c.value)
        .eq(r.working.coefficients.iter().map(|c| c.value))
    );
    values.extend(inference.covariance.iter().flatten().copied());
    values.extend(c.iter().map(|c| c.standard_error));
    values.extend(c.iter().map(|c| c.statistic));
    values.extend(c.iter().map(|c| c.p_value));
    values.extend(c.iter().map(|c| c.confidence_lower));
    values.extend(c.iter().map(|c| c.confidence_upper));
    assert_eq!(inference.wald_df, 2);
    values.extend([inference.wald_statistic, inference.wald_p_value]);
  }
  assert_eq!(values.len(), TARGETS.lines().count());
  for (actual, expected) in values.into_iter().zip(TARGETS.lines()) {
    close(actual, expected.parse().unwrap());
  }
}

#[test]
fn log_gee_equivariant_to_predictor_and_response_units() {
  let mut p = signed_problem();
  let base = fit_gaussian_log_gee(&p, "id").unwrap().fit;
  for row in &mut p.design_matrix {
    row[1] *= 1e-6;
  }
  p.response.iter_mut().for_each(|v| *v *= 1000.0);
  let next = fit_gaussian_log_gee(&p, "id").unwrap().fit;
  close(next.phi / 1e6, base.phi);
  for (before, after) in [
    (&base.working, &next.working),
    (&base.sandwich, &next.sandwich),
  ] {
    let scale = [1.0, 1.0, 1e6];
    for (i, &factor) in scale.iter().enumerate() {
      let shift = if i == 0 { 1000_f64.ln() } else { 0.0 };
      close(
        after.coefficients[i].value / factor,
        before.coefficients[i].value + shift,
      );
      for (j, &other) in scale.iter().enumerate() {
        close(
          after.covariance[i][j] / factor / other,
          before.covariance[i][j],
        );
      }
    }
  }
}

#[test]
fn log_gee_rejects_invalid_domains_and_indeterminate_uncertainty() {
  for case in 0..10 {
    let mut p = signed_problem();
    match case {
      0 => p.response.fill(-1.0),
      1 => p.response.fill(0.0),
      2 => p.response.fill(4.0),
      3 => p.design_matrix.iter_mut().for_each(|r| r[0] = r[1]),
      4 => p.sample.as_mut().unwrap().retained_indices.swap(1, 2),
      5 => p.sample.as_mut().unwrap().cluster_groups = None,
      6 => p
        .sample
        .as_mut()
        .unwrap()
        .cluster_groups
        .as_mut()
        .unwrap()
        .fill("same".into()),
      7 => p.predictor_names[0] = "intercept".into(),
      8 => p.weights = Some(vec![1.0; 35]),
      _ => p.include_intercept = false,
    }
    assert!(fit_gaussian_log_gee(&p, "id").is_err(), "case {case}");
  }
}

#[test]
fn group_score_cancellation_is_not_a_zero_standard_error() {
  let x = (1..=8)
    .flat_map(|i| [vec![i as f64], vec![i as f64]])
    .collect();
  let y = (1..=8)
    .flat_map(|i| {
      let mu = (0.3 * i as f64).exp();
      [mu - 1.0, mu + 1.0]
    })
    .collect();
  let ids = (1..=8)
    .flat_map(|i| [i.to_string(), i.to_string()])
    .collect();
  let p = EstimationProblem::new("y", vec!["x".into()], y, x)
    .unwrap()
    .with_sample(EstimationSample::new((0..16).collect(), 16, 0, None, Some(ids)).unwrap());
  let e = fit_gaussian_log_gee(&p, "id").unwrap_err();
  assert!(e.to_string().contains("indeterminate"), "{e}");
}
