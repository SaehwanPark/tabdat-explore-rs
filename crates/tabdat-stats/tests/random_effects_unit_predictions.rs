use tabdat_stats::{
  EstimationProblem, EstimationSample, fit_random_effects_ml, fit_random_effects_unbalanced,
};

fn problem(input: &str, case: &str) -> EstimationProblem {
  let rows: Vec<_> = input
    .lines()
    .skip(1)
    .map(|l| l.split(',').collect::<Vec<_>>())
    .filter(|row| row[0] == case)
    .collect();
  let n = rows.len();
  assert_eq!(n, 24);
  EstimationProblem::new(
    "y",
    vec!["x".into(), "z".into()],
    rows.iter().map(|r| r[3].parse().unwrap()).collect(),
    rows
      .iter()
      .map(|r| vec![r[4].parse().unwrap(), r[5].parse().unwrap()])
      .collect(),
  )
  .unwrap()
  .with_sample(
    EstimationSample::new(
      (0..n).collect(),
      n,
      0,
      None,
      Some(rows.iter().map(|r| r[1].into()).collect()),
    )
    .unwrap(),
  )
}
const GLS: &str = include_str!("fixtures/random_effects_gls_unbalanced_inputs.csv");
const ML: &str = include_str!("fixtures/random_effects_ml_unbalanced_inputs.csv");

#[test]
fn fitted_unit_effects_and_thetas_match_dense_marginal_system_and_inverse_root() {
  let mut checked = 0;
  for (method, source, boundary) in [("gls", GLS, "zero_component"), ("ml", ML, "boundary")] {
    for scenario in ["unequal", "shifted_interleaved", boundary] {
      let p = problem(source, scenario);
      let result = if method == "gls" {
        fit_random_effects_unbalanced(&p, "id")
      } else {
        fit_random_effects_ml(&p, "id")
      }
      .unwrap();
      let units = result.unit_predictions(&p).unwrap();
      assert_eq!(units.len(), 8);
      let reference: Vec<_> = include_str!("fixtures/random_effects_unit_predictions.csv")
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|r| r[0] == method && r[1] == scenario)
        .collect();
      assert_eq!(units.len(), reference.len());
      for (unit, row) in units.iter().zip(reference) {
        assert_eq!(unit.key, row[2]);
        assert_eq!(unit.observation_count, row[3].parse::<usize>().unwrap());
        for (value, expected) in [(unit.theta, row[4]), (unit.effect, row[5])] {
          // Reference uses independently fitted variance components and a
          // dense eigendecomposition, including a large common level shift.
          let error = (value - expected.parse::<f64>().unwrap()).abs();
          assert!(error < 1e-9, "{method} {scenario} {row:?} {value} {error}");
          if scenario == boundary {
            assert_eq!(value, 0.0);
          }
          checked += 1;
        }
      }
    }
  }
  assert_eq!(checked, 96);
}

#[test]
fn unit_prediction_rejects_incompatible_fit_metadata_and_bad_dimensions() {
  let p = problem(GLS, "unequal");
  let result = fit_random_effects_unbalanced(&p, "id").unwrap();
  let mut bad = p.clone();
  bad.predictor_names.reverse();
  assert!(result.unit_predictions(&bad).is_err());
  bad = p.clone();
  bad
    .sample
    .as_mut()
    .unwrap()
    .cluster_groups
    .as_mut()
    .unwrap()
    .pop();
  assert!(result.unit_predictions(&bad).is_err());
  bad = p.clone();
  bad.design_matrix[0].pop();
  assert!(result.unit_predictions(&bad).is_err());
  let mut broken = result.clone();
  broken.sigma_e_squared = f64::NAN;
  assert!(broken.unit_predictions(&p).is_err());
  broken = result;
  broken.gls.coefficients.pop();
  assert!(broken.unit_predictions(&p).is_err());
}
