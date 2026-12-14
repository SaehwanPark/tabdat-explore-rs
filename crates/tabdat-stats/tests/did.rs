use tabdat_stats::{CovarianceType, TreatmentObservation, TreatmentPanel, fit_did};

fn rows(csv: &str) -> Vec<Vec<f64>> {
  csv
    .lines()
    .skip(1)
    .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
    .collect()
}

fn panel() -> TreatmentPanel {
  let input = rows(include_str!("fixtures/did/input.csv"));
  let data = input
    .iter()
    .map(|r| TreatmentObservation {
      unit: r[0].to_string(),
      period: r[1] as i128,
      post: Some(r[2] == 1.),
      treated: Some(r[3] == 1.),
      controls: vec![Some(r[4]), Some(r[5])],
      outcome: Some(r[6]),
    })
    .collect();
  TreatmentPanel {
    id_variable: "id".into(),
    time_variable: "time".into(),
    outcome: "y".into(),
    controls: vec!["x".into(), "w".into()],
    treatment_variable: "treat".into(),
    post_variable: "post".into(),
    rows: data,
  }
}

fn check(a: f64, b: f64) {
  // R uses explicit dummy variables. Allow small QR and t-tail differences
  // in the unbalanced, scaled design, well below display precision.
  assert!((a - b).abs() <= 2e-9 * (1. + b.abs()), "{a} != {b}");
}

#[test]
fn unbalanced_panel_all_covariances_and_current_indices_match_r_dummies() {
  let data = panel();
  let reference = rows(include_str!("fixtures/did/did_reference.csv"));
  let predictions = rows(include_str!("fixtures/did/did_predictions.csv"));
  for (column, mode) in [
    CovarianceType::NonRobust,
    CovarianceType::RobustHc1,
    CovarianceType::Cluster("id".into()),
  ]
  .into_iter()
  .enumerate()
  {
    let r = fit_did(&data, mode).unwrap();
    assert_eq!(r.sample.retained_indices, (0..169).collect::<Vec<_>>());
    assert_eq!(
      (r.period_count, r.pre_period_count, r.treated_units),
      (4, 2, 15)
    );
    assert_eq!(r.covariance.parameter_names, ["x", "w", "did_interaction"]);
    let mut cells = vec![
      r.observation_count as f64,
      r.group_count as f64,
      r.df_residual as f64,
      r.inference_degrees_of_freedom as f64,
    ];
    cells.extend(r.cells.iter().map(|c| c.count as f64));
    cells.extend(r.cells.iter().map(|c| c.mean));
    cells.push(r.raw_diff_in_diff);
    for c in &r.coefficients {
      cells.extend([
        c.value,
        c.standard_error,
        c.statistic.unwrap(),
        c.p_value.unwrap(),
        c.confidence_lower.unwrap(),
        c.confidence_upper.unwrap(),
      ]);
    }
    cells.extend(r.covariance.matrix.iter().flatten());
    assert_eq!(cells.len(), reference.len());
    for (actual, row) in cells.into_iter().zip(&reference) {
      check(actual, row[column]);
    }
    let model = r.inference_model();
    assert_eq!(model.degrees_of_freedom, r.inference_degrees_of_freedom);
    assert_eq!(model.covariance, r.covariance);
    assert_eq!(predictions.len(), data.rows.len());
    for (row, reference) in data.rows.iter().zip(&predictions) {
      let x = row.controls.iter().map(|v| v.unwrap()).collect::<Vec<_>>();
      check(
        r.index(&x, row.treated.unwrap(), row.post.unwrap())
          .unwrap(),
        reference[5],
      );
    }
  }
}

#[test]
fn paired_changes_and_informative_rows_include_no_one_sided_units() {
  let mut data = panel();
  data.controls.clear();
  data.rows.clear();
  // Control changes 1,2,3 and treated changes 4,6,8 give an effect of 4.
  for (i, delta) in [1., 2., 3., 4., 6., 8., 0.].into_iter().enumerate() {
    for period in [1, 0] {
      data.rows.push(TreatmentObservation {
        unit: format!("unit {i}"),
        period,
        post: Some(period == 1),
        treated: Some(i >= 3),
        controls: vec![],
        outcome: (!(i == 6 && period == 0)).then_some(17. * i as f64 + period as f64 * delta),
      });
    }
  }
  let r = fit_did(&data, CovarianceType::NonRobust).unwrap();
  assert_eq!(
    (
      r.observation_count,
      r.complete_observations,
      r.sample.dropped_observations
    ),
    (12, 13, 2)
  );
  assert_eq!(
    (r.candidate_group_count, r.group_count, r.df_residual),
    (7, 6, 4)
  );
  assert_eq!(r.sample.retained_indices, (0..12).collect::<Vec<_>>());
  check(r.raw_diff_in_diff, 4.);
  check(r.coefficients[0].value, 4.);
  check(r.covariance.matrix[0][0], 5. / 3.);
  let mut changed = data.clone();
  changed.rows.reverse();
  for (i, row) in changed.rows.iter_mut().enumerate() {
    row.outcome = row
      .outcome
      .map(|y| y + 5e10 * (i / 2) as f64 + 7200. * row.period as f64);
  }
  let other = fit_did(&changed, CovarianceType::RobustHc1).unwrap();
  check(other.coefficients[0].value, 4.);
  check(other.covariance.matrix[0][0], 5. / 3.);
}

#[test]
fn reject_mixed_assignment_timing_missing_overlap_and_absorbed_controls() {
  let fails = |data: &TreatmentPanel| assert!(fit_did(data, CovarianceType::NonRobust).is_err());
  let mut data = panel();
  data.rows[0].treated = Some(!data.rows[0].treated.unwrap());
  fails(&data);
  let mut data = panel();
  data.rows[0].post = Some(!data.rows[0].post.unwrap());
  fails(&data);
  let mut data = panel();
  for row in &mut data.rows {
    row.post = Some(row.period == 2);
  }
  fails(&data);
  let mut data = panel();
  data.rows.retain(|r| r.period != 1 || !r.treated.unwrap());
  fails(&data);
  let mut data = panel();
  for row in &mut data.rows {
    row.controls[0] = Some(row.period as f64);
  }
  fails(&data);
  for row in &mut data.rows {
    row.controls[0] = Some(1.);
  }
  fails(&data);
  let mut data = panel();
  data.rows.push(data.rows[0].clone());
  fails(&data);
  assert!(fit_did(&panel(), CovarianceType::Cluster("time".into())).is_err());
}

#[test]
fn only_the_binary_post_key_may_overlap_the_model() {
  let mut p = panel();
  p.id_variable = "x".into();
  assert!(fit_did(&p, CovarianceType::NonRobust).is_err());
  p.id_variable = "id".into();
  p.time_variable = "post".into();
  assert!(fit_did(&p, CovarianceType::NonRobust).is_err());
  p.rows.retain(|r| r.period == 2 || r.period == 3);
  for r in &mut p.rows {
    r.period -= 2;
  }
  assert_eq!(
    fit_did(&p, CovarianceType::NonRobust).unwrap().period_count,
    2
  );
}
