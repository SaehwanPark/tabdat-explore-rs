use tabdat_stats::{
  ArConfidenceSetShape as Shape, InstrumentalVariablesProblem,
  subset_anderson_rubin_confidence_set as ci, subset_anderson_rubin_test as test,
};

fn fixture(controls: bool) -> InstrumentalVariablesProblem {
  let rows = include_str!("fixtures/robust_ar_data.csv")
    .lines()
    .skip(1)
    .filter_map(|line| {
      line
        .split(',')
        .skip(1)
        .take(7)
        .map(|s| s.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()
    })
    .collect::<Vec<_>>();
  assert_eq!(rows.len(), 70);
  InstrumentalVariablesProblem {
    outcome: "y".into(),
    response: rows.iter().map(|r| r[0]).collect(),
    include_intercept: controls,
    exogenous_names: if controls {
      vec!["w".into()]
    } else {
      Vec::new()
    },
    exogenous: rows
      .iter()
      .map(|r| if controls { vec![r[1]] } else { Vec::new() })
      .collect(),
    endogenous_names: vec!["x1".into(), "x2".into()],
    endogenous: rows.iter().map(|r| r[2..4].to_vec()).collect(),
    instrument_names: vec!["z1".into(), "z2".into(), "z3".into()],
    instruments: rows.iter().map(|r| r[4..].to_vec()).collect(),
    sample: None,
  }
}

fn near(x: f64, y: f64) {
  assert!((x - y).abs() < 1e-9 * (1. + y.abs()), "{x} vs {y}");
}

fn check(p: &InstrumentalVariablesProblem, name: &str, null: f64, stat: f64, tail: f64) {
  let out = test(p, &[name.into()], &[null]).unwrap();
  assert_eq!(out.design.degrees_of_freedom, 2);
  assert_eq!(
    out.design.auxiliary_residual_df,
    if p.include_intercept { 65 } else { 67 }
  );
  near(out.statistic, stat);
  near(out.p_value, tail);
}

#[test]
fn subset_ratio_and_closed_boundaries_match_base_r_generalized_roots() {
  // examples/mma04p4ivweak/reference_ar_subset.R (base R 4.6.2).
  let p = fixture(true);
  check(&p, "x1", 1.7, 2.391699570605479, 0.302446830076414);
  check(&p, "x2", -0.6, 1.320137974796917, 0.51681567949263);
  let result = ci(&p, "x1", 95.).unwrap();
  assert_eq!(result.design.nuisance_endogenous, ["x2"]);
  assert_eq!(result.shape, Shape::Bounded);
  assert!(!result.all_real_conservative_fallback);
  let part = &result.intervals[0];
  near(part.lower.unwrap(), 1.355435139196167);
  near(part.upper.unwrap(), 3.016527375218999);
  let mut changed = p.clone();
  for z in &mut changed.instruments {
    z.swap(0, 1);
    z[2] *= -1e7;
  }
  changed.instrument_names.swap(0, 1);
  for x in &mut changed.endogenous {
    x[0] *= -1e-4;
    x[1] *= 1e6;
  }
  let r = ci(&changed, "x1", 95.).unwrap();
  near(-1e-4 * r.intervals[0].upper.unwrap(), part.lower.unwrap());
  near(-1e-4 * r.intervals[0].lower.unwrap(), part.upper.unwrap());
  check(
    &changed,
    "x1",
    -17000.,
    2.391699570605479,
    0.302446830076414,
  );
}

#[test]
fn indefinite_nuisance_curvature_accepts_all_and_two_rays_follow_direct_tests() {
  let p = fixture(false);
  check(&p, "x1", 1.7, 1.375252524574403, 0.502768093313773);
  check(&p, "x2", -0.6, 10.21674249928371, 0.006045922206516);
  let narrow = ci(&p, "x1", 90.).unwrap();
  assert_eq!(narrow.shape, Shape::Bounded);
  near(narrow.intervals[0].lower.unwrap(), -4.503850520901476);
  near(narrow.intervals[0].upper.unwrap(), 3.254734607638828);
  let wide = ci(&p, "x1", 95.).unwrap();
  assert_eq!(wide.shape, Shape::AllReal);
  assert!(!wide.all_real_conservative_fallback);
  for b in [-10000., -10., 0., 1.7, 3.3, 4., 10000.] {
    assert!(test(&p, &["x1".into()], &[b]).unwrap().p_value > 0.05);
  }
  let split = ci(&p, "x2", 95.).unwrap();
  assert_eq!(split.shape, Shape::Disjoint);
  let left = split.intervals[0].upper.unwrap();
  let right = split.intervals[1].lower.unwrap();
  near(left, -33.49696387870664);
  near(right, 0.115628355330407);
  for b in [left, right] {
    near(test(&p, &["x2".into()], &[b]).unwrap().p_value, 0.05);
  }
  for (b, accepted) in [
    (left - 1., true),
    (left + 1., false),
    (right - 0.01, false),
    (right + 0.01, true),
  ] {
    assert_eq!(
      test(&p, &["x2".into()], &[b]).unwrap().p_value >= 0.05,
      accepted
    );
  }
}

#[test]
fn protects_nuisance_rank_and_rejects_invalid_subsets_or_undefined_variance() {
  let mut p = fixture(true);
  for (names, null) in [
    (vec![], vec![]),
    (vec!["x1"], vec![]),
    (vec!["w"], vec![1.]),
    (vec!["x1", "x2"], vec![1., 1.]),
    (vec!["x1"], vec![f64::NAN]),
  ] {
    assert!(
      test(
        &p,
        &names.into_iter().map(String::from).collect::<Vec<_>>(),
        &null
      )
      .is_err()
    );
  }
  for level in [0., 100., f64::NAN, 1e-200] {
    assert!(ci(&p, "x1", level).is_err());
  }
  for (x, z) in p.endogenous.iter_mut().zip(&p.instruments) {
    x[1] = z[0];
  }
  assert!(test(&p, &["x1".into()], &[0.]).is_err());
  assert!(ci(&p, "x1", 95.).is_err());
  let mut p = fixture(true);
  p.response = p.endogenous.iter().map(|x| 2. * x[0] + x[1]).collect();
  assert!(test(&p, &["x1".into()], &[2.]).is_err());
  assert!(ci(&p, "x1", 95.).is_err());
}

#[test]
fn distinguishes_boundary_fallback_from_flat_target_innovation() {
  let mut p = fixture(true);
  // Orthogonal cosines have equal norm. Choose the nuisance concentration
  // to coincide with qchisq(.95,2) (base R) after the df scaling.
  let strength = (5.99146454710798_f64 / 65.).sqrt();
  for i in 0..70 {
    let basis = |j: usize| (std::f64::consts::TAU * (i * j) as f64 / 70.).cos();
    p.exogenous[i][0] = basis(1);
    p.instruments[i] = vec![basis(2), basis(3), basis(4)];
    p.endogenous[i] = vec![basis(2) + basis(5), strength * basis(3) + basis(6)];
    p.response[i] = 0.2 * p.endogenous[i][0] + 0.3 * p.endogenous[i][1] + basis(7);
  }
  let set = ci(&p, "x1", 95.).unwrap();
  assert_eq!(set.shape, Shape::AllReal);
  assert!(set.all_real_conservative_fallback);
  assert_eq!(ci(&p, "x1", 90.).unwrap().shape, Shape::Bounded);
  // As in DATA66, two endogenous columns can sum to an instrument
  // after removing controls. The sole nuisance innovation still has rank.
  for i in 0..70 {
    p.endogenous[i][1] += p.instruments[i][1];
    p.endogenous[i][0] = p.instruments[i][0] - p.endogenous[i][1] - 6.;
    p.response[i] = 0.2 * p.endogenous[i][0]
      + 0.3 * p.endogenous[i][1]
      + (std::f64::consts::TAU * (7 * i) as f64 / 70.).cos();
  }
  let set = ci(&p, "x1", 95.).unwrap();
  assert_eq!(set.shape, Shape::Bounded);
  let interval = &set.intervals[0];
  // With a target innovation of zero the remaining target direction is
  // orthogonal to the nuisance direction. The endpoints follow directly.
  near(interval.lower.unwrap(), 0.2 - strength);
  near(interval.upper.unwrap(), 0.2 + strength);
  for b in [0.2 - strength, 0.2 + strength] {
    near(test(&p, &["x1".into()], &[b]).unwrap().p_value, 0.05);
  }
}
