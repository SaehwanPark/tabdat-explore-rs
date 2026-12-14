use tabdat_stats::{EstimationProblem, fit_clad};

fn problem() -> EstimationProblem {
  let x: Vec<_> = (0..64)
    .map(|i| {
      let j = i as f64;
      vec![(j - 28.0) / 13.0 + (j * 0.7).cos() / 50.0]
    })
    .collect();
  let y = x
    .iter()
    .enumerate()
    .map(|(i, r)| {
      let j = i as f64;
      (-1.35 + 1.8 * r[0] + (j * 3.9).sin() + 0.21 * (j * 2.1).cos()).max(-2.0)
    })
    .collect();
  EstimationProblem::new("hours", vec!["wage".into()], y, x).unwrap()
}

fn close(a: f64, b: f64) {
  assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn negative_limit_matches_rq_and_refits_every_iid_draw() {
  let p = problem();
  // R quantreg 6.1 rq.fit.br at tau=.5 on the same 64 rows. Repeat on
  // successively trimmed subsets. Geometric zeros are within 1e-10.
  for (strict, n, a, b, loss, pseudo) in [
    (
      false,
      40,
      -1.413962176505543,
      1.8492488196465373,
      25.65273554967209,
      0.5899231723788769,
    ),
    (
      true,
      39,
      -1.4257836688991667,
      1.853740116856377,
      25.643095071460287,
      0.5695867776977083,
    ),
  ] {
    let r = fit_clad(&p, -2.0, 10101, 8, strict).unwrap();
    assert_eq!(r.final_observation_count, n);
    assert_eq!(r.final_indices.len(), n);
    let omitted = (0..64)
      .filter(|&i| !r.final_indices.contains(&i) && a + b * p.design_matrix[i][0] > -2.0 + 1e-10)
      .count();
    assert_eq!(r.removed_above_limit, omitted);
    assert_eq!(r.passes.last().unwrap().trimmed_count, 0);
    assert_eq!(
      r.passes.iter().map(|v| v.trimmed_count).sum::<usize>(),
      64 - n
    );
    assert_eq!(
      r.passes.last().unwrap().boundary_count,
      usize::from(!strict)
    );
    close(r.fitted.intercept, a);
    close(r.fitted.slope, b);
    close(r.fitted.absolute_loss, loss);
    close(r.final_pseudo_r_squared.unwrap(), pseudo);
    assert_eq!(r.covariance_parameter_names, ["intercept", "wage"]);
    assert_eq!(r.symmetric_df, 7);
    assert_eq!(r.draws.len(), 8);
    for d in &r.draws {
      assert_eq!(d.indices.len(), 64);
      assert!(d.indices.iter().all(|&i| i < 64));
      assert!(d.passes >= 1 && d.final_observation_count <= 64);
      let v = d
        .indices
        .iter()
        .map(|&i| {
          let latent = d.coefficients[0] + d.coefficients[1] * p.design_matrix[i][0];
          (p.response[i] - latent.max(-2.0)).abs()
        })
        .sum::<f64>();
      close(v, d.absolute_loss);
    }
    for i in 0..2 {
      let c = &r.coefficients[i];
      close(c.bias, c.bootstrap_mean - c.estimate);
      let variance = r
        .draws
        .iter()
        .map(|d| (d.coefficients[i] - c.bootstrap_mean).powi(2))
        .sum::<f64>()
        / 7.0;
      close(variance, r.covariance_matrix[i][i]);
      close(c.standard_error, variance.sqrt());
      // R qt(.975,7) and type-2 endpoints for B=8.
      close(
        c.symmetric_interval[0],
        c.estimate - 2.364624251592785 * c.standard_error,
      );
      let mut refits: Vec<_> = r.draws.iter().map(|d| d.coefficients[i]).collect();
      refits.sort_by(f64::total_cmp);
      assert_eq!(c.percentile_interval, [refits[0], refits[7]]);
    }
  }
}

#[test]
fn rescaling_and_shifting_do_not_change_trimming_or_draw_order() {
  let p = problem();
  let mut shifted = p.clone();
  for row in &mut shifted.design_matrix {
    row[0] *= 2.0;
  }
  for row in &mut shifted.response {
    *row = 3.0 * *row + 10.0;
  }
  let a = fit_clad(&p, -2.0, u64::MAX, 4, true).unwrap();
  let b = fit_clad(&shifted, 4.0, u64::MAX, 4, true).unwrap();
  // In pass two the optimum is pinned by two repeated rows. R rq.fit.br
  // places just 2.27343e-5 total dual slack on three identical copies
  // of one row. Per-copy thresholding alone misses this isolated vertex.
  assert_eq!(a.draws[0].passes, 4);
  close(a.draws[0].coefficients[0], -0.9872663067393248);
  close(a.draws[0].coefficients[1], 1.6636915982651412);
  close(a.draws[0].absolute_loss, 27.44342714220454);
  assert_eq!(a.final_indices, b.final_indices);
  close(1.5 * a.fitted.slope, b.fitted.slope);
  close(3.0 * a.fitted.intercept + 10.0, b.fitted.intercept);
  close(3.0 * a.fitted.absolute_loss, b.fitted.absolute_loss);
  close(4.5 * a.covariance_matrix[1][0], b.covariance_matrix[0][1]);
  for (left, right) in a.draws.iter().zip(&b.draws) {
    assert_eq!(left.indices, right.indices);
    assert_eq!(left.final_observation_count, right.final_observation_count);
    close(left.coefficients[1] * 1.5, right.coefficients[1]);
  }
}

#[test]
fn unsupported_and_collapsed_designs_stop_without_redrawing() {
  let p = problem();
  for (ll, b) in [(f64::NAN, 2), (-1.0, 5), (-2.0, 1), (-2.0, 501)] {
    assert!(fit_clad(&p, ll, 0, b, false).is_err());
  }
  let mut many = p.clone();
  many.predictor_names.push("z".into());
  for row in &mut many.design_matrix {
    row.push(row[0] * row[0]);
  }
  assert!(fit_clad(&many, -2.0, 0, 2, false).is_err());
  assert!(fit_clad(&p.clone().with_intercept(false), -2.0, 0, 2, false).is_err());
  let mut invalid = p;
  invalid.design_matrix.fill(vec![1.0]);
  assert!(fit_clad(&invalid, -2.0, 0, 2, false).is_err());
  let small = EstimationProblem::new(
    "y",
    vec!["x".into()],
    vec![3., 5., 7.],
    vec![vec![0.], vec![1.], vec![2.]],
  )
  .unwrap();
  let err = fit_clad(&small, 0.0, 1, 100, false)
    .unwrap_err()
    .to_string();
  assert!(err.contains("bootstrap replicate"), "{err}");
}
