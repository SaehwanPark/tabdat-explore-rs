use tabdat_stats::{
  CoxBaselineCurve, CoxOptions, CoxPredictionKind::*, CoxProblem, CoxSampling, EstimationSample,
  cox_predict_interval, cox_predict_row, fit_cox_intervals, fit_cox_with_kp,
};

macro_rules! csv {
  ($name:literal) => {
    include_str!(concat!("fixtures/cox_intervals/", $name, ".csv"))
  };
}

fn rows(text: &str, skip: usize) -> Vec<Vec<f64>> {
  text
    .lines()
    .skip(1)
    .map(|line| {
      line
        .split(',')
        .skip(skip)
        .map(|s| s.parse().unwrap())
        .collect()
    })
    .collect()
}

fn example(cluster: bool) -> (CoxProblem, Vec<f64>) {
  let data = rows(csv!("observations"), 0);
  let n = data.len();
  let p = CoxProblem {
    time_variable: "stop".into(),
    failure_variable: "event".into(),
    predictor_names: vec!["x".into(), "z".into()],
    time: data.iter().map(|r| r[1]).collect(),
    events: data.iter().map(|r| r[2]).collect(),
    design_matrix: data.iter().map(|r| r[4..].to_vec()).collect(),
    sample: Some(
      EstimationSample::new(
        (0..n).collect(),
        n,
        0,
        None,
        cluster.then(|| data.iter().map(|r| r[3].to_string()).collect()),
      )
      .unwrap(),
    ),
  };
  (p, data.iter().map(|r| r[0]).collect())
}

fn check(x: f64, y: f64) {
  // Separate Newton stopping rules and 1e-14 absolute KP root tolerance.
  assert!((x - y).abs() < 1e-9 * (1. + y.abs()), "{x} vs {y}");
}

#[test]
fn counting_process_breslow_and_grouped_martingale_covariance_match_survival() {
  for (covariance, summary, robust, cluster) in [
    (csv!("model"), csv!("model_summary"), false, false),
    (csv!("robust"), csv!("robust_summary"), true, false),
    (csv!("cluster"), csv!("cluster_summary"), false, true),
  ] {
    let (p, a) = example(cluster);
    let design = CoxSampling {
      entry: Some(("start", &a)),
      cluster_variable: cluster.then_some("id"),
    };
    let fit = fit_cox_intervals(
      &p,
      &CoxOptions {
        robust,
        ..Default::default()
      },
      true,
      design,
    )
    .unwrap();
    assert_eq!(fit.observation_count, 72);
    assert_eq!(fit.failure_count, 30);
    assert_eq!(fit.cluster_count, cluster.then_some(36));
    assert_eq!(fit.robust, robust || cluster);
    check(
      fit.covariance_correction,
      if cluster {
        36. / 35.
      } else if robust {
        72. / 71.
      } else {
        1.
      },
    );
    let reference = rows(summary, 0);
    let r = &reference[0];
    check(fit.null_log_likelihood, r[4]);
    check(fit.log_likelihood, r[5]);
    check(fit.likelihood_ratio, r[6]);
    if fit.robust {
      assert_eq!(fit.likelihood_ratio_p_value, None);
    } else {
      check(fit.likelihood_ratio_p_value.unwrap(), r[7]);
    }
    check(fit.omnibus_wald.statistic.unwrap(), r[8]);
    check(fit.omnibus_wald.p_value.unwrap(), r[9]);
    let mut compared = 0;
    for (j, row) in rows(covariance, 1).iter().enumerate() {
      let c = &fit.coefficients[j];
      for (i, x) in [
        fit.baseline_reference_values[j],
        c.value,
        c.standard_error,
        c.statistic.unwrap(),
        c.p_value.unwrap(),
        c.confidence_lower.unwrap(),
        c.confidence_upper.unwrap(),
        fit.covariance_matrix[j][0],
        fit.covariance_matrix[j][1],
      ]
      .iter()
      .enumerate()
      {
        check(*x, row[i]);
        compared += 1;
      }
    }
    assert_eq!(fit.baseline.len(), 12);
    for (j, row) in rows(csv!("baseline"), 0).iter().enumerate() {
      let knot = &fit.baseline[j];
      let kp = &fit.kp_baseline.as_ref().unwrap()[j];
      for (i, x) in [
        knot.time,
        knot.risk_count as f64,
        knot.event_count as f64,
        knot.increment.unwrap(),
        knot.cumulative_hazard.unwrap(),
        knot.survival,
        kp.survival,
      ]
      .iter()
      .enumerate()
      {
        check(*x, row[i]);
        compared += 1;
      }
    }
    for (i, row) in rows(csv!("predictions"), 1).iter().enumerate() {
      let predicted =
        |kind| cox_predict_interval(&fit, &p.design_matrix[i], a[i], p.time[i], kind).unwrap();
      for (j, kind) in [Xb, CumulativeHazard, Survival, KpSurvival, HazardJump]
        .iter()
        .enumerate()
      {
        check(predicted(*kind), row[j]);
        compared += 1;
      }
      check(fit.fitted_cumulative_hazard[i], row[1]);
      check(fit.fitted_martingale[i], row[5]);
      compared += 2;
    }
    assert_eq!(compared, 606);
    assert!(cox_predict_row(&fit, &p.design_matrix[0], Some(4.), Survival).is_err());
  }
}

fn base(time: &[f64], events: &[f64]) -> CoxProblem {
  CoxProblem {
    time_variable: "t".into(),
    failure_variable: "d".into(),
    predictor_names: vec![],
    time: time.to_vec(),
    events: events.to_vec(),
    design_matrix: vec![vec![]; time.len()],
    sample: None,
  }
}

#[test]
fn exhausted_risk_set_retains_zero_origin_curve_but_new_subjects_can_survive() {
  let p = base(&[1., 2., 2., 3., 4.], &[1., 1., 0., 0., 1.]);
  let a = [0., 1., 1., 1.5, 2.];
  let fit = fit_cox_intervals(
    &p,
    &CoxOptions::default(),
    true,
    CoxSampling {
      entry: Some(("a", &a)),
      cluster_variable: None,
    },
  )
  .unwrap();
  assert_eq!(
    fit
      .baseline
      .iter()
      .map(|k| k.risk_count)
      .collect::<Vec<_>>(),
    [1, 3, 1]
  );
  assert!(
    fit
      .kp_baseline
      .as_ref()
      .unwrap()
      .iter()
      .all(|k| k.survival == 0.)
  );
  let q = |a, t, kind| cox_predict_interval(&fit, &[], a, t, kind).unwrap();
  check(q(1., 2., KpSurvival), 2. / 3.);
  check(q(1., 2., CumulativeHazard), 1. / 3.);
  check(q(1., 2., Survival), (-1_f64 / 3.).exp());
  assert_eq!(q(0., 2., KpSurvival), 0.);
  assert_eq!(q(2., 3., Survival), 1.);
  assert_eq!(q(2., 3., CumulativeHazard), 0.);
  assert_eq!(q(2., 4., KpSurvival), 0.);
  let km = CoxBaselineCurve::new(&fit, KpSurvival, 95.).unwrap();
  let h = CoxBaselineCurve::new(&fit, CumulativeHazard, 95.).unwrap();
  let s = CoxBaselineCurve::new(&fit, Survival, 95.).unwrap();
  assert_eq!(km.at(2.).unwrap().standard_error, None);
  assert_eq!(km.between(0., 2.).unwrap().lower, None);
  check(
    km.between(1., 2.).unwrap().standard_error.unwrap(),
    2. / 3. / 6_f64.sqrt(),
  );
  check(h.between(1., 2.).unwrap().standard_error.unwrap(), 1. / 3.);
  check(
    s.between(1., 2.).unwrap().standard_error.unwrap(),
    (-1_f64 / 3.).exp() / 3.,
  );
  assert_eq!(km.between(2., 3.).unwrap().lower, Some(1.));
  assert!(km.between(3., 3.).is_err());
  assert!(cox_predict_interval(&fit, &[], 3., 2., Survival).is_err());
}

#[test]
fn zero_entry_identity_split_spells_and_cluster_rank() {
  let (mut p, _) = example(false);
  let a = vec![0.; p.time.len()];
  let opts = CoxOptions::default();
  let zero = fit_cox_intervals(
    &p,
    &opts,
    true,
    CoxSampling {
      entry: Some(("a", &a)),
      cluster_variable: None,
    },
  )
  .unwrap();
  let legacy = fit_cox_with_kp(&p, &opts).unwrap();
  assert_eq!(zero.baseline, legacy.baseline);
  assert_eq!(zero.coefficients, legacy.coefficients);
  for i in 0..p.time.len() {
    for k in [KpSurvival, CumulativeHazard, Survival] {
      check(
        cox_predict_interval(&zero, &p.design_matrix[i], 0., p.time[i], k).unwrap(),
        cox_predict_row(&legacy, &p.design_matrix[i], Some(p.time[i]), k).unwrap(),
      );
    }
  }
  let n = p.time.len();
  let names = (0..n).map(|i| format!("g{i}")).collect::<Vec<_>>();
  let grouped = CoxSampling {
    entry: None,
    cluster_variable: Some("id"),
  };
  p.sample.as_mut().unwrap().cluster_groups = Some(names.clone());
  let unsplit = fit_cox_intervals(&p, &opts, false, grouped).unwrap();
  let mut starts = vec![0.; n];
  for i in 0..n {
    starts.push(p.time[i] / 2.);
    p.time.push(p.time[i]);
    p.time[i] /= 2.;
    p.events.push(p.events[i]);
    p.events[i] = 0.;
    p.design_matrix.push(p.design_matrix[i].clone());
  }
  p.sample = Some(
    EstimationSample::new(
      (0..2 * n).collect(),
      2 * n,
      0,
      None,
      Some([names.clone(), names].concat()),
    )
    .unwrap(),
  );
  let spec = CoxSampling {
    entry: Some(("start", &starts)),
    ..grouped
  };
  let split = fit_cox_intervals(&p, &opts, false, spec).unwrap();
  check(split.log_likelihood, unsplit.log_likelihood);
  for j in 0..2 {
    check(split.coefficients[j].value, unsplit.coefficients[j].value);
    for l in 0..2 {
      check(
        split.covariance_matrix[j][l],
        unsplit.covariance_matrix[j][l],
      );
    }
  }
  p.sample.as_mut().unwrap().cluster_groups =
    Some((0..2 * n).map(|i| (i % 2).to_string()).collect());
  let rank = fit_cox_intervals(&p, &opts, false, spec).unwrap();
  assert_eq!(
    rank.omnibus_wald.unavailable_reason.as_deref(),
    Some("insufficient_cluster_rank")
  );
}

#[test]
fn reject_invalid_intervals_inconsistent_group_options_and_excessive_work() {
  let opts = CoxOptions::default();
  let (mut p, mut start) = example(true);
  let spec = |p: &CoxProblem, a: &[f64], o: &CoxOptions| {
    fit_cox_intervals(
      p,
      o,
      false,
      CoxSampling {
        entry: Some(("s", a)),
        cluster_variable: Some("id"),
      },
    )
  };
  assert!(spec(&p, &start[1..], &opts).is_err());
  assert!(
    spec(
      &p,
      &start,
      &CoxOptions {
        robust: true,
        ..Default::default()
      }
    )
    .is_err()
  );
  for input in [p.time[0], -0.1, f64::NAN, f64::INFINITY] {
    start[0] = input;
    assert!(spec(&p, &start, &opts).is_err());
  }
  start[0] = 0.;
  p.sample.as_mut().unwrap().cluster_groups = Some(vec!["one".into(); start.len()]);
  assert!(spec(&p, &start, &opts).is_err());
  p.sample = None;
  assert!(spec(&p, &start, &opts).is_err());
  let big = base(
    &(1..=4500).map(|i| i as f64).collect::<Vec<_>>(),
    &vec![1.; 4500],
  );
  let times = vec![0.5; 4500];
  assert!(
    fit_cox_intervals(
      &big,
      &opts,
      false,
      CoxSampling {
        entry: Some(("a", &times)),
        cluster_variable: None
      }
    )
    .unwrap_err()
    .to_string()
    .contains("20000000")
  );
}

#[test]
fn row_permutation_and_cluster_relabeling_preserve_joint_inference() {
  let (mut p, mut start) = example(true);
  let solve = |p: &CoxProblem, a: &[f64]| {
    fit_cox_intervals(
      p,
      &CoxOptions::default(),
      true,
      CoxSampling {
        entry: Some(("s", a)),
        cluster_variable: Some("id"),
      },
    )
    .unwrap()
  };
  let a = solve(&p, &start);
  let sample = p.sample.as_mut().unwrap();
  let labels = sample.cluster_groups.as_mut().unwrap();
  for label in labels.iter_mut() {
    *label = format!("patient-{:03}", 100 - label.parse::<usize>().unwrap());
  }
  labels.reverse();
  start.reverse();
  p.events.reverse();
  p.time.reverse();
  p.design_matrix.reverse();
  let b = solve(&p, &start);
  check(a.log_likelihood, b.log_likelihood);
  check(
    a.omnibus_wald.statistic.unwrap(),
    b.omnibus_wald.statistic.unwrap(),
  );
  for (l, r) in a.coefficients.iter().zip(&b.coefficients) {
    check(l.value, r.value);
  }
  for (l, r) in a
    .covariance_matrix
    .iter()
    .flatten()
    .zip(b.covariance_matrix.iter().flatten())
  {
    check(*l, *r);
  }
  for (l, r) in a
    .fitted_martingale
    .iter()
    .zip(b.fitted_martingale.iter().rev())
  {
    check(*l, *r);
  }
}

#[test]
fn time_interaction_scores_match_cox_zph_and_keep_rank_ties_and_delayed_entry() {
  use tabdat_stats::CoxTimeScale::*;
  for (scale, reversed) in [(1., false), (1e80, true), (1e-80, false)] {
    let (mut p, mut start) = example(false);
    for x in start.iter_mut().chain(&mut p.time) {
      *x *= scale;
    }
    if reversed {
      p.time.reverse();
      p.events.reverse();
      p.design_matrix.reverse();
      start.reverse();
      p.sample.as_mut().unwrap().retained_indices.reverse();
    }
    let fit = fit_cox_intervals(
      &p,
      &CoxOptions::default(),
      true,
      CoxSampling {
        entry: Some(("start", &start)),
        cluster_variable: None,
      },
    )
    .unwrap();
    let mut lines = csv!("ph").lines().skip(1);
    for (transform, label) in [
      (Identity, "identity"),
      (Log, "log"),
      (Rank, "rank"),
      (Km, "km"),
    ] {
      let test = fit.ph_test(transform, true).unwrap();
      assert_eq!(
        (
          test.observation_count,
          test.failure_count,
          test.distinct_failure_times
        ),
        (72, 30, 12)
      );
      assert_eq!(test.degrees_of_freedom, 2);
      assert_eq!(test.terms.len(), 2);
      let mut compare = |name: &str, stat: f64, df: usize, tail: f64| {
        let cells: Vec<_> = lines.next().unwrap().split(',').collect();
        assert_eq!(&cells[..2], &[label, name]);
        check(stat, cells[2].parse().unwrap());
        assert_eq!(df, cells[3].parse::<usize>().unwrap());
        check(tail, cells[4].parse().unwrap());
      };
      for term in &test.terms {
        compare(&term.name, term.statistic, 1, term.p_value);
      }
      compare("GLOBAL", test.statistic, 2, test.p_value);
      let concise = fit.ph_test(transform, false).unwrap();
      assert!(concise.terms.is_empty());
      assert_eq!(test.statistic, concise.statistic);
    }
    assert!(lines.next().is_none());
  }
}

#[test]
fn unidentifiable_time_terms_do_not_discard_an_otherwise_usable_fit() {
  use tabdat_stats::{CoxTimeScale::*, fit_cox};
  let (mut p, _) = example(false);
  p.time.fill(1.);
  let fit = fit_cox(&p, &CoxOptions::default()).unwrap();
  assert!(fit.ph_test(Identity, true).is_err());
  assert_eq!(fit.baseline.len(), 1);
  assert_eq!(fit.fitted_survival.len(), 72);
  // Only one covariate value is at risk after the first knot.
  p.predictor_names.truncate(1);
  for i in 0..72 {
    p.time[i] = if i < 48 { 1. } else { 2. };
    p.design_matrix[i] = vec![if i < 48 { (i % 3) as f64 } else { 1. }];
  }
  let fit = fit_cox(&p, &CoxOptions::default()).unwrap();
  assert_eq!(fit.baseline.len(), 2);
  for t in [Identity, Log, Rank, Km] {
    assert!(fit.ph_test(t, false).is_err());
  }
  let robust = fit_cox(
    &p,
    &CoxOptions {
      robust: true,
      ..Default::default()
    },
  )
  .unwrap();
  assert!(robust.ph_diagnostics.is_none());
  assert!(robust.ph_test(Identity, false).is_err());
}

#[test]
fn stratified_risk_sets_share_slopes_and_keep_cross_stratum_cluster_scores() {
  check_stratified_intervals(tabdat_stats::CoxTies::Breslow);
}

#[test]
fn efron_fractional_exposures_match_individual_and_clustered_scores_and_ph_tests() {
  check_stratified_intervals(tabdat_stats::CoxTies::Efron);
}

#[test]
fn exactp_ph_information_matches_enumerated_subsets_and_r_survival() {
  check_stratified_intervals(tabdat_stats::CoxTies::Exactp);
}

fn check_stratified_intervals(ties: tabdat_stats::CoxTies) {
  use tabdat_stats::{CoxTies, CoxTimeScale, fit_cox_with_ties};
  macro_rules! fixture {
    (sandwich $name:literal) => {
      match ties {
        CoxTies::Breslow => include_str!(concat!("fixtures/cox_intervals/strata/", $name, ".csv")),
        CoxTies::Efron => include_str!(concat!("fixtures/cox_intervals/efron/", $name, ".csv")),
        CoxTies::Exactp => "", // rejected before any sandwich comparisons
      }
    };
    ($name:literal) => {
      match ties {
        CoxTies::Breslow => include_str!(concat!("fixtures/cox_intervals/strata/", $name, ".csv")),
        CoxTies::Efron => include_str!(concat!("fixtures/cox_intervals/efron/", $name, ".csv")),
        CoxTies::Exactp => include_str!(concat!("fixtures/cox_intervals/exactp/", $name, ".csv")),
      }
    };
  }

  let observations = rows(csv!("observations"), 0);
  let labels = observations
    .iter()
    .map(|r| (((r[3] + r[0]) as i32) % 2).to_string())
    .collect::<Vec<_>>();
  let points = rows(fixture!("points"), 0);
  let knots = rows(fixture!("knots"), 0);
  assert_eq!((points.len(), knots.len()), (72, 18));
  for (covariance, summary, robust, cluster) in [
    (fixture!("model"), fixture!("model_summary"), false, false),
    (
      fixture!(sandwich "robust"),
      fixture!(sandwich "robust_summary"),
      true,
      false,
    ),
    (
      fixture!(sandwich "cluster"),
      fixture!(sandwich "cluster_summary"),
      false,
      true,
    ),
  ] {
    let (p, a) = example(cluster);
    let sampling = CoxSampling {
      entry: Some(("start", &a)),
      cluster_variable: cluster.then_some("id"),
    };
    let opt = CoxOptions {
      robust,
      ..Default::default()
    };
    let fit = fit_cox_with_ties(&p, &opt, true, sampling, Some(("g", &labels)), ties);
    if ties == CoxTies::Exactp && (robust || cluster) {
      assert!(
        fit
          .unwrap_err()
          .to_string()
          .contains("exactp requires model-based")
      );
      continue;
    }
    let fit = fit.unwrap();
    assert!(fit.has_product_limit());
    assert!(
      fit.baseline.is_empty()
        && fit.baseline_reference_values.is_empty()
        && fit.kp_baseline.is_none()
    );
    assert!(fit.baseline_for(None).is_err() && fit.baseline_for(Some("unseen")).is_err());
    assert!(cox_predict_interval(&fit, &p.design_matrix[0], 0., 1., Survival).is_err());
    assert!(cox_predict_row(&fit, &p.design_matrix[0], None, Xb).is_ok());
    let r = &rows(summary, 0)[0];
    check(fit.null_log_likelihood, r[4]);
    check(fit.log_likelihood, r[5]);
    check(fit.likelihood_ratio, r[6]);
    assert_eq!(fit.robust, robust || cluster);
    if robust || cluster {
      assert!(fit.likelihood_ratio_p_value.is_none() && fit.ph_diagnostics.is_none());
    } else {
      check(fit.likelihood_ratio_p_value.unwrap(), r[7]);
      let expected = rows(fixture!("ph"), 2);
      for (j, scale) in [
        CoxTimeScale::Identity,
        CoxTimeScale::Log,
        CoxTimeScale::Rank,
        CoxTimeScale::Km,
      ]
      .into_iter()
      .enumerate()
      {
        let report = fit.ph_test(scale, true).unwrap();
        assert_eq!(report.ties, ties);
        assert_eq!(report.distinct_failure_times, 12);
        check(report.statistic, expected[j * 3 + 2][0]);
        check(report.p_value, expected[j * 3 + 2][2]);
        for (i, t) in report.terms.iter().enumerate() {
          check(t.statistic, expected[j * 3 + i][0]);
          check(t.p_value, expected[j * 3 + i][2]);
        }
      }
    }
    check(fit.omnibus_wald.statistic.unwrap(), r[8]);
    check(fit.omnibus_wald.p_value.unwrap(), r[9]);
    for (j, row) in rows(covariance, 1).iter().enumerate() {
      let c = &fit.coefficients[j];
      for (i, x) in [
        c.value,
        c.standard_error,
        c.statistic.unwrap(),
        c.p_value.unwrap(),
        c.confidence_lower.unwrap(),
        c.confidence_upper.unwrap(),
        fit.covariance_matrix[j][0],
        fit.covariance_matrix[j][1],
      ]
      .into_iter()
      .enumerate()
      {
        check(x, row[i]);
      }
    }
    let strata = fit.strata.as_ref().unwrap();
    assert_eq!(strata.variable, "g");
    assert_eq!(strata.levels.len(), 2);
    for (j, level) in strata.levels.iter().enumerate() {
      assert_eq!(level.key, j.to_string());
      assert_eq!(level.observation_count, 36);
      assert_eq!(level.failure_count, [14, 16][j]);
      assert_eq!(
        level.retained_indices,
        (0..72)
          .filter(|&i| labels[i] == level.key)
          .collect::<Vec<_>>()
      );
      let expected = knots
        .iter()
        .filter(|row| row[0] == j as f64)
        .collect::<Vec<_>>();
      assert_eq!(level.baseline.len(), expected.len());
      for (i, row) in expected.iter().enumerate() {
        let knot = &level.baseline[i];
        let kp = &level.kp_baseline.as_ref().unwrap()[i];
        assert_eq!(
          (knot.time, knot.risk_count, knot.event_count),
          (row[1], row[2] as usize, row[3] as usize)
        );
        check(knot.increment.unwrap(), row[4]);
        check(knot.cumulative_hazard.unwrap(), row[5]);
        check(knot.survival, row[6]);
        check(kp.survival, row[7]);
        if ties == CoxTies::Efron && knot.event_count > 1 {
          check(knot.log_failure_increment.unwrap().exp(), row[8]);
        } else {
          assert!(knot.log_failure_increment.is_none());
        }
      }
    }
    for (i, row) in points.iter().enumerate() {
      assert_eq!(row[0], (i + 1) as f64);
      assert_eq!(labels[i], row[1].to_string());
      let level = fit.baseline_for(Some(&labels[i])).unwrap();
      for (j, kind) in [Xb, CumulativeHazard, Survival, KpSurvival, HazardJump]
        .into_iter()
        .enumerate()
      {
        check(
          level
            .predict_interval(&p.design_matrix[i], a[i], p.time[i], kind)
            .unwrap(),
          row[j + 2],
        );
      }
      check(fit.fitted_cumulative_hazard[i], row[3]);
      check(fit.fitted_survival[i], row[4]);
      check(fit.fitted_martingale[i], row[7]);
      check(
        level
          .martingale(&p.design_matrix[i], Some(a[i]), p.time[i], p.events[i])
          .unwrap(),
        row[7],
      );
    }
  }
}

#[test]
fn separate_centering_removes_stratum_intercepts_and_rejects_aliases() {
  use tabdat_stats::fit_cox_stratified;
  let (mut p, a) = example(false);
  let labels = (0..72).map(|i| (i % 2).to_string()).collect::<Vec<_>>();
  let fit = |p: &CoxProblem, name: &str, keys: &[String]| {
    fit_cox_stratified(
      p,
      &Default::default(),
      false,
      CoxSampling {
        entry: Some(("start", &a)),
        cluster_variable: None,
      },
      Some((name, keys)),
    )
  };
  let original = fit(&p, "stratum", &labels).unwrap();
  for (i, row) in p.design_matrix.iter_mut().enumerate() {
    row[0] += if i % 2 == 0 { 10000. } else { -50000. };
  }
  let moved = fit(&p, "stratum", &labels).unwrap();
  check(moved.log_likelihood, original.log_likelihood);
  for (h, ref_h) in moved
    .fitted_cumulative_hazard
    .iter()
    .zip(&original.fitted_cumulative_hazard)
  {
    check(*h, *ref_h);
  }
  for bad in ["", "start", "stop", "event", "x", "z"] {
    assert!(fit(&p, bad, &labels).is_err());
  }
  assert!(fit(&p, "g", &labels[..71]).is_err());
  for (i, row) in p.design_matrix.iter_mut().enumerate() {
    row[1] = (i % 2) as f64;
  }
  assert!(fit(&p, "g", &labels).is_err());
  for (i, row) in p.design_matrix.iter_mut().enumerate() {
    row[0] = (i % 17) as f64;
    row[1] = row[0] + (i % 2) as f64;
  }
  assert!(fit(&p, "g", &labels).is_err());
}

#[test]
fn stratified_baseline_only_uses_local_risk_counts_and_preserves_event_free_levels() {
  use tabdat_stats::fit_cox_stratified;
  let p = base(&[1., 1., 2., 1., 2., 1., 3.], &[1., 0., 1., 1., 1., 0., 0.]);
  let keys = ["a", "a", "a", "b", "b", "c", "c"].map(String::from);
  let fit = fit_cox_stratified(
    &p,
    &Default::default(),
    true,
    Default::default(),
    Some(("g", &keys)),
  )
  .unwrap();
  assert!(CoxBaselineCurve::new(&fit, Survival, 95.).is_err());
  for (key, d) in [("a", 3.), ("b", 2.), ("c", f64::INFINITY)] {
    let level = fit.baseline_for(Some(key)).unwrap();
    let h = CoxBaselineCurve::from_baseline(level, CumulativeHazard, 95.)
      .unwrap()
      .at(1.)
      .unwrap();
    let kp = CoxBaselineCurve::from_baseline(level, KpSurvival, 95.)
      .unwrap()
      .at(1.)
      .unwrap();
    check(h.value, 1. / d);
    check(h.standard_error.unwrap(), 1. / d);
    check(kp.value, 1. - 1. / d);
    check(
      level.predict_row(&[], Some(1.), Survival).unwrap(),
      (-1. / d).exp(),
    );
    check(
      level.predict_row(&[], Some(4.), KpSurvival).unwrap(),
      if key == "c" { 1. } else { 0. },
    );
  }
}

#[test]
fn tied_baseline_and_effective_exposure_are_distinct_even_without_slopes() {
  use tabdat_stats::{CoxTies, fit_cox_with_ties};
  let p = base(&[1., 1., 1., 2., 3.], &[1., 1., 0., 1., 1.]);
  let fit = fit_cox_with_ties(
    &p,
    &Default::default(),
    true,
    CoxSampling::default(),
    None,
    CoxTies::Efron,
  )
  .unwrap();
  let baseline = fit.baseline_for(None).unwrap();
  // Efron substeps give 1/5 + 1/4 to a censor and 1/5 + (1/2)/4 to a
  // tied failure. R survival::survfit with ctype=2 uses the first pair.
  let h = CoxBaselineCurve::new(&fit, CumulativeHazard, 95.)
    .unwrap()
    .at(1.)
    .unwrap();
  check(h.value, 0.45);
  check(h.standard_error.unwrap(), (1. / 25. + 1. / 16.0f64).sqrt());
  check(
    baseline.predict_row(&[], Some(1.), KpSurvival).unwrap(),
    0.6,
  );
  check(
    baseline.predict_row(&[], Some(1.), HazardJump).unwrap(),
    0.45,
  );
  check(
    baseline.predict_row(&[], Some(1.5), HazardJump).unwrap(),
    0.,
  );
  for (i, r) in [0.675, 0.675, -0.45, 0.05, -0.95].into_iter().enumerate() {
    check(fit.fitted_martingale[i], r);
    check(
      baseline
        .martingale(&[], None, p.time[i], p.events[i])
        .unwrap(),
      r,
    );
  }
  check(baseline.martingale(&[], None, 1.5, 1.).unwrap(), 0.55);
  assert!(baseline.martingale(&[], Some(0.), 1., 1.).is_err());
  assert!(baseline.martingale(&[], None, 1., 0.99).is_err());
  let a = [0.; 5];
  let interval = fit_cox_with_ties(
    &p,
    &Default::default(),
    true,
    CoxSampling {
      entry: Some(("start", &a)),
      cluster_variable: None,
    },
    None,
    CoxTies::Efron,
  )
  .unwrap();
  let curve = CoxBaselineCurve::new(&interval, CumulativeHazard, 95.).unwrap();
  assert_eq!(curve.between(0., 1.).unwrap(), h);
  let local = curve.between(1., 2.).unwrap();
  check(local.value, 0.5);
  check(local.standard_error.unwrap(), 0.5);
}

#[test]
fn efron_and_exactp_equal_breslow_without_ties_and_efron_is_finite_at_full_depletion() {
  use tabdat_stats::{CoxTies, fit_cox_with_ties};
  let (mut p, _) = example(false);
  for (i, t) in p.time.iter_mut().enumerate() {
    *t = (i + 1) as f64;
  }
  let efron = |p: &CoxProblem| {
    fit_cox_with_ties(
      p,
      &Default::default(),
      true,
      Default::default(),
      None,
      CoxTies::Efron,
    )
    .unwrap()
  };
  let a = fit_cox_with_kp(&p, &Default::default()).unwrap();
  let b = efron(&p);
  let exact = fit_cox_with_ties(
    &p,
    &Default::default(),
    true,
    Default::default(),
    None,
    CoxTies::Exactp,
  )
  .unwrap();
  assert_eq!(exact.coefficients, a.coefficients);
  assert_eq!(exact.log_likelihood, a.log_likelihood);
  assert_eq!(exact.covariance_matrix, a.covariance_matrix);
  assert_eq!(exact.baseline, a.baseline);
  assert_eq!(a.coefficients, b.coefficients);
  assert_eq!(a.covariance_matrix, b.covariance_matrix);
  assert_eq!(a.baseline, b.baseline);
  assert_eq!(a.fitted_martingale, b.fitted_martingale);
  let q = base(&[2.; 200], &[1.; 200]);
  let fit = efron(&q);
  check(
    fit.baseline[0].increment.unwrap(),
    (1..=200).map(|j| 1. / j as f64).sum(),
  );
  assert_eq!(fit.kp_baseline.unwrap()[0].survival, 0.);
  for m in fit.fitted_martingale {
    check(m, 0.);
  }
  check(
    fit.null_log_likelihood,
    -(1..=200).map(|j| (j as f64).ln()).sum::<f64>(),
  );
}

#[test]
fn exactp_uniform_subsets_exceed_double_range_and_complete_depletion_is_uninformative() {
  use tabdat_stats::{CoxTies, fit_cox_with_ties};
  let exact = |p: &CoxProblem| {
    fit_cox_with_ties(
      p,
      &Default::default(),
      true,
      Default::default(),
      None,
      CoxTies::Exactp,
    )
  };
  let mut p = base(&[1.; 3343], &[0.; 3343]);
  p.events[..294].fill(1.);
  let fit = exact(&p).unwrap();
  // log(math.comb(3343,294)) with Python's exact integer binomial.
  assert!((fit.log_likelihood + 991.6874945402118).abs() < 1e-12);
  assert_eq!(fit.null_log_likelihood, fit.log_likelihood);
  let h = CoxBaselineCurve::new(&fit, CumulativeHazard, 95.)
    .unwrap()
    .at(1.)
    .unwrap();
  check(h.value, 294. / 3343.);
  check(h.standard_error.unwrap(), 294_f64.sqrt() / 3343.);
  check(fit.fitted_martingale[0], 1. - h.value);
  check(fit.fitted_martingale[294], -h.value);
  let mut p = base(&[1.; 5], &[1.; 5]);
  let fit = exact(&p).unwrap();
  assert_eq!(fit.log_likelihood, 0.);
  check(fit.baseline[0].increment.unwrap(), 1.);
  check(fit.kp_baseline.unwrap()[0].survival, 0.);
  p.predictor_names.push("x".into());
  p.design_matrix = (0..5).map(|i| vec![i as f64]).collect();
  assert!(exact(&p).unwrap_err().to_string().contains("singular"));
}

#[test]
fn exactp_limits_both_the_number_of_states_and_the_cost_of_covariance_updates() {
  use tabdat_stats::{CoxTies, fit_cox_with_ties};
  for (n, k, d) in [(4_000, 1, 1_300), (1_000, 64, 500)] {
    let mut p = base(&vec![1.; n], &vec![0.; n]);
    p.events[..d].fill(1.);
    p.predictor_names = (0..k).map(|j| format!("x{j}")).collect();
    p.design_matrix = (0..n)
      .map(|i| (0..k).map(|j| f64::from(i == j)).collect())
      .collect();
    let err = fit_cox_with_ties(
      &p,
      &Default::default(),
      false,
      Default::default(),
      None,
      CoxTies::Exactp,
    )
    .unwrap_err();
    assert!(err.to_string().contains("exactp exceeds"), "{err}");
  }
}
