use tabdat_stats::{
  ExitKind, RankInterval, SurvivalInterval, SurvivalTestMethod::*, survival_test,
};

fn close(x: f64, y: f64) {
  assert!((x - y).abs() <= 1e-12 * (1. + y.abs()), "{x} vs {y}");
}
fn row(start: f64, stop: f64, d: bool, g: usize, s: usize) -> RankInterval {
  RankInterval {
    interval: SurvivalInterval {
      entry: start,
      exit: stop,
      kind: if d {
        ExitKind::Failure
      } else {
        ExitKind::Censor
      },
    },
    group: g,
    stratum: s,
  }
}
fn fixture() -> Vec<RankInterval> {
  include_str!("fixtures/survival_rank/input.csv")
    .lines()
    .skip(1)
    .map(|l| {
      let v = l.split(',').collect::<Vec<_>>();
      row(
        v[0].parse().unwrap(),
        v[1].parse().unwrap(),
        v[2] == "1",
        (v[3].as_bytes()[0] - b'A') as usize,
        v[4].len(),
      )
    })
    .collect()
}
#[test]
fn compare_every_score_and_covariance_to_conditional_enumeration() {
  let x = fixture();
  let reference = include_str!("fixtures/survival_rank/reference.csv")
    .lines()
    .skip(1)
    .collect::<Vec<_>>();
  assert_eq!(reference.len(), 12);
  for (i, method) in [Logrank, Wilcoxon, Tware, Peto].into_iter().enumerate() {
    let stat = survival_test(&x, 3, method).unwrap();
    assert_eq!((stat.strata_count, stat.df), (3, 2));
    assert_eq!(stat.observed, [3, 4, 6]);
    assert_eq!(stat.failure_times, 9);
    assert_eq!(stat.informative_times, 8);
    for j in 0..3 {
      let values = reference[3 * i + j]
        .split(',')
        .skip(2)
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
      assert_eq!(stat.observed[j] as f64, values[0]);
      close(stat.expected[j], values[1]);
      close(stat.score[j], values[2]);
      for k in 0..3 {
        close(stat.covariance[j][k], values[3 + k]);
      }
      close(stat.covariance[j].iter().sum(), 0.);
      close(stat.chi_square, values[6]);
      assert_eq!(stat.df as f64, values[7]);
      close(stat.p_value, values[8]);
    }
    let mut rotated = x.clone();
    rotated.reverse();
    for r in &mut rotated {
      r.group = (r.group + 1) % 3;
    }
    let b = survival_test(&rotated, 3, method).unwrap();
    close(b.chi_square, stat.chi_square);
    close(b.p_value, stat.p_value);
  }
}
#[test]
fn hand_tied_time_checks_the_finite_population_correction_and_touching_entries() {
  let x = [
    row(0., 1., true, 0, 0),
    row(0., 1., true, 0, 0),
    row(0., 1., false, 1, 0),
    row(0., 2., true, 1, 0),
    row(1., 2., true, 0, 0),
  ];
  let a = survival_test(&x, 2, Logrank).unwrap();
  // First time, both failures come from group zero among 2+2. At time
  // two both at risk fail, so that second tie adds no information.
  assert_eq!((a.failure_times, a.informative_times), (2, 1));
  assert_eq!(a.observed, [3, 1]);
  assert_eq!(a.expected, [2., 2.]);
  assert_eq!(a.score, [1., -1.]);
  close(a.covariance[0][0], 1. / 3.);
  close(a.covariance[0][1], -1. / 3.);
  close(a.chi_square, 3.);
  close(a.p_value, 0.0832645166635504);
  let mut split = x.to_vec();
  split[3].interval.exit = 1.;
  split[3].interval.kind = ExitKind::Continue;
  split.push(row(1., 2., true, 1, 0));
  for m in [Logrank, Wilcoxon, Tware, Peto] {
    assert_eq!(survival_test(&x, 2, m), survival_test(&split, 2, m));
  }
}
#[test]
fn groups_connected_only_through_other_strata_and_null_score() {
  let a = [
    row(0., 1., true, 0, 2),
    row(0., 1., false, 0, 2),
    row(0., 1., true, 1, 2),
    row(0., 1., false, 1, 2),
  ];
  let mut x = a.to_vec();
  x.extend(a.map(|mut r| {
    r.group += 1;
    r.stratum = usize::MAX;
    r
  }));
  let stat = survival_test(&x, 3, Logrank).unwrap();
  assert_eq!(stat.df, 2);
  assert_eq!(stat.chi_square, 0.);
  assert_eq!(stat.p_value, 1.);
  let alone = [row(0., 1., false, 2, 3), row(0., 1., true, 3, 3)];
  assert!(survival_test(&[&a[..], &alone].concat(), 4, Logrank).is_err());
}
#[test]
fn uninformative_histories_and_bad_dimensions_are_errors() {
  for group_count in [0, 1, 4, 33, usize::MAX] {
    assert!(survival_test(&fixture(), group_count, Logrank).is_err());
  }
  let a = row(0., 1., false, 0, 0);
  let b = row(0., 1., false, 1, 0);
  for x in [
    vec![],
    vec![a, b],
    vec![row(0., 1., true, 0, 0), row(0., 1., true, 1, 0)],
    vec![a, b, row(2., 3., true, 1, 0)],
    vec![a; 10001],
  ] {
    assert!(survival_test(&x, 2, Logrank).is_err());
  }
  for (start, stop) in [
    (0., 0.),
    (-1., 3.),
    (2., 1.),
    (f64::NAN, 1.),
    (0., f64::INFINITY),
  ] {
    let mut data = fixture();
    data.push(row(start, stop, true, 0, 1));
    assert!(survival_test(&data, 3, Logrank).is_err());
  }
}
#[test]
fn maximum_number_of_groups_has_a_joint_test() {
  let x = (0..32)
    .map(|i| row(0., 1., i < 16, i, 1))
    .collect::<Vec<_>>();
  let r = survival_test(&x, 32, Logrank).unwrap();
  close(r.chi_square, 31.);
  assert_eq!(r.df, 31);
  assert!(r.p_value > 0. && r.p_value < 1.);
}

#[test]
fn a_peto_weight_that_cannot_be_squared_is_rejected() {
  let mut rows = vec![row(0., 1., true, 0, 0), row(0., 2., false, 1, 0)];
  for i in 2..602 {
    rows.push(row(i as f64, (i + 1) as f64, true, i % 2, 0));
  }
  assert!(
    survival_test(&rows, 2, Peto)
      .unwrap_err()
      .to_string()
      .contains("weight underflow")
  );
  let r = survival_test(&rows, 2, Logrank).unwrap();
  assert_eq!(r.informative_times, 1);
  close(r.chi_square, 1.);
}
