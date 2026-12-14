use tabdat_stats::{
  BinaryModel, EstimationProblem, EstimationSample, fit_binary_clustered, fit_binary_robust,
  fit_fractional, response_mean_prediction,
};

const LINKS: [BinaryModel; 2] = [BinaryModel::Logit, BinaryModel::Probit];

fn problem(intercept: bool, clustered: bool) -> EstimationProblem {
  let mut groups = Vec::new();
  let mut x = Vec::new();
  let mut y = Vec::new();
  for line in include_str!("fixtures/fractional/design.csv")
    .lines()
    .skip(1)
  {
    let row: Vec<_> = line.split(',').collect();
    y.push(row[0].parse().unwrap());
    x.push(vec![row[1].parse().unwrap(), row[2].parse().unwrap()]);
    groups.push(row[3].to_owned());
  }
  let ids = (0..y.len()).map(|i| i * 2).collect();
  let sample = EstimationSample::new(ids, 86, 43, None, clustered.then_some(groups)).unwrap();
  EstimationProblem::new("share", vec!["x".into(), "d".into()], y, x)
    .unwrap()
    .with_intercept(intercept)
    .with_sample(sample)
}

#[test]
fn both_links_match_glm_and_independently_differenced_sandwiches() {
  let mut checked = 0;
  for line in include_str!("fixtures/fractional/fits.csv").lines() {
    let mut columns = line.split(',');
    let link = match columns.next().unwrap() {
      "logit" => BinaryModel::Logit,
      "probit" => BinaryModel::Probit,
      _ => unreachable!(),
    };
    let intercept = columns.next().unwrap() == "1";
    let clustered = columns.next().unwrap() == "1";
    let input = problem(intercept, clustered);
    let fit = fit_fractional(&input, link, clustered.then_some("g")).unwrap();
    assert_eq!(fit.sample, input.sample);
    assert_eq!(
      fit.cluster.as_ref().map(|c| c.group_count),
      clustered.then_some(7)
    );
    assert_eq!(
      (fit.observation_count, fit.zero_count, fit.one_count),
      (43, 1, 3)
    );
    assert_eq!(fit.omnibus_wald.degrees_of_freedom, 2);
    assert!(fit.max_abs_scaled_score <= 1e-10);
    assert!(fit.max_abs_scaled_newton_step <= 1e-10);
    let mut values = vec![
      fit.response_mean,
      fit.quasi_log_likelihood,
      fit.null_quasi_log_likelihood,
      fit.mean_squared_error,
      fit.omnibus_wald.statistic.unwrap(),
      fit.omnibus_wald.p_value.unwrap(),
    ];
    for c in &fit.coefficients {
      values.extend([
        c.value,
        c.standard_error,
        c.statistic,
        c.p_value,
        c.confidence_lower,
        c.confidence_upper,
      ]);
    }
    values.extend(fit.covariance.iter().flatten());
    for i in [0, 11, 36] {
      let mut row = input.design_matrix[i].clone();
      if intercept {
        row.insert(0, 1.0);
      }
      let p = response_mean_prediction(link, &fit.coefficients, &fit.covariance, &row, Some(95.))
        .unwrap();
      assert!((p.estimate - fit.fitted_means[i]).abs() < 2e-15);
      values.extend([
        p.estimate,
        p.standard_error,
        p.lower.unwrap(),
        p.upper.unwrap(),
      ]);
    }
    let reference = columns
      .map(|v| v.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    assert_eq!(values.len(), reference.len());
    for (j, (got, want)) in values.into_iter().zip(reference).enumerate() {
      // Allow for numerical differences of the score, link tails and the
      // scaled solver's 1e-10 step bound, including quantities near zero.
      assert!(
        (got - want).abs() <= 2e-10 * (1.0 + want.abs()),
        "{link:?}, intercept {intercept}, clustered {clustered}, field {j}: {got} vs {want}"
      );
      checked += 1;
    }
  }
  assert_eq!(checked, 316);
}

#[test]
fn endpoints_reproduce_binary_robust_and_cluster_fits_without_relaxing_binary_input() {
  for link in LINKS {
    for clustered in [false, true] {
      let mut input = problem(true, clustered);
      let binary = |p: &EstimationProblem| {
        if clustered {
          fit_binary_clustered(p, link, "g")
        } else {
          fit_binary_robust(p, link)
        }
      };
      assert!(binary(&input).is_err());
      for y in &mut input.response {
        *y = y.round();
      }
      let ordinary = binary(&input).unwrap();
      let result = fit_fractional(&input, link, clustered.then_some("g")).unwrap();
      assert_eq!(result.coefficients, ordinary.coefficients);
      assert_eq!(result.covariance, ordinary.covariance);
      assert_eq!(result.fitted_means, ordinary.fitted_probabilities);
      assert_eq!(result.one_count, ordinary.event_count);
      assert_eq!(
        result.zero_count + result.one_count,
        result.observation_count
      );
      assert_eq!(result.quasi_log_likelihood, ordinary.log_likelihood);
      assert_eq!(
        result.null_quasi_log_likelihood,
        ordinary.null_log_likelihood
      );
      assert_eq!(Some(result.omnibus_wald), ordinary.omnibus_wald);
    }
  }
}

#[test]
fn invalid_responses_singular_design_bad_groups_and_weights_fail_closed() {
  for link in LINKS {
    let mut p = problem(true, false);
    for invalid in [
      -f64::MIN_POSITIVE,
      1. + f64::EPSILON,
      f64::NAN,
      f64::INFINITY,
    ] {
      p.response[0] = invalid;
      assert!(fit_fractional(&p, link, None).is_err());
    }
    for constant in [0., 0.4, 1.] {
      p.response.fill(constant);
      assert!(fit_fractional(&p, link, None).is_err());
    }
    let mut p = problem(true, false);
    assert!(fit_fractional(&p, link, Some("g")).is_err());
    p.weights = Some(vec![1.; 43]);
    assert!(fit_fractional(&p, link, None).is_err());
    p.weights = None;
    p.design_matrix.iter_mut().for_each(|row| row[1] = row[0]);
    assert!(fit_fractional(&p, link, None).is_err());
    let mut p = problem(true, true);
    assert!(fit_fractional(&p, link, None).is_err());
    assert!(fit_fractional(&p, link, Some("")).is_err());
    for size in [42, 43] {
      p.sample.as_mut().unwrap().cluster_groups = Some(vec!["A".into(); size]);
      assert!(fit_fractional(&p, link, Some("g")).is_err());
    }
  }
}

#[test]
fn a_perfectly_predicted_subset_cannot_be_hidden_by_other_interior_rows() {
  for link in LINKS {
    for endpoint in [0., 1.] {
      let p = EstimationProblem::new(
        "share",
        vec!["x".into()],
        vec![0.2, 0.4, 0.8, 0.6, endpoint, endpoint],
        vec![vec![0.], vec![0.], vec![0.], vec![0.], vec![1.], vec![1.]],
      )
      .unwrap();
      assert!(fit_fractional(&p, link, None).is_err());
    }
  }
}

#[test]
fn an_interior_only_sample_fits_and_reflects_the_complement() {
  for link in LINKS {
    let mut p = problem(true, false);
    for v in &mut p.response {
      *v = 0.05 + 0.9 * *v;
    }
    let a = fit_fractional(&p, link, None).unwrap();
    assert_eq!((a.zero_count, a.one_count), (0, 0));
    for v in &mut p.response {
      *v = 1. - *v;
    }
    let b = fit_fractional(&p, link, None).unwrap();
    for (u, v) in a.coefficients.iter().zip(b.coefficients) {
      assert!((u.value + v.value).abs() < 1e-11);
      assert!((u.standard_error - v.standard_error).abs() < 1e-11);
    }
    assert!((a.quasi_log_likelihood - b.quasi_log_likelihood).abs() < 1e-11);
  }
}
