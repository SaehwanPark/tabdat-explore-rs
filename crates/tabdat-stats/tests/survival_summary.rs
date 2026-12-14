use tabdat_stats::{
  ExitKind::{Censor, Failure},
  SurvivalInterval as I, describe_survival, survival_time_summary,
};
fn event(exit: f64) -> I {
  I {
    entry: 0.,
    exit,
    kind: Failure,
  }
}

#[test]
fn first_exact_crossing_is_used_even_with_a_flat_segment() {
  let x = [event(1.), event(3.), event(5.), event(7.)];
  let r = survival_time_summary(&x).unwrap();
  assert_eq!((r.p25, r.p50, r.p75), (Some(1.), Some(3.), Some(5.)));
  assert_eq!(r.incidence_rate, 0.25);
  let many = (1..=10000)
    .rev()
    .map(|i| event(i as f64))
    .collect::<Vec<_>>();
  let r = survival_time_summary(&many).unwrap();
  assert_eq!(
    (r.p25, r.p50, r.p75),
    (Some(2500.), Some(5000.), Some(7500.))
  );
}
#[test]
fn censored_tail_has_unattained_quartiles_and_finite_incidence() {
  let mut x = [event(1.), event(1.), event(4.), event(2.)];
  for r in &mut x[1..] {
    r.kind = Censor;
  }
  let r = survival_time_summary(&x).unwrap();
  assert_eq!((r.p25, r.p50, r.p75), (Some(1.), None, None));
  assert_eq!(r.incidence_rate, 1. / 8.);
  x[0].kind = Censor;
  let r = survival_time_summary(&x).unwrap();
  assert_eq!((r.p25, r.p50, r.p75), (None, None, None));
  assert_eq!(r.incidence_rate, 0.);
  assert!(survival_time_summary(&[event(f64::from_bits(1))]).is_err());
  assert!(survival_time_summary(&[event(f64::MAX); 2]).is_err());
}
#[test]
fn histories_summarize_distinct_people_with_positive_gaps_only_and_repeat_events() {
  let x = [
    I {
      entry: 7.,
      exit: 9.,
      kind: Failure,
    },
    I {
      entry: 1.,
      exit: 2.,
      kind: Failure,
    },
    I {
      entry: 4.,
      exit: 5.,
      kind: Censor,
    },
    I {
      entry: 2.,
      exit: 6.,
      kind: Censor,
    },
  ];
  let groups = [vec![1, 2, 0], vec![3]];
  let d = describe_survival(&x, &groups).unwrap();
  assert_eq!(d.records.median, 2.);
  assert_eq!(d.first_entry.median, 1.5);
  assert_eq!(d.final_exit.median, 7.5);
  assert_eq!(d.failures.mean, 1.);
  assert_eq!(d.failures.maximum, 2.);
  assert_eq!(d.subjects_with_gaps, 1);
  assert_eq!(d.total_gap_time, 4.);
  assert_eq!(d.gap_time_if_gap.unwrap().mean, 4.);
  assert_eq!(d.time_at_risk.mean, 4.);
  let d = describe_survival(&x, &[]).unwrap();
  assert_eq!(d.records.maximum, 1.);
  assert_eq!(d.subjects_with_gaps, 0);
  assert!(d.gap_time_if_gap.is_none());
  for bad in [
    vec![vec![]],
    vec![vec![1, 0, 2], vec![3]],
    vec![vec![0, 0]],
    vec![vec![0, 4]],
    vec![vec![0]],
    vec![vec![3, 2]],
  ] {
    assert!(describe_survival(&x, &bad).is_err());
  }
  assert!(describe_survival(&[], &[]).is_err());
}
#[test]
fn means_of_large_absolute_times_are_finite() {
  let t = 1.6e308;
  let r = I {
    entry: t,
    exit: 1.61e308,
    kind: Censor,
  };
  let d = describe_survival(&[r, r], &[]).unwrap();
  assert_eq!(d.first_entry.mean, t);
  assert_eq!(d.first_entry.median, t);
}
