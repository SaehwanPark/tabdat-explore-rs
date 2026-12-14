#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn workspace_dependencies_keep_contracts_and_surfaces_backend_independent() {
  let output = Command::new(env!("CARGO"))
    .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let expected = [
    "tabdat-domain",
    "tabdat-language",
    "tabdat-execution",
    "tabdat-data",
    "tabdat-io",
    "tabdat-stats",
    "tabdat-reporting",
    "tabdat-shell",
    "tabdat-mcp",
    "tabdat-runtime",
  ];
  for name in expected {
    let package = metadata["packages"]
      .as_array()
      .unwrap()
      .iter()
      .find(|p| p["name"] == name)
      .unwrap_or_else(|| panic!("missing {name}"));
    let manifest = std::path::Path::new(package["manifest_path"].as_str().unwrap());
    let source = std::fs::read_to_string(manifest.parent().unwrap().join("src/lib.rs")).unwrap();
    assert!(source.contains("#![forbid(unsafe_code)]"), "{name}");
    let dependencies = package["dependencies"]
      .as_array()
      .unwrap()
      .iter()
      .filter(|d| d["kind"].is_null())
      .map(|d| d["name"].as_str().unwrap())
      .collect::<Vec<_>>();
    if name == "tabdat-domain" {
      assert!(
        dependencies
          .iter()
          .all(|d| ["serde", "tabdat-stats"].contains(d))
      );
    }
    if [
      "tabdat-language",
      "tabdat-io",
      "tabdat-reporting",
      "tabdat-stats",
    ]
    .contains(&name)
    {
      assert!(
        !dependencies.iter().any(|d| [
          "duckdb",
          "tabdat-runtime",
          "tabdat-execution",
          "tabdat-data"
        ]
        .contains(d)),
        "{name}: {dependencies:?}"
      );
    }
    if name == "tabdat-execution" {
      assert!(!dependencies.contains(&"duckdb"));
    }
  }
}

#[test]
fn mcp_execute_returns_the_same_owned_count_as_the_coordinator() {
  use std::io::Write;
  use tabdat_domain::{Command as DomainCommand, DataSource, ExecutionMode, ExecutionResult};
  struct OwnedCsv(std::path::PathBuf);
  impl Drop for OwnedCsv {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }
  let (fixture, mut file) = (0..1000)
    .find_map(|index| {
      let path = std::env::temp_dir().join(format!(
        "tabdat-phase2-mcp-{}-{index}.csv",
        std::process::id()
      ));
      match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
      {
        Ok(file) => Some((OwnedCsv(path), file)),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
        Err(error) => panic!("fixture creation failed: {error}"),
      }
    })
    .expect("exclusive fixture path");
  file.write_all(b"x\n1\n2\n").unwrap();
  drop(file);
  let mut session = tabdat_execution::Session::new();
  session
    .execute(DomainCommand::Use {
      source: DataSource::LocalPath(fixture.0.to_str().unwrap().into()),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
      delimiter: None,
      has_header: Some(true),
    })
    .unwrap();
  let expected = session.execute(DomainCommand::Count).unwrap();
  let reply = tabdat_mcp::dispatch(
    &mut session,
    tabdat_mcp::ToolRequest::Execute {
      command: "count".into(),
    },
  )
  .unwrap();
  let tabdat_mcp::ToolReply::Executed(result) = &reply else {
    panic!("not an execution reply")
  };
  assert_eq!(result.as_ref(), &expected);
  assert!(matches!(result.as_ref(), ExecutionResult::Count(count) if count.row_count == 2));
  assert_eq!(
    reply.execution_json(),
    tabdat_reporting::json_results::serialize_execution_result(&expected)
  );
}

#[test]
fn reporting_effects_preserve_all_pinned_python_entries() {
  let oracle: serde_json::Value =
    serde_json::from_str(include_str!("fixtures/python-command-effects-v1.json")).unwrap();
  let mut actual =
    serde_json::to_value(tabdat_reporting::catalog::command_effect_catalog_result()).unwrap();
  let entries = actual["commands"].as_array_mut().unwrap();
  let expected_extensions = serde_json::json!([
    {"name":"bootstrap","effects":["read","write"]},
    {"name":"clad","effects":["read"]},
    {"name":"clogit","effects":["read"]},
    {"name":"condition","effects":["read"]},
    {"name":"corr","effects":["read"]},
    {"name":"correlate","effects":["read"]},
    {"name":"eivlogit","effects":["read"]},
    {"name":"estimates","effects":["read","write","control"]},
    {"name":"fracreg","effects":["read"]},
    {"name":"hettest","effects":["read"]},
    {"name":"hurdle","effects":["read"]},
    {"name":"ivprobit","effects":["read"]},
    {"name":"line","effects":["read","plot"]},
    {"name":"lpoly","effects":["read","write"]},
    {"name":"maxscore","effects":["read"]},
    {"name":"mi","effects":["read","write"]},
    {"name":"mkspline","effects":["read","write"]},
    {"name":"mlogit","effects":["read"]},
    {"name":"nlogit","effects":["read"]},
    {"name":"ologit","effects":["read"]},
    {"name":"psbalance","effects":["read"]},
    {"name":"psmatch","effects":["read"]},
    {"name":"qregplot","effects":["read","plot"]},
    {"name":"reg3","effects":["read"]},
    {"name":"sktest","effects":["read"]},
    {"name":"sqreg","effects":["read"]},
    {"name":"stcif","effects":["read"]},
    {"name":"stcox","effects":["read"]},
    {"name":"stdes","effects":["read"]},
    {"name":"stdescribe","effects":["read"]},
    {"name":"sts","effects":["read","write","plot"]},
    {"name":"stset","effects":["read","control"]},
    {"name":"stsum","effects":["read"]},
    {"name":"sureg","effects":["read"]},
    {"name":"svy","effects":["read"]},
    {"name":"svyset","effects":["read","control"]},
    {"name":"truncreg","effects":["read"]},
    {"name":"xtdes","effects":["read"]},
    {"name":"xtdescribe","effects":["read"]},
    {"name":"xtgee","effects":["read"]},
    {"name":"xtpoisson","effects":["read"]},
    {"name":"xtsum","effects":["read"]}
  ]);
  let expected_extensions = expected_extensions.as_array().unwrap();
  let mut extensions = Vec::new();
  entries.retain(|entry| {
    if expected_extensions
      .iter()
      .any(|expected| entry["name"] == expected["name"])
    {
      extensions.push(entry.clone());
      false
    } else {
      true
    }
  });
  assert_eq!(&extensions, expected_extensions);
  // Native estat gmmcompare, into(TABLE) adds one write capability.
  // Preserve the order and membership of every pinned effect.
  let estat = entries.iter_mut().find(|e| e["name"] == "estat").unwrap();
  assert_eq!(
    estat["effects"],
    serde_json::json!(["read", "write", "plot"])
  );
  assert_eq!(estat["effects"].as_array_mut().unwrap().remove(1), "write");
  // Everything outside the explicit native additions matches the pinned Python entries.
  assert_eq!(actual, oracle["data"]);
}

#[test]
fn mcp_tools_normalize_failures_without_eager_backend_initialization() {
  use tabdat_domain::{Diagnostic, ErrorCategory};
  let mut session = tabdat_execution::Session::new();
  for (command, category) in [
    ("count", ErrorCategory::Execution),
    ("not_a_command", ErrorCategory::Parse),
  ] {
    let error = tabdat_mcp::dispatch(
      &mut session,
      tabdat_mcp::ToolRequest::Execute {
        command: command.into(),
      },
    )
    .unwrap_err();
    assert_eq!(Diagnostic::from(&error).category, category);
    assert!(session.initialized_capabilities().is_empty());
  }
  assert!(
    serde_json::from_str::<tabdat_mcp::ToolRequest>(
      r#"{"tool":"execute","command":"count","unexpected":true}"#
    )
    .is_err()
  );
}

#[test]
fn reporting_and_mcp_share_typed_domain_success_without_a_server() {
  let result = tabdat_domain::ExecutionResult::Count(tabdat_domain::CountResult { row_count: 3 });
  let cli = tabdat_reporting::json_results::serialize_execution_result(&result).unwrap();
  let reply = tabdat_mcp::ToolReply::Executed(Box::new(result));
  assert_eq!(reply.execution_json().unwrap(), cli);
  let mut session = tabdat_execution::Session::new();
  let reply = tabdat_mcp::dispatch(
    &mut session,
    tabdat_mcp::ToolRequest::Explain {
      command: "count".into(),
    },
  )
  .unwrap();
  assert!(matches!(reply, tabdat_mcp::ToolReply::Explained(_)));
  assert_eq!(session.state(), tabdat_domain::ExecutionState::default());
  assert!(session.initialized_capabilities().is_empty());
}
