use tabdat_stats::{
  ConditionalChoiceInference, ConditionalLogitProblem, EstimationProblem, LinearIndexPrediction,
  MultinomialInference, MultinomialOptions, fit_conditional_logit, fit_multinomial_logit,
};

const CODES: [i64; 3] = [-2, 1, 7];
const COUNTS: [usize; 3] = [2, 3, 5];

fn wide() -> EstimationProblem {
  let y = CODES
    .into_iter()
    .zip(COUNTS)
    .flat_map(|(c, n)| std::iter::repeat_n(c as f64, n))
    .collect();
  EstimationProblem::new("mode", vec![], y, vec![vec![]; 10]).unwrap()
}

fn long() -> ConditionalLogitProblem {
  let mut y = vec![];
  let mut x = vec![];
  for code in wide().response {
    for c in CODES {
      y.push(f64::from(c as f64 == code));
      x.push(vec![f64::from(c == 1), f64::from(c == 7)]);
    }
  }
  ConditionalLogitProblem {
    design: EstimationProblem::new("chosen", vec!["one".into(), "seven".into()], y, x)
      .unwrap()
      .with_intercept(false),
    group_variable: "id".into(),
    alternative_variable: "alt".into(),
    case_rows: (0..10).map(|i| (3 * i..3 * i + 3).collect()).collect(),
    alternative_codes: CODES.repeat(10),
  }
}

fn close(a: f64, b: f64) {
  assert!((a - b).abs() <= 2e-10 * b.abs().max(1.), "{a} vs {b}");
}

// With saturated shares, the selected count is marginally binomial. Its
// logit and the log ratio to one reference cell have different variances.
fn check_probability(p: LinearIndexPrediction, count: f64) {
  let s = count / 10.;
  close(p.estimate, s);
  close(p.standard_error, (s * (1. - s) / 10.).sqrt());
  let shift = 1.6448536269514722 * (1. / count + 1. / (10. - count)).sqrt();
  let prob = |v: f64| 1. / (1. + ((1. - s) / s) * v.exp());
  let (lo, hi) = p.interval.unwrap();
  close(lo, prob(shift));
  close(hi, prob(-shift));
}

#[test]
fn multinomial_shares_include_the_base_and_index_uncertainty_changes_with_the_base() {
  for (b, base) in CODES.into_iter().enumerate() {
    let fit = fit_multinomial_logit(
      &wide(),
      &MultinomialOptions {
        base_outcome: Some(base),
        ..Default::default()
      },
    )
    .unwrap();
    for (j, code) in CODES.into_iter().enumerate() {
      let score = MultinomialInference::new(&fit, code, Some(90.)).unwrap();
      check_probability(score.predict(&[], true).unwrap(), COUNTS[j] as f64);
      let xb = score.predict(&[], false).unwrap();
      let n = COUNTS[j] as f64;
      let n0 = COUNTS[b] as f64;
      let se = if b == j {
        0.
      } else {
        (1. / n + 1. / n0).sqrt()
      };
      close(xb.estimate, (n / n0).ln());
      close(xb.standard_error, se);
      let (lo, hi) = xb.interval.unwrap();
      close(lo, (n / n0).ln() - 1.6448536269514722 * se);
      close(hi, (n / n0).ln() + 1.6448536269514722 * se);
    }
  }
}

#[test]
fn common_utility_shifts_and_unordered_current_sets_preserve_all_three_share_intervals() {
  let fit = fit_conditional_logit(&long(), &Default::default()).unwrap();
  let score = ConditionalChoiceInference::new(&fit, Some(90.)).unwrap();
  for c in [0., 1e12] {
    let x = [vec![c, c + 1.], vec![c, c], vec![c + 1., c]];
    let outputs = score.predict_set(&x, &[7, -2, 1]).unwrap();
    for (p, n) in outputs.into_iter().zip([5., 2., 3.]) {
      check_probability(p, n);
    }
    assert!(score.predict_set(&x, &[7, -2, 7]).is_err());
    assert!(score.predict_set(&x[..2], &[7, -2]).is_err());
  }
}

#[test]
fn saturated_probabilities_do_not_erase_tail_uncertainty() {
  let fit = fit_conditional_logit(&long(), &Default::default()).unwrap();
  let score = ConditionalChoiceInference::new(&fit, Some(95.)).unwrap();
  let x = [vec![0., 0.], vec![0., 0.], vec![0., 50.]];
  let p = score.predict_set(&x, &CODES).unwrap()[2];
  assert_eq!(p.estimate, 1.);
  let odds = 2.5f64.powi(50) / 2.;
  let se = 50. * 0.7f64.sqrt() * odds / (1. + odds).powi(2);
  assert!((p.standard_error / se - 1.).abs() < 1e-9);
  let (lo, hi) = p.interval.unwrap();
  assert!(lo > 0. && lo < 0.01 && hi == 1.);
  let identical = vec![vec![3., 4.]; 3];
  let zero = score.predict_set(&identical, &CODES).unwrap()[0];
  close(zero.estimate, 1. / 3.);
  assert_eq!(zero.standard_error, 0.);
  let (lo, hi) = zero.interval.unwrap();
  assert_eq!(lo, hi);
  assert_eq!(lo, zero.estimate);
}

#[test]
fn malformed_or_indefinite_retained_covariance_and_bad_inputs_fail_explicitly() {
  let fit = fit_multinomial_logit(&wide(), &Default::default()).unwrap();
  for v in [
    vec![vec![1.]],
    vec![vec![0., 0.]; 2],
    vec![vec![1., 0.], vec![0., 0.]],
    vec![vec![1., 0.8], vec![0.2, 1.]],
    vec![vec![1., 1.], vec![1., 1.]],
    vec![vec![1., 0.], vec![0., f64::NAN]],
  ] {
    let mut bad = fit.clone();
    bad.covariance = v;
    assert!(MultinomialInference::new(&bad, 1, None).is_err());
  }
  let mut bad = fit.clone();
  bad.coefficients[1].estimate.name = "wrong intercept".into();
  assert!(MultinomialInference::new(&bad, 1, None).is_err());
  assert!(MultinomialInference::new(&fit, 1, Some(100.)).is_err());
  assert!(MultinomialInference::new(&fit, 2, None).is_err());
  assert!(
    MultinomialInference::new(&fit, 1, None)
      .unwrap()
      .predict(&[1.], true)
      .is_err()
  );
  let mut cl = fit_conditional_logit(&long(), &Default::default()).unwrap();
  cl.coefficients.swap(0, 1);
  assert!(ConditionalChoiceInference::new(&cl, None).is_err());
}

#[test]
fn conditional_inference_is_invariant_to_predictor_units() {
  let mut fit = fit_conditional_logit(&long(), &Default::default()).unwrap();
  let factors = [1e-90, 1e90];
  for (i, &a) in factors.iter().enumerate() {
    fit.coefficients[i].value /= a;
    for (j, &b) in factors.iter().enumerate() {
      fit.covariance[i][j] /= a * b;
    }
  }
  let design = [vec![0., 0.], vec![factors[0], 0.], vec![0., factors[1]]];
  let pred = ConditionalChoiceInference::new(&fit, Some(90.))
    .unwrap()
    .predict_set(&design, &CODES)
    .unwrap();
  for (p, n) in pred.into_iter().zip(COUNTS) {
    check_probability(p, n as f64);
  }
}
