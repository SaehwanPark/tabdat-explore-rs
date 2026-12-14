use std::{
  collections::BTreeMap,
  fs,
  path::{Path, PathBuf},
};
use tabdat_stats::{
  EstimationProblem, EstimationSample, GaussianGeeCorrelation, GaussianGeeOptions,
  bootstrap_exchangeable_gaussian_gee, fit_gaussian_gee,
};

const PREDICTORS: [&str; 6] = ["lnhhexp", "age", "sex", "hhsize", "farm", "educ"];
fn fixture(name: &str) -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../tests/fixtures/mma24_household_gee")
    .join(name)
}
fn rows(path: &Path) -> Vec<BTreeMap<String, String>> {
  let text = fs::read_to_string(path).unwrap();
  let mut lines = text.lines();
  let names = lines
    .next()
    .unwrap()
    .split(',')
    .map(|v| v.trim_matches('"').to_owned())
    .collect::<Vec<_>>();
  lines
    .map(|line| {
      let values = line
        .split(',')
        .map(|v| v.trim_matches('"').to_owned())
        .collect::<Vec<_>>();
      assert_eq!(names.len(), values.len());
      names.iter().cloned().zip(values).collect()
    })
    .collect()
}
fn problem(root: &Path) -> (EstimationProblem, Vec<String>) {
  let source = rows(&root.join("input.csv"));
  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut keys = Vec::new();
  let mut positions = Vec::new();
  let mut ids = Vec::new();
  for (i, row) in source.iter().enumerate() {
    if ["lnexp12m", "commune"]
      .iter()
      .chain(PREDICTORS.iter())
      .any(|key| row[*key].is_empty())
    {
      continue;
    }
    y.push(row["lnexp12m"].parse().unwrap());
    x.push(
      PREDICTORS
        .iter()
        .map(|key| row[*key].parse().unwrap())
        .collect(),
    );
    keys.push(row["commune"].clone());
    positions.push(i);
    ids.push(row["source_row"].clone());
  }
  let n = y.len();
  let sample =
    EstimationSample::new(positions, source.len(), source.len() - n, None, Some(keys)).unwrap();
  (
    EstimationProblem::new("lnexp12m", PREDICTORS.map(str::to_owned).to_vec(), y, x)
      .unwrap()
      .with_intercept_name("_cons")
      .with_sample(sample),
    ids,
  )
}
fn close(actual: f64, expected: f64, path: &str) {
  let tol = if path.ends_with("p_value") {
    expected.abs() * 1e-8
  } else {
    1e-9
  };
  assert!(
    actual.is_finite() && expected.is_finite() && (actual - expected).abs() <= tol,
    "{path}: {actual} vs {expected}, tolerance {tol}"
  );
}
fn audit(root: &Path) -> f64 {
  let (p, ids) = problem(root);
  let fit = fit_gaussian_gee(&p, "commune", &Default::default()).unwrap();
  let mut actual = BTreeMap::<String, f64>::new();
  for (key, val) in [
    ("source_count", fit.sample.total_observations as f64),
    ("observation_count", fit.observation_count as f64),
    ("group_count", fit.group_count as f64),
    ("minimum_group_size", fit.minimum_group_size as f64),
    ("maximum_group_size", fit.maximum_group_size as f64),
    ("singleton_group_count", fit.singleton_group_count as f64),
    ("parameter_count", fit.working.coefficients.len() as f64),
    ("ordered_pair_count", fit.ordered_pair_count as f64),
    ("phi", fit.phi),
    ("rho", fit.rho),
  ] {
    actual.insert(key.into(), val);
  }
  for (kind, inf) in [("working", &fit.working), ("sandwich", &fit.sandwich)] {
    for (i, c) in inf.coefficients.iter().enumerate() {
      for (field, v) in [
        ("estimate", c.value),
        ("standard_error", c.standard_error),
        ("statistic", c.statistic),
        ("p_value", c.p_value),
        ("ci_lower", c.confidence_lower),
        ("ci_upper", c.confidence_upper),
      ] {
        actual.insert(format!("{kind}.{}.{field}", c.name), v);
      }
      for (j, other) in inf.coefficients.iter().enumerate() {
        actual.insert(
          format!("{kind}.covariance.{}.{}", c.name, other.name),
          inf.covariance[i][j],
        );
      }
    }
    for (key, v) in [
      ("wald_statistic", inf.wald_statistic),
      ("wald_df", inf.wald_df as f64),
      ("wald_p_value", inf.wald_p_value),
    ] {
      actual.insert(format!("{kind}.{key}"), v);
    }
  }
  let reference = rows(&root.join("reference.csv"));
  assert_eq!(reference.len(), 198);
  assert_eq!(actual.len(), 198);
  for row in reference {
    let path = &row["path"];
    close(
      *actual.get(path).unwrap_or_else(|| panic!("missing {path}")),
      row["value"].parse().unwrap(),
      path,
    );
  }
  let predictions = rows(&root.join("predictions.csv"))
    .into_iter()
    .map(|r| (r["source_row"].clone(), r))
    .collect::<BTreeMap<_, _>>();
  assert_eq!(ids.len(), fit.fitted_means.len());
  assert_eq!(predictions.len(), fit.sample.total_observations);
  let retained = ids.iter().collect::<std::collections::BTreeSet<_>>();
  for (id, row) in &predictions {
    assert_eq!(
      row["selected"] == "1",
      retained.contains(id),
      "sample row {id}"
    );
  }
  for (i, id) in ids.iter().enumerate() {
    let r = &predictions[id];
    assert_eq!(r["selected"], "1");
    close(fit.fitted_means[i], r["mean"].parse().unwrap(), "mean");
    close(
      p.response[i] - fit.fitted_means[i],
      r["residual"].parse().unwrap(),
      "residual",
    );
  }
  assert_eq!(&fit.sample, p.sample.as_ref().unwrap());
  assert!(fit.max_abs_scaled_score <= 1e-10);
  fit.rho
}
#[test]
fn independently_validated_positive_and_negative_exchangeable_panels() {
  assert!(audit(&fixture("positive")) > 0.0);
  assert!(audit(&fixture("negative")) < 0.0);
  if let Some(root) = std::env::var_os("TABDAT_GAUSSIAN_GEE_REFERENCE_ROOT") {
    audit(Path::new(&root));
  }
}

#[test]
fn exchangeable_bootstrap_keeps_complete_case_groups_and_copied_sample_sizes() {
  let (problem, _) = problem(&fixture("positive"));
  let result = bootstrap_exchangeable_gaussian_gee(&problem, "commune", 4, 10001).unwrap();
  let keys = problem
    .sample
    .as_ref()
    .unwrap()
    .cluster_groups
    .as_ref()
    .unwrap();
  assert_eq!(result.cluster_labels[0], keys[0]);
  assert_eq!(result.observation_count, problem.observation_count());
  assert_eq!(result.sample, *problem.sample.as_ref().unwrap());
  assert_eq!(
    result.cluster_sizes.iter().sum::<usize>(),
    result.observation_count
  );
  assert!(result.cluster_sizes.contains(&1));
  assert!(
    result
      .replicate_observation_counts
      .iter()
      .any(|&n| n != result.observation_count)
  );
  let draws = &result.replicate_cluster_indices[0];
  let n = result.replicate_observation_counts[0];
  assert_eq!(
    n,
    draws
      .iter()
      .map(|&draw| result.cluster_sizes[draw])
      .sum::<usize>()
  );
  assert!(
    draws
      .iter()
      .collect::<std::collections::BTreeSet<_>>()
      .len()
      < draws.len()
  );

  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut copied_keys = Vec::new();
  for (copy, &draw) in draws.iter().enumerate() {
    for (row, key) in keys.iter().enumerate() {
      if *key == result.cluster_labels[draw] {
        y.push(problem.response[row]);
        x.push(problem.design_matrix[row].clone());
        copied_keys.push(format!("{copy:05}"));
      }
    }
  }
  let sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(copied_keys)).unwrap();
  let copied = EstimationProblem::new(&problem.outcome, problem.predictor_names.clone(), y, x)
    .unwrap()
    .with_intercept_name(&problem.intercept_name)
    .with_sample(sample);
  let replay = fit_gaussian_gee(&copied, "commune", &Default::default()).unwrap();
  close(result.replicate_rhos[0], replay.rho, "copied rho");
  close(result.replicate_phis[0], replay.phi, "copied scale");
  for (&actual, expected) in result.replicate_coefficients[0]
    .iter()
    .zip(replay.working.coefficients)
  {
    close(actual, expected.value, "copied coefficient");
  }
}

#[test]
fn exchangeable_bootstrap_reports_the_first_unidentified_draw() {
  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut keys = Vec::new();
  for group in 0..3 {
    for t in 0..4 {
      let g = group as f64;
      x.push(vec![g]);
      y.push(3.0 + 0.4 * g + 0.5 * (g - 1.0).powi(2) + 0.1 * ((t * 2 + group) as f64).sin());
      keys.push(group.to_string());
    }
  }
  let n = y.len();
  let sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(keys)).unwrap();
  let problem = EstimationProblem::new("y", vec!["x".into()], y, x)
    .unwrap()
    .with_sample(sample);
  // With seed 7, the oracle draws the third entity in all three positions.
  // Its constant predictor is collinear with the intercept in that draw.
  let error = bootstrap_exchangeable_gaussian_gee(&problem, "person", 2, 7)
    .unwrap_err()
    .to_string();
  assert!(error.contains("replicate 1 failed"), "{error}");
}
#[test]
fn rejects_unbalanced_non_positive_definite_correlation() {
  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut keys = Vec::new();
  for group in 0..30 {
    let size = if group == 0 { 20 } else { 2 };
    for row in 0..size {
      let residual = if group == 0 {
        0.0
      } else if row == 0 {
        -1.0
      } else {
        1.0
      };
      x.push(vec![group as f64]);
      y.push(1.0 + 2.0 * group as f64 + residual);
      keys.push(group.to_string());
    }
  }
  let n = y.len();
  let sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(keys)).unwrap();
  let p = EstimationProblem::new("y", vec!["x".into()], y, x)
    .unwrap()
    .with_sample(sample);
  let err = fit_gaussian_gee(&p, "group", &Default::default()).unwrap_err();
  assert!(
    err
      .to_string()
      .contains("non-positive-definite exchangeable correlation"),
    "{err}"
  );
}

#[test]
fn independent_working_fit_matches_unbalanced_qr_reference_with_singletons() {
  let sizes = [1usize, 2, 4, 3, 5, 2];
  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut keys = Vec::new();
  for (group, size) in sizes.into_iter().enumerate() {
    for period in 1..=size {
      let g = (group + 1) as f64;
      let t = period as f64;
      let predictor = (g - 3.0) * 0.3 + (t - 1.0) * 0.2 + (g * t).sin() * 0.13;
      let response = 1.5 + 0.7 * predictor + g * 0.09 + t * 0.06 + (g * t * 1.31).sin() * 0.2;
      x.push(vec![predictor]);
      y.push(response);
      keys.push((group + 1).to_string());
    }
  }
  let n = y.len();
  let sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(keys)).unwrap();
  let problem = EstimationProblem::new("y", vec!["x".into()], y, x)
    .unwrap()
    .with_intercept_name("_cons")
    .with_sample(sample);
  let fit = fit_gaussian_gee(
    &problem,
    "group",
    &GaussianGeeOptions {
      correlation: GaussianGeeCorrelation::Independent,
      ..Default::default()
    },
  )
  .unwrap();

  assert_eq!(fit.correlation, GaussianGeeCorrelation::Independent);
  assert_eq!((fit.observation_count, fit.group_count), (17, 6));
  assert_eq!((fit.minimum_group_size, fit.maximum_group_size), (1, 5));
  assert_eq!(fit.singleton_group_count, 1);
  assert_eq!(fit.ordered_pair_count, 0);
  assert_eq!(fit.iterations, 1);
  assert_eq!(fit.rho, 0.0);
  assert_eq!(fit.working.coefficients[0].name, "_cons");
  close(
    fit.working.coefficients[0].value,
    1.8209418044045698,
    "independent intercept",
  );
  close(
    fit.working.coefficients[1].value,
    1.0837522308843426,
    "independent slope",
  );
  close(fit.phi, 0.017467069899617636, "independent RSS/N");
  let working = [
    [0.001_995_423_050_568_744, -0.0019045083803627058],
    [-0.0019045083803627058, 0.0037472579695561887],
  ];
  let sandwich = [
    [0.0020694827624338358, -0.001637363431776586],
    [-0.001637363431776586, 0.0030820394378017054],
  ];
  for i in 0..2 {
    for j in 0..2 {
      close(
        fit.working.covariance[i][j],
        working[i][j],
        "independent working covariance",
      );
      close(
        fit.sandwich.covariance[i][j],
        sandwich[i][j],
        "independent raw group sandwich",
      );
    }
  }
  assert!(fit.max_abs_scaled_score <= 1e-10);
  assert_eq!(fit.fitted_means.len(), n);
}

#[test]
fn independent_fit_rejects_rank_and_zero_scale_without_finite_adjustment() {
  let sizes = [1usize, 2, 4, 3, 5, 2];
  let mut y = Vec::new();
  let mut x = Vec::new();
  let mut keys = Vec::new();
  for (group, size) in sizes.into_iter().enumerate() {
    for period in 1..=size {
      let predictor = group as f64 + period as f64 * 0.1;
      x.push(vec![predictor, predictor]);
      y.push(1.0 + 0.5 * predictor);
      keys.push((group + 1).to_string());
    }
  }
  let n = y.len();
  let problem = EstimationProblem::new("y", vec!["x".into(), "z".into()], y, x)
    .unwrap()
    .with_sample(EstimationSample::new((0..n).collect(), n, 0, None, Some(keys)).unwrap());
  let options = GaussianGeeOptions {
    correlation: GaussianGeeCorrelation::Independent,
    ..Default::default()
  };
  assert!(fit_gaussian_gee(&problem, "group", &options).is_err());

  let mut perfect = problem.clone();
  perfect.design_matrix = perfect
    .design_matrix
    .iter()
    .map(|row| vec![row[0]])
    .collect();
  perfect.predictor_names.truncate(1);
  perfect.response = perfect
    .design_matrix
    .iter()
    .map(|row| 1.0 + 0.5 * row[0])
    .collect();
  assert!(fit_gaussian_gee(&perfect, "group", &options).is_err());
}

#[test]
fn ordering_scaling_and_explicit_failures() {
  let (p, _) = problem(&fixture("negative"));
  let fit = fit_gaussian_gee(&p, "commune", &Default::default()).unwrap();
  let mut reversed = p.clone();
  reversed.response.reverse();
  reversed.design_matrix.reverse();
  let sample = reversed.sample.as_mut().unwrap();
  sample.retained_indices.reverse();
  sample.cluster_groups.as_mut().unwrap().reverse();
  let other = fit_gaussian_gee(&reversed, "commune", &Default::default()).unwrap();
  close(other.rho, fit.rho, "reverse rho");
  for (a, b) in other
    .working
    .coefficients
    .iter()
    .zip(&fit.working.coefficients)
  {
    close(a.value, b.value, "reverse coefficient");
  }
  let mut scaled = p.clone();
  for row in &mut scaled.design_matrix {
    row[0] *= 1000.0;
  }
  let scaled = fit_gaussian_gee(&scaled, "commune", &Default::default()).unwrap();
  close(
    scaled.working.coefficients[1].value * 1000.0,
    fit.working.coefficients[1].value,
    "scaled slope",
  );
  close(scaled.rho, fit.rho, "scaled rho");
  let mut bad = p.clone();
  for row in &mut bad.design_matrix {
    row[1] = row[0];
  }
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
  assert!(
    fit_gaussian_gee(
      &p,
      "commune",
      &GaussianGeeOptions {
        max_iterations: 1,
        ..Default::default()
      }
    )
    .is_err()
  );
  assert!(
    fit_gaussian_gee(
      &p,
      "commune",
      &GaussianGeeOptions {
        max_iterations: 101,
        ..Default::default()
      }
    )
    .is_err()
  );
  bad = p.clone();
  bad.sample.as_mut().unwrap().cluster_groups =
    Some((0..bad.response.len()).map(|i| i.to_string()).collect());
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
  bad = p.clone();
  bad.response = bad.design_matrix.iter().map(|row| 3.0 + row[0]).collect();
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
  bad = p.clone();
  bad.sample.as_mut().unwrap().retained_indices[0] =
    bad.sample.as_ref().unwrap().retained_indices[1];
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
  bad = p.clone();
  bad.sample.as_mut().unwrap().total_observations = 40_001;
  bad.sample.as_mut().unwrap().dropped_observations = 40_001 - bad.response.len();
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
  bad = p.clone().with_intercept(false);
  assert!(fit_gaussian_gee(&bad, "commune", &Default::default()).is_err());
}

#[test]
fn adjusted_sandwich_recomputes_full_covariance_intervals_and_joint_test() {
  let root = fixture("positive");
  let (p, _) = problem(&root);
  let fit = fit_gaussian_gee(&p, "commune", &Default::default()).unwrap();
  let raw = &fit.sandwich;
  assert!(raw.group_adjustment.is_none());
  assert_eq!(fit.group_count, 48);
  let adjusted = raw.with_group_adjustment(fit.group_count).unwrap();
  assert_eq!(adjusted.group_adjustment, Some(48. / 47.));
  assert_eq!(adjusted.wald_df, 6);
  let units = rows(&root.join("units.csv"));
  for (i, c) in adjusted.coefficients.iter().enumerate() {
    assert_eq!(c.value, raw.coefficients[i].value);
    for (j, d) in adjusted.coefficients.iter().enumerate() {
      let a = format!("influence_{}", c.name);
      let b = format!("influence_{}", d.name);
      let v = units
        .iter()
        .map(|r| r[&a].parse::<f64>().unwrap() * r[&b].parse::<f64>().unwrap())
        .sum::<f64>()
        * 48.
        / 47.;
      assert!((adjusted.covariance[i][j] - v).abs() < 1e-11);
    }
  }
  // R crossprod(influence)*48/47 with pnorm, qnorm and the six-slope
  // quadratic form + pchisq. Use relative tolerance for very small tails.
  let c = &adjusted.coefficients[0];
  close(c.standard_error, 0.1969513426149089, "se");
  close(c.statistic, 4.822833436646214, "z");
  close(c.p_value, 1.415331553630435e-6, "p_value");
  close(c.confidence_lower, 0.5638459823235169, "lo");
  close(c.confidence_upper, 1.335881058787577, "hi");
  close(adjusted.wald_statistic, 294.5214893235461, "wald");
  close(adjusted.wald_p_value, 1.220431217642639e-60, "wald_p_value");
  assert!(adjusted.with_group_adjustment(48).is_err());
  assert!(raw.with_group_adjustment(1).is_err());
  let mut broken = raw.clone();
  broken.covariance[0].clear();
  assert!(broken.with_group_adjustment(48).is_err());
  let mut overflow = raw.clone();
  overflow.covariance[0][0] = f64::MAX;
  assert!(overflow.with_group_adjustment(48).is_err());
}
