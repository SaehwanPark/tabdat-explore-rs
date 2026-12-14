//! Script parsing, macro expansion, and directives engine for `.td` script files.

use std::collections::HashMap;
use std::path::Path;

use crate::is_command_whitespace;

/// A single discrete command line extracted from a script file or buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptCommand {
  /// The command text, retaining internal whitespace or multiline block content.
  pub text: String,
  /// The 1-based source line where this command began.
  pub start_line: usize,
}

impl ScriptCommand {
  /// Construct a new script command with its 1-based start line.
  pub fn new(text: impl Into<String>, start_line: usize) -> Self {
    Self {
      text: text.into(),
      start_line,
    }
  }
}

/// Evaluation context tracking registered macros and optional random seed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptContext {
  /// Registered macro definitions mapping names to string replacement values.
  pub macros: HashMap<String, String>,
  /// Optional random seed specified by a `seed` directive.
  pub seed: Option<i64>,
}

impl ScriptContext {
  /// Construct an empty script context without defined macros or seed.
  pub fn empty() -> Self {
    Self::default()
  }

  /// Construct a script context with specified macros and optional seed.
  pub fn new(macros: HashMap<String, String>, seed: Option<i64>) -> Self {
    Self { macros, seed }
  }
}

/// Directive specifying a random seed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedDirective {
  /// The parsed integer seed value.
  pub value: i64,
}

/// Directive defining a macro variable name and replacement value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetDirective {
  /// The macro variable name.
  pub name: String,
  /// The macro replacement value.
  pub value: String,
}

/// Top-level script environment directives (`seed` or `let`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptDirective {
  /// Seed directive.
  Seed(SeedDirective),
  /// Macro assignment directive.
  Let(LetDirective),
}

/// Directive initiating a conditional block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IfDirective {
  /// Whether the condition evaluated to true.
  pub active: bool,
}

/// Directive switching execution to the alternate branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElseDirective;

/// Directive closing a conditional block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndDirective;

/// Control flow directives (`if`, `else`, `end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlFlowDirective {
  /// If block start.
  If(IfDirective),
  /// Else branch.
  Else(ElseDirective),
  /// End of block.
  End(EndDirective),
}

/// State tracking for nested or active conditional blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptBlockState {
  /// The 1-based start line of the enclosing `if` block.
  pub start_line: usize,
  /// Whether the `if` condition evaluated to true.
  pub condition_active: bool,
  /// Whether execution has transitioned into the `else` branch.
  pub in_else: bool,
}

impl ScriptBlockState {
  /// Construct a new script block state for an active or inactive `if` directive.
  pub fn new(start_line: usize, condition_active: bool) -> Self {
    Self {
      start_line,
      condition_active,
      in_else: false,
    }
  }

  /// Construct a script block state specifying `in_else`.
  pub fn with_in_else(start_line: usize, condition_active: bool, in_else: bool) -> Self {
    Self {
      start_line,
      condition_active,
      in_else,
    }
  }

  /// Whether commands in the current branch (then vs. else) should be executed.
  pub fn current_branch_active(&self) -> bool {
    if self.in_else {
      !self.condition_active
    } else {
      self.condition_active
    }
  }
}

pub use tabdat_domain::ScriptError;

/// Read a script file from disk and parse it into discrete structured commands.
pub fn read_script(path: &Path) -> Result<Vec<ScriptCommand>, ScriptError> {
  let text = tabdat_io::read_script_text(path)?;
  parse_script(&text, path)
}

/// Diagnostic shared by script parsing and terminal input.
pub const UNCLOSED_SQL: &str = "sql multiline query is missing closing \"\"\"";

/// Accumulate a triple-quoted SQL command from physical lines without
/// re-scanning the previous lines. The caller handles comments and blank
/// lines only when no statement is open.
#[derive(Default)]
pub struct SqlCommandBuffer {
  pending: Option<String>,
}

impl SqlCommandBuffer {
  /// Whether the next line is part of the current SQL command.
  pub fn is_pending(&self) -> bool {
    self.pending.is_some()
  }

  /// Supply one line without its final line terminator. Preserve all
  /// internal text, including blank lines and SQL comments. Each closing
  /// line can carry the existing `into name` suffix.
  pub fn push_line(&mut self, raw: &str) -> Option<String> {
    if let Some(text) = &mut self.pending {
      text.push('\n');
      text.push_str(raw);
      if !raw.matches("\"\"\"").count().is_multiple_of(2) {
        return self.pending.take();
      }
      return None;
    }
    if starts_multiline_sql(raw.trim_matches(is_command_whitespace))
      && !raw.matches("\"\"\"").count().is_multiple_of(2)
    {
      self.pending = Some(raw.to_owned());
      None
    } else {
      Some(raw.to_owned())
    }
  }
}

/// Decompose raw script text into discrete commands.
///
/// Blank lines and whole-line comments starting with `#` are ignored.
/// Multiline SQL commands bounded by triple quotes (`"""`) are grouped.
pub fn parse_script(text: &str, path: &Path) -> Result<Vec<ScriptCommand>, ScriptError> {
  let mut commands: Vec<ScriptCommand> = Vec::new();
  let mut sql = SqlCommandBuffer::default();
  let mut pending_start = 0;
  for (line_index, raw_line) in script_lines(text).enumerate() {
    if !sql.is_pending() {
      let stripped = raw_line.trim_matches(is_command_whitespace);
      if stripped.is_empty() || stripped.starts_with('#') {
        continue;
      }
      pending_start = line_index + 1;
    }
    if let Some(text) = sql.push_line(raw_line) {
      commands.push(ScriptCommand::new(text, pending_start));
    }
  }

  if sql.is_pending() {
    return Err(ScriptError::parse(path, pending_start, UNCLOSED_SQL));
  }

  Ok(commands)
}

// Python splitlines treats these Unicode/control separators as line boundaries;
// CRLF is one boundary and a final separator does not create another empty line.
fn script_lines(text: &str) -> impl Iterator<Item = &str> {
  let mut remaining = text;
  std::iter::from_fn(move || {
    if remaining.is_empty() {
      return None;
    }
    let Some(end) = remaining.find(|character| {
      matches!(
        character,
        '\n'
          | '\r'
          | '\u{b}'
          | '\u{c}'
          | '\u{1c}'
          | '\u{1d}'
          | '\u{1e}'
          | '\u{85}'
          | '\u{2028}'
          | '\u{2029}'
      )
    }) else {
      let line = remaining;
      remaining = "";
      return Some(line);
    };
    let line = &remaining[..end];
    let boundary = &remaining[end..];
    let width = if boundary.starts_with("\r\n") {
      2
    } else {
      boundary.chars().next().unwrap().len_utf8()
    };
    remaining = &remaining[end + width..];
    Some(line)
  })
}

fn starts_multiline_sql(stripped_line: &str) -> bool {
  let mut parts = stripped_line
    .split(is_command_whitespace)
    .filter(|part| !part.is_empty());
  match (parts.next(), parts.next()) {
    (Some(cmd), Some(rest)) => {
      cmd.eq_ignore_ascii_case("sql")
        && rest
          .trim_start_matches(is_command_whitespace)
          .starts_with("\"\"\"")
    }
    _ => false,
  }
}

/// Replace macro references (prefixed with `$`) in a command text with their defined values.
pub fn expand_script_macros(
  text: &str,
  context: &ScriptContext,
  path: &Path,
  line: usize,
) -> Result<String, ScriptError> {
  let mut result = String::with_capacity(text.len());
  let bytes = text.as_bytes();
  let mut i = 0;

  while i < bytes.len() {
    if bytes[i] == b'$'
      && i + 1 < bytes.len()
      && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_')
    {
      let start = i + 1;
      let mut end = start;
      while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
        end += 1;
      }
      let macro_name = &text[start..end];
      let value = context
        .macros
        .get(macro_name)
        .ok_or_else(|| ScriptError::parse(path, line, format!("undefined macro: {macro_name}")))?;
      result.push_str(value);
      i = end;
      continue;
    }

    let ch = text[i..].chars().next().unwrap();
    result.push(ch);
    i += ch.len_utf8();
  }

  Ok(result)
}

fn is_macro_identifier(name: &str) -> bool {
  if name.is_empty() {
    return false;
  }
  let mut chars = name.chars();
  let first = chars.next().unwrap();
  if !first.is_ascii_alphabetic() && first != '_' {
    return false;
  }
  chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Parse a special script directive command (`seed` or `let`).
pub fn parse_script_directive(
  text: &str,
  context: &ScriptContext,
  path: &Path,
  line: usize,
) -> Result<Option<ScriptDirective>, ScriptError> {
  let stripped = text.trim_matches(is_command_whitespace);
  let command_name = stripped
    .split(is_command_whitespace)
    .find(|part| !part.is_empty())
    .unwrap_or("")
    .to_ascii_lowercase();

  if command_name == "seed" {
    let parts: Vec<&str> = stripped
      .split(is_command_whitespace)
      .filter(|part| !part.is_empty())
      .collect();
    if parts.len() != 2 {
      return Err(ScriptError::parse(path, line, "seed expects an integer"));
    }
    let value = parts[1]
      .parse::<i64>()
      .map_err(|_| ScriptError::parse(path, line, "seed expects an integer"))?;
    return Ok(Some(ScriptDirective::Seed(SeedDirective { value })));
  }

  if command_name == "let" {
    let body = stripped[3..].trim_matches(is_command_whitespace);
    let (name, value) = body
      .split_once('=')
      .ok_or_else(|| ScriptError::parse(path, line, "let expects syntax: let <name> = <value>"))?;
    let name = name.trim_matches(is_command_whitespace);
    let value = value.trim_matches(is_command_whitespace);
    if name.is_empty() {
      return Err(ScriptError::parse(
        path,
        line,
        "let expects syntax: let <name> = <value>",
      ));
    }
    if !is_macro_identifier(name) {
      return Err(ScriptError::parse(
        path,
        line,
        format!("macro name must be an identifier: {name}"),
      ));
    }
    if value.is_empty() {
      return Err(ScriptError::parse(
        path,
        line,
        format!("macro value cannot be empty: {name}"),
      ));
    }
    if context.macros.contains_key(name) {
      return Err(ScriptError::parse(
        path,
        line,
        format!("macro already defined: {name}"),
      ));
    }
    return Ok(Some(ScriptDirective::Let(LetDirective {
      name: name.to_string(),
      value: value.to_string(),
    })));
  }

  Ok(None)
}

/// Parse a conditional branching directive (`if`, `else`, `end`).
pub fn parse_control_flow_directive(
  text: &str,
  path: &Path,
  line: usize,
) -> Result<Option<ControlFlowDirective>, ScriptError> {
  let stripped = text.trim_matches(is_command_whitespace);
  let (command_name, body) = match stripped.split_once(' ') {
    Some((cmd, rest)) => (cmd, rest.trim_matches(is_command_whitespace)),
    None => (stripped, ""),
  };
  let normalized = command_name.to_ascii_lowercase();

  if normalized == "if" {
    if body.is_empty() {
      return Err(ScriptError::parse(path, line, "if expects a condition"));
    }
    let active = evaluate_script_condition(body, path, line)?;
    return Ok(Some(ControlFlowDirective::If(IfDirective { active })));
  }

  if normalized == "else" {
    if !body.is_empty() {
      return Err(ScriptError::parse(
        path,
        line,
        "else does not accept a condition",
      ));
    }
    return Ok(Some(ControlFlowDirective::Else(ElseDirective)));
  }

  if normalized == "end" {
    if !body.is_empty() {
      return Err(ScriptError::parse(
        path,
        line,
        "end does not accept arguments",
      ));
    }
    return Ok(Some(ControlFlowDirective::End(EndDirective)));
  }

  Ok(None)
}

/// Evaluate a script conditional expression to a boolean state.
pub fn evaluate_script_condition(
  condition: &str,
  path: &Path,
  line: usize,
) -> Result<bool, ScriptError> {
  let normalized = condition
    .trim_matches(is_command_whitespace)
    .to_ascii_lowercase();
  match normalized.as_str() {
    "true" | "on" | "1" => return Ok(true),
    "false" | "off" | "0" => return Ok(false),
    _ => {}
  }

  for operator in ["==", "!="] {
    if let Some((left, right)) = condition.split_once(operator) {
      let left_val = left.trim_matches(is_command_whitespace);
      let right_val = right.trim_matches(is_command_whitespace);
      if left_val.is_empty() || right_val.is_empty() {
        return Err(ScriptError::parse(
          path,
          line,
          "if condition expects true/false, 1/0, on/off, ==, or !=",
        ));
      }
      return Ok(if operator == "==" {
        left_val == right_val
      } else {
        left_val != right_val
      });
    }
  }

  Err(ScriptError::parse(
    path,
    line,
    "if condition expects true/false, 1/0, on/off, ==, or !=",
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_script_ignores_blank_lines_and_whole_line_comments() {
    let script = r#"
    # load data

    use patients.parquet
      # inspect data
    describe
    "#;
    let commands = parse_script(script, Path::new("<script>")).unwrap();
    assert_eq!(
      commands,
      vec![
        ScriptCommand::new("    use patients.parquet", 4),
        ScriptCommand::new("    describe", 6),
      ]
    );
  }

  #[test]
  fn sql_input_groups_only_triple_quoted_queries_and_preserves_text() {
    let mut sql = SqlCommandBuffer::default();
    for input in [
      "use source",
      "sql SELECT 'a'",
      "sql \"\"\"SELECT 1\"\"\" into a",
      "other \"\"\"",
    ] {
      assert_eq!(sql.push_line(input).as_deref(), Some(input));
      assert!(!sql.is_pending());
    }
    let lines = [
      "  SqL \t\"\"\" SELECT 'x",
      "",
      "# inside string",
      "y' AS note -- comment",
      "FROM active",
      "\"\"\" into notes",
    ];
    for s in &lines[..5] {
      assert_eq!(sql.push_line(s), None);
      assert!(sql.is_pending());
    }
    let expected = lines.join("\n");
    assert_eq!(sql.push_line(lines[5]), Some(expected.clone()));
    assert!(!sql.is_pending());
    let source = format!("\n# skipped\n{expected}\ncount");
    assert_eq!(
      parse_script(&source, Path::new("cohort.td")).unwrap(),
      [
        ScriptCommand::new(expected, 3),
        ScriptCommand::new("count", 9)
      ]
    );
  }

  #[test]
  fn parse_script_preserves_multiline_sql_command() {
    let script = "use patients.parquet\nsql \"\"\"\nselect *\nfrom active\n\"\"\"\ncount\n";
    let commands = parse_script(script, Path::new("<script>")).unwrap();
    assert_eq!(
      commands,
      vec![
        ScriptCommand::new("use patients.parquet", 1),
        ScriptCommand::new("sql \"\"\"\nselect *\nfrom active\n\"\"\"", 2),
        ScriptCommand::new("count", 6),
      ]
    );
  }

  #[test]
  fn parse_script_rejects_unterminated_multiline_sql() {
    let script = "use patients.parquet\nsql \"\"\"\nselect *\n";
    let err = parse_script(script, Path::new("<script>")).unwrap_err();
    assert_eq!(
      err.to_string(),
      "<script>:2: sql multiline query is missing closing \"\"\""
    );
  }

  #[test]
  fn read_script_reports_missing_file() {
    let missing = Path::new("non_existent_file_xyz_123.td");
    let err = read_script(missing).unwrap_err();
    assert_eq!(err.message(), "script file not found");
  }

  #[test]
  fn expand_script_macros_substitutes_defined_values() {
    let mut macros = HashMap::new();
    macros.insert("data".to_string(), "patients.parquet".to_string());
    macros.insert("condition".to_string(), "age >= 18".to_string());
    let context = ScriptContext::new(macros, None);

    let expanded = expand_script_macros(
      "use $data\nkeep if $condition",
      &context,
      Path::new("analysis.td"),
      2,
    )
    .unwrap();

    assert_eq!(expanded, "use patients.parquet\nkeep if age >= 18");
  }

  #[test]
  fn expand_script_macros_rejects_undefined_reference() {
    let context = ScriptContext::empty();
    let err = expand_script_macros("use $data", &context, Path::new("analysis.td"), 3).unwrap_err();
    assert_eq!(err.to_string(), "analysis.td:3: undefined macro: data");
  }

  #[test]
  fn parse_script_seed_directive() {
    let context = ScriptContext::empty();
    assert_eq!(
      parse_script_directive("seed 123", &context, Path::new("analysis.td"), 1).unwrap(),
      Some(ScriptDirective::Seed(SeedDirective { value: 123 }))
    );
  }

  #[test]
  fn parse_script_seed_directive_rejects_invalid_value() {
    let context = ScriptContext::empty();
    let err =
      parse_script_directive("seed 1.5", &context, Path::new("analysis.td"), 1).unwrap_err();
    assert_eq!(err.to_string(), "analysis.td:1: seed expects an integer");
  }

  #[test]
  fn parse_script_let_directive() {
    let context = ScriptContext::empty();
    assert_eq!(
      parse_script_directive(
        "let data = patients.parquet",
        &context,
        Path::new("analysis.td"),
        1
      )
      .unwrap(),
      Some(ScriptDirective::Let(LetDirective {
        name: "data".to_string(),
        value: "patients.parquet".to_string(),
      }))
    );
  }

  #[test]
  fn parse_script_let_directive_allows_previous_macro_references() {
    let mut macros = HashMap::new();
    macros.insert("root".to_string(), "data".to_string());
    let context = ScriptContext::new(macros, None);
    let expanded = expand_script_macros(
      "let file = $root/patients.parquet",
      &context,
      Path::new("analysis.td"),
      2,
    )
    .unwrap();

    assert_eq!(
      parse_script_directive(&expanded, &context, Path::new("analysis.td"), 2).unwrap(),
      Some(ScriptDirective::Let(LetDirective {
        name: "file".to_string(),
        value: "data/patients.parquet".to_string(),
      }))
    );
  }

  #[test]
  fn parse_script_let_directive_rejects_invalid_syntax() {
    let context = ScriptContext::empty();
    let err = parse_script_directive(
      "let data patients.parquet",
      &context,
      Path::new("analysis.td"),
      1,
    )
    .unwrap_err();
    assert_eq!(
      err.to_string(),
      "analysis.td:1: let expects syntax: let <name> = <value>"
    );
  }

  #[test]
  fn parse_script_let_directive_rejects_invalid_name() {
    let context = ScriptContext::empty();
    let err = parse_script_directive(
      "let 1data = patients.parquet",
      &context,
      Path::new("analysis.td"),
      1,
    )
    .unwrap_err();
    assert_eq!(
      err.to_string(),
      "analysis.td:1: macro name must be an identifier: 1data"
    );
  }

  #[test]
  fn parse_script_let_directive_rejects_empty_value() {
    let context = ScriptContext::empty();
    let err =
      parse_script_directive("let data = ", &context, Path::new("analysis.td"), 1).unwrap_err();
    assert_eq!(
      err.to_string(),
      "analysis.td:1: macro value cannot be empty: data"
    );
  }

  #[test]
  fn parse_script_let_directive_rejects_duplicate_name() {
    let mut macros = HashMap::new();
    macros.insert("data".to_string(), "patients.parquet".to_string());
    let context = ScriptContext::new(macros, None);
    let err = parse_script_directive(
      "let data = other.parquet",
      &context,
      Path::new("analysis.td"),
      1,
    )
    .unwrap_err();
    assert_eq!(
      err.to_string(),
      "analysis.td:1: macro already defined: data"
    );
  }

  #[test]
  fn parse_script_control_flow_directives() {
    assert_eq!(
      parse_control_flow_directive("if true", Path::new("analysis.td"), 1).unwrap(),
      Some(ControlFlowDirective::If(IfDirective { active: true }))
    );
    assert_eq!(
      parse_control_flow_directive("else", Path::new("analysis.td"), 2).unwrap(),
      Some(ControlFlowDirective::Else(ElseDirective))
    );
    assert_eq!(
      parse_control_flow_directive("end", Path::new("analysis.td"), 3).unwrap(),
      Some(ControlFlowDirective::End(EndDirective))
    );
    assert_eq!(
      parse_control_flow_directive("count", Path::new("analysis.td"), 4).unwrap(),
      None
    );
  }

  #[test]
  fn script_block_state_reports_current_branch_activity() {
    assert!(ScriptBlockState::new(1, true).current_branch_active());
    assert!(!ScriptBlockState::with_in_else(1, true, true).current_branch_active());
    assert!(ScriptBlockState::with_in_else(1, false, true).current_branch_active());
  }

  #[test]
  fn evaluate_script_condition_cases() {
    let path = Path::new("analysis.td");
    assert!(evaluate_script_condition("true", path, 1).unwrap());
    assert!(evaluate_script_condition("on", path, 1).unwrap());
    assert!(evaluate_script_condition("1", path, 1).unwrap());
    assert!(!evaluate_script_condition("false", path, 1).unwrap());
    assert!(!evaluate_script_condition("off", path, 1).unwrap());
    assert!(!evaluate_script_condition("0", path, 1).unwrap());
    assert!(evaluate_script_condition("duckdb == duckdb", path, 1).unwrap());
    assert!(evaluate_script_condition("duckdb != polars", path, 1).unwrap());
    assert!(!evaluate_script_condition("duckdb == polars", path, 1).unwrap());
  }

  #[test]
  fn evaluate_script_condition_rejects_unsupported_condition() {
    let err = evaluate_script_condition("duckdb", Path::new("analysis.td"), 1).unwrap_err();
    assert_eq!(
      err.to_string(),
      "analysis.td:1: if condition expects true/false, 1/0, on/off, ==, or !="
    );
  }

  #[test]
  fn parse_control_flow_rejects_missing_condition() {
    let err = parse_control_flow_directive("if", Path::new("analysis.td"), 1).unwrap_err();
    assert_eq!(err.to_string(), "analysis.td:1: if expects a condition");
  }
}
