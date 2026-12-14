use tabdat_stats::{
  BinaryModel, EstimationSample, InstrumentalVariablesProblem, IvProbitCovariance as Cov,
  fit_iv_probit, response_mean_prediction,
};

fn sample(intercept: bool, clustered: bool) -> InstrumentalVariablesProblem {
  let rows = include_str!("fixtures/iv_probit/design.csv")
    .lines()
    .skip(1)
    .map(|s| {
      s.split(',')
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let groups = clustered.then(|| rows.iter().map(|r| r[4].to_string()).collect::<Vec<_>>());
  InstrumentalVariablesProblem {
    outcome: "y".into(),
    exogenous_names: vec!["w".into()],
    endogenous_names: vec!["x".into()],
    instrument_names: vec!["z".into()],
    include_intercept: intercept,
    response: rows.iter().map(|r| r[0]).collect(),
    exogenous: rows.iter().map(|r| vec![r[1]]).collect(),
    endogenous: rows.iter().map(|r| vec![r[2]]).collect(),
    instruments: rows.iter().map(|r| vec![r[3]]).collect(),
    sample: Some(
      EstimationSample::new((0..144).map(|i| i * 2).collect(), 288, 144, None, groups).unwrap(),
    ),
  }
}

#[test]
fn joint_ml_and_all_covariances_match_direct_structural_optimization() {
  let mut count = 0;
  for line in include_str!("fixtures/iv_probit/fits.csv").lines() {
    let mut parts = line.split(',');
    let intercept = parts.next().unwrap() == "1";
    let mode = match parts.next().unwrap() {
      "observed" => Cov::Observed,
      "robust" => Cov::Robust,
      "cluster" => Cov::Cluster("g"),
      _ => unreachable!(),
    };
    let clustered = mode == Cov::Cluster("g");
    let p = sample(intercept, clustered);
    let f = fit_iv_probit(&p, mode).unwrap();
    assert_eq!(f.sample, p.sample);
    assert_eq!(f.observation_count, 144);
    assert_eq!(
      f.event_count,
      p.response.iter().filter(|v| **v == 1.).count()
    );
    assert_eq!(
      f.cluster.as_ref().map(|c| c.group_count),
      clustered.then_some(17)
    );
    assert!(f.first_stage_coefficients.last().unwrap().value < 0.);
    assert_eq!(f.exogeneity_test.degrees_of_freedom, 1);
    assert_eq!(f.excluded_instrument_test.parameter, "first:z");
    let mut values = vec![
      f.log_likelihood,
      f.conditional_log_likelihood,
      f.first_stage_log_likelihood,
      f.sigma,
      f.rho,
      f.excluded_instrument_test.statistic,
      f.exogeneity_test.statistic,
      f.brier_score,
    ];
    for (j, c) in f
      .coefficients
      .iter()
      .chain(&f.first_stage_coefficients)
      .chain([&f.log_sigma, &f.atanh_rho])
      .enumerate()
    {
      assert_eq!(c.name, f.covariance_parameter_names[j]);
      values.extend([
        c.value,
        c.standard_error,
        c.statistic,
        c.p_value,
        c.confidence_lower,
        c.confidence_upper,
      ]);
    }
    values.extend(f.covariance_matrix.iter().flatten());
    let cov = f.structural_covariance();
    for i in [0, 40, 99, 143] {
      let mut design = intercept
        .then_some(1.)
        .into_iter()
        .chain([p.exogenous[i][0]])
        .collect::<Vec<_>>();
      let mut z = design.clone();
      z.push(p.instruments[i][0]);
      design.push(p.endogenous[i][0]);
      values.push(
        f.coefficients
          .iter()
          .zip(&design)
          .map(|(b, x)| b.value * x)
          .sum(),
      );
      values.push(
        f.first_stage_coefficients
          .iter()
          .zip(z)
          .map(|(b, x)| b.value * x)
          .sum(),
      );
      let mut conditional = design.clone();
      conditional.push(p.instruments[i][0]);
      for (b, v, row) in [
        (&f.coefficients, &cov, &design),
        (
          &f.conditional_coefficients,
          &f.conditional_covariance,
          &conditional,
        ),
      ] {
        let pred = response_mean_prediction(BinaryModel::Probit, b, v, row, Some(95.)).unwrap();
        values.extend([
          pred.estimate,
          pred.standard_error,
          pred.lower.unwrap(),
          pred.upper.unwrap(),
        ]);
      }
    }
    let reference = parts.map(|v| v.parse::<f64>().unwrap()).collect::<Vec<_>>();
    assert_eq!(values.len(), reference.len());
    for (i, (a, b)) in values.into_iter().zip(reference).enumerate() {
      // Direct BFGS plus a numerically differentiated structural score and
      // prediction Jacobian. Permit roundoff after the 1e-10 QR step bound.
      assert!(
        (a - b).abs() <= 5e-9 * (1. + b.abs()),
        "{mode:?}, constant {intercept}, {i}: {a} vs {b}"
      );
      count += 1;
    }
  }
  assert_eq!(count, 840);
}

#[test]
fn rescaling_and_reversing_the_instrument_preserves_identification_and_paired_scores() {
  let mut p = sample(true, true);
  let fit = |p: &InstrumentalVariablesProblem| fit_iv_probit(p, Cov::Cluster("g")).unwrap();
  let original = fit(&p);
  for z in &mut p.instruments {
    z[0] *= -1e-5;
  }
  for x in &mut p.endogenous {
    x[0] *= 1e4;
  }
  let other = fit(&p);
  assert!(other.first_stage_coefficients[2].value > 0.);
  assert!((original.rho - other.rho).abs() < 1e-12);
  assert!((original.sigma - other.sigma / 1e4).abs() < 1e-12);
  assert!((original.conditional_log_likelihood - other.conditional_log_likelihood).abs() < 1e-10);
  let ratio = [1., 1., 1e-4, 1e4, 1e4, -1e9, 1., 1.];
  for (i, row) in original.covariance_matrix.iter().enumerate() {
    for (j, v) in row.iter().enumerate() {
      assert!((v - other.covariance_matrix[i][j] / ratio[i] / ratio[j]).abs() < 1e-11);
    }
  }
}

#[test]
fn missing_identification_and_invalid_equations_do_not_return_structural_inference() {
  let fail = |p: &InstrumentalVariablesProblem| assert!(fit_iv_probit(p, Cov::Observed).is_err());
  let mut p = sample(true, false);
  p.response[3] = 0.5;
  fail(&p);
  p.response = p.endogenous.iter().map(|x| f64::from(x[0] > 0.)).collect();
  fail(&p);
  p = sample(true, false);
  p.endogenous = p.instruments.clone();
  fail(&p);
  p.endogenous = p.response.iter().map(|y| vec![*y]).collect();
  fail(&p);
  p = sample(true, false);
  p.instrument_names.push("z2".into());
  for z in &mut p.instruments {
    z.push(z[0].powi(2));
  }
  fail(&p);
  p = sample(true, false);
  p.instrument_names[0] = "w".into();
  fail(&p);
  p = sample(true, false);
  p.exogenous_names[0] = "lnsigma".into();
  fail(&p);
  p = sample(true, false);
  p.exogenous_names.clear();
  p.exogenous.iter_mut().for_each(Vec::clear);
  for (i, (x, z)) in p.endogenous.iter_mut().zip(&mut p.instruments).enumerate() {
    z[0] = if i % 2 == 0 { 1. } else { -1. };
    x[0] = (i / 2) as f64 + 1e-12 * z[0];
  }
  let err = fit_iv_probit(&p, Cov::Observed).unwrap_err();
  assert!(err.to_string().contains("negligible"), "{err}");
}

#[test]
fn malformed_sample_one_cluster_or_weights_fail_without_silent_fallback() {
  let mut p = sample(false, false);
  assert!(fit_iv_probit(&p, Cov::Cluster("g")).is_err());
  p.sample.as_mut().unwrap().weights = Some(vec![1.; 144]);
  assert!(fit_iv_probit(&p, Cov::Robust).is_err());
  let mut p = sample(false, true);
  assert!(fit_iv_probit(&p, Cov::Observed).is_err());
  assert!(fit_iv_probit(&p, Cov::Cluster("")).is_err());
  p.sample.as_mut().unwrap().cluster_groups = Some(vec!["a".into(); 144]);
  assert!(fit_iv_probit(&p, Cov::Cluster("g")).is_err());
  let mut p = sample(true, true);
  p.sample.as_mut().unwrap().retained_indices.swap(0, 1);
  assert!(fit_iv_probit(&p, Cov::Cluster("g")).is_err());
}
