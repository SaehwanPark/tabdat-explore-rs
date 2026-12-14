use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_domain::{Command, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
  fn new(text: &str) -> Self {
    let p = std::env::temp_dir().join(format!(
      "tabdat-bootstrap-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&p).unwrap();
    fs::write(p.join("data.csv"), text).unwrap();
    Self(p)
  }
  fn load(&self) -> Session {
    let mut s = Session::new();
    run(
      &mut s,
      &format!("use {}", self.0.join("data.csv").display()),
    );
    s
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}
#[test]
fn complete_case_order_seeds_and_every_success_failure_preserve_the_existing_model() {
  let raw = include_str!("../../tabdat-stats/tests/fixtures/bootstrap/inputs.csv");
  let mut csv = String::from("y,x,z\n,0,0\n");
  csv.push_str(&raw.lines().skip(1).collect::<Vec<_>>().join("\n"));
  csv.push_str("\n0,,0\nInf,0,0\n");
  let f = Fixture::new(&csv);
  let mut s = f.load();
  run(&mut s, "regress y x z");
  run(&mut s, "estimates store original");
  run(&mut s, "label variable x \"original x\"");
  let before = s.state();
  let rows = run(&mut s, "head 100");
  let a = run(
    &mut s,
    "bootstrap y x z, seed(18446744073709551615) reps(40)",
  );
  let ExecutionResult::Bootstrap(r) = &a else {
    panic!("bootstrap")
  };
  assert_eq!(r.observation_count, 12);
  assert_eq!(
    r.sample.as_ref().unwrap().retained_indices,
    (1..=12).collect::<Vec<_>>()
  );
  assert_eq!(r.sample.as_ref().unwrap().dropped_observations, 3);
  assert_eq!(
    a,
    run(
      &mut s,
      "bootstrap y x z, seed(18446744073709551615) reps(40)"
    )
  );
  assert_eq!(s.state(), before);
  assert_eq!(run(&mut s, "head 100"), rows);
  for command in ["bootstrap absent x, seed(1)", "bootstrap y x x, seed(1)"] {
    assert!(s.execute(parse_command(command).unwrap()).is_err());
    assert_eq!(s.state(), before);
  }
  let Command::Bootstrap { mut command } = parse_command("bootstrap y x, seed(1)").unwrap() else {
    panic!("bootstrap")
  };
  command.regression.robust = true;
  assert!(s.execute(Command::Bootstrap { command }).is_err());
  assert_eq!(s.state(), before);
  run(&mut s, "replace y = y + 100");
  let changed = s.state();
  let ExecutionResult::Bootstrap(current) = run(
    &mut s,
    "bootstrap y x z, seed(18446744073709551615) reps(40)",
  ) else {
    panic!("bootstrap")
  };
  assert!((current.coefficients[0].estimate - r.coefficients[0].estimate - 100.0).abs() < 1e-9);
  assert_eq!(s.state(), changed);
  run(&mut s, "predict preserved");
}
#[test]
fn a_failed_resample_does_not_clear_the_prior_fit_or_publish_any_dataset_change() {
  let f = Fixture::new("y,x\n1,0\n4,0\n2,0\n8,1\n");
  let mut s = f.load();
  run(&mut s, "regress y x");
  let before = s.state();
  let error = s
    .execute(parse_command("bootstrap y x, seed(1) reps(100)").unwrap())
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("replicate") && error.contains("no draws were discarded or retried"),
    "{error}"
  );
  assert_eq!(s.state(), before);
  run(&mut s, "predict after_failure");
}

#[test]
fn whole_clusters_use_current_complete_cases_and_exact_decimal_keys_without_state_changes() {
  let raw = include_str!("../../tabdat-stats/tests/fixtures/cluster-bootstrap/inputs.csv");
  let mut csv = String::from("y,x,z,balanced,unbalanced\n,0,0,excluded,excluded\n");
  csv.push_str(&raw.lines().skip(1).collect::<Vec<_>>().join("\n"));
  csv.push_str("\n1,2,3,,\nInf,0,0,excluded,excluded\n");
  let f = Fixture::new(&csv);
  let mut s = f.load();
  run(&mut s, "regress y x z");
  run(&mut s, "estimates store original");
  run(&mut s, "label variable x \"preserved x\"");
  run(
    &mut s,
    "sql SELECT *, CAST(CASE unbalanced WHEN 'C' THEN '9007199254740993.1' WHEN 'A' THEN '9007199254740993.2' WHEN 'B' THEN '9007199254740993.3' WHEN 'D' THEN '9007199254740993.4' END AS DECIMAL(38,1)) AS exact_key FROM active into exact_keys",
  );
  let before = s.state();
  let rows = run(&mut s, "head 100");
  let fit = run(
    &mut s,
    "bootstrap y x z, cluster(exact_key) seed(7) reps(40)",
  );
  let ExecutionResult::ClusterBootstrap(r) = &fit else {
    panic!("cluster bootstrap")
  };
  assert_eq!(r.cluster_count, 4);
  assert_eq!(r.cluster_sizes, vec![3, 4, 6, 7]);
  let sample = r.bootstrap.sample.as_ref().unwrap();
  assert_eq!(sample.retained_indices, (1..=20).collect::<Vec<_>>());
  assert_eq!(sample.dropped_observations, 3);
  assert_eq!(
    sample.cluster_groups.as_ref().unwrap()[0],
    "9007199254740993.1"
  );
  assert_eq!(
    fit,
    run(
      &mut s,
      "bootstrap y x z, cluster(exact_key) seed(7) reps(40)"
    )
  );
  assert_eq!(s.state(), before);
  assert_eq!(run(&mut s, "head 100"), rows);
  for text in [
    "bootstrap y x x, cluster(exact_key) seed(7)",
    "bootstrap y x, cluster(absent) seed(7)",
    "bootstrap y x, cluster(exact_key) reps(5001) seed(7)",
  ] {
    if let Ok(command) = parse_command(text) {
      assert!(s.execute(command).is_err());
    }
    assert_eq!(s.state(), before);
  }
  run(
    &mut s,
    "sql SELECT *, DATE '2020-01-01' AS date_key FROM active into unsupported_keys",
  );
  let unsupported = s.state();
  let error = s
    .execute(parse_command("bootstrap y x z, cluster(date_key) seed(7)").unwrap())
    .unwrap_err()
    .to_string();
  assert!(error.contains("numeric, text or boolean"), "{error}");
  assert_eq!(s.state(), unsupported);
  run(&mut s, "predict preserved_after_cluster");
}
#[test]
fn cluster_replicate_failure_is_atomic_and_nonfinite_keys_are_excluded() {
  let f = Fixture::new("y,x,g\n1,0,1\n4,0,1\n2,0,2\n8,1,2\n3,1,Inf\n");
  let mut s = f.load();
  run(&mut s, "regress y x");
  let before = s.state();
  let error = s
    .execute(parse_command("bootstrap y x, cluster(g) seed(1) reps(100)").unwrap())
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("replicate") && error.contains("no draws were discarded or retried"),
    "{error}"
  );
  assert_eq!(s.state(), before);
  run(&mut s, "predict preserved_after_failed_cluster");
}

#[test]
fn missing_nonfinite_and_signed_zero_float_groups_have_explicit_sample_semantics() {
  let f = Fixture::new("y,x,g\n1,0,0.0\n3,1,-0.0\n2,2,1.0\n5,3,1.0\n9,4,Inf\n8,5,NaN\n7,6,\n");
  let mut s = f.load();
  let before = s.state();
  let ExecutionResult::ClusterBootstrap(r) =
    run(&mut s, "bootstrap y x, cluster(g) seed(7) reps(40)")
  else {
    panic!("cluster bootstrap")
  };
  assert_eq!(r.cluster_count, 2);
  assert_eq!(r.cluster_sizes, vec![2, 2]);
  assert_eq!(
    r.bootstrap.sample.as_ref().unwrap().retained_indices,
    vec![0, 1, 2, 3]
  );
  assert_eq!(r.bootstrap.sample.as_ref().unwrap().dropped_observations, 3);
  assert_eq!(s.state(), before);
}

#[test]
fn joint_quantile_reports_preserve_current_data_labels_named_models_and_retained_fits() {
  let raw = include_str!("../../tabdat-stats/tests/fixtures/quantile-bootstrap/inputs.csv");
  let mut csv = String::from("y,x,z\n,0,0\n");
  csv.push_str(&raw.lines().skip(1).collect::<Vec<_>>().join("\n"));
  csv.push_str("\n0,,0\nInf,0,0\n");
  let f = Fixture::new(&csv);
  let mut s = f.load();
  run(&mut s, "regress y x z");
  run(&mut s, "estimates store original");
  run(&mut s, "label variable x \"original x\"");
  let before = s.state();
  let rows = run(&mut s, "head 200");
  let text = "bootstrap y x z, quantiles(.2 .5 .8) seed(18446744073709551615) reps(40)";
  let a = run(&mut s, text);
  let ExecutionResult::QuantileBootstrap(r) = &a else {
    panic!("quantile bootstrap")
  };
  assert_eq!(
    r.sample.as_ref().unwrap().retained_indices,
    (1..=120).collect::<Vec<_>>()
  );
  assert_eq!(r.sample.as_ref().unwrap().dropped_observations, 3);
  assert_eq!(a, run(&mut s, text));
  assert_eq!(s.state(), before);
  assert_eq!(run(&mut s, "head 200"), rows);
  for text in [
    "bootstrap absent x, quantiles(.5) seed(7)",
    "bootstrap y x x, quantiles(.5) seed(7)",
  ] {
    assert!(s.execute(parse_command(text).unwrap()).is_err());
    assert_eq!(s.state(), before);
  }
  let Command::QuantileBootstrap { mut command } = parse_command(text).unwrap() else {
    panic!("command")
  };
  command.bootstrap.regression.robust = true;
  assert!(s.execute(Command::QuantileBootstrap { command }).is_err());
  assert_eq!(s.state(), before);
  run(&mut s, "replace y = y + 100");
  let changed = s.state();
  let ExecutionResult::QuantileBootstrap(current) = run(&mut s, text) else {
    panic!("current")
  };
  assert!((current.coefficients[0].estimate - r.coefficients[0].estimate - 100.).abs() < 1e-8);
  assert_eq!(s.state(), changed);
  run(&mut s, "predict preserved");
}

#[test]
fn failed_quantile_bootstrap_replication_keeps_the_prior_model_and_data() {
  let f = Fixture::new("y,x\n1,0\n2,1\n4,2\n8,3\n16,4\n");
  let mut s = f.load();
  run(&mut s, "regress y x");
  let before = s.state();
  let rows = run(&mut s, "head");
  let error = s
    .execute(parse_command("bootstrap y x, quantiles(.5) seed(1) reps(100)").unwrap())
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("replicate") && error.contains("no draws were discarded or retried"),
    "{error}"
  );
  assert_eq!(s.state(), before);
  assert_eq!(run(&mut s, "head"), rows);
  run(&mut s, "predict preserved");
}

#[test]
fn contrast_reports_use_joint_sample_and_preserve_prior_fits_on_success_or_failure() {
  let raw = include_str!("../../tabdat-stats/tests/fixtures/quantile-bootstrap/inputs.csv");
  let f = Fixture::new(&format!("{raw},0,0\n1,,0\nInf,0,0\n"));
  let mut s = f.load();
  run(&mut s, "regress y x z");
  run(&mut s, "estimates store original");
  let before = s.state();
  let rows = run(&mut s, "head 200");
  let ExecutionResult::QuantileBootstrap(report) = run(
    &mut s,
    "bootstrap y x z, quantiles(.25 .75) contrast(x) seed(7) reps(40)",
  ) else {
    panic!("contrast")
  };
  assert_eq!(
    report.sample.as_ref().unwrap().retained_indices,
    (0..120).collect::<Vec<_>>()
  );
  assert_eq!(report.sample.as_ref().unwrap().dropped_observations, 3);
  assert!(report.contrast.as_ref().unwrap().p_value.is_some());
  assert_eq!(s.state(), before);
  assert_eq!(run(&mut s, "head 200"), rows);
  for command in [
    "bootstrap y x z, quantiles(.25 .75) contrast(absent) seed(7)",
    "bootstrap y x z, quantiles(.25 .75) contrast(intercept) noconstant seed(7)",
  ] {
    assert!(s.execute(parse_command(command).unwrap()).is_err());
    assert_eq!(s.state(), before);
  }
  run(&mut s, "predict preserved");
}

#[test]
fn whole_cluster_quantile_bootstrap_uses_retained_groups_and_preserves_session_state() {
  let raw = include_str!("../../tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv");
  let f = Fixture::new(raw);
  let mut s = f.load();
  run(&mut s, "regress y x z");
  run(&mut s, "estimates store original");
  run(&mut s, "label variable x \"preserved x\"");
  let before = s.state();
  let text = "bootstrap y x z, quantiles(.25 .5 .75) cluster(group) seed(918273) reps(80)";
  let ExecutionResult::QuantileBootstrap(report) = run(&mut s, text) else {
    panic!("clustered quantile bootstrap")
  };
  assert_eq!(report.observation_count, 100);
  assert_eq!(
    report.sample.as_ref().unwrap().retained_indices,
    (0..100).collect::<Vec<_>>()
  );
  assert_eq!(report.sample.as_ref().unwrap().total_observations, 103);
  assert_eq!(report.sample.as_ref().unwrap().dropped_observations, 3);
  assert_eq!(report.cluster_variable.as_deref(), Some("group"));
  assert_eq!(report.cluster_count, Some(20));
  assert_eq!(
    report.cluster_sizes.as_ref().unwrap(),
    &[4, 5, 6, 5].repeat(5)
  );
  assert_eq!(
    report.replicate_observation_counts.as_ref().unwrap().len(),
    80
  );
  assert_eq!(
    report
      .replicate_observation_counts
      .as_ref()
      .unwrap()
      .iter()
      .min(),
    Some(&93)
  );
  assert_eq!(
    report
      .replicate_observation_counts
      .as_ref()
      .unwrap()
      .iter()
      .max(),
    Some(&108)
  );
  assert_eq!(s.state(), before);
  assert_eq!(
    ExecutionResult::QuantileBootstrap(report.clone()),
    run(&mut s, text)
  );
  assert_eq!(s.state(), before);
  let ExecutionResult::QuantileBootstrap(contrast) = run(
    &mut s,
    "bootstrap y x z, quantiles(.25 .75) contrast(x) cluster(group) seed(918273) reps(80)",
  ) else {
    panic!("clustered quantile contrast")
  };
  assert_eq!(contrast.cluster_variable.as_deref(), Some("group"));
  assert!(contrast.contrast.as_ref().unwrap().standard_error.unwrap() > 0.0);
  assert_eq!(s.state(), before);
  run(&mut s, "predict preserved");
}

#[test]
fn clustered_quantile_bootstrap_rejects_fewer_than_three_groups_atomically() {
  let f = Fixture::new("y,x,g\n1,0,a\n3,1,a\n5,2,a\n2,0,b\n4,1,b\n7,2,b\n");
  let mut s = f.load();
  run(&mut s, "regress y x");
  let before = s.state();
  let error = s
    .execute(parse_command("bootstrap y x, quantiles(.5) cluster(g) seed(1) reps(10)").unwrap())
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("at least three retained clusters"),
    "{error}"
  );
  assert_eq!(s.state(), before);
  run(&mut s, "predict preserved_after_cluster_failure");
}

#[test]
fn coefficient_tables_preserve_the_source_fit_labels_and_complete_case_order() {
  use tabdat_domain::BootstrapDrawsReport;
  let raw = include_str!("../../tabdat-stats/tests/fixtures/cluster-bootstrap/inputs.csv");
  let csv = format!("{}\n,1,2,A,A\n", raw.trim_end());
  for (options, k) in [("cluster(unbalanced)", 3), ("noconstant", 2)] {
    let f = Fixture::new(&csv);
    let mut s = f.load();
    run(&mut s, "sql SELECT * FROM active into source");
    run(&mut s, "regress y x z");
    run(&mut s, "estimates store original");
    run(&mut s, "label variable x \"original x\"");
    let plain = format!("bootstrap y x z, seed(7) reps(40) {options}");
    let ordinary = run(&mut s, &plain);
    let mut state = s.state();
    let input = run(&mut s, "head 100");
    let cmd = format!("{plain} coefdraws(refits)");
    let ExecutionResult::BootstrapDraws(saved) = run(&mut s, &cmd) else {
      panic!()
    };
    assert_eq!(saved.table_name, "refits");
    assert_eq!(saved.dataset.row_count, 40 * k);
    let (report, counts) = match (ordinary, saved.report) {
      (ExecutionResult::Bootstrap(original), BootstrapDrawsReport::Ols(r)) => {
        assert_eq!(*original, r);
        (r, vec![20; 40])
      }
      (ExecutionResult::ClusterBootstrap(original), BootstrapDrawsReport::ClusterOls(r)) => {
        assert_eq!(*original, r);
        assert!(r.replicate_observation_counts.iter().any(|&n| n != 20));
        (r.bootstrap, r.replicate_observation_counts)
      }
      _ => panic!(),
    };
    assert_eq!(report.observation_count, 20);
    assert_eq!(report.sample.as_ref().unwrap().dropped_observations, 1);
    state.named_tables.insert("refits".into(), saved.dataset);
    assert_eq!(s.state(), state);
    assert_eq!(run(&mut s, "head 100"), input);
    for key in ["refits", "source"] {
      let error = s
        .execute(parse_command(&format!("{plain} coefdraws({key})")).unwrap())
        .unwrap_err();
      assert!(error.to_string().contains("already exists"));
      assert_eq!(s.state(), state);
    }
    run(&mut s, "predict retained");
    run(&mut s, "use refits");
    let ExecutionResult::Table(table) = run(&mut s, "sql SELECT * FROM active") else {
      panic!()
    };
    assert_eq!(
      table.headers,
      [
        "replicate",
        "observation_count",
        "coefficient_index",
        "term",
        "estimate"
      ]
    );
    assert_eq!(table.rows.len(), 40 * k as usize);
    use tabdat_domain::CellValue::{Float, SignedInteger, Text};
    let mut values = vec![Vec::new(); k as usize];
    for (i, row) in table.rows.iter().enumerate() {
      let r = i / k as usize;
      let j = i % k as usize;
      assert_eq!(row[0], SignedInteger((r + 1) as i128));
      assert_eq!(row[1], SignedInteger(counts[r] as i128));
      assert_eq!(row[2], SignedInteger(j as i128));
      assert_eq!(row[3], Text(report.covariance_parameter_names[j].clone()));
      let Float(value) = row[4] else { panic!() };
      values[j].push(value);
    }
    for (i, x) in values.iter().enumerate() {
      for (j, z) in values.iter().enumerate() {
        let cov = x
          .iter()
          .zip(z)
          .map(|(x, z)| {
            (x - report.coefficients[i].bootstrap_mean)
              * (z - report.coefficients[j].bootstrap_mean)
          })
          .sum::<f64>()
          / 39.0;
        assert!((cov - report.covariance_matrix[i][j]).abs() < 1e-12);
      }
    }
  }
}

#[test]
fn failed_draws_and_forged_names_never_create_an_output_table() {
  let f = Fixture::new("y,x,g\n1,0,1\n4,0,1\n2,0,2\n8,1,2\n");
  let mut s = f.load();
  run(&mut s, "regress y x");
  let state = s.state();
  for option in ["", "cluster(g)"] {
    let cmd = format!("bootstrap y x, seed(1) reps(100) {option} coefdraws(draws)");
    assert!(
      s.execute(parse_command(&cmd).unwrap())
        .unwrap_err()
        .to_string()
        .contains("replicate")
    );
    assert_eq!(s.state(), state);
  }
  let Command::Bootstrap { command } = parse_command("bootstrap y x, seed(1)").unwrap() else {
    panic!()
  };
  for name in ["active", "__tabdat_next", "bad name", ""] {
    let typed = Command::BootstrapDraws {
      command: command.clone(),
      table_name: name.into(),
    };
    assert!(s.execute(typed).is_err());
    assert_eq!(s.state(), state);
  }
  run(&mut s, "sql SELECT * FROM active into draws");
}

#[test]
fn quantile_coefdraws_preserve_unequal_cluster_sizes_terms_fits_and_paired_covariance() {
  use tabdat_domain::{
    BootstrapDrawsReport,
    CellValue::{Float, SignedInteger, Text},
  };
  let f = Fixture::new(include_str!(
    "../../tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv"
  ));
  let mut session = f.load();
  run(&mut session, "regress y x z");
  run(&mut session, "estimates store original");
  run(&mut session, "label variable z \"covariate z\"");
  let plain = "bootstrap y x z, quantiles(.25 .75) contrast(x) cluster(group) seed(918273) reps(8)";
  let mut before = session.state();
  let input = run(&mut session, "head 120");
  let ExecutionResult::QuantileBootstrap(fit) = run(&mut session, plain) else {
    panic!()
  };
  let cmd = format!("{plain} coefdraws(pairs)");
  let ExecutionResult::BootstrapDraws(saved) = run(&mut session, &cmd) else {
    panic!()
  };
  let BootstrapDrawsReport::Quantile(result) = saved.report else {
    panic!()
  };
  assert_eq!(result, *fit);
  assert_eq!(result.cluster_count, Some(20));
  assert_eq!(result.cluster_variable.as_deref(), Some("group"));
  assert_eq!(saved.dataset.row_count, 48);
  before.named_tables.insert("pairs".into(), saved.dataset);
  assert_eq!(session.state(), before);
  assert_eq!(run(&mut session, "head 120"), input);
  assert!(
    session
      .execute(parse_command(&cmd).unwrap())
      .unwrap_err()
      .to_string()
      .contains("already exists")
  );
  assert_eq!(session.state(), before);
  run(&mut session, "predict preserved");
  run(&mut session, "use pairs");
  let ExecutionResult::Table(data) = run(&mut session, "sql SELECT * FROM active") else {
    panic!()
  };
  assert_eq!(
    data.headers,
    [
      "replicate",
      "observation_count",
      "coefficient_index",
      "term",
      "estimate"
    ]
  );
  let expected =
    include_str!("../../tabdat-stats/tests/fixtures/quantile-bootstrap/coefficients.csv")
      .lines()
      .filter(|s| s.starts_with("cluster,"))
      .map(|s| s.split(',').collect::<Vec<_>>())
      .collect::<Vec<_>>();
  assert_eq!(data.rows.len(), 48);
  let counts = fit.replicate_observation_counts.as_ref().unwrap();
  assert!(counts.iter().any(|&n| n != 100));
  let mut columns = vec![Vec::new(); 6];
  for (i, row) in data.rows.iter().enumerate() {
    let (b, k) = (i / 6, i % 6);
    assert_eq!(row[0], SignedInteger((b + 1) as i128));
    assert_eq!(row[1], SignedInteger(counts[b] as i128));
    assert_eq!(counts[b], expected[b][2].parse::<usize>().unwrap());
    assert_eq!(row[2], SignedInteger(k as i128));
    assert_eq!(row[3], Text(result.covariance_parameter_names[k].clone()));
    let Float(x) = row[4] else { panic!() };
    // quantreg simplex and polished LP on the same whole clusters.
    assert!((x - expected[b][3 + k].parse::<f64>().unwrap()).abs() < 1e-9);
    columns[k].push(x);
  }
  for (j, left) in columns.iter().enumerate() {
    for (k, right) in columns.iter().enumerate() {
      let v = left
        .iter()
        .zip(right)
        .map(|(l, r)| {
          (l - fit.coefficients[j].bootstrap_mean) * (r - fit.coefficients[k].bootstrap_mean)
        })
        .sum::<f64>()
        / 7.;
      assert!((v - fit.covariance_matrix[j][k]).abs() < 1e-12);
    }
  }
}

#[test]
fn quantile_coefdraws_failures_leave_no_partial_table_or_model_change() {
  let f = Fixture::new("y,x\n1,0\n2,1\n4,2\n8,3\n16,4\n");
  let mut session = f.load();
  run(&mut session, "regress y x");
  run(&mut session, "estimates store fit");
  let state = session.state();
  let base = "bootstrap y x, quantiles(.5) seed(1) reps(100)";
  let Command::QuantileBootstrap { mut command } = parse_command(base).unwrap() else {
    panic!()
  };
  for name in ["active", "__tabdat_internal", "bad name", ""] {
    command.draw_table = Some(name.into());
    assert!(
      session
        .execute(Command::QuantileBootstrap {
          command: command.clone()
        })
        .is_err()
    );
    assert_eq!(session.state(), state);
  }
  for _ in 0..2 {
    let err = session
      .execute(parse_command(&format!("{base} coefdraws(partial)")).unwrap())
      .unwrap_err();
    assert!(
      err
        .to_string()
        .contains("no draws were discarded or retried")
    );
    assert_eq!(session.state(), state);
  }
  run(&mut session, "predict still_here");
}
