use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};

use tabdat_domain::{ExecutionResult, RuntimeError};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

const SOURCE: &str = "source_row,y,x1,x2\n\
1,0,0,1\n2,1,2,0\n3,2,0,3\n4,3,1,1\n5,4,3,5\n6,5,,2\n7,6,2,\n8,7,,\n";
const MI: &str = "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(3) burnin(2) thin(3) into(completed summaries)";

struct Scratch(PathBuf);

impl Scratch {
  fn new() -> Self {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
      let path = std::env::temp_dir().join(format!(
        "tabdat-mi-contract-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
      ));
      match fs::create_dir(&path) {
        Ok(()) => return Self(path),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
        Err(error) => panic!("create test directory: {error}"),
      }
    }
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn run(session: &mut Session, command: &str) -> ExecutionResult {
  session.execute(parse_command(command).unwrap()).unwrap()
}

#[test]
fn publication_keeps_prior_fit_and_duplicate_outputs_refuse_without_mutation() {
  let dir = Scratch::new();
  let path = dir.0.join("missing.csv");
  fs::write(&path, SOURCE).unwrap();
  let mut session = Session::new();
  run(&mut session, &format!("use {:?}", path.to_str().unwrap()));
  run(&mut session, "regress y x1 x2");
  let ExecutionResult::Status(before) = run(&mut session, "status") else {
    panic!("expected status");
  };
  assert!(before.linear_model.is_some());
  assert!(matches!(
    run(&mut session, MI),
    ExecutionResult::GaussianImputation(_)
  ));
  let status = run(&mut session, "status");
  let ExecutionResult::Status(after) = &status else {
    panic!("expected status");
  };
  assert_eq!(after.linear_model, before.linear_model);
  assert_eq!(after.active_table_name.as_deref(), Some("completed"));
  let collision = MI.replace("into(completed summaries)", "into(unpublished summaries)");
  assert!(matches!(
    session.execute(parse_command(&collision).unwrap()),
    Err(RuntimeError::GaussianImputationFailed(_))
  ));
  assert_eq!(run(&mut session, "status"), status);
  assert!(matches!(
    run(&mut session, "use summaries"),
    ExecutionResult::Activate(_)
  ));
}

#[test]
fn row_key_and_design_refusals_leave_the_active_data_and_tables_as_they_were() {
  let cases = [
    (SOURCE.replace("8,7,,", "7,7,,"), "unique"),
    (SOURCE.replace("8,7,,", "8.5,7,,"), "BIGINT"),
    (SOURCE.replace("8,7,,", "8,,,"), "finite outcomes"),
    (SOURCE.replace("8,7,,", "8,7,string,"), "numeric"),
    (
      "source_row,y,x1,x2\n1,1,2,3\n2,2,4,6\n3,3,6,9\n4,4,8,12\n5,5,,4\n".to_owned(),
      "Cholesky pivot",
    ),
  ];
  let dir = Scratch::new();
  for (index, (text, expected)) in cases.into_iter().enumerate() {
    let path = dir.0.join(format!("bad{index}.csv"));
    fs::write(&path, text).unwrap();
    let mut session = Session::new();
    run(&mut session, &format!("use {:?}", path.to_str().unwrap()));
    run(&mut session, "sql SELECT * FROM active into original");
    let before = run(&mut session, "status");
    let error = session.execute(parse_command(MI).unwrap()).unwrap_err();
    assert!(
      error.to_string().contains(expected),
      "case {index}: {error}"
    );
    assert_eq!(run(&mut session, "status"), before);
  }
}

#[test]
fn logit_publishes_asymptotic_summaries_and_refuses_invalid_or_separated_draws() {
  let mixed =
    "source_row,y,x1,x2\n1,0,0,0\n2,1,0,0\n3,0,1,0\n4,1,1,0\n5,0,0,1\n6,1,0,1\n7,0,,1\n8,1,0,\n";
  let separated =
    "source_row,y,x1,x2\n1,0,-3,1\n2,0,-2,-1\n3,0,-1,2\n4,1,1,-2\n5,1,2,2\n6,1,3,-1\n";
  let command = format!("{MI} analysis(logit) joint");
  let directory = Scratch::new();
  for (index, (source, expected_error)) in [
    (mixed.to_owned(), None),
    (mixed.replacen("1,0,0,0", "1,2,0,0", 1), Some("0/1 outcome")),
    (separated.to_owned(), Some("logit on imputation")),
  ]
  .into_iter()
  .enumerate()
  {
    let path = directory.0.join(format!("logit{index}.csv"));
    fs::write(&path, source).unwrap();
    let mut session = Session::new();
    run(&mut session, &format!("use {:?}", path.to_str().unwrap()));
    let before = run(&mut session, "status");
    let outcome = session.execute(parse_command(&command).unwrap());
    if let Some(expected_error) = expected_error {
      let error = outcome.unwrap_err().to_string();
      assert!(error.contains(expected_error), "{error}");
      assert_eq!(run(&mut session, "status"), before);
    } else {
      let ExecutionResult::GaussianImputation(result) = outcome.unwrap() else {
        panic!("expected imputation result");
      };
      assert_eq!(
        result.analysis,
        tabdat_domain::GaussianImputationAnalysis::Logit
      );
      let joint = result
        .joint
        .expect("joint flag must report covariance and D1");
      assert_eq!(joint.parameter_names, ["intercept", "x1", "x2"]);
      assert_eq!(joint.moments.d1.numerator_df, 2);
      assert!((0.0..=1.0).contains(&joint.moments.d1.p_value));
      run(&mut session, "use summaries");
      let ExecutionResult::Table(table) = run(
        &mut session,
        "sql SELECT COUNT(*) FROM active WHERE complete_df IS NULL",
      ) else {
        panic!("expected count table");
      };
      assert_eq!(
        table.rows,
        vec![vec![tabdat_domain::CellValue::SignedInteger(9)]]
      );
    }
  }
}
