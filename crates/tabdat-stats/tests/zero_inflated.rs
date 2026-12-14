use tabdat_stats::{
  EstimationProblem, EstimationSample,
  ZeroInflatedCovariance::{Cluster, ModelBased, Robust},
  ZeroInflatedLaw::{self, Nb2, Poisson},
  fit_hurdle, fit_zero_inflated, hurdle_predict_row, zero_inflated_predict_row,
};

fn sample(cluster: bool, intercept: bool) -> EstimationProblem {
  let mut y = Vec::new();
  let mut design = Vec::new();
  let mut groups = Vec::new();
  for line in include_str!("fixtures/zero_inflated/inputs.csv")
    .lines()
    .skip(1)
  {
    let fields: Vec<_> = line.split(',').collect();
    y.push(fields[0].parse().unwrap());
    let x = fields[1].parse().unwrap();
    design.push(vec![
      x,
      fields[2].parse().unwrap(),
      fields[3].parse().unwrap(),
      x,
    ]);
    groups.push(fields[4].to_owned());
  }
  let mut sample = EstimationSample::all_retained(y.len());
  if cluster {
    sample.cluster_groups = Some(groups);
  }
  EstimationProblem::new(
    "y",
    vec!["x".into(), "w".into(), "z".into(), "x".into()],
    y,
    design,
  )
  .unwrap()
  .with_intercept(intercept)
  .with_sample(sample)
}

fn check(actual: f64, expected: f64, key: &str) {
  // R starts at pscl ML, refines its score numerically and differentiates
  // the score with Richardson steps. Tiny normal tails amplify SE roundoff.
  let tolerance = if key.ends_with("/p_value") {
    2e-6 * expected.abs() + 1e-300
  } else {
    2e-8 + 2e-10 * expected.abs()
  };
  assert!(
    (actual - expected).abs() <= tolerance,
    "{key}: {actual} vs {expected}"
  );
}

fn compare(
  hurdle: bool,
  law: ZeroInflatedLaw,
  intercept: bool,
  reference: &str,
  predictions: &str,
) -> (usize, usize) {
  let mut totals = (0, 0);
  let mut model = None;
  for (tag, mode) in [
    ("nonrobust", ModelBased),
    ("robust", Robust),
    ("cluster", Cluster("unit")),
  ] {
    let problem = sample(tag == "cluster", intercept);
    let fit = if hurdle {
      fit_hurdle(&problem, 2, law, mode)
    } else {
      fit_zero_inflated(&problem, 2, law, mode)
    }
    .unwrap();
    assert_eq!(fit.is_hurdle(), hurdle);
    assert_eq!(fit.sample, problem.sample);
    assert_eq!(fit.observation_count, 480);
    assert_eq!(fit.include_intercept, intercept);
    assert_eq!(fit.robust, mode == Robust);
    assert_eq!(
      fit.cluster.as_ref().map(|c| c.group_count),
      (tag == "cluster").then_some(60)
    );
    assert_eq!(
      fit.covariance_multiplier,
      match tag {
        "robust" => 480. / 479.,
        "cluster" => 60. / 59.,
        _ => 1.0,
      }
    );
    assert!(fit.max_abs_scaled_newton_step <= 1e-9);
    assert!(fit.max_abs_scaled_score <= 1e-10);
    assert!(fit.converged_starts >= 1);
    assert!(fit.log_likelihood_null.is_none() || intercept);
    assert_eq!(
      fit.log_likelihood_null.is_some(),
      fit.pseudo_r_squared.is_some()
    );
    let mut names = if hurdle && intercept {
      vec![
        "count:intercept",
        "count:x",
        "count:w",
        "positive:intercept",
        "positive:z",
        "positive:x",
      ]
    } else if hurdle {
      vec!["count:x", "count:w", "positive:z", "positive:x"]
    } else if intercept {
      vec![
        "count:intercept",
        "count:x",
        "count:w",
        "inflate:intercept",
        "inflate:z",
        "inflate:x",
      ]
    } else {
      vec!["count:x", "count:w", "inflate:z", "inflate:x"]
    };
    if law == Nb2 {
      names.push("lnalpha");
      assert_eq!(
        fit.alpha,
        Some(fit.coefficients.last().unwrap().value.exp())
      );
    } else {
      assert_eq!(fit.alpha, None);
    }
    assert_eq!(fit.covariance_parameter_names, names);
    for (i, coef) in fit.coefficients.iter().enumerate() {
      assert_eq!(coef.name, names[i]);
    }
    let data = serde_json::to_value(&fit).unwrap();
    for line in reference.lines().skip(1) {
      let (path, target) = line.split_once(',').unwrap();
      let key = if path.starts_with('/') && tag == "nonrobust" {
        path
      } else if let Some(key) = path.strip_prefix(tag) {
        key
      } else {
        continue;
      };
      check(
        data.pointer(key).unwrap().as_f64().unwrap(),
        target.parse().unwrap(),
        path,
      );
      totals.0 += 1;
    }
    if mode == ModelBased {
      model = Some(fit);
    }
  }
  let fit = model.unwrap();
  let problem = sample(false, intercept);
  for line in predictions.lines().skip(1) {
    let fields: Vec<_> = line.split(',').collect();
    let i: usize = fields[0].parse().unwrap();
    let row = &problem.design_matrix[i];
    let values = if hurdle {
      let p = hurdle_predict_row(&fit, &row[..2], &row[2..]).unwrap();
      let residual = problem.response[i] - p.mean;
      let (pmf2, cdf2) = p.probabilities(2).unwrap();
      assert!(zero_inflated_predict_row(&fit, &row[..2], &row[2..]).is_err());
      assert!(p.positive_mean >= 1.);
      assert_eq!(
        p.probabilities(0).unwrap(),
        (p.zero_probability, p.zero_probability)
      );
      check(p.positive_probability + p.zero_probability, 1., "gate");
      check(p.mean, p.positive_mean * p.positive_probability, "mean");
      vec![
        p.xb,
        p.mean,
        p.positive_probability,
        p.positive_mean,
        p.zero_probability,
        pmf2,
        cdf2,
        residual,
        residual / p.variance.sqrt(),
      ]
    } else {
      assert!(hurdle_predict_row(&fit, &row[..2], &row[2..]).is_err());
      let p = zero_inflated_predict_row(&fit, &row[..2], &row[2..]).unwrap();
      let residual = problem.response[i] - p.mean;
      let (pmf2, cdf2) = p.probabilities(2).unwrap();
      let values = [
        p.xb,
        p.mean,
        p.structural_zero_probability,
        p.zero_probability,
        pmf2,
        cdf2,
        residual,
        residual / p.variance.sqrt(),
      ];
      assert!(p.zero_probability >= p.structural_zero_probability);
      assert_eq!(
        p.probabilities(0).unwrap(),
        (p.zero_probability, p.zero_probability)
      );
      values.to_vec()
    };
    assert_eq!(values.len() + 1, fields.len());
    for (v, expected) in values.into_iter().zip(&fields[1..]) {
      check(v, expected.parse().unwrap(), line);
      totals.1 += 1;
    }
  }
  totals
}

#[test]
fn zip_zinb_joint_scores_normal_inference_and_predictions_match_independent_r() {
  macro_rules! case {
    ($law:expr,$constant:expr,$name:literal) => {
      compare(
        false,
        $law,
        $constant,
        include_str!(concat!("fixtures/zero_inflated/", $name, "_ref.csv")),
        include_str!(concat!("fixtures/zero_inflated/", $name, "_pred.csv")),
      )
    };
  }
  let checks = [
    case!(Poisson, true, "poisson"),
    case!(Poisson, false, "poisson_nc"),
    case!(Nb2, true, "negbin"),
    case!(Nb2, false, "negbin_nc"),
  ];
  assert_eq!(checks.iter().map(|p| p.0).sum::<usize>(), 802);
  assert_eq!(checks.iter().map(|p| p.1).sum::<usize>(), 320);
}

#[test]
fn hurdle_full_inference_positive_predictions_and_zero_mass_match_independent_r() {
  macro_rules! case {
    ($law:expr,$constant:expr,$name:literal) => {
      compare(
        true,
        $law,
        $constant,
        include_str!(concat!("fixtures/hurdle/", $name, "_ref.csv")),
        include_str!(concat!("fixtures/hurdle/", $name, "_pred.csv")),
      )
    };
  }
  let checks = [
    case!(Poisson, true, "poisson"),
    case!(Poisson, false, "poisson_nc"),
    case!(Nb2, true, "negbin"),
    case!(Nb2, false, "negbin_nc"),
  ];
  assert_eq!(checks.iter().map(|p| p.0).sum::<usize>(), 806);
  assert_eq!(checks.iter().map(|p| p.1).sum::<usize>(), 360);
}

#[test]
fn hurdle_separation_binary_outcomes_and_rank_only_on_zero_rows_are_rejected() {
  let fail = |p: &EstimationProblem| fit_hurdle(p, 2, Poisson, ModelBased).unwrap_err();
  let mut problem = sample(false, true);
  for y in &mut problem.response {
    *y = f64::from(*y > 0.);
  }
  assert!(fail(&problem).to_string().contains("above one"));
  let mut problem = sample(false, true);
  for (x, &y) in problem.design_matrix.iter_mut().zip(&problem.response) {
    if y > 0. {
      x[0] = 0.;
    }
  }
  assert!(fail(&problem).to_string().contains("rank"));
  let mut problem = sample(false, true);
  for (x, &y) in problem.design_matrix.iter_mut().zip(&problem.response) {
    x[2] = f64::from(y > 0.);
  }
  assert!(fail(&problem).to_string().contains("interior"));
}

#[test]
fn invalid_joint_domains_missing_groups_and_degenerate_equations_are_rejected() {
  let base = sample(false, true);
  let fail = |p: &EstimationProblem| fit_zero_inflated(p, 2, Poisson, ModelBased).unwrap_err();
  for y in [-1.0, 0.1, 100001.0, f64::INFINITY] {
    let mut invalid = base.clone();
    invalid.response[1] = y;
    fail(&invalid);
  }
  for count in [0., 1.] {
    let mut invalid = base.clone();
    invalid.response.fill(count);
    assert!(fail(&invalid).to_string().contains("zero and positive"));
  }
  for split in [0, 4, 5] {
    assert!(fit_zero_inflated(&base, split, Poisson, ModelBased).is_err());
  }
  let mut invalid = base.clone();
  for x in &mut invalid.design_matrix {
    x[2] = x[3];
  }
  assert!(fail(&invalid).to_string().contains("rank"));
  let mut invalid = base.clone();
  invalid.predictor_names[1] = "x".into();
  assert!(fail(&invalid).to_string().contains("duplicate"));
  let weighted = base.clone().with_weights(vec![1.0; 480]);
  assert!(fail(&weighted).to_string().contains("weights"));
  assert!(fit_zero_inflated(&base, 2, Nb2, Cluster("g")).is_err());
  let mut grouped = sample(true, true);
  assert!(fit_zero_inflated(&grouped, 2, Nb2, Robust).is_err());
  assert!(fit_zero_inflated(&grouped, 2, Nb2, Cluster("")).is_err());
  grouped.sample.as_mut().unwrap().cluster_groups = Some(vec!["a".into(); 480]);
  assert!(
    fit_zero_inflated(&grouped, 2, Nb2, Cluster("g"))
      .unwrap_err()
      .to_string()
      .contains("two clusters")
  );
}

#[test]
fn separated_inflation_and_poisson_boundary_are_not_interior_maxima() {
  let mut p = sample(false, true);
  for (x, &y) in p.design_matrix.iter_mut().zip(&p.response) {
    x[2] = f64::from(y == 0.0);
  }
  for law in [Poisson, Nb2] {
    assert!(
      fit_zero_inflated(&p, 2, law, ModelBased)
        .unwrap_err()
        .to_string()
        .contains("interior")
    );
  }
  let mut p = sample(false, true);
  for y in &mut p.response {
    *y = f64::from(*y > 0.0);
  }
  assert!(
    fit_zero_inflated(&p, 2, Nb2, ModelBased)
      .unwrap_err()
      .to_string()
      .contains("interior")
  );
}

#[test]
fn predictor_units_and_noncontiguous_cluster_identifiers_leave_the_fit_invariant() {
  let mut p = sample(true, true);
  let mode = Cluster("unit");
  let base = fit_zero_inflated(&p, 2, Nb2, mode).unwrap();
  for row in &mut p.design_matrix {
    row[0] *= 1e-5;
    row[2] = 12.5 + row[2] * 20.0;
    row[3] *= 1e-5;
  }
  for key in p.sample.as_mut().unwrap().cluster_groups.as_mut().unwrap() {
    *key = format!("person-{key}");
  }
  let shifted = fit_zero_inflated(&p, 2, Nb2, mode).unwrap();
  for (i, factor) in [(1, 1e-5), (4, 20.0), (5, 1e-5), (6, 1.0)] {
    check(
      shifted.coefficients[i].value * factor,
      base.coefficients[i].value,
      "rescaled coefficient",
    );
    check(
      shifted.coefficients[i].standard_error * factor,
      base.coefficients[i].standard_error,
      "rescaled SE",
    );
    check(
      shifted.covariance_matrix[i][6] * factor,
      base.covariance_matrix[i][6],
      "log-alpha covariance",
    );
  }
  check(
    shifted.log_likelihood,
    base.log_likelihood,
    "rescaled likelihood",
  );
  let prediction = zero_inflated_predict_row(&base, &[1.0, 1.0], &[0.5, 1.0]).unwrap();
  assert!(prediction.probabilities(100001).is_err());
  assert!(zero_inflated_predict_row(&base, &[], &[]).is_err());
  assert!(zero_inflated_predict_row(&base, &[f64::NAN, 1.0], &[0.0, 1.0]).is_err());
  assert!(zero_inflated_predict_row(&base, &[1e100, 1.0], &[0.0, 1.0]).is_err());
}
