use tabdat_stats::{
  CoxBaselineCurve, CoxOptions, CoxPredictionKind, CoxProblem, EstimationSample,
  ExitKind::{Censor, Continue, Failure},
  SurvivalInterval as I, fit_cox_with_kp, survival_table,
};

fn spells(group: &str) -> Vec<I> {
  include_str!("fixtures/survival_table/input.csv")
    .lines()
    .skip(1)
    .filter_map(|s| {
      let v = s.split(',').collect::<Vec<_>>();
      (group == "all" || v[3] == group).then(|| I {
        entry: v[0].parse().unwrap(),
        exit: v[1].parse().unwrap(),
        kind: if v[2] == "1" { Failure } else { Censor },
      })
    })
    .collect()
}
fn check(x: f64, y: f64) {
  assert!((x - y).abs() < 1e-12 * (1. + y.abs()), "{x} vs {y}");
}

#[test]
fn complete_grouped_and_pooled_curves_match_r_on_ties_and_strict_entry() {
  let mut count = 0;
  for group in ["all", "A", "B"] {
    let mut x = spells(group);
    let tab = survival_table(&x, 90.).unwrap();
    x.reverse();
    assert_eq!(survival_table(&x, 90.).unwrap(), tab);
    let mut refs = include_str!("fixtures/survival_table/reference.csv")
      .lines()
      .skip(1)
      .map(|s| s.split(',').collect::<Vec<_>>())
      .filter(|row| row[0] == group);
    for p in tab {
      let row = refs.next().unwrap();
      assert_eq!(p.time, row[1].parse::<f64>().unwrap());
      assert_eq!(p.continued, 0);
      for (n, r) in [p.at_risk, p.failures, p.censored]
        .into_iter()
        .zip(&row[2..5])
      {
        assert_eq!(n, r.parse::<usize>().unwrap());
      }
      let s = p.survival;
      let h = p.cumulative_hazard;
      let f = p.failure_probability();
      assert_eq!(f.value, 1. - s.value);
      assert_eq!(f.lower, s.upper.map(|x| 1. - x));
      assert_eq!(f.upper, s.lower.map(|x| 1. - x));
      assert_eq!(f.standard_error, s.standard_error);
      let fields = [
        Some(p.hazard_increment),
        Some(s.value),
        s.standard_error,
        s.lower,
        s.upper,
        Some(h.value),
        h.standard_error,
        h.lower,
        h.upper,
      ];
      for (x, r) in fields.into_iter().zip(&row[5..]) {
        if r.is_empty() {
          assert_eq!(x, None)
        } else {
          check(x.unwrap(), r.parse().unwrap());
        }
        count += 1;
      }
    }
    assert!(refs.next().is_none());
  }
  assert_eq!(count, 162);
}
#[test]
fn touching_splits_are_one_risk_member_and_continuations_are_not_censors() {
  let spells = [
    I {
      entry: 0.,
      exit: 2.,
      kind: Continue,
    },
    I {
      entry: 2.,
      exit: 4.,
      kind: Failure,
    },
    I {
      entry: 0.,
      exit: 2.,
      kind: Failure,
    },
    I {
      entry: 2.,
      exit: 3.,
      kind: Censor,
    },
  ];
  let table = survival_table(&spells, 95.).unwrap();
  let p = table[0];
  assert_eq!(
    (p.time, p.at_risk, p.failures, p.censored, p.continued),
    (2., 2, 1, 0, 1)
  );
  assert_eq!(table[1].at_risk, 2);
  check(p.survival.value, 0.5);
  assert_eq!(table[1].survival, p.survival);
  assert_eq!(table[2].survival.value, 0.);
  assert_eq!(table[2].survival.standard_error, None);
  let resumed = survival_table(&[spells[2], spells[1], spells[3]], 95.).unwrap();
  assert!(
    resumed
      .iter()
      .all(|p| p.survival.value == 0. && p.survival.upper.is_none())
  );
  check(resumed.last().unwrap().cumulative_hazard.value, 2.);
}
#[test]
fn single_spell_definition_agrees_with_both_unadjusted_cox_curves() {
  let mut x = spells("all");
  for r in &mut x {
    r.entry = 0.;
  }
  let problem = CoxProblem {
    time_variable: "t".into(),
    failure_variable: "d".into(),
    predictor_names: vec![],
    time: x.iter().map(|r| r.exit).collect(),
    events: x.iter().map(|r| f64::from(r.kind == Failure)).collect(),
    design_matrix: vec![vec![]; x.len()],
    sample: Some(EstimationSample::new((0..x.len()).collect(), x.len(), 0, None, None).unwrap()),
  };
  let fit = fit_cox_with_kp(&problem, &CoxOptions::default()).unwrap();
  let s = CoxBaselineCurve::new(&fit, CoxPredictionKind::KpSurvival, 95.).unwrap();
  let h = CoxBaselineCurve::new(&fit, CoxPredictionKind::CumulativeHazard, 95.).unwrap();
  for p in survival_table(&x, 95.).unwrap() {
    for (a, b) in [
      (p.survival, s.at(p.time).unwrap()),
      (p.cumulative_hazard, h.at(p.time).unwrap()),
    ] {
      check(a.value, b.value);
      check(a.standard_error.unwrap(), b.standard_error.unwrap());
      check(a.lower.unwrap(), b.lower.unwrap());
      check(a.upper.unwrap(), b.upper.unwrap());
    }
  }
}
#[test]
fn zero_failures_are_flat_and_invalid_support_or_levels_are_rejected() {
  let c = I {
    entry: 0.,
    exit: 1.,
    kind: Censor,
  };
  let v = survival_table(&[c; 10_000], 95.).unwrap();
  assert_eq!(v.len(), 1);
  let row = v[0];
  assert_eq!(row.survival.lower, Some(1.));
  assert_eq!(row.cumulative_hazard.upper, Some(0.));
  assert_eq!(row.hazard_increment, 0.);
  for level in [0., 100., 101., f64::NAN, f64::MIN_POSITIVE] {
    assert!(survival_table(&[c], level).is_err());
  }
  for (entry, exit) in [
    (-1., 3.),
    (1., 1.),
    (2., 1.),
    (0., f64::INFINITY),
    (f64::NAN, 1.),
  ] {
    assert!(survival_table(&[I { entry, exit, ..c }], 95.).is_err());
  }
  assert!(survival_table(&[], 95.).is_err());
  assert!(survival_table(&[c; 10_001], 95.).is_err());
}
