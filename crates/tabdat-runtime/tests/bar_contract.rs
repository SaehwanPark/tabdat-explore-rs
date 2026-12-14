use std::{fs, path::PathBuf};
use tabdat_domain::{BarPlotResult, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  let c = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
  s.execute(c).unwrap_or_else(|e| panic!("{line} {e}"))
}
fn error(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap())
    .unwrap_err()
    .to_string()
}
struct Temp(PathBuf);
impl Temp {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-bar-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    Temp(path)
  }
  fn command(&self, kind: &str, name: &str) -> String {
    format!(
      "bar {kind}, saving(\"{}\") noopen",
      self.0.join(name).display()
    )
  }
}
impl Drop for Temp {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn loaded() -> Session {
  let mut s = Session::new();
  run(
    &mut s,
    &format!(
      "use \"{}/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv\"",
      env!("CARGO_MANIFEST_DIR")
    ),
  );
  s
}

fn draw(s: &mut Session, line: &str) -> BarPlotResult {
  let before = s.state();
  let ExecutionResult::BarPlot(plot) = run(s, line) else {
    panic!()
  };
  assert_eq!(before, s.state());
  plot
}

#[test]
fn category_counts_preserve_the_fit_and_sort_ties_in_native_order() {
  let d = Temp::new();
  let mut s = loaded();
  run(
    &mut s,
    r#"sql """SELECT y,x,CASE WHEN n<=2 THEN 10 WHEN n<=4 THEN 2
    WHEN n<=7 THEN 30 END AS code FROM (SELECT *,row_number() over() n FROM active)""" into categories"#,
  );
  run(&mut s, "label variable code \"Mode & data\"");
  run(&mut s, "label define names 2 \"two\" 10 \"ten\"");
  run(&mut s, "label values code names");
  run(&mut s, "regress y x");
  run(&mut s, "estimates store kept");
  let before = run(&mut s, "head 4");
  let plot = draw(&mut s, &d.command("code", "sub/none.svg"));
  assert_eq!(
    (plot.candidate_rows, plot.plotted_rows, plot.omitted_rows),
    (16, 7, 9)
  );
  assert!(!plot.include_missing);
  assert_eq!(plot.variable_label, "Mode & data");
  assert_eq!(
    plot
      .categories
      .iter()
      .map(|c| (c.label.as_str(), c.count))
      .collect::<Vec<_>>(),
    [("30", 3), ("2", 2), ("10", 2)]
  );
  let svg = fs::read_to_string(plot.path).unwrap();
  assert!(svg.contains("Mode &amp; data"));
  assert!(svg.contains("42.86%"));
  let plot = draw(
    &mut s,
    &d.command("code", "all.svg")
      .replace(", saving", ", missing saving"),
  );
  assert_eq!(plot.plotted_rows, 16);
  assert_eq!(plot.omitted_rows, 0);
  assert!(plot.include_missing);
  let last = &plot.categories[3];
  assert_eq!(
    (last.value.as_deref(), last.label.as_str(), last.count),
    (None, "<missing>", 9)
  );
  assert_eq!(before, run(&mut s, "head 4"));
  assert!(fs::read_to_string(plot.path).unwrap().contains("56.25%"));
}

#[test]
fn literal_missing_empty_and_reserved_suffix_categories_remain_distinct() {
  let d = Temp::new();
  let mut s = loaded();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES ('<missing>'),('<missing> [None]'),(''),(NULL),('A & <B>'),('""'),('한글')) AS t("a b")""" into chart"#,
  );
  let plot = draw(
    &mut s,
    &d.command("\x60a b\x60", "plot.svg")
      .replace(", saving", ", missing saving"),
  );
  let labels = plot
    .categories
    .iter()
    .map(|c| c.label.as_str())
    .collect::<std::collections::BTreeSet<_>>();
  assert_eq!(labels.len(), 7);
  assert!(labels.contains("<missing> [str='<missing>']"));
  assert!(labels.contains("<missing> [None]"));
  assert!(labels.contains("<missing> [None; 2]"));
  let svg = fs::read_to_string(plot.path).unwrap();
  assert!(svg.contains("A &amp; &lt;B&gt;") && !svg.contains("<B>"));
  assert_eq!(svg.matches("class=\"bar\"").count(), 7);
}

#[test]
fn nulls_are_opt_in_and_nonfinite_numbers_are_native_categories() {
  let mut s = loaded();
  let d = Temp::new();
  run(
    &mut s,
    r#"sql """SELECT NULL::INT AS absent,x FROM (VALUES
    ('NaN'::DOUBLE),('Infinity'),('NaN'),('-Infinity'),(0),(NULL)) t(x)""" into measures"#,
  );
  assert!(error(&mut s, &d.command("absent", "absent.svg")).contains("categories"));
  let only = draw(
    &mut s,
    &d.command("absent", "only.svg")
      .replace(", saving", ", missing saving"),
  );
  assert_eq!(only.categories.len(), 1);
  assert_eq!(only.categories[0].count, 6);
  let p = draw(&mut s, &d.command("x", "numbers.svg"));
  assert_eq!((p.plotted_rows, p.omitted_rows), (5, 1));
  assert_eq!(p.categories.len(), 4);
  assert_eq!(p.categories[0].count, 2);
  assert_eq!(p.categories[0].label.to_lowercase(), "nan");
}

#[test]
fn bad_paths_columns_limits_and_xml_leave_state_and_files_intact() {
  let d = Temp::new();
  let mut empty = Session::new();
  error(&mut empty, &d.command("x", "n.svg"));
  let mut s = loaded();
  let existing = d.0.join("taken.svg");
  fs::write(&existing, b"original").unwrap();
  run(
    &mut s,
    r#"sql """SELECT i,repeat('a',81) AS long_label,chr(11) AS control FROM range(61) t(i)""" into categories"#,
  );
  let before = s.state();
  for line in [
    "bar i".into(),
    "bar i, noopen".into(),
    d.command("i", "a.png"),
    d.command("i", "huge.svg"),
    d.command("absent", "unknown.svg"),
    d.command("control", "bad.svg"),
    d.command("long_label", "wide.svg"),
    d.command("control", "open.svg").replace(" noopen", ""),
  ] {
    error(&mut s, &line);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "keep if i < 60");
  let before = s.state();
  error(&mut s, &d.command("i", "taken.svg"));
  assert_eq!(s.state(), before);
  assert_eq!(fs::read(existing).unwrap(), b"original");
  assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
  assert_eq!(
    draw(&mut s, &d.command("i", "max.svg")).categories.len(),
    60
  );
}
