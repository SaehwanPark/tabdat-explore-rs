#![forbid(unsafe_code)]

mod lpoly;
pub mod script;
mod stcox;
mod sts;
mod stset;
mod sureg;
mod survey;
mod tabulate;
pub use script::{
  ControlFlowDirective, ElseDirective, EndDirective, IfDirective, LetDirective, ScriptBlockState,
  ScriptCommand, ScriptContext, ScriptDirective, ScriptError, SeedDirective,
  evaluate_script_condition, expand_script_macros, parse_control_flow_directive, parse_script,
  parse_script_directive, read_script,
};

use std::error::Error;
use std::fmt;

pub use tabdat_domain::*;

/// A deterministic error produced while parsing a command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
  message: String,
}

/// The lexical categories emitted by [`tokenize`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
  /// An identifier, optionally decoded from backtick quoting.
  Identifier { quoted: bool },
  /// A single- or double-quoted string.
  String,
  /// A decimal number spelling.
  Number,
  /// A command or expression operator.
  Symbol,
}

/// An owned lexical token from a command line.
///
/// Offsets mirror the Python oracle's `_Token` fields. In particular, a
/// quoted-string token's `start` is the offset immediately after its opening
/// quote because that is the recovered oracle contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
  /// The token category.
  pub kind: TokenKind,
  /// The decoded token text.
  pub text: String,
  /// The recorded Unicode-scalar start offset in the source text.
  pub start: usize,
  /// The exclusive Unicode-scalar end offset in the source text.
  pub end: usize,
}

fn is_command_whitespace(character: char) -> bool {
  character.is_whitespace() || matches!(character, '\u{1c}'..='\u{1f}')
}

fn leading_quote_error(command: &str, quote: u8) -> &'static str {
  let identifier = quote == b'`';
  let mut index = 1;
  let mut content_nonempty = false;
  let bytes = command.as_bytes();
  while index < bytes.len() {
    if bytes[index] == quote {
      if bytes.get(index + 1) == Some(&quote) {
        content_nonempty = true;
        index += 2;
        continue;
      }
      if identifier && !content_nonempty {
        return "quoted identifier cannot be empty";
      }
      return "command must start with an unquoted command name";
    }
    content_nonempty = true;
    index += 1;
  }
  if identifier {
    "unterminated quoted identifier"
  } else {
    "unterminated quoted string"
  }
}

impl ParseError {
  fn new(message: impl Into<String>) -> Self {
    Self {
      message: message.into(),
    }
  }

  /// Return the stable human-readable parse diagnostic.
  pub fn message(&self) -> &str {
    &self.message
  }
}

impl fmt::Display for ParseError {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str(&self.message)
  }
}

impl Error for ParseError {}

/// Parse one syntax-only command without executing it or initializing a backend.
pub fn parse_command(input: &str) -> Result<Command, ParseError> {
  parse_command_with_depth(input, 0)
}

fn parse_command_with_depth(input: &str, depth: usize) -> Result<Command, ParseError> {
  if depth >= 32 {
    return Err(ParseError::new("command nesting exceeds limit of 32"));
  }
  let command = input.trim_matches(is_command_whitespace);
  if command.is_empty() {
    return Err(ParseError::new("empty command"));
  }

  if let Some(quote @ (b'`' | b'\'' | b'"')) = command.as_bytes().first().copied() {
    return Err(ParseError::new(leading_quote_error(command, quote)));
  }

  if command
    .get(..3)
    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("by:"))
  {
    return Err(ParseError::new("unknown command: by"));
  }

  if let Some(help_body) = command.strip_prefix('?') {
    return parse_help(help_body.trim());
  }

  // An attached colon is rejected only for this compatibility-defined set;
  // `by`, `bayes`, and `gsort` have distinct command-boundary rules.
  if let Some((name, _)) = command.split_once(':')
    && [
      "use",
      "rename",
      "sort",
      "select",
      "run",
      "sql",
      "truncreg",
      "stcif",
      "stcox",
      "regress",
      "logit",
      "probit",
      "poisson",
      "nbreg",
      "hurdle",
      "zip",
      "zinb",
      "qreg",
      "sqreg",
      "maxscore",
      "qregplot",
      "tobit",
      "heckman",
      "nl",
      "streg",
      "spregress",
      "lasso",
      "postlasso",
      "ridge",
      "elasticnet",
      "cvlasso",
      "cvridge",
      "cvelasticnet",
      "predict",
      "xtlogit",
      "lowess",
      "lpoly",
      "mkspline",
      "did",
      "drdid",
      "dml",
      "cfregress",
      "eivlogit",
      "fracreg",
      "ivprobit",
      "lincom",
      "test",
      "histogram",
      "scatter",
      "line",
      "bar",
      "bayesplot",
    ]
    .iter()
    .any(|candidate| name.eq_ignore_ascii_case(candidate))
  {
    return Err(ParseError::new("unsupported token in command: :"));
  }

  let first_word = command
    .split(is_command_whitespace)
    .next()
    .unwrap_or("")
    .to_ascii_lowercase();

  if matches!(first_word.as_str(), "stdes" | "stdescribe") {
    if command[first_word.len()..].trim().is_empty() {
      return Ok(Command::Stdescribe);
    }
    return Err(ParseError::new("stdescribe expects no arguments"));
  }
  if first_word == "stsum" || first_word.starts_with("stsum,") {
    let rest = command[5..].trim();
    if rest.is_empty() {
      return Ok(Command::Stsum { by: None });
    }
    let syntax = || ParseError::new("stsum expects stsum [, by(group)]");
    let options = parse_use_options(rest.strip_prefix(',').ok_or_else(syntax)?)?;
    let [option] = options.as_slice() else {
      return Err(syntax());
    };
    if option.name.eq_ignore_ascii_case("by")
      && let UseOptionValue::Identifiers(names) = &option.value
      && let [name] = names.as_slice()
      && !name.trim().is_empty()
    {
      return Ok(Command::Stsum {
        by: Some(name.clone()),
      });
    }
    return Err(syntax());
  }
  if first_word == "sts" {
    return sts::parse(&command[3..]);
  }
  if first_word == "stset" || first_word.starts_with("stset,") {
    return stset::parse(&command[5..]);
  }
  if first_word.starts_with("stcox,") {
    return stcox::parse(&command[5..]);
  }
  if first_word == "reg3" {
    return sureg::parse_reg3(&command[4..]);
  }
  if first_word == "sureg" {
    return sureg::parse(&command[5..]);
  }
  if first_word == "svy:" || first_word.starts_with("svy,") || first_word == "svy" {
    return survey::parse_svy(&command[3..]);
  }
  if first_word.starts_with("svyset,") || first_word == "svyset" {
    return survey::parse_svyset(&command[6..]);
  }

  if first_word == "bayes:"
    || first_word.starts_with("bayes,")
    || (first_word == "bayes" && first_unquoted_colon(command).is_some())
  {
    return parse_bayes_prefix_command(command, depth);
  }

  // `status` keeps the Python tokenizer's punctuation diagnostics for
  // attached unary-sign forms such as `status-1` and `status+1`.
  if command.len() > 6
    && command
      .as_bytes()
      .get(..6)
      .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"status"))
    && command
      .get(6..)
      .and_then(|suffix| suffix.chars().next())
      .is_some_and(|character| matches!(character, '-' | '+'))
  {
    return parse_named_command("status", &command[6..], depth);
  }

  // `gsort` permits attached symbolic key text (for example `gsort-age` and
  // `gsort:age`) in the pinned Python tokenizer. Split only this command's
  // non-identifier suffix before the generic command-name boundary scan.
  if command.len() > 5
    && command
      .as_bytes()
      .get(..5)
      .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"gsort"))
    && command
      .get(5..)
      .and_then(|suffix| suffix.chars().next())
      .is_some_and(|character| !character.is_alphanumeric() && character != '_')
  {
    return parse_named_command("gsort", &command[5..], depth);
  }

  for (name, prefix_length) in [("save", 4usize), ("export", 6usize)] {
    if command.len() > prefix_length
      && command
        .as_bytes()
        .get(..prefix_length)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(name.as_bytes()))
      && command
        .get(prefix_length..)
        .and_then(|suffix| suffix.chars().next())
        .is_some_and(|character| !character.is_alphanumeric() && character != '_')
    {
      return parse_named_command(name, &command[prefix_length..], depth);
    }
  }

  let Some(command_end) = command
    .find(|character: char| is_command_whitespace(character) || matches!(character, ',' | '='))
  else {
    return parse_named_command(command, "", depth);
  };
  let delimiter = command[command_end..]
    .chars()
    .next()
    .expect("command_end always points to a character");
  let name = &command[..command_end];
  let body = command[command_end..].trim_matches(is_command_whitespace);
  if name.eq_ignore_ascii_case("use") && delimiter == ',' {
    parse_use_options(command[command_end + 1..].trim_matches(is_command_whitespace))?;
    return Err(ParseError::new("unknown command: use"));
  }
  if delimiter == ','
    && let Some(name) = ["run", "lincom", "test", "sql"]
      .into_iter()
      .find(|candidate| name.eq_ignore_ascii_case(candidate))
  {
    if name != "sql"
      && command[command_end + 1..]
        .trim_matches(is_command_whitespace)
        .is_empty()
    {
      return Err(ParseError::new(
        "comma must be followed by at least one option",
      ));
    }
    return Err(ParseError::new(format!("unknown command: {name}")));
  }
  if delimiter == '='
    && let Some(name) = [
      "use",
      "run",
      "sql",
      "regress",
      "logit",
      "probit",
      "truncreg",
      "bayes",
      "stcif",
      "stcox",
      "poisson",
      "nbreg",
      "hurdle",
      "zip",
      "zinb",
      "qreg",
      "sqreg",
      "maxscore",
      "qregplot",
      "tobit",
      "heckman",
      "nl",
      "streg",
      "spregress",
      "lasso",
      "postlasso",
      "ridge",
      "elasticnet",
      "cvlasso",
      "cvridge",
      "cvelasticnet",
      "predict",
      "xtlogit",
      "lowess",
      "lpoly",
      "mkspline",
      "did",
      "drdid",
      "dml",
      "cfregress",
      "eivlogit",
      "fracreg",
      "ivprobit",
      "lincom",
      "test",
      "histogram",
      "scatter",
      "line",
      "bar",
      "bayesplot",
    ]
    .into_iter()
    .find(|candidate| name.eq_ignore_ascii_case(candidate))
  {
    if body.starts_with("==") {
      return Err(ParseError::new("unsupported token in command: =="));
    }
    return Err(ParseError::new(format!(
      "{name} assignment requires a target before ="
    )));
  }
  if name.eq_ignore_ascii_case("help") && !is_command_whitespace(delimiter) {
    return Err(ParseError::new("unknown command: help"));
  }
  parse_named_command(name, body, depth)
}

fn parse_named_command(name: &str, body: &str, depth: usize) -> Result<Command, ParseError> {
  let normalized_name = name.to_lowercase();
  match normalized_name.as_str() {
    "help" => parse_help(body),
    "status" => parse_status_command(body),
    "estimates" => parse_estimates_command(body),
    "bootstrap" => parse_bootstrap_command(body),
    "mi" => parse_gaussian_imputation_command(body),
    "describe" => {
      if body.is_empty() {
        Ok(Command::Describe)
      } else if body.trim_matches(is_command_whitespace).ends_with(',') {
        Err(ParseError::new(
          "comma must be followed by at least one option",
        ))
      } else if body.starts_with('=') && !body.starts_with("==") {
        Err(ParseError::new(
          "describe assignment requires a target before =",
        ))
      } else if body.starts_with("==") {
        Err(ParseError::new("unsupported token in command: =="))
      } else if body.starts_with('-') {
        Err(ParseError::new("unsupported token in command: -"))
      } else if body.starts_with('+') {
        Err(ParseError::new("unsupported token in command: +"))
      } else {
        Err(ParseError::new(
          "describe does not accept arguments, if clauses, or options",
        ))
      }
    }
    "doctor" => {
      if body.is_empty() {
        Ok(Command::Doctor)
      } else if body.trim_matches(is_command_whitespace).ends_with(',') {
        Err(ParseError::new(
          "comma must be followed by at least one option",
        ))
      } else if body.starts_with('=') && !body.starts_with("==") {
        Err(ParseError::new(
          "doctor assignment requires a target before =",
        ))
      } else if body.starts_with("==") {
        Err(ParseError::new("unsupported token in command: =="))
      } else if body.starts_with('-') {
        Err(ParseError::new("unsupported token in command: -"))
      } else if body.starts_with('+') {
        Err(ParseError::new("unsupported token in command: +"))
      } else if body.eq_ignore_ascii_case("if") {
        Err(ParseError::new("missing expression after if"))
      } else {
        Err(ParseError::new(
          "doctor does not accept arguments, if clauses, options, or assignment syntax",
        ))
      }
    }
    "sktest" => parse_numeric_list_command(body, NumericListCommand::SkTest),
    "hettest" => {
      let parts = parse_simple_body(body, false)?;
      if !parts.arguments.is_empty()
        || parts.has_condition
        || parts.has_assignment
        || parts.assignment_target_missing
        || parts.missing_condition_expression
      {
        return Err(ParseError::new("hettest expects [, rhs iid|fstat]"));
      }
      let (rhs, method) = parse_hettest_options(body)?;
      Ok(Command::HetTest { rhs, method })
    }
    "condition" => parse_numeric_list_command(body, NumericListCommand::Condition),
    "corr" | "correlate" => parse_numeric_list_command(body, NumericListCommand::Correlate),
    "summarize" => parse_summarize_command(body),
    "datasignature" => parse_datasignature_command(body),
    "assert" => parse_assert_command(body),
    "codebook" => parse_codebook_command(body),
    "missing" => parse_missing_command(body),
    "duplicates" => parse_duplicates_command(body),
    "isid" => parse_isid_command(body),
    "keep" => parse_keep_command(body),
    "drop" => parse_drop_command(body),
    "select" => parse_select_command(body),
    "sort" => parse_sort_command(body),
    "gsort" => parse_gsort_command(body),
    "recode" => parse_recode_command(body),
    "encode" => parse_encode_command(body),
    "decode" => parse_decode_command(body),
    "label" => parse_label_command(body),
    "tabulate" => parse_tabulate_command(body),
    "join" => parse_join_command(body),
    "append" => parse_append_command(body),
    "reshape" => parse_reshape_command(body),
    "panel" => parse_panel_command(body),
    "xtdata" => parse_xtdata_command(body),
    "psbalance" => parse_psbalance_command(body),
    "psmatch" => parse_psmatch_command(body),
    "xtsum" => parse_xtsum_command(body),
    "xtdes" => parse_xtdes_command(body, "xtdes"),
    "xtdescribe" => parse_xtdes_command(body, "xtdescribe"),
    "ivregress" => parse_ivregress_command(body),
    "xtreg" => parse_xtreg_command(body),
    "xtabond" => parse_xtabond_command(body),
    "xtlogit" => parse_xtlogit_command(body),
    "lowess" => parse_lowess_command(body),
    "lpoly" => lpoly::parse(body),
    "mkspline" => parse_mkspline_command(body),
    "did" => parse_did_command(body),
    "drdid" => parse_drdid_command(body),
    "dml" => parse_dml_command(body),
    "eivlogit" => parse_eivlogit_command(body),
    "cfregress" | "ivprobit" => parse_single_endogenous_command(&normalized_name, body),
    "lincom" => parse_lincom_command(body),
    "test" => parse_test_command(body),
    "histogram" => parse_histogram_command(body),
    "line" => parse_line_command(body),
    "scatter" => parse_scatter_command(body),
    "qregplot" => parse_qregplot_command(body),
    "bar" => parse_bar_command(body),
    "bayesplot" => parse_bayesplot_command(body),
    "estat" => parse_estat_command(body),
    "ttest" => parse_ttest_command(body),
    "by" => parse_by_command(body, depth),
    "collapse" => parse_collapse_command(body),
    "rename" => parse_rename_command(body),
    "generate" => parse_generate_command(body),
    "replace" => parse_replace_command(body),
    "run" => parse_run_command(body),
    "set" => parse_set_command(body),
    "save" | "export" => parse_save_export_command(normalized_name.as_str(), body),
    "use" => parse_use_command(body),
    "count" | "head" | "tail" => parse_inspection_command(normalized_name.as_str(), body),
    "sql" => parse_sql_command(body),
    "regress" => parse_regress_command(body),
    "fracreg" => parse_binary_or_count_response_command("fracreg", body),
    "logit" => parse_binary_or_count_response_command("logit", body),
    "probit" => parse_binary_or_count_response_command("probit", body),
    "mlogit" => parse_mlogit_command(body),
    "ologit" => parse_ologit_command(body),
    "clogit" => parse_clogit_command(body),
    "xtpoisson" => parse_xtpoisson_command(body),
    "xtgee" => parse_xtgee_command(body),
    "nlogit" => parse_nlogit_command(body),
    "poisson" => parse_binary_or_count_response_command("poisson", body),
    "nbreg" => parse_binary_or_count_response_command("nbreg", body),
    "hurdle" => parse_two_part_count_command("hurdle", body),
    "zip" => parse_two_part_count_command("zip", body),
    "zinb" => parse_two_part_count_command("zinb", body),
    "clad" => parse_clad_command(body),
    "qreg" => parse_qreg_command(body),
    "sqreg" => parse_sqreg_command(body),
    "maxscore" => parse_maximum_score_command(body),
    "tobit" => parse_tobit_command(body),
    "truncreg" => parse_truncreg_command(body),
    "heckman" => parse_heckman_command(body),
    "nl" => parse_nl_command(body),
    "streg" => parse_streg_command(body),
    "stcif" => parse_stcif_command(body),
    "stcox" => stcox::parse(body),
    "spregress" => parse_spregress_command(body),
    "lasso" => parse_lasso_command(body),
    "postlasso" => parse_postlasso_command(body),
    "ridge" => parse_ridge_command(body),
    "elasticnet" => parse_elasticnet_command(body),
    "cvlasso" => parse_cvlasso_command(body),
    "cvridge" => parse_cvridge_command(body),
    "cvelasticnet" => parse_cvelasticnet_command(body),
    "bayes" => parse_bayes_command(body),
    "predict" => parse_predict_command(body),
    "exit" | "quit" => {
      if body.is_empty() {
        Ok(Command::Exit)
      } else if body.trim_matches(is_command_whitespace).ends_with(',') {
        Err(ParseError::new(
          "comma must be followed by at least one option",
        ))
      } else if body.starts_with('=') && !body.starts_with("==") {
        Err(ParseError::new(format!(
          "{normalized_name} assignment requires a target before ="
        )))
      } else if body.starts_with("==") {
        Err(ParseError::new("unsupported token in command: =="))
      } else {
        Err(ParseError::new(format!(
          "{normalized_name} does not accept arguments, if clauses, or options"
        )))
      }
    }
    other => Err(ParseError::new(format!("unknown command: {other}"))),
  }
}

fn parse_estimates_command(body: &str) -> Result<Command, ParseError> {
  use tabdat_domain::GaussianGeeReportCovariance;
  let (head, option) = body
    .split_once(',')
    .map_or((body, None), |(h, o)| (h, Some(o.trim())));
  let tokens: Vec<_> = head
    .split(is_command_whitespace)
    .filter(|s| !s.is_empty())
    .collect();
  let syntax = || {
    ParseError::new(
      "estimates expects store NAME [, covariance(working|sandwich)], table NAME [NAME ...] [, criteria | into(TABLE)], or drop NAME [NAME ...]; covariance() requires Gaussian GEE or Poisson GEE; restore is not installed",
    )
  };
  let Some(action) = tokens.first() else {
    return Err(syntax());
  };
  let names: Vec<String> = tokens[1..].iter().map(|s| (*s).to_owned()).collect();
  let command = match (action.to_ascii_lowercase().as_str(), option) {
    ("store", Some(option)) if names.len() == 1 => {
      let covariance = match option.to_ascii_lowercase().as_str() {
        "covariance(working)" => GaussianGeeReportCovariance::Working,
        "covariance(sandwich)" => GaussianGeeReportCovariance::Sandwich,
        _ => return Err(syntax()),
      };
      EstimatesCommand::StoreGaussianGee {
        name: names[0].clone(),
        covariance,
      }
    }
    ("store", None) if names.len() == 1 => EstimatesCommand::Store(names[0].clone()),
    ("table", None) => EstimatesCommand::Table(names),
    ("table", Some(option)) if option.eq_ignore_ascii_case("criteria") => {
      EstimatesCommand::TableCriteria(names)
    }
    ("table", Some(option)) => {
      let (keyword, rest) = option.split_once('(').ok_or_else(syntax)?;
      if !keyword.eq_ignore_ascii_case("into") {
        return Err(syntax());
      }
      let table_name = rest.strip_suffix(')').ok_or_else(syntax)?;
      EstimatesCommand::TableInto {
        reports: names,
        table_name: table_name.into(),
      }
    }
    ("drop", None) => EstimatesCommand::Drop(names),
    _ => return Err(syntax()),
  };
  command.validate().map_err(ParseError::new)?;
  Ok(Command::Estimates { command })
}

fn parse_status_command(body: &str) -> Result<Command, ParseError> {
  if body.is_empty() {
    return Ok(Command::Status);
  }
  if body.starts_with('-') {
    return Err(ParseError::new("unsupported token in command: -"));
  }
  if body.starts_with('+') {
    return Err(ParseError::new("unsupported token in command: +"));
  }
  if body.eq_ignore_ascii_case("if") {
    return Err(ParseError::new("missing expression after if"));
  }
  if body.trim_matches(is_command_whitespace).ends_with(',') {
    return Err(ParseError::new(
      "comma must be followed by at least one option",
    ));
  }
  if body.starts_with('=') && !body.starts_with("==") {
    return Err(ParseError::new(
      "status assignment requires a target before =",
    ));
  }
  if body.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  Err(ParseError::new(
    "status does not accept arguments, if clauses, options, or assignment syntax",
  ))
}

#[derive(Debug)]
struct SimpleArgument {
  text: String,
  quoted: bool,
  backtick_quoted: bool,
}

#[derive(Debug, Default)]
struct SimpleBody {
  arguments: Vec<SimpleArgument>,
  has_options: bool,
  has_assignment: bool,
  assignment_target_missing: bool,
  has_condition: bool,
  missing_condition_expression: bool,
}

fn parse_inspection_command(name: &str, body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(format!(
      "{name} assignment requires a target before ="
    )));
  }

  if name == "count" {
    // Simple-body parsing stops at `if`; inspect trailing command options separately.
    let condition_has_options = parts.has_condition && first_top_level_comma(body).is_some();
    if parts.arguments.is_empty()
      && !parts.has_options
      && !parts.has_assignment
      && !condition_has_options
    {
      return if parts.has_condition {
        Ok(Command::CountQuery {
          condition: parse_row_condition(body)?,
        })
      } else {
        Ok(Command::Count)
      };
    }
    return Err(ParseError::new(
      "count does not accept arguments, options, or assignment syntax",
    ));
  }

  if parts.has_options || parts.has_assignment || parts.has_condition {
    return Err(ParseError::new(format!(
      "{name} does not accept if clauses, options, or assignment syntax"
    )));
  }
  if parts.arguments.len() > 1 {
    return Err(ParseError::new(format!(
      "{name} accepts at most one row limit"
    )));
  }
  let limit = parts
    .arguments
    .first()
    .map(|argument| parse_row_limit(&argument.text, name))
    .transpose()?
    .unwrap_or_default();
  Ok(match name {
    "head" => Command::Head { limit },
    "tail" => Command::Tail { limit },
    _ => unreachable!("parse_inspection_command only handles inspection names"),
  })
}

fn parse_set_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, true)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new("set assignment requires a target before ="));
  }
  if parts.has_options || parts.has_assignment || parts.has_condition || parts.arguments.len() != 2
  {
    return Err(ParseError::new("set expects syntax: set name value"));
  }

  let setting_name = parts.arguments[0].text.to_lowercase();
  let name = match (setting_name.as_str(), parts.arguments[0].backtick_quoted) {
    ("graph_format", false) => SettingName::GraphFormat,
    ("artifact_dir", false) => SettingName::ArtifactDir,
    ("graph_open", false) => SettingName::GraphOpen,
    _ => {
      return Err(ParseError::new(format!(
        "unknown setting: {}",
        parts.arguments[0].text
      )));
    }
  };
  Ok(Command::Set {
    name,
    value: parts.arguments[1].text.clone(),
  })
}

fn parse_datasignature_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "datasignature assignment requires a target before =",
    ));
  }
  if parts.arguments.is_empty()
    && !parts.has_options
    && !parts.has_assignment
    && !parts.has_condition
  {
    return Ok(Command::Datasignature);
  }
  Err(ParseError::new(
    "datasignature does not accept arguments, if clauses, options, or assignment syntax",
  ))
}

fn parse_assert_command(body: &str) -> Result<Command, ParseError> {
  let tokens = tokenize_use_options(body)?;
  if tokens.is_empty() {
    return Err(ParseError::new("assert expects a boolean expression"));
  }

  let mut depth = 0_i32;
  for token in &tokens {
    match (&token.kind, token.text.as_str()) {
      (UseTokenKind::Symbol, "(") => depth += 1,
      (UseTokenKind::Symbol, ")") => {
        depth -= 1;
        if depth < 0 {
          return Err(ParseError::new("unsupported token in expression: )"));
        }
      }
      (UseTokenKind::Symbol, ",") if depth == 0 => {
        return Err(ParseError::new("assert does not accept options"));
      }
      (UseTokenKind::Identifier { quoted: false }, name)
        if depth == 0 && name.eq_ignore_ascii_case("if") =>
      {
        return Err(ParseError::new("assert does not accept if clauses"));
      }
      _ => {}
    }
  }
  if depth != 0 {
    return Err(ParseError::new("unsupported token in expression: ("));
  }
  if tokens
    .iter()
    .any(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  {
    return Err(ParseError::new("assert does not accept assignment syntax"));
  }

  let expression = AssertExpressionParser::new(tokens).parse()?;
  Ok(Command::Assert { expression })
}

fn parse_generate_command(body: &str) -> Result<Command, ParseError> {
  let tokens = tokenize_use_options(body)?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "generate expects syntax: generate new = expression",
    ));
  }
  if tokens
    .first()
    .is_some_and(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  {
    return Err(ParseError::new(
      "generate assignment requires a target before =",
    ));
  }
  if tokens.first().is_some_and(|token| {
    matches!(token.kind, UseTokenKind::Identifier { quoted: false })
      && token.text.eq_ignore_ascii_case("if")
  }) {
    match tokens.get(1) {
      None => {
        return Err(ParseError::new("missing expression after if"));
      }
      Some(token) if token.kind == UseTokenKind::Symbol && token.text == "," => {
        return Err(ParseError::new("missing expression after if"));
      }
      Some(token) if token.kind == UseTokenKind::Symbol && token.text == "=" => {
        return Err(ParseError::new("unsupported token in expression: ="));
      }
      _ => {
        return Err(ParseError::new(
          "generate does not accept if clauses or options",
        ));
      }
    }
  }

  let Some(equal_index) = tokens
    .iter()
    .position(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  else {
    if let Some(token) = tokens.iter().find(|token| {
      token.kind == UseTokenKind::Symbol
        && matches!(token.text.as_str(), "==" | "+" | "-" | "!" | "@" | ":")
    }) {
      return Err(ParseError::new(format!(
        "unsupported token in command: {}",
        token.text
      )));
    }
    return Err(ParseError::new(
      "generate expects syntax: generate new = expression",
    ));
  };

  let target = tokens[..equal_index].iter().collect::<Vec<_>>();
  if target.len() != 1 || !matches!(target[0].kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(
      "generate expects syntax: generate new = expression",
    ));
  }
  let variable = target[0].text.clone();
  let expression_tokens = &tokens[equal_index + 1..];
  if expression_tokens.is_empty() {
    return Err(ParseError::new(
      "generate assignment requires an expression after =",
    ));
  }

  let mut depth = 0_i32;
  let mut option_start = None;
  for (index, token) in expression_tokens.iter().enumerate() {
    match (&token.kind, token.text.as_str()) {
      (UseTokenKind::Symbol, "(") => depth += 1,
      (UseTokenKind::Symbol, ")") => depth -= 1,
      (UseTokenKind::Identifier { quoted: false }, name)
        if depth == 0 && name.eq_ignore_ascii_case("if") =>
      {
        return Err(ParseError::new("duplicate if clause"));
      }
      (UseTokenKind::Symbol, ",") if depth == 0 => {
        option_start = Some(index);
        break;
      }
      _ => {}
    }
  }
  let expression_end = option_start.unwrap_or(expression_tokens.len());
  if expression_end == 0 {
    return Err(ParseError::new(
      "generate assignment requires an expression after =",
    ));
  }
  if option_start.is_some_and(|index| index + 1 < expression_tokens.len()) {
    return Err(ParseError::new(
      "generate does not accept if clauses or options",
    ));
  }
  let expression =
    GenerateExpressionParser::new(expression_tokens[..expression_end].to_vec()).parse()?;
  Ok(Command::Generate {
    variable,
    expression,
  })
}

fn parse_replace_command(body: &str) -> Result<Command, ParseError> {
  let tokens = tokenize_use_options(body)?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "replace expects syntax: replace existing = expression",
    ));
  }
  if tokens
    .first()
    .is_some_and(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  {
    return Err(ParseError::new(
      "replace assignment requires a target before =",
    ));
  }
  if tokens.first().is_some_and(|token| {
    matches!(token.kind, UseTokenKind::Identifier { quoted: false })
      && token.text.eq_ignore_ascii_case("if")
  }) {
    match tokens.get(1) {
      None => return Err(ParseError::new("missing expression after if")),
      Some(token)
        if token.kind == UseTokenKind::Symbol
          && matches!(token.text.as_str(), "," | "=" | "==") =>
      {
        if token.text == "," {
          return Err(ParseError::new("missing expression after if"));
        }
        return Err(ParseError::new(format!(
          "unsupported token in expression: {}",
          token.text
        )));
      }
      _ => {
        return Err(ParseError::new(
          "replace expects syntax: replace existing = expression",
        ));
      }
    }
  }

  let Some(equal_index) = tokens
    .iter()
    .position(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  else {
    if tokens.last().is_some_and(|token| {
      matches!(token.kind, UseTokenKind::Identifier { quoted: false })
        && token.text.eq_ignore_ascii_case("if")
    }) {
      return Err(ParseError::new("missing expression after if"));
    }
    if let Some(token) = tokens.iter().find(|token| {
      token.kind == UseTokenKind::Symbol
        && matches!(token.text.as_str(), "==" | "+" | "-" | "!" | "@" | ":")
    }) {
      return Err(ParseError::new(format!(
        "unsupported token in command: {}",
        token.text
      )));
    }
    return Err(ParseError::new(
      "replace expects syntax: replace existing = expression",
    ));
  };

  let target = tokens[..equal_index].iter().collect::<Vec<_>>();
  if target.len() != 1 || !matches!(target[0].kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(
      "replace expects syntax: replace existing = expression",
    ));
  }
  let variable = target[0].text.clone();
  let expression_tokens = &tokens[equal_index + 1..];
  if expression_tokens.is_empty() {
    return Err(ParseError::new(
      "replace assignment requires an expression after =",
    ));
  }

  let mut depth = 0_i32;
  let mut expression_end = expression_tokens.len();
  let mut condition_tokens = &expression_tokens[expression_tokens.len()..];
  let mut has_options = false;
  for (index, token) in expression_tokens.iter().enumerate() {
    match (&token.kind, token.text.as_str()) {
      (UseTokenKind::Symbol, "(") => depth += 1,
      (UseTokenKind::Symbol, ")") => depth -= 1,
      (UseTokenKind::Identifier { quoted: false }, name)
        if depth == 0 && name.eq_ignore_ascii_case("if") =>
      {
        expression_end = index;
        let tail = &expression_tokens[index + 1..];
        let mut tail_depth = 0_i32;
        let mut condition_end = tail.len();
        for (tail_index, tail_token) in tail.iter().enumerate() {
          match (&tail_token.kind, tail_token.text.as_str()) {
            (UseTokenKind::Symbol, "(") => tail_depth += 1,
            (UseTokenKind::Symbol, ")") => tail_depth -= 1,
            (UseTokenKind::Identifier { quoted: false }, name)
              if tail_depth == 0 && name.eq_ignore_ascii_case("if") =>
            {
              return Err(ParseError::new("duplicate if clause"));
            }
            (UseTokenKind::Symbol, ",") if tail_depth == 0 => {
              condition_end = tail_index;
              has_options = true;
              break;
            }
            _ => {}
          }
        }
        condition_tokens = &tail[..condition_end];
        break;
      }
      (UseTokenKind::Symbol, ",") if depth == 0 => {
        expression_end = index;
        has_options = true;
        break;
      }
      _ => {}
    }
  }

  let condition = if condition_tokens.is_empty() {
    None
  } else {
    Some(GenerateExpressionParser::new(condition_tokens.to_vec()).parse()?)
  };
  if expression_end == 0 {
    return Err(ParseError::new(
      "replace assignment requires an expression after =",
    ));
  }
  if has_options {
    return Err(ParseError::new("replace does not accept options"));
  }
  let expression =
    GenerateExpressionParser::new(expression_tokens[..expression_end].to_vec()).parse()?;
  Ok(Command::Replace {
    variable,
    expression,
    condition,
  })
}

fn check_expression_budget(tokens: usize) -> Result<(), ParseError> {
  // Bound recursion and resulting AST depth, including long left-associative
  // chains whose parsing is iterative but whose drop/equality/visitors recurse.
  if tokens > 256 {
    return Err(ParseError::new("expression exceeds limit of 256 tokens"));
  }
  Ok(())
}

struct GenerateExpressionParser {
  tokens: Vec<UseToken>,
  index: usize,
}

impl GenerateExpressionParser {
  fn new(tokens: Vec<UseToken>) -> Self {
    Self { tokens, index: 0 }
  }

  fn parse(mut self) -> Result<GenerateExpression, ParseError> {
    check_expression_budget(self.tokens.len())?;
    let expression = self.parse_comparison()?;
    if let Some(token) = self.peek() {
      return Err(ParseError::new(format!(
        "unsupported token in expression: {}",
        token.text
      )));
    }
    Ok(expression)
  }

  fn parse_comparison(&mut self) -> Result<GenerateExpression, ParseError> {
    let mut expression = self.parse_additive()?;
    while let Some(operator) = self.peek().and_then(generate_comparison_operator) {
      self.index += 1;
      if self.peek().is_none() {
        return Err(ParseError::new(format!(
          "incomplete expression after {}",
          generate_operator_text(operator)
        )));
      }
      let right = self.parse_additive()?;
      expression = GenerateExpression::Binary {
        left: Box::new(expression),
        operator,
        right: Box::new(right),
      };
    }
    Ok(expression)
  }

  fn parse_additive(&mut self) -> Result<GenerateExpression, ParseError> {
    let mut expression = self.parse_multiplicative()?;
    loop {
      let Some(operator) = self.peek().and_then(|token| match token.text.as_str() {
        "+" => Some(GenerateBinaryOperator::Add),
        "-" => Some(GenerateBinaryOperator::Subtract),
        _ => None,
      }) else {
        return Ok(expression);
      };
      self.index += 1;
      if self.peek().is_none() {
        return Err(ParseError::new(format!(
          "incomplete expression after {}",
          generate_operator_text(operator)
        )));
      }
      let right = self.parse_multiplicative()?;
      expression = GenerateExpression::Binary {
        left: Box::new(expression),
        operator,
        right: Box::new(right),
      };
    }
  }

  fn parse_multiplicative(&mut self) -> Result<GenerateExpression, ParseError> {
    let mut expression = self.parse_unary()?;
    loop {
      let Some(operator) = self.peek().and_then(|token| match token.text.as_str() {
        "*" => Some(GenerateBinaryOperator::Multiply),
        "/" => Some(GenerateBinaryOperator::Divide),
        _ => None,
      }) else {
        return Ok(expression);
      };
      self.index += 1;
      if self.peek().is_none() {
        return Err(ParseError::new(format!(
          "incomplete expression after {}",
          generate_operator_text(operator)
        )));
      }
      let right = self.parse_unary()?;
      expression = GenerateExpression::Binary {
        left: Box::new(expression),
        operator,
        right: Box::new(right),
      };
    }
  }

  fn parse_unary(&mut self) -> Result<GenerateExpression, ParseError> {
    if self.peek().is_some_and(|token| token.text == "-") {
      self.index += 1;
      if self.peek().is_none() {
        return Err(ParseError::new("incomplete expression after -"));
      }
      return Ok(GenerateExpression::UnaryMinus(Box::new(
        self.parse_unary()?,
      )));
    }
    self.parse_primary()
  }

  fn parse_primary(&mut self) -> Result<GenerateExpression, ParseError> {
    let Some(token) = self.consume() else {
      return Err(ParseError::new("missing expression"));
    };
    match token.kind {
      UseTokenKind::Number => {
        if token.text.parse::<f64>().is_err() {
          return Err(ParseError::new(format!("malformed number: {}", token.text)));
        }
        Ok(GenerateExpression::Number(token.text))
      }
      UseTokenKind::String => Ok(GenerateExpression::String(token.text)),
      UseTokenKind::Identifier { quoted } => {
        if !quoted && token.text.eq_ignore_ascii_case("null") {
          return Ok(GenerateExpression::Null);
        }
        if !quoted
          && self
            .peek()
            .is_some_and(|next| next.kind == UseTokenKind::Symbol && next.text == "(")
        {
          return self.parse_function_call(token.text);
        }
        Ok(GenerateExpression::Identifier(token.text))
      }
      UseTokenKind::Symbol if token.text == "(" => {
        let expression = self.parse_comparison()?;
        let Some(closing) = self.consume() else {
          return Err(ParseError::new("missing closing ) in expression"));
        };
        if closing.kind != UseTokenKind::Symbol || closing.text != ")" {
          return Err(ParseError::new(format!(
            "unsupported token in expression: {}",
            closing.text
          )));
        }
        Ok(expression)
      }
      UseTokenKind::Symbol => Err(ParseError::new(format!(
        "unsupported token in expression: {}",
        token.text
      ))),
    }
  }

  fn parse_function_call(&mut self, name: String) -> Result<GenerateExpression, ParseError> {
    self.index += 1;
    let mut arguments = Vec::new();
    if self
      .peek()
      .is_some_and(|token| token.kind == UseTokenKind::Symbol && token.text == ")")
    {
      self.index += 1;
      return Ok(GenerateExpression::FunctionCall { name, arguments });
    }
    loop {
      arguments.push(self.parse_comparison()?);
      let Some(separator) = self.consume() else {
        return Err(ParseError::new(format!(
          "missing closing ) in function call: {name}"
        )));
      };
      if separator.kind == UseTokenKind::Symbol && separator.text == ")" {
        break;
      }
      if separator.kind != UseTokenKind::Symbol || separator.text != "," {
        return Err(ParseError::new(format!(
          "function call {name} arguments must be separated by commas"
        )));
      }
    }
    Ok(GenerateExpression::FunctionCall { name, arguments })
  }

  fn peek(&self) -> Option<&UseToken> {
    self.tokens.get(self.index)
  }

  fn consume(&mut self) -> Option<UseToken> {
    let token = self.tokens.get(self.index).cloned();
    self.index += usize::from(token.is_some());
    token
  }
}

fn generate_comparison_operator(token: &UseToken) -> Option<GenerateBinaryOperator> {
  match token.text.as_str() {
    "==" => Some(GenerateBinaryOperator::Equal),
    "!=" => Some(GenerateBinaryOperator::NotEqual),
    "<" => Some(GenerateBinaryOperator::Less),
    "<=" => Some(GenerateBinaryOperator::LessOrEqual),
    ">" => Some(GenerateBinaryOperator::Greater),
    ">=" => Some(GenerateBinaryOperator::GreaterOrEqual),
    _ => None,
  }
}

fn generate_operator_text(operator: GenerateBinaryOperator) -> &'static str {
  match operator {
    GenerateBinaryOperator::Add => "+",
    GenerateBinaryOperator::Subtract => "-",
    GenerateBinaryOperator::Multiply => "*",
    GenerateBinaryOperator::Divide => "/",
    GenerateBinaryOperator::Equal => "==",
    GenerateBinaryOperator::NotEqual => "!=",
    GenerateBinaryOperator::Less => "<",
    GenerateBinaryOperator::LessOrEqual => "<=",
    GenerateBinaryOperator::Greater => ">",
    GenerateBinaryOperator::GreaterOrEqual => ">=",
  }
}

struct AssertExpressionParser {
  tokens: Vec<UseToken>,
  index: usize,
}

impl AssertExpressionParser {
  fn new(tokens: Vec<UseToken>) -> Self {
    Self { tokens, index: 0 }
  }

  fn parse(mut self) -> Result<AssertExpression, ParseError> {
    check_expression_budget(self.tokens.len())?;
    let expression = self.parse_comparison()?;
    if let Some(token) = self.peek() {
      return Err(ParseError::new(format!(
        "unsupported token in expression: {}",
        token.text
      )));
    }
    Ok(expression)
  }

  fn parse_comparison(&mut self) -> Result<AssertExpression, ParseError> {
    let mut expression = self.parse_additive()?;
    let Some(operator) = self.peek().and_then(assert_comparison_operator) else {
      return Ok(expression);
    };
    self.index += 1;
    let right = self.parse_additive()?;
    expression = AssertExpression::Binary {
      left: Box::new(expression),
      operator,
      right: Box::new(right),
    };
    if let Some(token) = self.peek()
      && assert_comparison_operator(token).is_some()
    {
      return Err(ParseError::new(format!(
        "unsupported token in expression: {}",
        token.text
      )));
    }
    Ok(expression)
  }

  fn parse_additive(&mut self) -> Result<AssertExpression, ParseError> {
    let mut expression = self.parse_multiplicative()?;
    loop {
      let Some(operator) = self.peek().and_then(|token| match token.text.as_str() {
        "+" => Some(AssertBinaryOperator::Add),
        "-" => Some(AssertBinaryOperator::Subtract),
        _ => None,
      }) else {
        return Ok(expression);
      };
      self.index += 1;
      let right = self.parse_multiplicative()?;
      expression = AssertExpression::Binary {
        left: Box::new(expression),
        operator,
        right: Box::new(right),
      };
    }
  }

  fn parse_multiplicative(&mut self) -> Result<AssertExpression, ParseError> {
    let mut expression = self.parse_unary()?;
    loop {
      let Some(operator) = self.peek().and_then(|token| match token.text.as_str() {
        "*" => Some(AssertBinaryOperator::Multiply),
        "/" => Some(AssertBinaryOperator::Divide),
        _ => None,
      }) else {
        return Ok(expression);
      };
      self.index += 1;
      let right = self.parse_unary()?;
      expression = AssertExpression::Binary {
        left: Box::new(expression),
        operator,
        right: Box::new(right),
      };
    }
  }

  fn parse_unary(&mut self) -> Result<AssertExpression, ParseError> {
    if self.peek().is_some_and(|token| token.text == "-") {
      self.index += 1;
      return Ok(AssertExpression::UnaryMinus(Box::new(self.parse_unary()?)));
    }
    self.parse_primary()
  }

  fn parse_primary(&mut self) -> Result<AssertExpression, ParseError> {
    let Some(token) = self.consume() else {
      return Err(ParseError::new("assert expects a boolean expression"));
    };
    match token.kind {
      UseTokenKind::Number => {
        if token.text.parse::<f64>().is_err() {
          return Err(ParseError::new(format!("malformed number: {}", token.text)));
        }
        Ok(AssertExpression::Number(token.text))
      }
      UseTokenKind::String => Ok(AssertExpression::String(token.text)),
      UseTokenKind::Identifier { quoted } => {
        if !quoted && token.text.eq_ignore_ascii_case("null") {
          Ok(AssertExpression::Null)
        } else {
          Ok(AssertExpression::Identifier(token.text))
        }
      }
      UseTokenKind::Symbol if token.text == "(" => {
        let expression = self.parse_comparison()?;
        let Some(closing) = self.consume() else {
          return Err(ParseError::new("unsupported token in expression: ("));
        };
        if closing.kind != UseTokenKind::Symbol || closing.text != ")" {
          return Err(ParseError::new(format!(
            "unsupported token in expression: {}",
            closing.text
          )));
        }
        Ok(expression)
      }
      UseTokenKind::Symbol => Err(ParseError::new(format!(
        "unsupported token in expression: {}",
        token.text
      ))),
    }
  }

  fn peek(&self) -> Option<&UseToken> {
    self.tokens.get(self.index)
  }

  fn consume(&mut self) -> Option<UseToken> {
    let token = self.tokens.get(self.index).cloned();
    self.index += usize::from(token.is_some());
    token
  }
}

fn assert_comparison_operator(token: &UseToken) -> Option<AssertBinaryOperator> {
  if token.kind != UseTokenKind::Symbol {
    return None;
  }
  match token.text.as_str() {
    "==" => Some(AssertBinaryOperator::Equal),
    "!=" => Some(AssertBinaryOperator::NotEqual),
    "<" => Some(AssertBinaryOperator::Less),
    "<=" => Some(AssertBinaryOperator::LessOrEqual),
    ">" => Some(AssertBinaryOperator::Greater),
    ">=" => Some(AssertBinaryOperator::GreaterOrEqual),
    _ => None,
  }
}

enum NumericListCommand {
  SkTest,
  Correlate,
  Condition,
}

fn parse_numeric_list_command(body: &str, kind: NumericListCommand) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  let (command, flag, minimum, syntax) = match kind {
    NumericListCommand::SkTest => (
      "sktest",
      "noadjust",
      1,
      "sktest expects 1 to 64 variables [if expr] [, noadjust]",
    ),
    NumericListCommand::Correlate => (
      "correlate",
      "covariance",
      2,
      "correlate expects 2 to 64 variables [if expr] [, covariance]",
    ),
    NumericListCommand::Condition => (
      "condition",
      "noconstant",
      1,
      "condition expects varlist [if expr] [, noconstant]",
    ),
  };
  if parts.has_assignment
    || parts.assignment_target_missing
    || parts.missing_condition_expression
    || !(minimum..=64).contains(&parts.arguments.len())
  {
    return Err(ParseError::new(syntax));
  }
  let variables = parts
    .arguments
    .into_iter()
    .map(|arg| arg.text)
    .collect::<Vec<_>>();
  if variables
    .iter()
    .collect::<std::collections::BTreeSet<_>>()
    .len()
    != variables.len()
  {
    return Err(ParseError::new(format!(
      "{command} requires distinct variables"
    )));
  }
  let selected = if let Some(index) = first_top_level_comma(body) {
    let options = parse_use_options(&body[index + 1..])?;
    if options.len() != 1 || options[0].name != flag || options[0].value != UseOptionValue::Flag {
      return Err(ParseError::new(format!(
        "{command} accepts only one bare {flag} option"
      )));
    }
    true
  } else {
    false
  };
  let condition = parts
    .has_condition
    .then(|| parse_row_condition(body))
    .transpose()?;
  match kind {
    NumericListCommand::SkTest => Ok(Command::SkTest {
      variables,
      condition,
      adjust: !selected,
    }),
    NumericListCommand::Correlate => Ok(Command::Correlate {
      variables,
      condition,
      covariance: selected,
    }),
    NumericListCommand::Condition => {
      let include_intercept = !selected;
      if !(2..=64).contains(&(variables.len() + usize::from(include_intercept))) {
        return Err(ParseError::new(
          "condition expects 2 to 64 columns including any intercept",
        ));
      }
      Ok(Command::Condition {
        variables,
        condition,
        include_intercept,
      })
    }
  }
}

fn parse_summarize_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "summarize assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    return Err(ParseError::new(
      "summarize does not accept assignment syntax",
    ));
  }
  if parts.has_condition || parts.has_options {
    let options = first_top_level_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default()
      .into_iter()
      .map(|option| SyntaxOption {
        name: option.name,
        value: match option.value {
          UseOptionValue::Flag => SyntaxOptionValue::Flag,
          UseOptionValue::Number(value) => SyntaxOptionValue::Number(value),
          UseOptionValue::String(value) => SyntaxOptionValue::String(value),
          UseOptionValue::Boolean(value) => SyntaxOptionValue::Boolean(value),
          UseOptionValue::Identifiers(value) => SyntaxOptionValue::Identifiers(value),
          UseOptionValue::Numbers(value) => SyntaxOptionValue::Numbers(value),
          UseOptionValue::Prior(name, value) => SyntaxOptionValue::Prior(name, value),
        },
      })
      .collect();
    let condition = if parts.has_condition {
      Some(parse_row_condition(body)?)
    } else {
      None
    };
    return Ok(Command::SummarizeQuery {
      variables: parts
        .arguments
        .into_iter()
        .map(|argument| argument.text)
        .collect(),
      condition,
      options,
    });
  }
  Ok(Command::Summarize {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_stcif_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  let [time, cause] = parts.arguments.as_slice() else {
    return Err(ParseError::new("stcif expects stcif time cause"));
  };
  if parts.has_condition || parts.has_options || parts.has_assignment {
    return Err(ParseError::new("stcif expects stcif time cause"));
  }
  Ok(Command::Stcif {
    time_variable: time.text.clone(),
    cause_variable: cause.text.clone(),
  })
}

fn parse_codebook_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "codebook assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    return Err(ParseError::new(
      "codebook does not accept assignment syntax",
    ));
  }
  if parts.has_condition || parts.has_options {
    return Err(ParseError::new(
      "codebook does not accept if clauses or options",
    ));
  }
  Ok(Command::Codebook {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_missing_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "missing assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    return Err(ParseError::new("missing does not accept assignment syntax"));
  }
  if parts.has_condition || parts.has_options {
    return Err(ParseError::new(
      "missing does not accept if clauses or options",
    ));
  }
  Ok(Command::Missing {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_duplicates_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "duplicates assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    return Err(ParseError::new(
      "duplicates does not accept assignment syntax",
    ));
  }
  if parts.has_condition || parts.has_options {
    return Err(ParseError::new(
      "duplicates does not accept if clauses or options",
    ));
  }

  let mut arguments = parts.arguments;
  if arguments.first().is_some_and(|argument| {
    !argument.backtick_quoted && argument.text.eq_ignore_ascii_case("report")
  }) {
    arguments.remove(0);
  }
  Ok(Command::Duplicates {
    variables: arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_isid_command(body: &str) -> Result<Command, ParseError> {
  let (variable_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(variable_body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "isid assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    if variable_body
      .trim_matches(is_command_whitespace)
      .ends_with('=')
    {
      return Err(ParseError::new(
        "isid assignment requires an expression after =",
      ));
    }
    return Err(ParseError::new(
      "isid only accepts a variable list and missok option",
    ));
  }
  if parts.has_condition {
    return Err(ParseError::new(
      "isid only accepts a variable list and missok option",
    ));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  if parts.arguments.is_empty() {
    return Err(ParseError::new("isid expects at least one key variable"));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| option.name != "missok")
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "isid unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  if options
    .iter()
    .any(|option| option.name == "missok" && option.value != UseOptionValue::Flag)
  {
    return Err(ParseError::new(
      "isid option missok does not accept a value",
    ));
  }

  Ok(Command::Isid {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
    missok: options.iter().any(|option| option.name == "missok"),
  })
}

fn parse_select_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.has_condition
    && let Some(error) = condition_syntax_error(body)
  {
    return Err(error);
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "select assignment requires a target before =",
    ));
  }
  if parts.has_assignment && body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "select assignment requires an expression after =",
    ));
  }
  if parts.has_options || parts.has_assignment || parts.has_condition {
    return Err(ParseError::new("select only accepts a variable list"));
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new("select expects at least one variable"));
  }
  Ok(Command::Select {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_keep_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  let condition_has_options = parts.has_condition && keep_condition_has_options(body);
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "keep assignment requires a target before =",
    ));
  }
  if parts.has_assignment && body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "keep assignment requires an expression after =",
    ));
  }
  if condition_has_options || parts.has_options || parts.has_assignment {
    return Err(ParseError::new(
      "keep does not accept options or assignment syntax",
    ));
  }
  if parts.has_condition {
    if parts.arguments.is_empty() {
      return Ok(Command::RowFilter {
        action: RowFilterAction::Keep,
        condition: parse_row_condition(body)?,
      });
    }
    return Err(ParseError::new(
      "keep cannot combine a variable list with an if clause",
    ));
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new("keep expects a variable list or if clause"));
  }
  Ok(Command::Keep {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_drop_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  let condition_has_options = parts.has_condition && keep_condition_has_options(body);
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.has_condition
    && let Some(error) = condition_syntax_error(body)
  {
    return Err(error);
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "drop assignment requires a target before =",
    ));
  }
  if parts.has_assignment && body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "drop assignment requires an expression after =",
    ));
  }
  if condition_has_options || parts.has_options || parts.has_assignment {
    return Err(ParseError::new(
      "drop does not accept options or assignment syntax",
    ));
  }
  if parts.has_condition {
    if parts.arguments.is_empty() {
      return Ok(Command::RowFilter {
        action: RowFilterAction::Drop,
        condition: parse_row_condition(body)?,
      });
    }
    return Err(ParseError::new(
      "drop cannot combine a variable list with an if clause",
    ));
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new("drop expects a variable list or if clause"));
  }
  Ok(Command::Drop {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_row_condition(body: &str) -> Result<GenerateExpression, ParseError> {
  if let Some(error) = condition_syntax_error(body) {
    return Err(error);
  }
  let expression_body = first_top_level_comma(body).map_or(body, |index| &body[..index]);
  let tokens = tokenize(expression_body)?;
  let start = tokens
    .iter()
    .position(|token| {
      matches!(token.kind, TokenKind::Identifier { quoted: false })
        && token.text.eq_ignore_ascii_case("if")
    })
    .ok_or_else(|| ParseError::new("missing expression after if"))?;
  GenerateExpressionParser::new(tokens.into_iter().skip(start + 1).collect()).parse()
}

fn condition_syntax_error(body: &str) -> Option<ParseError> {
  let tokens = match tokenize_use_options(body) {
    Ok(tokens) => tokens,
    Err(error) => return Some(error),
  };
  let condition_start = tokens.iter().position(|token| {
    matches!(token.kind, UseTokenKind::Identifier { quoted: false })
      && token.text.eq_ignore_ascii_case("if")
  })?;
  let mut depth = 0_i32;
  let mut saw_operand = false;
  let mut last_condition_token = None;
  for token in tokens.into_iter().skip(condition_start + 1) {
    if token.kind == UseTokenKind::Symbol {
      match token.text.as_str() {
        "(" => depth += 1,
        ")" => depth -= 1,
        "," if depth == 0 => break,
        _ => {}
      }
      if depth == 0 && token.text.eq_ignore_ascii_case("if") {
        return Some(ParseError::new("duplicate if clause"));
      }
      last_condition_token = Some(token);
      continue;
    }
    if depth == 0
      && matches!(token.kind, UseTokenKind::Identifier { quoted: false })
      && token.text.eq_ignore_ascii_case("if")
    {
      return Some(ParseError::new("duplicate if clause"));
    }
    saw_operand = true;
    last_condition_token = Some(token);
  }
  let last = last_condition_token?;
  if saw_operand
    && matches!(
      last.text.as_str(),
      "+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">="
    )
  {
    return Some(ParseError::new(format!(
      "incomplete expression after {}",
      last.text
    )));
  }
  None
}

fn keep_condition_has_options(body: &str) -> bool {
  first_top_level_comma(body).is_some_and(|index| {
    !body[index + 1..]
      .trim_matches(is_command_whitespace)
      .is_empty()
  })
}

// Function argument commas are expression syntax, not command option boundaries.
fn first_top_level_comma(text: &str) -> Option<usize> {
  let bytes = text.as_bytes();
  let mut quote = None;
  let mut depth = 0usize;
  let mut index = 0;
  while index < bytes.len() {
    let character = bytes[index];
    if let Some(active) = quote {
      if character == active {
        if bytes.get(index + 1) == Some(&active) {
          index += 2;
          continue;
        }
        quote = None;
      }
    } else {
      match character {
        b'\'' | b'"' | b'`' => quote = Some(character),
        b'(' => depth += 1,
        b')' => depth = depth.saturating_sub(1),
        b',' if depth == 0 => return Some(index),
        _ => {}
      }
    }
    index += 1;
  }
  None
}

fn parse_sort_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "sort assignment requires a target before =",
    ));
  }
  if parts.has_assignment && body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "sort assignment requires an expression after =",
    ));
  }
  if parts.has_options || parts.has_assignment || parts.has_condition {
    return Err(ParseError::new("sort only accepts a variable list"));
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new("sort expects at least one variable"));
  }
  Ok(Command::Sort {
    variables: parts
      .arguments
      .into_iter()
      .map(|argument| argument.text)
      .collect(),
  })
}

fn parse_recode_command(body: &str) -> Result<Command, ParseError> {
  let tokens = tokenize_use_options(body)?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "recode command: missing variable list and rules",
    ));
  }

  let mut depth = 0_i32;
  let mut comma_index = None;
  for (index, token) in tokens.iter().enumerate() {
    match (token.kind.clone(), token.text.as_str()) {
      (UseTokenKind::Symbol, "(") => depth += 1,
      (UseTokenKind::Symbol, ")") => depth -= 1,
      (UseTokenKind::Symbol, ",") if depth == 0 => {
        comma_index = Some(index);
        break;
      }
      _ => {}
    }
  }

  let (body_tokens, option_tokens) = match comma_index {
    Some(index) => (&tokens[..index], Some(&tokens[index + 1..])),
    None => (&tokens[..], None),
  };
  let target = parse_recode_target(option_tokens)?;

  let Some(first_rule_index) = body_tokens
    .iter()
    .position(|token| token.kind == UseTokenKind::Symbol && token.text == "(")
  else {
    return Err(ParseError::new("recode command: no rules specified"));
  };
  if first_rule_index == 0 {
    return Err(ParseError::new("recode command: no variables specified"));
  }

  let variables = body_tokens[..first_rule_index]
    .iter()
    .map(|token| match &token.kind {
      UseTokenKind::Identifier { .. } => Ok(token.text.clone()),
      _ => Err(ParseError::new(format!(
        "invalid variable name in recode list: {}",
        token.text
      ))),
    })
    .collect::<Result<Vec<_>, _>>()?;

  let mut rules = Vec::new();
  let mut index = first_rule_index;
  while index < body_tokens.len() {
    if body_tokens[index].kind != UseTokenKind::Symbol || body_tokens[index].text != "(" {
      return Err(ParseError::new(format!(
        "expected '(' at start of rule, got: {}",
        body_tokens[index].text
      )));
    }

    let mut rule_depth = 1_i32;
    let mut end = index + 1;
    while end < body_tokens.len() && rule_depth > 0 {
      match (
        body_tokens[end].kind.clone(),
        body_tokens[end].text.as_str(),
      ) {
        (UseTokenKind::Symbol, "(") => rule_depth += 1,
        (UseTokenKind::Symbol, ")") => rule_depth -= 1,
        _ => {}
      }
      if rule_depth > 0 {
        end += 1;
      }
    }
    if rule_depth > 0 {
      return Err(ParseError::new("unterminated rule parenthesis"));
    }

    rules.push(parse_recode_rule(&body_tokens[index + 1..end])?);
    index = end + 1;
  }

  Ok(Command::Recode {
    variables,
    rules,
    target,
  })
}

fn parse_recode_target(tokens: Option<&[UseToken]>) -> Result<RecodeTarget, ParseError> {
  let Some(tokens) = tokens else {
    return Err(ParseError::new(
      "recode command requires either generate() or replace option",
    ));
  };
  if tokens.is_empty() {
    return Err(ParseError::new(
      "comma must be followed by at least one option",
    ));
  }

  let options = parse_use_option_tokens(tokens.to_vec())?;
  let mut generate = None;
  let mut replace = false;
  for option in options {
    let name = option.name.to_ascii_lowercase();
    match name.as_str() {
      "generate" => {
        if generate.is_some() {
          return Err(ParseError::new("recode option specified more than once"));
        }
        let UseOptionValue::Identifiers(variables) = option.value else {
          return Err(ParseError::new(
            "recode generate option expects variable names",
          ));
        };
        generate = Some(variables);
      }
      "replace" => {
        if replace {
          return Err(ParseError::new("recode option specified more than once"));
        }
        if option.value != UseOptionValue::Flag {
          return Err(ParseError::new(
            "recode replace option does not accept a value",
          ));
        }
        replace = true;
      }
      _ => {
        return Err(ParseError::new(format!(
          "recode unsupported option: {name}"
        )));
      }
    }
  }

  match (generate, replace) {
    (Some(variables), false) => Ok(RecodeTarget::Generate { variables }),
    (None, true) => Ok(RecodeTarget::Replace),
    (Some(_), true) => Err(ParseError::new(
      "recode command: cannot specify both generate() and replace",
    )),
    (None, false) => Err(ParseError::new(
      "recode command requires either generate() or replace option",
    )),
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RecodeAtom {
  Value(RecodeValue),
  Min,
  Max,
  Missing,
  NonMissing,
  Else,
  Slash,
}

fn parse_recode_rule(tokens: &[UseToken]) -> Result<RecodeRule, ParseError> {
  let equals = tokens
    .iter()
    .enumerate()
    .filter(|(_, token)| token.kind == UseTokenKind::Symbol && token.text == "=")
    .map(|(index, _)| index)
    .collect::<Vec<_>>();
  let Some(&equal_index) = equals.first() else {
    return Err(ParseError::new(
      "recode rule expects '=' between inputs and output",
    ));
  };
  if equals.len() > 1 {
    return Err(ParseError::new("recode rule contains multiple '=' symbols"));
  }
  let lhs_tokens = &tokens[..equal_index];
  let rhs_tokens = &tokens[equal_index + 1..];
  if lhs_tokens.is_empty() {
    return Err(ParseError::new("recode rule: missing inputs before '='"));
  }
  if rhs_tokens.is_empty() {
    return Err(ParseError::new("recode rule: missing output after '='"));
  }

  let lhs_atoms = parse_recode_atoms(lhs_tokens)?;
  let mut inputs = Vec::new();
  let mut index = 0;
  while index < lhs_atoms.len() {
    if lhs_atoms[index] == RecodeAtom::Slash {
      return Err(ParseError::new("invalid slash positioning in recode rule"));
    }
    if lhs_atoms.get(index + 1) == Some(&RecodeAtom::Slash) {
      let Some(end) = lhs_atoms.get(index + 2) else {
        return Err(ParseError::new("unterminated range in recode rule"));
      };
      let start = recode_range_endpoint(&lhs_atoms[index]).ok_or_else(|| {
        ParseError::new(format!(
          "invalid range start in recode rule: {}",
          recode_atom_text(&lhs_atoms[index])
        ))
      })?;
      let end = recode_range_endpoint(end).ok_or_else(|| {
        ParseError::new(format!(
          "invalid range end in recode rule: {}",
          recode_atom_text(end)
        ))
      })?;
      inputs.push(RecodeInput::Range { start, end });
      index += 3;
      continue;
    }
    inputs.push(recode_input(lhs_atoms[index].clone()));
    index += 1;
  }
  if inputs
    .iter()
    .filter(|input| matches!(input, RecodeInput::Else))
    .count()
    > 0
    && inputs.len() > 1
  {
    return Err(ParseError::new(
      "else rule must not be combined with other inputs",
    ));
  }

  let output_atoms = parse_recode_atoms(rhs_tokens)?;
  if output_atoms.len() != 1 {
    return Err(ParseError::new("recode rule output must be a single value"));
  }
  let output = match output_atoms.into_iter().next().expect("length checked") {
    RecodeAtom::Value(value) => value,
    atom => RecodeValue::Text(recode_atom_text(&atom)),
  };
  Ok(RecodeRule { inputs, output })
}

fn parse_recode_atoms(tokens: &[UseToken]) -> Result<Vec<RecodeAtom>, ParseError> {
  let mut atoms = Vec::new();
  let mut index = 0;
  while index < tokens.len() {
    let token = &tokens[index];
    if token.kind == UseTokenKind::Symbol && token.text == "/" {
      atoms.push(RecodeAtom::Slash);
      index += 1;
      continue;
    }
    if token.kind == UseTokenKind::Symbol
      && matches!(token.text.as_str(), "+" | "-")
      && tokens
        .get(index + 1)
        .is_some_and(|next| next.kind == UseTokenKind::Number)
    {
      let number = format!("{}{}", token.text, tokens[index + 1].text);
      atoms.push(RecodeAtom::Value(RecodeValue::Number(number)));
      index += 2;
      continue;
    }
    atoms.push(match &token.kind {
      UseTokenKind::Number => RecodeAtom::Value(RecodeValue::Number(token.text.clone())),
      UseTokenKind::String => RecodeAtom::Value(RecodeValue::Text(token.text.clone())),
      UseTokenKind::Identifier { .. } => match token.text.to_ascii_lowercase().as_str() {
        "min" => RecodeAtom::Min,
        "max" => RecodeAtom::Max,
        "missing" => RecodeAtom::Missing,
        "nonmissing" => RecodeAtom::NonMissing,
        "else" => RecodeAtom::Else,
        _ => RecodeAtom::Value(RecodeValue::Text(token.text.to_ascii_lowercase())),
      },
      UseTokenKind::Symbol => {
        return Err(ParseError::new(format!(
          "unexpected token in recode rule input: {}",
          token.text
        )));
      }
    });
    index += 1;
  }
  Ok(atoms)
}

fn recode_range_endpoint(atom: &RecodeAtom) -> Option<RecodeRangeEndpoint> {
  match atom {
    RecodeAtom::Min => Some(RecodeRangeEndpoint::Min),
    RecodeAtom::Max => Some(RecodeRangeEndpoint::Max),
    RecodeAtom::Value(RecodeValue::Number(value)) => {
      Some(RecodeRangeEndpoint::Number(value.clone()))
    }
    RecodeAtom::Value(RecodeValue::Text(_))
    | RecodeAtom::Missing
    | RecodeAtom::NonMissing
    | RecodeAtom::Else
    | RecodeAtom::Slash => None,
  }
}

fn recode_input(atom: RecodeAtom) -> RecodeInput {
  match atom {
    RecodeAtom::Value(value) => RecodeInput::Value(value),
    RecodeAtom::Missing => RecodeInput::Missing,
    RecodeAtom::NonMissing => RecodeInput::NonMissing,
    RecodeAtom::Else => RecodeInput::Else,
    RecodeAtom::Min => RecodeInput::Value(RecodeValue::Text("min".to_owned())),
    RecodeAtom::Max => RecodeInput::Value(RecodeValue::Text("max".to_owned())),
    RecodeAtom::Slash => unreachable!("slash is handled before scalar conversion"),
  }
}

fn recode_atom_text(atom: &RecodeAtom) -> String {
  match atom {
    RecodeAtom::Value(RecodeValue::Number(value)) => value.clone(),
    RecodeAtom::Value(RecodeValue::Text(value)) => value.clone(),
    RecodeAtom::Min => "min".to_owned(),
    RecodeAtom::Max => "max".to_owned(),
    RecodeAtom::Missing => "missing".to_owned(),
    RecodeAtom::NonMissing => "nonmissing".to_owned(),
    RecodeAtom::Else => "else".to_owned(),
    RecodeAtom::Slash => "/".to_owned(),
  }
}

fn parse_gsort_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, true)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "gsort assignment requires a target before =",
    ));
  }
  if parts.has_assignment && body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "gsort assignment requires an expression after =",
    ));
  }
  if parts.has_options || parts.has_assignment || parts.has_condition {
    return Err(ParseError::new("gsort only accepts a signed variable list"));
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new("gsort expects at least one variable"));
  }

  let mut keys = Vec::with_capacity(parts.arguments.len());
  for argument in parts.arguments {
    let mut variable = argument.text;
    let mut descending = false;
    if !argument.backtick_quoted
      && let Some(prefix) = variable
        .chars()
        .next()
        .filter(|prefix| matches!(prefix, '+' | '-'))
    {
      descending = prefix == '-';
      variable.remove(0);
      if variable.is_empty() {
        return Err(ParseError::new(
          "gsort expects a variable after each direction prefix",
        ));
      }
      if variable
        .chars()
        .next()
        .is_some_and(|prefix| matches!(prefix, '+' | '-'))
      {
        return Err(ParseError::new(
          "gsort keys must use at most one + or - prefix",
        ));
      }
    }
    if variable.is_empty() {
      return Err(ParseError::new(
        "gsort expects a variable after each direction prefix",
      ));
    }
    keys.push(SortKey {
      variable,
      descending,
    });
  }
  Ok(Command::Gsort { keys })
}

fn parse_append_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "append expects syntax: append <table>";
  let parts = parse_simple_body(body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() != 1
  {
    return Err(ParseError::new(syntax));
  }

  let table_name = parts
    .arguments
    .into_iter()
    .next()
    .expect("append arity checked before extracting the table")
    .text;
  validate_named_table_name(&table_name)?;
  Ok(Command::Append { table_name })
}

fn parse_reshape_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "reshape expects syntax: reshape long|wide varlist, i(id_vars) j(name)";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let argument_body = argument_body.trim_matches(is_command_whitespace);
  let simple_parts = parse_simple_body(argument_body, false)?;
  if simple_parts.has_condition
    || simple_parts.has_assignment
    || simple_parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  let argument_tokens = tokenize_use_options(argument_body)?;
  if argument_tokens.len() < 2 {
    return Err(ParseError::new(syntax));
  }
  let direction = match &argument_tokens[0].kind {
    UseTokenKind::Identifier { quoted: true } | UseTokenKind::Symbol => None,
    _ => Some(argument_tokens[0].text.to_ascii_lowercase()),
  };
  let direction = match direction.as_deref() {
    Some("long") => ReshapeDirection::Long,
    Some("wide") => ReshapeDirection::Wide,
    _ => return Err(ParseError::new("reshape direction must be long or wide")),
  };

  let variables = argument_tokens[1..]
    .iter()
    .map(|token| {
      if matches!(token.kind, UseTokenKind::Symbol) {
        Err(ParseError::new(syntax))
      } else {
        Ok(token.text.clone())
      }
    })
    .collect::<Result<Vec<_>, _>>()?;
  if variables.iter().enumerate().any(|(index, variable)| {
    variables[..index]
      .iter()
      .any(|previous| previous == variable)
  }) {
    return Err(ParseError::new("reshape variable list contains duplicates"));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .map(|option| option.name.clone())
    .filter(|name| name != "i" && name != "j")
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "reshape unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let identifiers = parse_identifier_option("reshape", &options, "i")?;
  let Some(identifiers) = identifiers.filter(|identifiers| !identifiers.is_empty()) else {
    return Err(ParseError::new(
      "reshape expects exactly one i(id_vars) option",
    ));
  };
  if identifiers.iter().enumerate().any(|(index, identifier)| {
    identifiers[..index]
      .iter()
      .any(|previous| previous == identifier)
  }) {
    return Err(ParseError::new("reshape variable list contains duplicates"));
  }

  let j_values = parse_identifier_option("reshape", &options, "j")?;
  let Some(j_values) = j_values.filter(|values| values.len() == 1) else {
    return Err(ParseError::new(
      "reshape expects exactly one j(name) option",
    ));
  };
  let j_variable = j_values
    .into_iter()
    .next()
    .expect("reshape j option arity checked before extracting the name");

  if variables
    .iter()
    .any(|variable| identifiers.iter().any(|identifier| identifier == variable))
    || variables.iter().any(|variable| variable == &j_variable)
    || identifiers
      .iter()
      .any(|identifier| identifier == &j_variable)
  {
    return Err(ParseError::new(
      "reshape variables, i(), and j() names must be distinct",
    ));
  }

  Ok(Command::Reshape {
    command: ReshapeCommand {
      direction,
      variables,
      identifiers,
      j_variable,
    },
  })
}

fn parse_panel_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "panel expects syntax: panel [<id_var> <time_var>|clear]";
  let parts = parse_simple_body(body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  if parts.arguments.is_empty() {
    return Ok(Command::Panel {
      command: PanelCommand {
        action: PanelAction::Report,
      },
    });
  }

  let first = &parts.arguments[0];
  if !first.backtick_quoted && first.text.eq_ignore_ascii_case("clear") {
    if parts.arguments.len() == 1 {
      return Ok(Command::Panel {
        command: PanelCommand {
          action: PanelAction::Clear,
        },
      });
    }
    return Err(ParseError::new(syntax));
  }

  if parts.arguments.len() != 2 {
    return Err(ParseError::new(syntax));
  }
  let time_variable = &parts.arguments[1].text;
  if first.text == *time_variable {
    return Err(ParseError::new(
      "panel id and time variables must be distinct",
    ));
  }

  Ok(Command::Panel {
    command: PanelCommand {
      action: PanelAction::Set {
        id_variable: first.text.clone(),
        time_variable: time_variable.clone(),
      },
    },
  })
}

fn parse_xtdata_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "xtdata expects syntax: xtdata <varlist>, within|between|lag(k)|lead(k)|diff(k)";
  let (variable_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(variable_body, false)?;
  if parts.arguments.is_empty()
    || parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "within" | "between" | "lag" | "lead" | "diff"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "xtdata unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let mut selected = None;
  for option in &options {
    let name = option.name.as_str();
    let choice = match name {
      "within" | "between" => {
        if option.value != UseOptionValue::Flag {
          return Err(ParseError::new(format!(
            "xtdata option {name} does not accept a value"
          )));
        }
        if name == "within" {
          XtDataTransform::Within
        } else {
          XtDataTransform::Between
        }
      }
      "lag" | "lead" | "diff" => {
        let UseOptionValue::Number(raw) = &option.value else {
          return Err(ParseError::new(format!(
            "xtdata option {name} expects a positive integer"
          )));
        };
        let k = raw.parse::<u32>().ok().filter(|&k| k > 0).ok_or_else(|| {
          ParseError::new(format!("xtdata option {name} expects a positive integer"))
        })?;
        match name {
          "lag" => XtDataTransform::Lag(k),
          "lead" => XtDataTransform::Lead(k),
          _ => XtDataTransform::Difference(k),
        }
      }
      _ => unreachable!("unknown options rejected earlier"),
    };
    // Repeated legacy flags remain idempotent.
    if selected.is_some_and(|old| old != choice || choice.periods().is_some()) {
      return Err(ParseError::new(
        "xtdata requires exactly one of within, between, lag(k), lead(k) or diff(k)",
      ));
    }
    selected = Some(choice);
  }
  let transform = selected.ok_or_else(|| {
    ParseError::new("xtdata requires exactly one of within, between, lag(k), lead(k) or diff(k)")
  })?;

  Ok(Command::XtData {
    command: XtDataCommand {
      variables: parts
        .arguments
        .into_iter()
        .map(|argument| argument.text)
        .collect(),
      transform,
    },
  })
}

// Numeric option values must be a single unquoted literal. The general
// option parser also accepts assignments and concatenates separated tokens.
fn parse_score_options(text: &str) -> Result<Vec<UseOption>, ParseError> {
  let tokens = tokenize_use_options(text)?;
  validate_score_options(&tokens)?;
  parse_use_option_tokens(tokens)
}

fn validate_score_options(tokens: &[UseToken]) -> Result<(), ParseError> {
  if tokens.iter().any(|t| {
    matches!(
      t.kind,
      UseTokenKind::String | UseTokenKind::Identifier { quoted: true }
    ) || t.text == "="
  }) {
    return Err(ParseError::new(
      "expected unquoted score options with parentheses for values",
    ));
  }
  let mut in_value = false;
  for (i, pair) in tokens.windows(2).enumerate() {
    match pair[0].text.as_str() {
      "(" => in_value = i == 0 || tokens[i - 1].text != "radii",
      ")" => in_value = false,
      _ if in_value && pair[1].text != ")" && pair[0].end != pair[1].start => {
        return Err(ParseError::new("expected a single numeric literal"));
      }
      _ => {}
    }
  }
  Ok(())
}

fn parse_match_method(
  name: &str,
  value: UseOptionValue,
  syntax: &str,
) -> Result<PsMatchMethod, ParseError> {
  Ok(match (name, value) {
    ("nearest", UseOptionValue::Flag) => PsMatchMethod::Nearest,
    ("radius", UseOptionValue::Number(radius))
      if radius.parse::<f64>().is_ok_and(|x| 0. < x && x <= 1.) =>
    {
      PsMatchMethod::Radius { radius }
    }
    ("kernel", UseOptionValue::Number(bandwidth))
      if bandwidth
        .parse::<f64>()
        .is_ok_and(|x| x.is_finite() && x > 0.) =>
    {
      PsMatchMethod::Kernel { bandwidth }
    }
    ("strata", UseOptionValue::Number(count)) => {
      let initial_blocks = count
        .parse()
        .ok()
        .filter(|n| (1..=256).contains(n))
        .ok_or_else(|| ParseError::new("psmatch strata() requires an integer from 1 to 256"))?;
      PsMatchMethod::Strata {
        initial_blocks,
        alpha: "0.005".into(),
      }
    }
    _ => return Err(ParseError::new(syntax)),
  })
}

fn parse_psmatch_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "psmatch expects syntax: psmatch outcome treatment score, {nearest [ties(all|first)] | radius(#) [fallback(nearest) [ties(all|first)]] | kernel(#) | strata(#) [alpha(#)]} [comsup detail]";
  let i = first_unquoted_comma(body).ok_or_else(|| ParseError::new(syntax))?;
  let parts = parse_simple_body(&body[..i], false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() != 3
  {
    return Err(ParseError::new(syntax));
  }
  let mut seen = std::collections::HashSet::new();
  let mut method = None;
  let mut alpha = None;
  let mut fallback = false;
  let mut ties = None;
  let mut common_support = false;
  let mut detail = false;
  for option in parse_score_options(&body[i + 1..])? {
    if !seen.insert(option.name.clone()) {
      return Err(ParseError::new(format!(
        "psmatch repeated option: {}",
        option.name
      )));
    }
    let selected = match (option.name.as_str(), option.value) {
      ("comsup", UseOptionValue::Flag) => {
        common_support = true;
        continue;
      }
      ("detail", UseOptionValue::Flag) => {
        detail = true;
        continue;
      }
      ("alpha", UseOptionValue::Number(p)) if p.parse::<f64>().is_ok_and(|x| 0. < x && x < 1.) => {
        alpha = Some(p);
        continue;
      }
      ("fallback", UseOptionValue::Identifiers(values))
        if values.len() == 1 && values[0].eq_ignore_ascii_case("nearest") =>
      {
        fallback = true;
        continue;
      }
      ("ties", UseOptionValue::Identifiers(values)) if values.len() == 1 => {
        ties = Some(match values[0].to_ascii_lowercase().as_str() {
          "first" => tabdat_domain::NearestTies::First,
          "all" => tabdat_domain::NearestTies::All,
          _ => return Err(ParseError::new("psmatch ties() expects all or first")),
        });
        continue;
      }
      (name, value) => parse_match_method(name, value, syntax)?,
    };
    if method.replace(selected).is_some() {
      return Err(ParseError::new("psmatch requires exactly one method"));
    }
  }
  let mut method = method.ok_or_else(|| ParseError::new(syntax))?;
  if fallback {
    let PsMatchMethod::Radius { radius } = method else {
      return Err(ParseError::new(
        "psmatch fallback(nearest) requires radius()",
      ));
    };
    method = PsMatchMethod::RadiusWithNearestFallback {
      radius,
      ties: ties.unwrap_or(tabdat_domain::NearestTies::All),
    };
  } else if let Some(ties) = ties {
    if !matches!(method, PsMatchMethod::Nearest) {
      return Err(ParseError::new(
        "psmatch ties() requires nearest or fallback(nearest)",
      ));
    }
    if ties == tabdat_domain::NearestTies::First {
      method = PsMatchMethod::NearestFirst;
    }
  }
  if let Some(p) = alpha {
    let PsMatchMethod::Strata { alpha, .. } = &mut method else {
      return Err(ParseError::new("psmatch alpha() requires strata()"));
    };
    *alpha = p;
  }
  let mut names = parts.arguments.into_iter().map(|a| a.text);
  Ok(Command::PsMatch {
    command: PsMatchCommand {
      outcome: names.next().expect("checked outcome"),
      treatment: names.next().expect("checked treatment"),
      score: names.next().expect("checked score"),
      method,
      common_support,
      detail,
    },
  })
}

fn parse_psbalance_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "psbalance expects syntax: psbalance treatment score covariates [, blocks(#) alpha(#) comsup detail]";
  let (variables, options) = match first_unquoted_comma(body) {
    Some(i) => (&body[..i], parse_score_options(&body[i + 1..])?),
    None => (body, Vec::new()),
  };
  let parts = parse_simple_body(variables, false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || !(3..=34).contains(&parts.arguments.len())
  {
    return Err(ParseError::new(syntax));
  }
  let mut names = parts.arguments.into_iter().map(|a| a.text);
  let mut command = PsBalanceCommand {
    treatment: names.next().expect("checked treatment"),
    score: names.next().expect("checked score"),
    covariates: names.collect(),
    blocks: 5,
    alpha: "0.005".into(),
    common_support: false,
    detail: false,
  };
  let mut seen = std::collections::HashSet::new();
  for option in options {
    if !seen.insert(option.name.clone()) {
      return Err(ParseError::new(format!(
        "psbalance repeated option: {}",
        option.name
      )));
    }
    match (option.name.as_str(), option.value) {
      ("comsup", UseOptionValue::Flag) => command.common_support = true,
      ("detail", UseOptionValue::Flag) => command.detail = true,
      ("blocks", UseOptionValue::Number(n)) => {
        command.blocks = n
          .parse()
          .ok()
          .filter(|n| (1..=256).contains(n))
          .ok_or_else(|| ParseError::new("psbalance blocks() expects an integer from 1 to 256"))?;
      }
      ("alpha", UseOptionValue::Number(p)) if p.parse::<f64>().is_ok_and(|x| 0. < x && x < 1.) => {
        command.alpha = p;
      }
      _ => return Err(ParseError::new(syntax)),
    }
  }
  Ok(Command::PsBalance { command })
}

fn parse_xtsum_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "xtsum expects syntax: xtsum [varlist], i(panelvar)";
  let (variable_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(variable_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| option.name != "i")
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "xtsum unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let id_variables = parse_identifier_option("xtsum", &options, "i")?;
  let Some(id_variables) = id_variables.filter(|variables| variables.len() == 1) else {
    return Err(ParseError::new(
      "xtsum expects exactly one i(panelvar) option",
    ));
  };
  let id_variable = id_variables
    .into_iter()
    .next()
    .expect("panel identifier arity checked before extraction");
  Ok(Command::XtSum {
    command: XtSumCommand {
      variables: parts
        .arguments
        .into_iter()
        .map(|argument| argument.text)
        .collect(),
      id_variable,
    },
  })
}

fn parse_xtdes_command(body: &str, command_name: &str) -> Result<Command, ParseError> {
  let syntax =
    format!("{command_name} expects syntax: {command_name}, i(panelvar) t(timevar) [patterns(#)]");
  let Some(comma) = first_unquoted_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let (argument_body, option_body) = (&body[..comma], &body[comma + 1..]);
  let parts = parse_simple_body(argument_body, false)?;
  if !parts.arguments.is_empty()
    || parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  let options = parse_use_options(option_body)?;
  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "i" | "t" | "patterns"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{command_name} unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let id_variables = parse_identifier_option(command_name, &options, "i")?;
  let Some(id_variables) = id_variables.filter(|variables| variables.len() == 1) else {
    return Err(ParseError::new(format!(
      "{command_name} expects exactly one i(panelvar) option"
    )));
  };
  let time_variables = parse_identifier_option(command_name, &options, "t")?;
  let Some(time_variables) = time_variables.filter(|variables| variables.len() == 1) else {
    return Err(ParseError::new(format!(
      "{command_name} expects exactly one t(timevar) option"
    )));
  };

  let pattern_options = options
    .iter()
    .filter(|option| option.name == "patterns")
    .collect::<Vec<_>>();
  if pattern_options.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option patterns may only be supplied once"
    )));
  }
  let patterns = match pattern_options.first().map(|option| &option.value) {
    None => 9,
    Some(UseOptionValue::Number(value)) => value
      .parse::<usize>()
      .ok()
      .filter(|value| (1..=100).contains(value))
      .ok_or_else(|| {
        ParseError::new(format!(
          "{command_name} patterns() must be an integer from 1 through 100"
        ))
      })?,
    Some(_) => {
      return Err(ParseError::new(format!(
        "{command_name} patterns() must be an integer from 1 through 100"
      )));
    }
  };

  Ok(Command::XtDes {
    command: XtDesCommand {
      id_variable: id_variables[0].clone(),
      time_variable: time_variables[0].clone(),
      patterns,
    },
  })
}

fn parse_identifier_option(
  command_name: &str,
  options: &[UseOption],
  name: &str,
) -> Result<Option<Vec<String>>, ParseError> {
  let mut matching = options.iter().filter(|option| option.name == name);
  let Some(option) = matching.next() else {
    return Ok(None);
  };
  // Duplicate-option diagnostics take precedence over the value's type.
  if matching.next().is_some() {
    return Err(ParseError::new(format!(
      "{command_name} option {name} may only be supplied once"
    )));
  }
  match &option.value {
    UseOptionValue::Identifiers(values) => Ok(Some(values.clone())),
    _ => Err(ParseError::new(format!(
      "{command_name} option {name} expects variables"
    ))),
  }
}

fn parse_psmatch_bootstrap(
  parts: SimpleBody,
  options: Vec<UseOption>,
  body: &str,
  seed: u64,
  reps: u64,
) -> Result<Command, ParseError> {
  let syntax = "bootstrap outcome treatment xvars, model(psmatch) seed(integer) [reps(200)] [nearest] [radii(values)] [kernel(#)] [strata(#) [alpha(#)]] [comsup]";
  if !(3..=18).contains(&parts.arguments.len()) || reps > 500 {
    return Err(ParseError::new(
      "bootstrap model(psmatch) requires 1..16 predictors and 2..500 replications",
    ));
  }
  validate_score_options(&tokenize_use_options(body)?)?;
  let mut methods = Vec::new();
  let mut common_support = false;
  let mut alpha = None;
  for opt in options {
    match (opt.name.as_str(), opt.value) {
      ("model" | "seed" | "reps", _) => {}
      ("comsup", UseOptionValue::Flag) => common_support = true,
      ("alpha", UseOptionValue::Number(a)) if a.parse::<f64>().is_ok_and(|v| 0. < v && v < 1.) => {
        alpha = Some(a)
      }
      ("radii", UseOptionValue::Numbers(values)) => {
        let mut distinct = Vec::new();
        for radius in values {
          let x = radius.parse::<f64>().map_err(|_| ParseError::new(syntax))?;
          if !(x > 0. && x <= 1.) || distinct.len() == 5 || distinct.contains(&x) {
            return Err(ParseError::new(
              "radii() requires 1..5 distinct values in (0,1]",
            ));
          }
          distinct.push(x);
          methods.push(PsMatchMethod::Radius { radius });
        }
      }
      (name @ ("nearest" | "kernel" | "strata"), value) => {
        methods.push(parse_match_method(name, value, syntax)?)
      }
      _ => return Err(ParseError::new(syntax)),
    }
  }
  if methods.is_empty() {
    return Err(ParseError::new(
      "bootstrap model(psmatch) requires at least one matching method",
    ));
  }
  if let Some(value) = alpha {
    let Some(PsMatchMethod::Strata { alpha, .. }) = methods
      .iter_mut()
      .find(|m| matches!(m, PsMatchMethod::Strata { .. }))
    else {
      return Err(ParseError::new(
        "bootstrap model(psmatch) alpha() requires strata()",
      ));
    };
    *alpha = value;
  }
  let mut names = parts.arguments.into_iter().map(|a| a.text);
  Ok(Command::PsMatchBootstrap {
    command: tabdat_domain::PsMatchBootstrapCommand {
      outcome: names.next().expect("outcome"),
      treatment: names.next().expect("treatment"),
      predictors: names.collect(),
      methods,
      common_support,
      seed,
      replications: reps as usize,
    },
  })
}

fn parse_sqreg_command(body: &str) -> Result<Command, ParseError> {
  let syntax =
    "sqreg y xvars, quantiles(values) seed(integer) [reps(200) cluster(unit) noconstant]";
  let result = parse_bootstrap_command(body)
    .map_err(|e| ParseError::new(e.message().replace("bootstrap", "sqreg")))?;
  let Command::QuantileBootstrap { command } = result else {
    return Err(ParseError::new(syntax));
  };
  if command.quantiles.len() < 2 || command.draw_table.is_some() || command.contrast.is_some() {
    return Err(ParseError::new(
      "sqreg requires 2..19 quantiles and no contrast() or coefdraws()",
    ));
  }
  if command
    .bootstrap
    .regression
    .predictors
    .iter()
    .any(|x| !is_plain_identifier(x))
  {
    return Err(ParseError::new(
      "sqreg requires plain predictor names for equation contrasts",
    ));
  }
  Ok(Command::Sqreg {
    command: SqregCommand {
      bootstrap: command.bootstrap,
      quantiles: command.quantiles,
    },
  })
}

fn parse_bootstrap_command(body: &str) -> Result<Command, ParseError> {
  let (arguments, option_body) = match first_top_level_comma(body) {
    Some(i) => (&body[..i], Some(&body[i + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(arguments, false)?;
  if parts.has_options || parts.has_assignment || parts.has_condition || parts.arguments.len() < 2 {
    return Err(ParseError::new(
      "bootstrap expects bootstrap y xvars, seed(integer) [reps(200) noconstant]",
    ));
  }
  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let model = parse_identifier_option("bootstrap", &options, "model")?;
  let matching = matches!(model.as_deref(), Some([kind]) if kind.eq_ignore_ascii_case("psmatch"));
  let pivot = matches!(model.as_deref(), Some([kind]) if kind.eq_ignore_ascii_case("gaussian_pooled_pivot_gee"));
  let draw_table = match parse_identifier_option("bootstrap", &options, "coefdraws")? {
    None => None,
    Some(names) if names.len() == 1 => {
      let gee = matches!(model.as_deref(), Some([kind]) if
        kind.eq_ignore_ascii_case("gaussian_exchangeable_gee") ||
        kind.eq_ignore_ascii_case("gaussian_ar1_gee"));
      if model.is_some() && !gee {
        return Err(ParseError::new(
          "bootstrap coefdraws() requires OLS, quantiles or Gaussian exchangeable/AR(1) GEE",
        ));
      }
      validate_named_table_name(&names[0])?;
      Some(names[0].clone())
    }
    Some(_) => {
      return Err(ParseError::new(
        "bootstrap coefdraws expects one named table",
      ));
    }
  };
  for option in &options {
    if !matching
      && !(pivot && option.name == "diagnose")
      && !matches!(
        option.name.as_str(),
        "seed"
          | "reps"
          | "noconstant"
          | "cluster"
          | "quantiles"
          | "contrast"
          | "model"
          | "time"
          | "coefdraws"
      )
    {
      return Err(ParseError::new(format!(
        "bootstrap unsupported option: {}",
        option.name
      )));
    }
    if options.iter().filter(|o| o.name == option.name).count() != 1 {
      return Err(ParseError::new(format!(
        "bootstrap option {} may only be supplied once",
        option.name
      )));
    }
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "bootstrap noconstant does not accept a value",
      ));
    }
  }
  let integer = |name: &str| -> Result<Option<u64>, ParseError> {
    options
      .iter()
      .find(|o| o.name == name)
      .map(|o| {
        let UseOptionValue::Number(v) = &o.value else {
          return Err(ParseError::new(format!(
            "bootstrap {name} requires an unsigned integer"
          )));
        };
        v.parse::<u64>()
          .map_err(|_| ParseError::new(format!("bootstrap {name} requires an unsigned integer")))
      })
      .transpose()
  };
  let seed =
    integer("seed")?.ok_or_else(|| ParseError::new("bootstrap requires explicit seed(integer)"))?;
  let reps = integer("reps")?.unwrap_or(200);
  if !(2..=5000).contains(&reps) {
    return Err(ParseError::new("bootstrap reps must be from 2 to 5000"));
  }
  if matching {
    return parse_psmatch_bootstrap(
      parts,
      options,
      option_body.expect("model option"),
      seed,
      reps,
    );
  }
  let cluster_values = parse_identifier_option("bootstrap", &options, "cluster")?;
  if cluster_values.as_ref().is_some_and(|v| v.len() != 1) {
    return Err(ParseError::new("bootstrap cluster expects one variable"));
  }
  let cluster_variable = cluster_values.and_then(|mut v| v.pop());
  let time = parse_identifier_option("bootstrap", &options, "time")?;
  if pivot {
    if !options
      .iter()
      .any(|o| o.name == "diagnose" && o.value == UseOptionValue::Flag)
      || options.iter().any(|o| {
        !matches!(
          o.name.as_str(),
          "model" | "seed" | "reps" | "cluster" | "time" | "diagnose"
        )
      })
      || reps > 500
    {
      return Err(ParseError::new(
        "pooled-pivot GEE supports only diagnose with cluster(), time(), seed() and 2 to 500 replications",
      ));
    }
    let entity_variable = cluster_variable
      .ok_or_else(|| ParseError::new("pooled-pivot diagnostic requires cluster(variable)"))?;
    let time_variable = match time {
      Some(mut values) if values.len() == 1 => values.pop().unwrap(),
      _ => {
        return Err(ParseError::new(
          "pooled-pivot diagnostic requires time(variable)",
        ));
      }
    };
    return Ok(Command::PooledPivotStability {
      command: tabdat_domain::PooledPivotStabilityCommand {
        outcome: parts.arguments[0].text.clone(),
        predictors: parts.arguments[1..]
          .iter()
          .map(|arg| arg.text.clone())
          .collect(),
        entity_variable,
        time_variable,
        replications: reps as usize,
        seed,
      },
    });
  }
  if matches!(model.as_deref(), Some([kind]) if kind.eq_ignore_ascii_case("gaussian_exchangeable_gee"))
  {
    if time.is_some() {
      return Err(ParseError::new(
        "Gaussian exchangeable GEE bootstrap does not use time(variable)",
      ));
    }
    let entity_variable = cluster_variable.ok_or_else(|| {
      ParseError::new("Gaussian exchangeable GEE bootstrap requires cluster(variable)")
    })?;
    if options
      .iter()
      .any(|o| matches!(o.name.as_str(), "noconstant" | "quantiles" | "contrast"))
    {
      return Err(ParseError::new(
        "Gaussian exchangeable GEE bootstrap requires an intercept and does not support quantiles or contrast",
      ));
    }
    if reps > 500 {
      return Err(ParseError::new(
        "Gaussian exchangeable GEE bootstrap reps must be from 2 to 500",
      ));
    }
    return Ok(Command::ExchangeableGeeBootstrap {
      command: tabdat_domain::ExchangeableGeeBootstrapCommand {
        draw_table,
        outcome: parts.arguments[0].text.clone(),
        predictors: parts.arguments[1..]
          .iter()
          .map(|arg| arg.text.clone())
          .collect(),
        entity_variable,
        replications: reps as usize,
        seed,
      },
    });
  }
  if matches!(model.as_deref(), Some([kind]) if kind.eq_ignore_ascii_case("gaussian_ar1_gee")) {
    let time_variable = match time {
      Some(values) if values.len() == 1 => values[0].clone(),
      _ => {
        return Err(ParseError::new(
          "Gaussian AR(1) bootstrap requires time(variable)",
        ));
      }
    };
    let entity_variable = cluster_variable
      .ok_or_else(|| ParseError::new("Gaussian AR(1) bootstrap requires cluster(variable)"))?;
    if options
      .iter()
      .any(|o| matches!(o.name.as_str(), "noconstant" | "quantiles" | "contrast"))
    {
      return Err(ParseError::new(
        "Gaussian AR(1) bootstrap requires an intercept and does not support quantiles or contrast",
      ));
    }
    if reps > 500 {
      return Err(ParseError::new(
        "Gaussian AR(1) bootstrap reps must be from 2 to 500",
      ));
    }
    return Ok(Command::Ar1GeeBootstrap {
      command: tabdat_domain::Ar1GeeBootstrapCommand {
        draw_table,
        outcome: parts.arguments[0].text.clone(),
        predictors: parts.arguments[1..]
          .iter()
          .map(|arg| arg.text.clone())
          .collect(),
        entity_variable,
        time_variable,
        replications: reps as usize,
        seed,
      },
    });
  }
  if time.is_some() {
    return Err(ParseError::new(
      "bootstrap time() requires model(gaussian_ar1_gee) or the pooled-pivot diagnostic",
    ));
  }
  if let Some(model) = model {
    if model.len() != 1
      || !(model[0].eq_ignore_ascii_case("poisson")
        || model[0].eq_ignore_ascii_case("conditional_poisson")
        || model[0].eq_ignore_ascii_case("gamma_poisson_re")
        || model[0].eq_ignore_ascii_case("normal_poisson_re"))
    {
      return Err(ParseError::new(
        "bootstrap model supports only poisson, conditional_poisson, gamma_poisson_re, normal_poisson_re, gaussian_exchangeable_gee, gaussian_ar1_gee, psmatch or gaussian_pooled_pivot_gee with diagnose",
      ));
    }
    if options
      .iter()
      .any(|o| matches!(o.name.as_str(), "noconstant" | "quantiles" | "contrast"))
    {
      return Err(ParseError::new(
        if model[0].eq_ignore_ascii_case("conditional_poisson") {
          "conditional Poisson FE has no common intercept; noconstant, quantiles and contrast options are unsupported"
        } else {
          "Poisson bootstrap requires an intercept and does not support quantiles or contrast"
        },
      ));
    }
    if reps > 500 {
      return Err(ParseError::new(
        "Poisson bootstrap reps must be from 2 to 500",
      ));
    }
    let cluster_variable = cluster_variable
      .ok_or_else(|| ParseError::new("Poisson bootstrap requires cluster(variable)"))?;
    let command = tabdat_domain::PoissonBootstrapCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      cluster_variable,
      replications: reps as usize,
      seed,
    };
    return Ok(if model[0].eq_ignore_ascii_case("poisson") {
      Command::PoissonBootstrap { command }
    } else if model[0].eq_ignore_ascii_case("conditional_poisson") {
      Command::ConditionalPoissonBootstrap { command }
    } else if model[0].eq_ignore_ascii_case("gamma_poisson_re") {
      Command::GammaPoissonBootstrap { command }
    } else {
      Command::NormalPoissonBootstrap { command }
    });
  }
  let command = tabdat_domain::BootstrapCommand {
    regression: RegressCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      estimator: RegressEstimator::Ols,
      weight_variable: None,
      robust: false,
      cluster_variable,
      include_intercept: !options.iter().any(|o| o.name == "noconstant"),
    },
    replications: reps as usize,
    seed,
  };
  let contrast = parse_identifier_option("bootstrap", &options, "contrast")?;
  if contrast.as_ref().is_some_and(|v| v.len() != 1) {
    return Err(ParseError::new("contrast expects one coefficient name"));
  }
  let contrast = contrast.and_then(|mut v| v.pop());
  if let Some(option) = options.iter().find(|o| o.name == "quantiles") {
    let quantiles = match &option.value {
      UseOptionValue::Number(q) => vec![q.clone()],
      UseOptionValue::Numbers(q) => q.clone(),
      _ => return Err(ParseError::new("quantiles expects numeric values")),
    };
    let values = quantiles
      .iter()
      .map(|q| q.parse::<f64>())
      .collect::<Result<Vec<_>, _>>()
      .map_err(|_| ParseError::new("invalid quantiles"))?;
    if values.is_empty()
      || values.len() > 19
      || values
        .iter()
        .any(|q| !q.is_finite() || !(0.05..=0.95).contains(q))
      || values.windows(2).any(|w| w[0] >= w[1])
    {
      return Err(ParseError::new(
        "quantiles requires 1..19 strictly increasing finite values from 0.05 to 0.95",
      ));
    }
    if contrast.is_some() && quantiles.len() != 2 {
      return Err(ParseError::new("contrast requires exactly two quantiles"));
    }
    return Ok(Command::QuantileBootstrap {
      command: tabdat_domain::QuantileBootstrapCommand {
        draw_table,
        bootstrap: command,
        quantiles,
        contrast,
      },
    });
  }
  if contrast.is_some() {
    return Err(ParseError::new("contrast requires quantiles(values)"));
  }
  if let Some(table_name) = draw_table {
    return Ok(Command::BootstrapDraws {
      command,
      table_name,
    });
  }
  Ok(Command::Bootstrap { command })
}

fn parse_gaussian_imputation_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "mi gaussian expects syntax: mi gaussian y x1 x2, id(source_row) seed(integer) imputations(integer) burnin(integer) thin(integer) into(completed estimates)";
  let Some(comma) = first_top_level_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let option_body = body[comma + 1..].trim_matches(is_command_whitespace);
  if option_body.contains('`') {
    return Err(ParseError::new(syntax));
  }
  let parts = parse_simple_body(&body[..comma], false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() != 4
    || !parts.arguments[0].text.eq_ignore_ascii_case("gaussian")
  {
    return Err(ParseError::new(syntax));
  }
  let [gaussian, outcome, first_predictor, second_predictor] = &parts.arguments[..] else {
    return Err(ParseError::new(syntax));
  };
  if gaussian.quoted || outcome.quoted || first_predictor.quoted || second_predictor.quoted {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(option_body)?;
  let allowed = [
    "id",
    "seed",
    "imputations",
    "burnin",
    "thin",
    "into",
    "analysis",
    "joint",
    "diagnostics",
  ];
  for option in &options {
    if !allowed.contains(&option.name.as_str()) {
      return Err(ParseError::new(format!(
        "mi gaussian unsupported option: {}",
        option.name
      )));
    }
    if options
      .iter()
      .filter(|candidate| candidate.name == option.name)
      .count()
      != 1
    {
      return Err(ParseError::new(format!(
        "mi gaussian option {} may only be supplied once",
        option.name
      )));
    }
  }
  let identifiers = |name: &str| -> Result<Vec<String>, ParseError> {
    let option = options
      .iter()
      .find(|option| option.name == name)
      .ok_or_else(|| ParseError::new(format!("mi gaussian requires {name}()")))?;
    let UseOptionValue::Identifiers(values) = &option.value else {
      return Err(ParseError::new(format!(
        "mi gaussian {name}() expects identifiers"
      )));
    };
    Ok(values.clone())
  };
  let id_values = identifiers("id")?;
  let joint = match options.iter().find(|option| option.name == "joint") {
    Some(option) if option.value == UseOptionValue::Flag => true,
    Some(_) => {
      return Err(ParseError::new(
        "mi gaussian joint is a flag without a value",
      ));
    }
    None => false,
  };
  let analysis = if options.iter().any(|option| option.name == "analysis") {
    let values = identifiers("analysis")?;
    match values.as_slice() {
      [name] if name.eq_ignore_ascii_case("ols") => tabdat_domain::GaussianImputationAnalysis::Ols,
      [name] if name.eq_ignore_ascii_case("logit") => {
        tabdat_domain::GaussianImputationAnalysis::Logit
      }
      _ => {
        return Err(ParseError::new(
          "mi gaussian analysis() expects ols or logit",
        ));
      }
    }
  } else {
    tabdat_domain::GaussianImputationAnalysis::Ols
  };
  if id_values.len() != 1 {
    return Err(ParseError::new("mi gaussian id() expects one identifier"));
  }
  if !is_plain_identifier(&id_values[0])
    || !is_plain_identifier(&outcome.text)
    || !is_plain_identifier(&first_predictor.text)
    || !is_plain_identifier(&second_predictor.text)
  {
    return Err(ParseError::new(syntax));
  }
  let diagnostics_requested = options.iter().any(|option| option.name == "diagnostics");
  let into_values = identifiers("into")?;
  let expected_into_names = if diagnostics_requested { 3 } else { 2 };
  if into_values.len() != expected_into_names {
    return Err(ParseError::new(if diagnostics_requested {
      "mi gaussian diagnostics requires into(completed estimates trace)"
    } else {
      "mi gaussian into() expects completed and estimates table identifiers"
    }));
  }
  for table_name in &into_values {
    validate_named_table_name(table_name)?;
  }
  if into_values.iter().enumerate().any(|(index, name)| {
    into_values[..index]
      .iter()
      .any(|previous| previous.eq_ignore_ascii_case(name))
  }) {
    return Err(ParseError::new(
      "mi gaussian into() table identifiers must be distinct",
    ));
  }
  let numeric = |name: &str| -> Result<String, ParseError> {
    let option = options
      .iter()
      .find(|option| option.name == name)
      .ok_or_else(|| ParseError::new(format!("mi gaussian requires {name}()")))?;
    let UseOptionValue::Number(value) = &option.value else {
      return Err(ParseError::new(format!(
        "mi gaussian {name}() expects an integer"
      )));
    };
    if !gaussian_numeric_option_is_strict(option_body, name)
      || value.is_empty()
      || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
      return Err(ParseError::new(format!(
        "mi gaussian {name}() expects an integer"
      )));
    }
    Ok(value.clone())
  };
  let seed_text = numeric("seed")?;
  let seed = seed_text
    .parse::<u64>()
    .map_err(|_| ParseError::new("mi gaussian seed() expects an unsigned integer"))?;
  let imputations = numeric("imputations")?
    .parse::<usize>()
    .ok()
    .filter(|value| (2..=100).contains(value))
    .ok_or_else(|| ParseError::new("mi gaussian imputations() must be from 2 to 100"))?;
  let burnin = numeric("burnin")?
    .parse::<usize>()
    .ok()
    .filter(|value| *value <= 10_000)
    .ok_or_else(|| ParseError::new("mi gaussian burnin() must be from 0 to 10000"))?;
  let thin = numeric("thin")?
    .parse::<usize>()
    .ok()
    .filter(|value| (1..=10_000).contains(value))
    .ok_or_else(|| ParseError::new("mi gaussian thin() must be from 1 to 10000"))?;
  let diagnostics = if diagnostics_requested {
    let draws = numeric("diagnostics")?
      .parse::<usize>()
      .ok()
      .filter(|value| (100..=2_000).contains(value))
      .ok_or_else(|| ParseError::new("mi gaussian diagnostics() must be from 100 to 2000"))?;
    Some(tabdat_domain::GaussianImputationDiagnosticsRequest {
      draws,
      trace_table: into_values[2].clone(),
    })
  } else {
    None
  };
  let names = [
    outcome.text.as_str(),
    first_predictor.text.as_str(),
    second_predictor.text.as_str(),
    id_values[0].as_str(),
  ];
  if names
    .iter()
    .any(|name| name.eq_ignore_ascii_case("imputation"))
  {
    return Err(ParseError::new(
      "mi gaussian variable name imputation is reserved for generated output",
    ));
  }
  if first_predictor.text.eq_ignore_ascii_case("intercept")
    || second_predictor.text.eq_ignore_ascii_case("intercept")
  {
    return Err(ParseError::new(
      "mi gaussian predictor name intercept is reserved for fit summaries",
    ));
  }
  if names.iter().enumerate().any(|(index, name)| {
    names[..index]
      .iter()
      .any(|previous| previous.eq_ignore_ascii_case(name))
  }) {
    return Err(ParseError::new(
      "mi gaussian outcome, predictors, and id must be distinct",
    ));
  }
  Ok(Command::GaussianImputation {
    command: GaussianImputationCommand {
      outcome: outcome.text.clone(),
      predictors: [first_predictor.text.clone(), second_predictor.text.clone()],
      id: id_values[0].clone(),
      seed,
      imputations,
      burnin,
      thin,
      completed_table: into_values[0].clone(),
      estimates_table: into_values[1].clone(),
      analysis,
      joint,
      diagnostics,
    },
  })
}

fn is_plain_identifier(text: &str) -> bool {
  let mut characters = text.chars();
  characters
    .next()
    .is_some_and(|character| character.is_alphabetic() || character == '_')
    && characters.all(|character| character.is_alphanumeric() || character == '_')
}

fn gaussian_numeric_option_is_strict(option_body: &str, name: &str) -> bool {
  let Ok(tokens) = tokenize_use_options(option_body) else {
    return false;
  };
  let mut index = 0;
  while index < tokens.len() {
    if !matches!(
      tokens[index].kind,
      UseTokenKind::Identifier { quoted: false }
    ) || tokens[index].text != name
    {
      index += 1;
      continue;
    }
    if tokens
      .get(index + 1)
      .is_none_or(|token| token.kind != UseTokenKind::Symbol || token.text != "(")
    {
      index += 1;
      continue;
    }
    let mut close = index + 2;
    let mut depth = 1;
    while close < tokens.len() && depth > 0 {
      if tokens[close].kind == UseTokenKind::Symbol {
        if tokens[close].text == "(" {
          depth += 1;
        } else if tokens[close].text == ")" {
          depth -= 1;
        }
      }
      close += 1;
    }
    if depth != 0 {
      return false;
    }
    let values = &tokens[index + 2..close - 1];
    return values.len() == 1
      && matches!(values[0].kind, UseTokenKind::Number)
      && values[0].text.bytes().all(|byte| byte.is_ascii_digit());
  }
  false
}

fn parse_qregplot_command(body: &str) -> Result<Command, ParseError> {
  let (arguments, option_body) = match first_top_level_comma(body) {
    Some(i) => (&body[..i], Some(&body[i + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(arguments, false)?;
  if parts.has_options || parts.has_assignment || parts.has_condition || parts.arguments.len() < 2 {
    return Err(ParseError::new(
      "qregplot expects qregplot y xvars, coefficient(x) quantiles(values) seed(integer) saving(file.svg) noopen",
    ));
  }
  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  for option in &options {
    if !matches!(
      option.name.as_str(),
      "coefficient"
        | "quantiles"
        | "seed"
        | "reps"
        | "noconstant"
        | "saving"
        | "noopen"
        | "title"
        | "simultaneous"
        | "cluster"
    ) {
      return Err(ParseError::new(format!(
        "qregplot unsupported option: {}",
        option.name
      )));
    }
    if options
      .iter()
      .filter(|candidate| candidate.name == option.name)
      .count()
      != 1
    {
      return Err(ParseError::new(format!(
        "qregplot option {} may only be supplied once",
        option.name
      )));
    }
    if matches!(
      option.name.as_str(),
      "noconstant" | "noopen" | "simultaneous"
    ) && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "qregplot {} does not accept a value",
        option.name
      )));
    }
  }

  let integer = |name: &str| -> Result<Option<u64>, ParseError> {
    options
      .iter()
      .find(|option| option.name == name)
      .map(|option| {
        let UseOptionValue::Number(value) = &option.value else {
          return Err(ParseError::new(format!(
            "qregplot {name} requires an unsigned integer"
          )));
        };
        value
          .parse::<u64>()
          .map_err(|_| ParseError::new(format!("qregplot {name} requires an unsigned integer")))
      })
      .transpose()
  };
  let seed =
    integer("seed")?.ok_or_else(|| ParseError::new("qregplot requires explicit seed(integer)"))?;
  let replications = integer("reps")?.unwrap_or(200);
  if !(2..=5000).contains(&replications) {
    return Err(ParseError::new("qregplot reps must be from 2 to 5000"));
  }

  let quantiles = match options.iter().find(|option| option.name == "quantiles") {
    Some(UseOption {
      value: UseOptionValue::Number(value),
      ..
    }) => vec![value.clone()],
    Some(UseOption {
      value: UseOptionValue::Numbers(values),
      ..
    }) => values.clone(),
    Some(_) => return Err(ParseError::new("qregplot quantiles expects numeric values")),
    None => return Err(ParseError::new("qregplot requires quantiles(values)")),
  };
  let parsed_quantiles = quantiles
    .iter()
    .map(|value| value.parse::<f64>())
    .collect::<Result<Vec<_>, _>>()
    .map_err(|_| ParseError::new("qregplot quantiles must be finite numeric values"))?;
  if !(2..=19).contains(&parsed_quantiles.len())
    || parsed_quantiles
      .iter()
      .any(|value| !value.is_finite() || !(0.05..=0.95).contains(value))
    || parsed_quantiles.windows(2).any(|pair| pair[0] >= pair[1])
  {
    return Err(ParseError::new(
      "qregplot quantiles requires 2..19 strictly increasing values from 0.05 to 0.95",
    ));
  }

  let cluster_variable = match parse_identifier_option("qregplot", &options, "cluster")? {
    None => None,
    Some(mut names) if names.len() == 1 => names.pop(),
    Some(_) => return Err(ParseError::new("qregplot cluster expects one variable")),
  };
  let coefficient_values = parse_identifier_option("qregplot", &options, "coefficient")?;
  let coefficient = coefficient_values
    .and_then(|mut values| (values.len() == 1).then(|| values.pop().unwrap()))
    .ok_or_else(|| ParseError::new("qregplot requires coefficient(variable)"))?;
  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect::<Vec<_>>();
  if !predictors.contains(&coefficient) {
    return Err(ParseError::new(
      "qregplot coefficient must name one of the listed predictors",
    ));
  }

  let saving = match options.iter().find(|option| option.name == "saving") {
    Some(UseOption {
      value: UseOptionValue::String(path),
      ..
    }) => Some(path.clone()),
    Some(_) => return Err(ParseError::new("qregplot saving expects an SVG path")),
    None => {
      return Err(ParseError::new("qregplot requires saving(\"file.svg\")"));
    }
  };
  if !options.iter().any(|option| option.name == "noopen") {
    return Err(ParseError::new("qregplot requires noopen"));
  }
  let title = match options.iter().find(|option| option.name == "title") {
    None => None,
    Some(UseOption {
      value: UseOptionValue::String(value),
      ..
    }) if !value.is_empty() => Some(value.clone()),
    Some(_) => return Err(ParseError::new("qregplot title expects nonempty text")),
  };

  Ok(Command::QregPlot {
    command: tabdat_domain::QregPlotCommand {
      bootstrap: tabdat_domain::BootstrapCommand {
        regression: RegressCommand {
          outcome,
          predictors,
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: false,
          cluster_variable,
          include_intercept: !options.iter().any(|option| option.name == "noconstant"),
        },
        replications: replications as usize,
        seed,
      },
      quantiles,
      coefficient,
      simultaneous: options.iter().any(|o| o.name == "simultaneous"),
      saving,
      title,
      open_artifact: !options.iter().any(|option| option.name == "noopen"),
    },
  })
}

fn parse_regress_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "regress expects syntax: regress <y> <xvars>";
  let (argument_body, option_body) = match first_top_level_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let parts = parse_simple_body_with_factor_terms(argument_body, false, true)?;
  if parts.has_options || parts.has_assignment || parts.arguments.len() < 2 {
    return Err(ParseError::new(syntax));
  }
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  let condition = parts
    .has_condition
    .then(|| parse_row_condition(argument_body))
    .transpose()?;

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "robust" | "cluster" | "noconstant" | "wls" | "gls"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "regress unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "regress option {} does not accept a value",
        option.name
      )));
    }
  }

  let cluster_values = parse_identifier_option("regress", &options, "cluster")?;
  if cluster_values
    .as_ref()
    .is_some_and(|values| values.len() != 1)
  {
    return Err(ParseError::new(
      "regress option cluster expects one variable",
    ));
  }
  let cluster_variable = cluster_values.and_then(|mut values| values.pop());

  let wls_values = parse_identifier_option("regress", &options, "wls")?;
  if wls_values.as_ref().is_some_and(|values| values.len() != 1) {
    return Err(ParseError::new("regress option wls expects one variable"));
  }

  let gls_values = parse_identifier_option("regress", &options, "gls")?;
  if gls_values.as_ref().is_some_and(|values| values.len() != 1) {
    return Err(ParseError::new("regress option gls expects one variable"));
  }

  if wls_values.is_some() && gls_values.is_some() {
    return Err(ParseError::new("regress cannot combine wls and gls"));
  }

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("regress cannot combine robust and cluster"));
  }

  let (estimator, weight_variable) = if let Some(mut wls) = wls_values {
    (RegressEstimator::Wls, wls.pop())
  } else if let Some(mut gls) = gls_values {
    (RegressEstimator::Gls, gls.pop())
  } else {
    (RegressEstimator::Ols, None)
  };

  let command = RegressCommand {
    outcome: parts.arguments[0].text.clone(),
    predictors: parts.arguments[1..]
      .iter()
      .map(|argument| argument.text.clone())
      .collect(),
    estimator,
    weight_variable,
    robust,
    cluster_variable,
    include_intercept: !options.iter().any(|option| option.name == "noconstant"),
  };
  Ok(match condition {
    Some(condition) => Command::RegressQuery { command, condition },
    None => Command::Regress { command },
  })
}

fn parse_category_code(value: &UseOptionValue, context: &str) -> Result<i64, ParseError> {
  if let UseOptionValue::Number(spelling) = value
    && let Ok(code) = spelling.parse::<i64>()
    && code.unsigned_abs() <= 9_007_199_254_740_991
  {
    return Ok(code);
  }
  Err(ParseError::new(format!(
    "{context} requires an integer code within +/- (2^53-1)"
  )))
}

fn parse_xtgee_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "xtgee expects: xtgee y xvars, family(gaussian) link(identity) corr(independent|exchangeable) id(group) or corr(ar1|unstructured) id(group) time(timevar) [moments(pooledpivot) for unstructured] [sandwich(adjusted) for Gaussian identity] or family(gaussian) link(log) corr(independent) id(group); Poisson supports family(poisson) link(log) corr(exchangeable) id(group). All allow [covariance(working|sandwich)]";
  let Some(i) = first_unquoted_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let parts = parse_simple_body(&body[..i], false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[i + 1..])?;
  for option in &options {
    if !matches!(
      option.name.as_str(),
      "family" | "link" | "corr" | "id" | "time" | "moments" | "sandwich" | "covariance"
    ) {
      return Err(ParseError::new(format!(
        "xtgee unsupported option: {}",
        option.name
      )));
    }
    if options.iter().filter(|o| o.name == option.name).count() != 1 {
      return Err(ParseError::new(format!(
        "xtgee option {} may only be supplied once",
        option.name
      )));
    }
  }
  let mut values = Vec::new();
  for name in ["family", "link", "corr"] {
    let value =
      parse_identifier_option("xtgee", &options, name)?.ok_or_else(|| ParseError::new(syntax))?;
    if value.len() != 1 {
      return Err(ParseError::new(syntax));
    }
    values.push(value[0].to_ascii_lowercase());
  }
  let (poisson, independent, needs_time) =
    match (values[0].as_str(), values[1].as_str(), values[2].as_str()) {
      ("gaussian", "identity", "exchangeable") => (false, false, false),
      ("gaussian", "identity" | "log", "independent") => (false, true, false),
      ("gaussian", "identity", "ar1" | "unstructured") => (false, false, true),
      ("poisson", "log", "exchangeable") => (true, false, false),
      _ => return Err(ParseError::new(syntax)),
    };
  let keys =
    parse_identifier_option("xtgee", &options, "id")?.ok_or_else(|| ParseError::new(syntax))?;
  if keys.len() != 1 {
    return Err(ParseError::new(syntax));
  }
  let time = parse_identifier_option("xtgee", &options, "time")?;
  let time_variable = match (needs_time, time) {
    (true, Some(values)) if values.len() == 1 => Some(values[0].clone()),
    (false, None) => None,
    _ => return Err(ParseError::new(syntax)),
  };
  let pooled_pivot = match parse_identifier_option("xtgee", &options, "moments")? {
    None => false,
    Some(method)
      if values[2] == "unstructured"
        && method.len() == 1
        && method[0].eq_ignore_ascii_case("pooledpivot") =>
    {
      true
    }
    _ => {
      return Err(ParseError::new(
        "xtgee only supports moments(pooledpivot) with corr(unstructured)",
      ));
    }
  };
  let adjusted_sandwich = match parse_identifier_option("xtgee", &options, "sandwich")? {
    None => false,
    Some(method)
      if !poisson
        && values[1] == "identity"
        && method.len() == 1
        && method[0].eq_ignore_ascii_case("adjusted") =>
    {
      true
    }
    _ => {
      return Err(ParseError::new(
        "xtgee sandwich(adjusted) requires family(gaussian) link(identity)",
      ));
    }
  };
  use tabdat_domain::GaussianGeeReportCovariance;
  let covariance = match parse_identifier_option("xtgee", &options, "covariance")?.as_deref() {
    None => None,
    Some([v]) if v.eq_ignore_ascii_case("working") => Some(GaussianGeeReportCovariance::Working),
    Some([v]) if v.eq_ignore_ascii_case("sandwich") => Some(GaussianGeeReportCovariance::Sandwich),
    _ => {
      return Err(ParseError::new(
        "xtgee expects covariance(working) or covariance(sandwich)",
      ));
    }
  };
  let command = XtGeeCommand {
    covariance,
    outcome: parts.arguments[0].text.clone(),
    predictors: parts.arguments[1..]
      .iter()
      .map(|a| a.text.clone())
      .collect(),
    entity_variable: keys[0].clone(),
    independent,
    ar1: values[2] == "ar1",
    pooled_pivot,
    adjusted_sandwich,
    time_variable,
  };
  Ok(if poisson {
    Command::XtGeePoisson { command }
  } else if values[1] == "log" {
    Command::XtGeeGaussianLog { command }
  } else {
    Command::XtGee { command }
  })
}

fn parse_xtpoisson_command(body: &str) -> Result<Command, ParseError> {
  let syntax =
    "xtpoisson expects: xtpoisson y xvars, fe|re id(group) [distribution(gamma|normal) for re]";
  let Some(i) = first_unquoted_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let parts = parse_simple_body(&body[..i], false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[i + 1..])?;
  for option in &options {
    if !matches!(option.name.as_str(), "fe" | "re" | "id" | "distribution") {
      return Err(ParseError::new(format!(
        "xtpoisson unsupported option: {}; only model-based conditional FE or gamma/normal RE is implemented",
        option.name
      )));
    }
    if options.iter().filter(|o| o.name == option.name).count() != 1 {
      return Err(ParseError::new(format!(
        "xtpoisson option {} may only be supplied once",
        option.name
      )));
    }
  }
  let methods = options
    .iter()
    .filter(|o| matches!(o.name.as_str(), "fe" | "re"))
    .collect::<Vec<_>>();
  if methods.len() != 1 || methods[0].value != UseOptionValue::Flag {
    return Err(ParseError::new(syntax));
  }
  let distribution = parse_identifier_option("xtpoisson", &options, "distribution")?;
  if methods[0].name == "fe" && distribution.is_some() {
    return Err(ParseError::new(
      "xtpoisson distribution() is only available with re",
    ));
  }
  let estimator = match (methods[0].name.as_str(), distribution.as_deref()) {
    ("fe", None) => XtPoissonEstimator::ConditionalFe,
    ("re", None) => XtPoissonEstimator::SharedGammaRe,
    ("re", Some([name])) if name == "gamma" => XtPoissonEstimator::SharedGammaRe,
    ("re", Some([name])) if name == "normal" => XtPoissonEstimator::NormalRe,
    _ => {
      return Err(ParseError::new(
        "xtpoisson distribution() expects gamma or normal",
      ));
    }
  };
  let keys =
    parse_identifier_option("xtpoisson", &options, "id")?.ok_or_else(|| ParseError::new(syntax))?;
  if keys.len() != 1 {
    return Err(ParseError::new(syntax));
  }
  Ok(Command::XtPoisson {
    command: XtPoissonCommand {
      estimator,
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      entity_variable: keys[0].clone(),
    },
  })
}

fn parse_clogit_command(body: &str) -> Result<Command, ParseError> {
  let syntax =
    "clogit expects: clogit <chosen> <predictors> , group(variable) alternative(variable)";
  let Some(i) = first_unquoted_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let parts = parse_simple_body(&body[..i], false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[i + 1..])?;
  let mut group = None;
  let mut alternative = None;
  for option in &options {
    let slot = match option.name.as_str() {
      "group" => &mut group,
      "alternative" => &mut alternative,
      name => {
        return Err(ParseError::new(format!(
          "clogit unsupported option: {name}; only unweighted model-based single-choice inference is implemented"
        )));
      }
    };
    if slot.is_some() {
      return Err(ParseError::new(format!(
        "clogit {}() may only be supplied once",
        option.name
      )));
    }
    let UseOptionValue::Identifiers(values) = &option.value else {
      return Err(ParseError::new(syntax));
    };
    if values.len() != 1 {
      return Err(ParseError::new(syntax));
    }
    *slot = Some(values[0].clone());
  }
  Ok(Command::Clogit {
    command: ClogitCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      group_variable: group.ok_or_else(|| ParseError::new(syntax))?,
      alternative_variable: alternative.ok_or_else(|| ParseError::new(syntax))?,
    },
  })
}

fn parse_nlogit_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "nlogit expects: nlogit <chosen> <lower predictors>, group(variable) alternative(variable) nest(variable) [upper(variables)] nonnormalized | normalized common; select exactly one explicit mode, with common required for normalized fitting";
  let Some(i) = first_unquoted_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let parts = parse_simple_body(&body[..i], false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[i + 1..])?;
  let mut seen = std::collections::BTreeSet::new();
  let mut group = None;
  let mut alternative = None;
  let mut nest = None;
  let mut upper = Vec::new();
  let mut nonnormalized = false;
  let mut normalized = false;
  let mut common = false;
  for option in &options {
    if !seen.insert(&option.name) {
      return Err(ParseError::new(format!(
        "nlogit {} may only be supplied once",
        option.name
      )));
    }
    match option.name.as_str() {
      "nonnormalized" if option.value == UseOptionValue::Flag => nonnormalized = true,
      "normalized" if option.value == UseOptionValue::Flag => normalized = true,
      "common" if option.value == UseOptionValue::Flag => common = true,
      "upper" => {
        let UseOptionValue::Identifiers(values) = &option.value else {
          return Err(ParseError::new(syntax));
        };
        if values.is_empty() {
          return Err(ParseError::new(syntax));
        }
        upper = values.clone();
      }
      "group" | "alternative" | "nest" => {
        let UseOptionValue::Identifiers(values) = &option.value else {
          return Err(ParseError::new(syntax));
        };
        if values.len() != 1 {
          return Err(ParseError::new(syntax));
        }
        let slot = match option.name.as_str() {
          "group" => &mut group,
          "alternative" => &mut alternative,
          _ => &mut nest,
        };
        *slot = Some(values[0].clone());
      }
      name => {
        return Err(ParseError::new(format!(
          "nlogit unsupported option: {name}; only explicit nonnormalized or normalized common unweighted model-based two-nest inference is implemented"
        )));
      }
    }
  }
  if !matches!(
    (nonnormalized, normalized, common),
    (true, false, false) | (false, true, true)
  ) {
    return Err(ParseError::new(syntax));
  }
  let command = NlogitCommand {
    outcome: parts.arguments[0].text.clone(),
    predictors: parts.arguments[1..]
      .iter()
      .map(|a| a.text.clone())
      .collect(),
    upper_predictors: upper,
    group_variable: group.ok_or_else(|| ParseError::new(syntax))?,
    alternative_variable: alternative.ok_or_else(|| ParseError::new(syntax))?,
    nest_variable: nest.ok_or_else(|| ParseError::new(syntax))?,
  };
  Ok(if normalized {
    Command::NlogitNormalizedCommon(command)
  } else {
    Command::Nlogit { command }
  })
}

fn parse_ologit_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(
      "ologit expects syntax: ologit <outcome> <numeric predictors>",
    ));
  }
  let mut names = parts.arguments.into_iter().map(|argument| argument.text);
  let outcome = names.next().expect("validated outcome argument");
  Ok(Command::Ologit {
    outcome,
    predictors: names.collect(),
  })
}

fn parse_mlogit_command(body: &str) -> Result<Command, ParseError> {
  let (arguments, option_body) = match first_unquoted_comma(body) {
    Some(i) => (&body[..i], Some(&body[i + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(arguments, false)?;
  if parts.has_condition
    || parts.has_assignment
    || parts.has_options
    || parts.missing_condition_expression
    || parts.arguments.is_empty()
  {
    return Err(ParseError::new(
      "mlogit expects syntax: mlogit <y> [<xvars>] [, baseoutcome(integer) noconstant]",
    ));
  }
  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut base_outcome = None;
  let mut include_intercept = true;
  for option in &options {
    match option.name.as_str() {
      "baseoutcome" => {
        if base_outcome.is_some() {
          return Err(ParseError::new(
            "mlogit baseoutcome() may only be supplied once",
          ));
        }
        base_outcome = Some(parse_category_code(&option.value, "mlogit baseoutcome()")?);
      }
      "noconstant" if option.value == UseOptionValue::Flag => include_intercept = false,
      "noconstant" => return Err(ParseError::new("mlogit noconstant does not accept a value")),
      name => {
        return Err(ParseError::new(format!(
          "mlogit unsupported option: {name}; only model-based unweighted inference is supported"
        )));
      }
    }
  }
  if !include_intercept && parts.arguments.len() == 1 {
    return Err(ParseError::new(
      "mlogit noconstant requires at least one predictor",
    ));
  }
  Ok(Command::Mlogit {
    command: MlogitCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      base_outcome,
      include_intercept,
    },
  })
}

fn parse_binary_or_count_response_command(
  command_name: &str,
  body: &str,
) -> Result<Command, ParseError> {
  let syntax = if command_name == "fracreg" {
    "fracreg expects syntax: fracreg logit|probit <share> <xvars> [, robust | cluster(variable)] [noconstant]".into()
  } else if matches!(command_name, "poisson" | "nbreg") {
    format!("{command_name} expects syntax: {command_name} <y> [<xvars>]")
  } else {
    format!("{command_name} expects syntax: {command_name} <y> <xvars>")
  };
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  // Binary GLMs share the existing bounded `i.var` / `ib(level).var` design
  // syntax with `regress`. Count models remain numeric-only in this slice.
  let parts = parse_simple_body_with_factor_terms(
    argument_body,
    false,
    matches!(command_name, "logit" | "probit" | "fracreg"),
  )?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len()
      < if matches!(command_name, "poisson" | "nbreg") {
        1
      } else {
        2
      }
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(option.name.as_str(), "robust" | "cluster" | "noconstant")
        && !(matches!(command_name, "poisson" | "nbreg")
          && matches!(option.name.as_str(), "offset" | "exposure"))
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{command_name} unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "{command_name} option {} does not accept a value",
        option.name
      )));
    }
  }

  let cluster_matches = options
    .iter()
    .filter(|option| option.name == "cluster")
    .collect::<Vec<_>>();
  if cluster_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option cluster may only be supplied once"
    )));
  }
  let cluster_values = match cluster_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new(format!(
            "{command_name} option cluster expects one variable"
          )));
        }
        Some(values[0].clone())
      }
      _ => {
        return Err(ParseError::new(format!(
          "{command_name} option cluster expects variables"
        )));
      }
    },
    None => None,
  };

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_values.is_some() {
    return Err(ParseError::new(format!(
      "{command_name} cannot combine robust and cluster"
    )));
  }

  if command_name == "fracreg" {
    if parts.arguments.len() < 3
      || parts.arguments[0].quoted
      || (!parts.arguments[1].backtick_quoted && !is_plain_identifier(&parts.arguments[1].text))
      || option_body.is_some() && options.is_empty()
    {
      return Err(ParseError::new(syntax));
    }
    for flag in ["robust", "noconstant"] {
      if options.iter().filter(|option| option.name == flag).count() > 1 {
        return Err(ParseError::new(format!(
          "fracreg option {flag} may only be supplied once"
        )));
      }
    }
    let link = match parts.arguments[0].text.to_ascii_lowercase().as_str() {
      "logit" => FractionalLink::Logit,
      "probit" => FractionalLink::Probit,
      _ => return Err(ParseError::new(syntax)),
    };
    return Ok(Command::FracReg {
      command: FracRegCommand {
        link,
        outcome: parts.arguments[1].text.clone(),
        predictors: parts.arguments[2..]
          .iter()
          .map(|arg| arg.text.clone())
          .collect(),
        cluster_variable: cluster_values,
        include_intercept: !options.iter().any(|option| option.name == "noconstant"),
      },
    });
  }

  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  let offset_matches: Vec<_> = options
    .iter()
    .filter(|option| option.name == "offset")
    .collect();
  if offset_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option offset may only be supplied once"
    )));
  }
  let offset_variable = match offset_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) if values.len() == 1 => Some(values[0].clone()),
      _ => {
        return Err(ParseError::new(format!(
          "{command_name} option offset expects one variable"
        )));
      }
    },
    None => None,
  };

  let exposure_matches: Vec<_> = options
    .iter()
    .filter(|option| option.name == "exposure")
    .collect();
  if exposure_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option exposure may only be supplied once"
    )));
  }
  let exposure_variable = match exposure_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) if values.len() == 1 => Some(values[0].clone()),
      _ => {
        return Err(ParseError::new(format!(
          "{command_name} option exposure expects one variable"
        )));
      }
    },
    None => None,
  };
  if offset_variable.is_some() && exposure_variable.is_some() {
    return Err(ParseError::new(format!(
      "{command_name} cannot combine offset and exposure"
    )));
  }

  match command_name {
    "logit" => Ok(Command::Logit {
      command: LogitCommand {
        outcome,
        predictors,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    "probit" => Ok(Command::Probit {
      command: ProbitCommand {
        outcome,
        predictors,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    "poisson" => Ok(Command::Poisson {
      command: PoissonCommand {
        outcome,
        predictors,
        offset_variable,
        exposure_variable,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    "nbreg" => Ok(Command::Nbreg {
      command: NbregCommand {
        outcome,
        predictors,
        offset_variable,
        exposure_variable,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    _ => unreachable!("unsupported binary or count response command: {command_name}"),
  }
}

fn parse_two_part_count_command(command_name: &str, body: &str) -> Result<Command, ParseError> {
  let hurdle = command_name == "hurdle";
  let gate = if hurdle { "positive" } else { "inflate" };
  let syntax =
    format!("{command_name} expects syntax: {command_name} <y> <xvars>, {gate}(<zvars>)");
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !(option.name == gate
        || (hurdle && option.name == "nb2")
        || matches!(option.name.as_str(), "robust" | "cluster" | "noconstant"))
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{command_name} unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant" | "nb2")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "{command_name} option {} does not accept a value",
        option.name
      )));
    }
  }

  if hurdle {
    for flag in ["nb2", "robust", "noconstant"] {
      if options.iter().filter(|o| o.name == flag).count() > 1 {
        return Err(ParseError::new(format!(
          "hurdle option {flag} may only be supplied once"
        )));
      }
    }
  }
  let gate_matches = options
    .iter()
    .filter(|option| option.name == gate)
    .collect::<Vec<_>>();
  if gate_matches.is_empty() {
    return Err(ParseError::new(format!(
      "{command_name} option {gate} expects one-or-more variables"
    )));
  }
  if gate_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option {gate} may only be supplied once"
    )));
  }
  let gate_predictors = match &gate_matches[0].value {
    UseOptionValue::Identifiers(values) => {
      if values.is_empty() {
        return Err(ParseError::new(format!(
          "{command_name} option {gate} expects one-or-more variables"
        )));
      }
      values.clone()
    }
    _ => {
      return Err(ParseError::new(format!(
        "{command_name} option {gate} expects variables"
      )));
    }
  };

  let cluster_matches = options
    .iter()
    .filter(|option| option.name == "cluster")
    .collect::<Vec<_>>();
  if cluster_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option cluster may only be supplied once"
    )));
  }
  let cluster_values = match cluster_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new(format!(
            "{command_name} option cluster expects one variable"
          )));
        }
        Some(values[0].clone())
      }
      _ => {
        return Err(ParseError::new(format!(
          "{command_name} option cluster expects variables"
        )));
      }
    },
    None => None,
  };

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_values.is_some() {
    return Err(ParseError::new(format!(
      "{command_name} cannot combine robust and cluster"
    )));
  }

  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  match command_name {
    "hurdle" => Ok(Command::Hurdle {
      command: HurdleCommand {
        outcome,
        predictors,
        positive_predictors: gate_predictors,
        nb2: options.iter().any(|o| o.name == "nb2"),
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    "zip" => Ok(Command::Zip {
      command: ZipCommand {
        outcome,
        predictors,
        inflate_predictors: gate_predictors,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    "zinb" => Ok(Command::Zinb {
      command: ZinbCommand {
        outcome,
        predictors,
        inflate_predictors: gate_predictors,
        robust,
        cluster_variable: cluster_values,
        include_intercept,
      },
    }),
    _ => unreachable!("unsupported two-part count command: {command_name}"),
  }
}

fn parse_clad_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "clad expects clad y x, ll(number) seed(integer) [reps(100) dropboundary]";
  let comma = first_unquoted_comma(body).ok_or_else(|| ParseError::new(syntax))?;
  let parts = parse_simple_body(&body[..comma], false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() != 2
    || parts.arguments[0].text == parts.arguments[1].text
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[comma + 1..])?;
  let mut seed = None;
  let mut replications = 100;
  let mut limit = None;
  let mut drop_boundary = false;
  for option in &options {
    if options.iter().filter(|o| o.name == option.name).count() != 1 {
      return Err(ParseError::new(format!(
        "clad option {} may only be supplied once",
        option.name
      )));
    }
    match (option.name.as_str(), &option.value) {
      ("ll", UseOptionValue::Number(s)) if s.parse::<f64>().is_ok_and(f64::is_finite) => {
        limit = Some(s.clone())
      }
      ("seed", UseOptionValue::Number(s)) => {
        seed = Some(
          s.parse::<u64>()
            .map_err(|_| ParseError::new("clad requires an unsigned seed"))?,
        )
      }
      ("reps", UseOptionValue::Number(s)) => {
        replications = s
          .parse::<usize>()
          .ok()
          .filter(|v| (2..=500).contains(v))
          .ok_or_else(|| ParseError::new("clad reps must be an integer from 2 to 500"))?
      }
      ("dropboundary", UseOptionValue::Flag) => drop_boundary = true,
      _ => return Err(ParseError::new(syntax)),
    }
  }
  Ok(Command::Clad {
    command: tabdat_domain::CladCommand {
      outcome: parts.arguments[0].text.clone(),
      predictor: parts.arguments[1].text.clone(),
      lower_limit: limit.ok_or_else(|| ParseError::new("clad requires a finite ll(number)"))?,
      seed: seed.ok_or_else(|| ParseError::new("clad requires seed(integer)"))?,
      replications,
      drop_boundary,
    },
  })
}

fn parse_qreg_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "qreg expects syntax: qreg <y> <xvars>";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "quantile" | "robust" | "cluster" | "noconstant"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "qreg unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "qreg option {} does not accept a value",
        option.name
      )));
    }
  }

  let quantile_matches = options
    .iter()
    .filter(|option| option.name == "quantile")
    .collect::<Vec<_>>();
  if quantile_matches.len() > 1 {
    return Err(ParseError::new(
      "qreg option quantile may only be supplied once",
    ));
  }
  let quantile = match quantile_matches.first() {
    Some(option) => {
      let num_str = match &option.value {
        UseOptionValue::Number(text) => text.as_str(),
        UseOptionValue::String(text) => text.as_str(),
        _ => {
          return Err(ParseError::new(
            "qreg option quantile expects a numeric value",
          ));
        }
      };
      let Ok(val) = num_str.parse::<f64>() else {
        return Err(ParseError::new(
          "qreg option quantile expects a numeric value",
        ));
      };
      if val <= 0.0 || val >= 1.0 {
        return Err(ParseError::new(
          "qreg option quantile must be between 0 and 1",
        ));
      }
      num_str.to_owned()
    }
    None => "0.5".to_owned(),
  };

  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();
  let robust = options.iter().any(|option| option.name == "robust");
  if options
    .iter()
    .filter(|option| option.name == "robust")
    .count()
    > 1
  {
    return Err(ParseError::new(
      "qreg option robust may only be supplied once",
    ));
  }
  let cluster_values = parse_identifier_option("qreg", &options, "cluster")?;
  if cluster_values
    .as_ref()
    .is_some_and(|values| values.len() != 1)
  {
    return Err(ParseError::new("qreg option cluster expects one variable"));
  }
  let cluster_variable = cluster_values.and_then(|mut values| values.pop());
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("qreg cannot combine robust and cluster"));
  }
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Qreg {
    command: QregCommand {
      outcome,
      predictors,
      quantile,
      robust,
      cluster_variable,
      include_intercept,
    },
  })
}

fn parse_maximum_score_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "maxscore expects syntax: maxscore <binary_y> <continuous_x>";
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression
    || parts.assignment_target_missing
    || parts.has_assignment
    || parts.has_condition
    || parts.has_options
    || parts.arguments.len() != 2
  {
    return Err(ParseError::new(syntax));
  }
  Ok(Command::MaximumScore {
    command: MaximumScoreCommand {
      outcome: parts.arguments[0].text.clone(),
      predictor: parts.arguments[1].text.clone(),
    },
  })
}

fn parse_tobit_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "tobit expects syntax: tobit <y> <xvars>, ll(<num>) [ul(<num>)]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "ll" | "ul" | "robust" | "cluster" | "noconstant"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "tobit unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "tobit option {} does not accept a value",
        option.name
      )));
    }
  }

  let ll_matches = options
    .iter()
    .filter(|option| option.name == "ll")
    .collect::<Vec<_>>();
  if ll_matches.is_empty() {
    return Err(ParseError::new("tobit option ll expects one numeric value"));
  }
  if ll_matches.len() > 1 {
    return Err(ParseError::new("tobit option ll may only be supplied once"));
  }
  let lower_limit = match &ll_matches[0].value {
    UseOptionValue::Number(text) => {
      if text.parse::<f64>().is_err() {
        return Err(ParseError::new("tobit option ll expects a numeric value"));
      }
      text.clone()
    }
    UseOptionValue::String(text) => {
      if text.parse::<f64>().is_err() {
        return Err(ParseError::new("tobit option ll expects a numeric value"));
      }
      text.clone()
    }
    _ => {
      return Err(ParseError::new("tobit option ll expects a numeric value"));
    }
  };

  let ul_matches = options
    .iter()
    .filter(|option| option.name == "ul")
    .collect::<Vec<_>>();
  if ul_matches.len() > 1 {
    return Err(ParseError::new("tobit option ul may only be supplied once"));
  }
  let upper_limit = match ul_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Number(text) => {
        if text.parse::<f64>().is_err() {
          return Err(ParseError::new("tobit option ul expects a numeric value"));
        }
        Some(text.clone())
      }
      UseOptionValue::String(text) => {
        if text.parse::<f64>().is_err() {
          return Err(ParseError::new("tobit option ul expects a numeric value"));
        }
        Some(text.clone())
      }
      _ => {
        return Err(ParseError::new("tobit option ul expects a numeric value"));
      }
    },
    None => None,
  };

  let cluster_matches = options
    .iter()
    .filter(|option| option.name == "cluster")
    .collect::<Vec<_>>();
  if cluster_matches.len() > 1 {
    return Err(ParseError::new(
      "tobit option cluster may only be supplied once",
    ));
  }
  let cluster_variable = match cluster_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new("tobit option cluster expects one variable"));
        }
        Some(values[0].clone())
      }
      _ => {
        return Err(ParseError::new("tobit option cluster expects variables"));
      }
    },
    None => None,
  };

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("tobit cannot combine robust and cluster"));
  }

  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Tobit {
    command: TobitCommand {
      outcome,
      predictors,
      lower_limit,
      upper_limit,
      robust,
      cluster_variable,
      include_intercept,
    },
  })
}

fn parse_truncreg_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "truncreg expects syntax: truncreg <y> <xvars>, ll(<finite number>) [noconstant]";
  let comma = first_unquoted_comma(body).ok_or_else(|| ParseError::new(syntax))?;
  let parts = parse_simple_body(&body[..comma], false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }
  let options = parse_use_options(&body[comma + 1..])?;
  for option in &options {
    if !matches!(option.name.as_str(), "ll" | "noconstant") {
      return Err(ParseError::new(format!(
        "truncreg unsupported option: {}",
        option.name
      )));
    }
    if options.iter().filter(|v| v.name == option.name).count() != 1 {
      return Err(ParseError::new(format!(
        "truncreg option {} may only be supplied once",
        option.name
      )));
    }
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "truncreg noconstant does not accept a value",
      ));
    }
  }
  let lower = options
    .iter()
    .find(|v| v.name == "ll")
    .ok_or_else(|| ParseError::new("truncreg requires ll(<finite number>)"))?;
  let lower_limit = match &lower.value {
    UseOptionValue::Number(v) | UseOptionValue::String(v)
      if v.parse::<f64>().is_ok_and(f64::is_finite) =>
    {
      v.clone()
    }
    _ => {
      return Err(ParseError::new(
        "truncreg ll expects one finite numeric value",
      ));
    }
  };
  Ok(Command::Truncreg {
    command: TruncregCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|v| v.text.clone())
        .collect(),
      lower_limit,
      include_intercept: !options.iter().any(|v| v.name == "noconstant"),
    },
  })
}

fn parse_heckman_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "heckman expects syntax: heckman <y> <xvars>, selectdep(<var>) select(<vars>)";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "selectdep" | "select" | "robust" | "cluster" | "noconstant" | "twostep"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "heckman unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant" | "twostep")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "heckman option {} does not accept a value",
        option.name
      )));
    }
  }

  let selectdep_matches = options
    .iter()
    .filter(|option| option.name == "selectdep")
    .collect::<Vec<_>>();
  if selectdep_matches.is_empty() {
    return Err(ParseError::new(
      "heckman option selectdep expects one variable",
    ));
  }
  if selectdep_matches.len() > 1 {
    return Err(ParseError::new(
      "heckman option selectdep may only be supplied once",
    ));
  }
  let selection_dependent = match &selectdep_matches[0].value {
    UseOptionValue::Identifiers(values) => {
      if values.len() != 1 {
        return Err(ParseError::new(
          "heckman option selectdep expects one variable",
        ));
      }
      values[0].clone()
    }
    _ => {
      return Err(ParseError::new(
        "heckman option selectdep expects variables",
      ));
    }
  };

  let select_matches = options
    .iter()
    .filter(|option| option.name == "select")
    .collect::<Vec<_>>();
  if select_matches.is_empty() {
    return Err(ParseError::new(
      "heckman option select expects at least one variable",
    ));
  }
  if select_matches.len() > 1 {
    return Err(ParseError::new(
      "heckman option select may only be supplied once",
    ));
  }
  let selection_predictors = match &select_matches[0].value {
    UseOptionValue::Identifiers(values) => {
      if values.is_empty() {
        return Err(ParseError::new(
          "heckman option select expects at least one variable",
        ));
      }
      values.clone()
    }
    _ => {
      return Err(ParseError::new("heckman option select expects variables"));
    }
  };

  let cluster_matches = options
    .iter()
    .filter(|option| option.name == "cluster")
    .collect::<Vec<_>>();
  if cluster_matches.len() > 1 {
    return Err(ParseError::new(
      "heckman option cluster may only be supplied once",
    ));
  }
  let cluster_variable = match cluster_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new(
            "heckman option cluster expects one variable",
          ));
        }
        Some(values[0].clone())
      }
      _ => {
        return Err(ParseError::new("heckman option cluster expects variables"));
      }
    },
    None => None,
  };

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("heckman cannot combine robust and cluster"));
  }

  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Heckman {
    command: HeckmanCommand {
      twostep: options.iter().any(|option| option.name == "twostep"),
      outcome,
      predictors,
      selection_dependent,
      selection_predictors,
      robust,
      cluster_variable,
      include_intercept,
    },
  })
}

fn parse_nl_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)";
  let tokens = tokenize_use_options(body)?;
  if tokens.is_empty() {
    return Err(ParseError::new(syntax));
  }
  if tokens
    .iter()
    .any(|token| token.kind == UseTokenKind::Symbol && token.text == "==")
  {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if tokens
    .first()
    .is_some_and(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  {
    return Err(ParseError::new("nl assignment requires a target before ="));
  }

  let Some(equal_index) = tokens
    .iter()
    .position(|token| token.kind == UseTokenKind::Symbol && token.text == "=")
  else {
    return Err(ParseError::new(syntax));
  };

  let target_tokens = &tokens[..equal_index];
  if target_tokens.is_empty() {
    return Err(ParseError::new("nl assignment requires a target before ="));
  }
  if target_tokens.len() != 1 || !matches!(target_tokens[0].kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(syntax));
  }
  let outcome = target_tokens[0].text.clone();

  let remaining = &tokens[equal_index + 1..];
  if remaining.is_empty() {
    return Err(ParseError::new(
      "nl assignment requires an expression after =",
    ));
  }

  let mut depth = 0_i32;
  let mut option_start = None;
  for (index, token) in remaining.iter().enumerate() {
    match (&token.kind, token.text.as_str()) {
      (UseTokenKind::Symbol, "(") => depth += 1,
      (UseTokenKind::Symbol, ")") => depth -= 1,
      (UseTokenKind::Identifier { quoted: false }, name)
        if depth == 0 && name.eq_ignore_ascii_case("if") =>
      {
        return Err(ParseError::new("duplicate if clause"));
      }
      (UseTokenKind::Symbol, ",") if depth == 0 => {
        option_start = Some(index);
        break;
      }
      _ => {}
    }
  }

  let (expression_tokens, option_tokens) = match option_start {
    Some(index) => (&remaining[..index], &remaining[index + 1..]),
    None => (remaining, &[][..]),
  };

  if expression_tokens.is_empty() {
    return Err(ParseError::new(
      "nl assignment requires an expression after =",
    ));
  }

  let expression = GenerateExpressionParser::new(expression_tokens.to_vec()).parse()?;

  let options = if option_tokens.is_empty() {
    Vec::new()
  } else {
    parse_use_option_tokens(option_tokens.to_vec())?
  };

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "params" | "start" | "robust" | "noconstant" | "gaussian"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "nl unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant" | "gaussian")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "nl option {} does not accept a value",
        option.name
      )));
    }
  }

  let gaussian = options
    .iter()
    .filter(|option| option.name == "gaussian")
    .count();
  if gaussian > 1 {
    return Err(ParseError::new(
      "nl option gaussian may only be supplied once",
    ));
  }
  let params_matches = options
    .iter()
    .filter(|option| option.name == "params")
    .collect::<Vec<_>>();
  if params_matches.is_empty() {
    return Err(ParseError::new(
      "nl option params expects one-or-more parameter names",
    ));
  }
  if params_matches.len() > 1 {
    return Err(ParseError::new(
      "nl option params may only be supplied once",
    ));
  }
  let parameter_names = match &params_matches[0].value {
    UseOptionValue::Identifiers(values) => {
      if values.is_empty() {
        return Err(ParseError::new(
          "nl option params expects one-or-more parameter names",
        ));
      }
      let mut seen = std::collections::HashSet::new();
      for name in values {
        if !seen.insert(name) {
          return Err(ParseError::new(
            "nl option params must not repeat parameter names",
          ));
        }
      }
      values.clone()
    }
    _ => {
      return Err(ParseError::new("nl option params expects variables"));
    }
  };

  let start_matches = options
    .iter()
    .filter(|option| option.name == "start")
    .collect::<Vec<_>>();
  if start_matches.is_empty() {
    return Err(ParseError::new(
      "nl option start expects one-or-more numeric values",
    ));
  }
  if start_matches.len() > 1 {
    return Err(ParseError::new("nl option start may only be supplied once"));
  }
  let start_values = match &start_matches[0].value {
    UseOptionValue::Numbers(values) => {
      if values.is_empty() {
        return Err(ParseError::new(
          "nl option start expects one-or-more numeric values",
        ));
      }
      for val in values {
        if val.parse::<f64>().is_err() {
          return Err(ParseError::new(
            "nl option start expects one-or-more numeric values",
          ));
        }
      }
      values.clone()
    }
    _ => {
      return Err(ParseError::new("nl option start expects variables"));
    }
  };

  if start_values.len() != parameter_names.len() {
    return Err(ParseError::new(
      "nl option start count must match params count",
    ));
  }

  let robust = options.iter().any(|option| option.name == "robust");
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Nl {
    command: NlCommand {
      outcome,
      expression,
      parameter_names,
      start_values,
      gaussian: gaussian == 1,
      robust,
      include_intercept,
    },
  })
}

fn parse_streg_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "streg assignment requires a target before =",
    ));
  }

  let syntax = "streg expects syntax: streg <time_var> <xvars>, failure(<event>) dist(...)";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let mut options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  for option in &mut options {
    option.name.make_ascii_lowercase();
  }
  let declared =
    !options.iter().any(|o| o.name == "failure") && options.iter().any(|o| o.name == "dist");
  let parts = parse_simple_body(argument_body, false)?;
  let time_arguments = usize::from(!declared);
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < time_arguments
    || (parts.arguments.len() == time_arguments && !options.iter().any(|o| o.name == "dist"))
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "failure" | "dist" | "robust" | "cluster" | "noconstant" | "frailty" | "hr" | "nohr"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "streg unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let hazard_ratios = stcox::ratio_option(&options, parts.arguments.len() > time_arguments)?;
  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "streg option {} does not accept a value",
        option.name
      )));
    }
  }

  let failure_matches = options
    .iter()
    .filter(|option| option.name == "failure")
    .collect::<Vec<_>>();
  if !declared && failure_matches.is_empty() {
    return Err(ParseError::new("streg option failure expects one variable"));
  }
  if failure_matches.len() > 1 {
    return Err(ParseError::new(
      "streg option failure may only be supplied once",
    ));
  }
  let failure_variable = match failure_matches.first().map(|o| &o.value) {
    None => None,
    Some(UseOptionValue::Identifiers(values)) => {
      if values.len() != 1 {
        return Err(ParseError::new("streg option failure expects one variable"));
      }
      Some(values[0].clone())
    }
    _ => {
      return Err(ParseError::new("streg option failure expects variables"));
    }
  };

  let dist_matches = options
    .iter()
    .filter(|option| option.name == "dist")
    .collect::<Vec<_>>();
  if dist_matches.is_empty() {
    return Err(ParseError::new("streg option dist expects one value"));
  }
  if dist_matches.len() > 1 {
    return Err(ParseError::new(
      "streg option dist may only be supplied once",
    ));
  }
  let distribution = match &dist_matches[0].value {
    UseOptionValue::Identifiers(values) => {
      if values.len() != 1 {
        return Err(ParseError::new("streg option dist expects one value"));
      }
      match values[0].to_ascii_lowercase().as_str() {
        "weibull" => StregDistribution::Weibull,
        "gompertz" => StregDistribution::Gompertz,
        "exponential" => StregDistribution::Exponential,
        _ => {
          return Err(ParseError::new(
            "streg option dist must be weibull, gompertz or exponential",
          ));
        }
      }
    }
    _ => {
      return Err(ParseError::new("streg option dist expects variables"));
    }
  };

  let frailty_matches = options
    .iter()
    .filter(|option| option.name == "frailty")
    .collect::<Vec<_>>();
  if frailty_matches.len() > 1 {
    return Err(ParseError::new(
      "streg option frailty may only be supplied once",
    ));
  }
  let frailty = match frailty_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new("streg option frailty expects one value"));
        }
        match values[0].to_ascii_lowercase().as_str() {
          "invgauss" => Some(StregFrailty::InverseGaussian),
          "gamma" => Some(StregFrailty::Gamma),
          _ => {
            return Err(ParseError::new(
              "streg option frailty must be invgauss or gamma",
            ));
          }
        }
      }
      _ => {
        return Err(ParseError::new("streg option frailty expects one value"));
      }
    },
    None => None,
  };
  if frailty.is_some() && distribution == StregDistribution::Gompertz {
    return Err(ParseError::new(
      "streg option frailty requires dist(exponential) or dist(weibull)",
    ));
  }

  let cluster_matches = options
    .iter()
    .filter(|option| option.name == "cluster")
    .collect::<Vec<_>>();
  if cluster_matches.len() > 1 {
    return Err(ParseError::new(
      "streg option cluster may only be supplied once",
    ));
  }
  let cluster_variable = match cluster_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new("streg option cluster expects one variable"));
        }
        Some(values[0].clone())
      }
      _ => {
        return Err(ParseError::new("streg option cluster expects variables"));
      }
    },
    None => None,
  };

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("streg cannot combine robust and cluster"));
  }

  let include_intercept = !options.iter().any(|option| option.name == "noconstant");
  if parts.arguments.len() == time_arguments
    && (distribution != StregDistribution::Exponential || !include_intercept)
  {
    return Err(ParseError::new(
      "streg needs a predictor unless fitting an exponential model with an intercept",
    ));
  }
  let Some(failure_variable) = failure_variable else {
    return Ok(Command::DeclaredStreg {
      command: DeclaredStregCommand {
        hazard_ratios,
        predictors: parts.arguments.into_iter().map(|a| a.text).collect(),
        distribution,
        frailty,
        robust,
        cluster_variable,
        include_intercept,
      },
    });
  };
  let time_variable = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();

  Ok(Command::Streg {
    command: StregCommand {
      hazard_ratios,
      time_variable,
      predictors,
      failure_variable,
      distribution,
      frailty,
      robust,
      cluster_variable,
      include_intercept,
    },
  })
}

fn parse_spregress_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "spregress assignment requires a target before =",
    ));
  }

  let syntax = "spregress expects syntax: spregress <y> <xvars>, [coord(<lat_var> <lon_var>) [knn(<k>)] | weights(<path_to_file>) id(<id_var>) [contiguity(queen|rook)]] [model(<lag|error|sarar>) robust]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "coord" | "model" | "knn" | "robust" | "weights" | "id" | "contiguity"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "spregress unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "robust" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "spregress option robust does not accept a value",
      ));
    }
  }

  let has_coord = options.iter().any(|option| option.name == "coord");
  let has_weights = options.iter().any(|option| option.name == "weights");

  if has_coord && has_weights {
    return Err(ParseError::new(
      "spregress option coord and weights are mutually exclusive",
    ));
  } else if !has_coord && !has_weights {
    return Err(ParseError::new(
      "spregress requires either coord() or weights() option",
    ));
  }

  let model_matches = options
    .iter()
    .filter(|option| option.name == "model")
    .collect::<Vec<_>>();
  if model_matches.len() > 1 {
    return Err(ParseError::new(
      "spregress option model may only be supplied once",
    ));
  }
  let model_type = match model_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new("spregress option model expects one value"));
        }
        match values[0].as_str() {
          "lag" => SpregressModelType::Lag,
          "error" => SpregressModelType::Error,
          "sarar" => SpregressModelType::Sarar,
          _ => {
            return Err(ParseError::new(
              "spregress option model must be 'lag', 'error', or 'sarar'",
            ));
          }
        }
      }
      _ => {
        return Err(ParseError::new("spregress option model expects a value"));
      }
    },
    None => SpregressModelType::Lag,
  };

  let (coord_variables, knn, weights_file, id_variable, contiguity) = if has_coord {
    if options.iter().any(|option| option.name == "id") {
      return Err(ParseError::new(
        "spregress option id can only be used with weights() option",
      ));
    }
    if options.iter().any(|option| option.name == "contiguity") {
      return Err(ParseError::new(
        "spregress option contiguity can only be used with weights() option",
      ));
    }

    let coord_matches = options
      .iter()
      .filter(|option| option.name == "coord")
      .collect::<Vec<_>>();
    if coord_matches.len() > 1 {
      return Err(ParseError::new(
        "spregress option coord may only be supplied once",
      ));
    }
    let coord_vars = match &coord_matches[0].value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 2 {
          return Err(ParseError::new(
            "spregress option coord expects exactly two variables representing latitude and longitude coordinates",
          ));
        }
        (values[0].clone(), values[1].clone())
      }
      _ => {
        return Err(ParseError::new("spregress option coord expects variables"));
      }
    };

    let knn_matches = options
      .iter()
      .filter(|option| option.name == "knn")
      .collect::<Vec<_>>();
    if knn_matches.len() > 1 {
      return Err(ParseError::new(
        "spregress option knn may only be supplied once",
      ));
    }
    let knn_val = match knn_matches.first() {
      Some(option) => match &option.value {
        UseOptionValue::Number(text) => {
          let Ok(val) = text.parse::<i64>() else {
            return Err(ParseError::new(
              "spregress option knn expects an integer value",
            ));
          };
          if val < 1 {
            return Err(ParseError::new("spregress option knn must be at least 1"));
          }
          val
        }
        _ => {
          return Err(ParseError::new(
            "spregress option knn expects an integer value",
          ));
        }
      },
      None => 5,
    };

    (Some(coord_vars), Some(knn_val), None, None, None)
  } else {
    if options.iter().any(|option| option.name == "knn") {
      return Err(ParseError::new(
        "spregress option knn/coord can only be used with coord() option",
      ));
    }

    let weights_matches = options
      .iter()
      .filter(|option| option.name == "weights")
      .collect::<Vec<_>>();
    if weights_matches.len() > 1 {
      return Err(ParseError::new(
        "spregress option weights may only be supplied once",
      ));
    }
    let weights_path = match &weights_matches[0].value {
      UseOptionValue::String(path) => path.clone(),
      _ => {
        return Err(ParseError::new("spregress option weights expects a path"));
      }
    };

    let id_matches = options
      .iter()
      .filter(|option| option.name == "id")
      .collect::<Vec<_>>();
    if id_matches.is_empty() {
      return Err(ParseError::new(
        "spregress option id() is required when weights() is specified",
      ));
    }
    if id_matches.len() > 1 {
      return Err(ParseError::new(
        "spregress option id may only be supplied once",
      ));
    }
    let id_var = match &id_matches[0].value {
      UseOptionValue::Identifiers(values) => {
        if values.len() != 1 {
          return Err(ParseError::new("spregress option id expects one value"));
        }
        values[0].clone()
      }
      _ => {
        return Err(ParseError::new("spregress option id expects a value"));
      }
    };

    let contiguity_matches = options
      .iter()
      .filter(|option| option.name == "contiguity")
      .collect::<Vec<_>>();
    if contiguity_matches.len() > 1 {
      return Err(ParseError::new(
        "spregress option contiguity may only be supplied once",
      ));
    }
    let contiguity_val = match contiguity_matches.first() {
      Some(option) => match &option.value {
        UseOptionValue::Identifiers(values) => {
          if values.len() != 1 {
            return Err(ParseError::new(
              "spregress option contiguity expects one value",
            ));
          }
          match values[0].as_str() {
            "queen" => SpregressContiguity::Queen,
            "rook" => SpregressContiguity::Rook,
            _ => {
              return Err(ParseError::new(
                "spregress option contiguity must be 'queen' or 'rook'",
              ));
            }
          }
        }
        _ => {
          return Err(ParseError::new(
            "spregress option contiguity expects a value",
          ));
        }
      },
      None => SpregressContiguity::Queen,
    };

    (
      None,
      None,
      Some(weights_path),
      Some(id_var),
      Some(contiguity_val),
    )
  };

  let robust = options.iter().any(|option| option.name == "robust");
  let outcome = parts.arguments[0].text.clone();
  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();

  Ok(Command::Spregress {
    command: SpregressCommand {
      outcome,
      predictors,
      model_type,
      coord_variables,
      knn,
      weights_file,
      id_variable,
      contiguity,
      robust,
    },
  })
}

fn parse_regularized_linear_command(
  command_name: &str,
  body: &str,
) -> Result<(String, Vec<String>, Vec<UseOption>), ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(format!(
      "{command_name} assignment requires a target before ="
    )));
  }

  let syntax = format!("{command_name} expects syntax: {command_name} linear <y> <xvars>");
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 3
  {
    return Err(ParseError::new(syntax));
  }

  let model_spec = &parts.arguments[0];
  if model_spec.backtick_quoted || !model_spec.text.eq_ignore_ascii_case("linear") {
    return Err(ParseError::new(format!(
      "{command_name} model must be linear"
    )));
  }

  let outcome = parts.arguments[1].text.clone();
  let predictors = parts.arguments[2..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect();

  Ok((outcome, predictors, options))
}

fn extract_alpha_option(command_name: &str, options: &[UseOption]) -> Result<String, ParseError> {
  let alpha_matches = options
    .iter()
    .filter(|option| option.name == "alpha")
    .collect::<Vec<_>>();
  if alpha_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option alpha may only be supplied once"
    )));
  }
  match alpha_matches.first() {
    Some(option) => {
      let num_str = match &option.value {
        UseOptionValue::Number(text) => text.as_str(),
        UseOptionValue::String(text) => text.as_str(),
        _ => {
          return Err(ParseError::new(format!(
            "{command_name} option alpha expects a numeric value"
          )));
        }
      };
      let Ok(val) = num_str.parse::<f64>() else {
        return Err(ParseError::new(format!(
          "{command_name} option alpha expects a numeric value"
        )));
      };
      if val <= 0.0 {
        return Err(ParseError::new(format!(
          "{command_name} option alpha must be positive"
        )));
      }
      Ok(num_str.to_owned())
    }
    None => Ok("1.0".to_owned()),
  }
}

fn parse_lasso_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("lasso", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "alpha" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "lasso unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "lasso option noconstant does not accept a value",
      ));
    }
  }

  let alpha = extract_alpha_option("lasso", &options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Lasso {
    command: LassoCommand {
      outcome,
      predictors,
      alpha,
      include_intercept,
    },
  })
}

fn parse_postlasso_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("postlasso", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "alpha" | "robust" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "postlasso unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "postlasso option {} does not accept a value",
        option.name
      )));
    }
  }

  let alpha = extract_alpha_option("postlasso", &options)?;
  let robust = options.iter().any(|option| option.name == "robust");
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Postlasso {
    command: PostlassoCommand {
      outcome,
      predictors,
      alpha,
      robust,
      include_intercept,
    },
  })
}

fn parse_ridge_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("ridge", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "alpha" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "ridge unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "ridge option noconstant does not accept a value",
      ));
    }
  }

  let alpha = extract_alpha_option("ridge", &options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Ridge {
    command: RidgeCommand {
      outcome,
      predictors,
      alpha,
      include_intercept,
    },
  })
}

fn parse_elasticnet_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("elasticnet", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "alpha" | "l1_ratio" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "elasticnet unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "elasticnet option noconstant does not accept a value",
      ));
    }
  }

  let alpha = extract_alpha_option("elasticnet", &options)?;

  let l1_matches = options
    .iter()
    .filter(|option| option.name == "l1_ratio")
    .collect::<Vec<_>>();
  if l1_matches.len() > 1 {
    return Err(ParseError::new(
      "elasticnet option l1_ratio may only be supplied once",
    ));
  }
  let l1_ratio = match l1_matches.first() {
    Some(option) => {
      let num_str = match &option.value {
        UseOptionValue::Number(text) => text.as_str(),
        UseOptionValue::Numbers(values) => {
          if values.len() != 1 {
            return Err(ParseError::new(
              "elasticnet option l1_ratio expects one value",
            ));
          }
          values[0].as_str()
        }
        _ => {
          return Err(ParseError::new(
            "elasticnet option l1_ratio expects a numeric value",
          ));
        }
      };
      let Ok(val) = num_str.parse::<f64>() else {
        return Err(ParseError::new(
          "elasticnet option l1_ratio expects a numeric value",
        ));
      };
      if !(0.0..=1.0).contains(&val) {
        return Err(ParseError::new(
          "elasticnet option l1_ratio must be between 0 and 1 inclusive",
        ));
      }
      num_str.to_owned()
    }
    None => "0.5".to_owned(),
  };

  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Elasticnet {
    command: ElasticnetCommand {
      outcome,
      predictors,
      alpha,
      l1_ratio,
      include_intercept,
    },
  })
}

fn extract_cv_option(command_name: &str, options: &[UseOption]) -> Result<i64, ParseError> {
  let cv_matches = options
    .iter()
    .filter(|option| option.name == "cv")
    .collect::<Vec<_>>();
  if cv_matches.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option cv may only be supplied once"
    )));
  }
  match cv_matches.first() {
    Some(option) => {
      let UseOptionValue::Number(value) = &option.value else {
        return Err(ParseError::new(format!(
          "{command_name} option cv expects an integer value"
        )));
      };
      let parsed = value.parse::<f64>().ok().filter(|val| val.is_finite());
      let Some(parsed) = parsed.filter(|val| val.fract() == 0.0) else {
        return Err(ParseError::new(format!(
          "{command_name} option cv expects an integer value"
        )));
      };
      if parsed < i64::MIN as f64 || parsed > i64::MAX as f64 {
        return Err(ParseError::new(format!(
          "{command_name} option cv expects an integer value"
        )));
      }
      let parsed = parsed as i64;
      if parsed < 2 {
        return Err(ParseError::new(format!(
          "{command_name} option cv must be at least 2"
        )));
      }
      Ok(parsed)
    }
    None => Ok(5),
  }
}

fn extract_cvelasticnet_l1_ratio(options: &[UseOption]) -> Result<CvelasticnetL1Ratio, ParseError> {
  let l1_matches = options
    .iter()
    .filter(|option| option.name == "l1_ratio")
    .collect::<Vec<_>>();
  if l1_matches.len() > 1 {
    return Err(ParseError::new(
      "cvelasticnet option l1_ratio may only be supplied once",
    ));
  }
  match l1_matches.first() {
    Some(option) => match &option.value {
      UseOptionValue::Number(text) => {
        let Ok(val) = text.parse::<f64>() else {
          return Err(ParseError::new(
            "cvelasticnet option l1_ratio expects a numeric value or list of numeric values",
          ));
        };
        if !(0.0..=1.0).contains(&val) {
          return Err(ParseError::new(
            "cvelasticnet option l1_ratio values must be between 0 and 1 inclusive",
          ));
        }
        Ok(CvelasticnetL1Ratio::Single(text.clone()))
      }
      UseOptionValue::Numbers(values) => {
        if values.is_empty() {
          return Err(ParseError::new(
            "cvelasticnet option l1_ratio cannot be empty",
          ));
        }
        for item in values {
          let Ok(val) = item.parse::<f64>() else {
            return Err(ParseError::new(
              "cvelasticnet option l1_ratio values must be numeric",
            ));
          };
          if !(0.0..=1.0).contains(&val) {
            return Err(ParseError::new(
              "cvelasticnet option l1_ratio values must be between 0 and 1 inclusive",
            ));
          }
        }
        Ok(CvelasticnetL1Ratio::Multiple(values.clone()))
      }
      _ => Err(ParseError::new(
        "cvelasticnet option l1_ratio expects a numeric value or list of numeric values",
      )),
    },
    None => Ok(CvelasticnetL1Ratio::Multiple(vec![
      "0.1".to_owned(),
      "0.5".to_owned(),
      "0.7".to_owned(),
      "0.9".to_owned(),
      "0.95".to_owned(),
      "0.99".to_owned(),
      "1.0".to_owned(),
    ])),
  }
}

fn parse_cvlasso_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("cvlasso", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "cv" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "cvlasso unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "cvlasso option noconstant does not accept a value",
      ));
    }
  }

  let cv = extract_cv_option("cvlasso", &options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Cvlasso {
    command: CvlassoCommand {
      outcome,
      predictors,
      cv,
      include_intercept,
    },
  })
}

fn parse_cvridge_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("cvridge", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "cv" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "cvridge unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "cvridge option noconstant does not accept a value",
      ));
    }
  }

  let cv = extract_cv_option("cvridge", &options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Cvridge {
    command: CvridgeCommand {
      outcome,
      predictors,
      cv,
      include_intercept,
    },
  })
}

fn parse_cvelasticnet_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("cvelasticnet", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "cv" | "l1_ratio" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "cvelasticnet unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "cvelasticnet option noconstant does not accept a value",
      ));
    }
  }

  let cv = extract_cv_option("cvelasticnet", &options)?;
  let l1_ratio = extract_cvelasticnet_l1_ratio(&options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Cvelasticnet {
    command: CvelasticnetCommand {
      outcome,
      predictors,
      cv,
      l1_ratio,
      include_intercept,
    },
  })
}

fn extract_n_iter_option(options: &[UseOption]) -> Result<i64, ParseError> {
  let matches = options
    .iter()
    .filter(|option| option.name == "n_iter")
    .collect::<Vec<_>>();
  if matches.len() > 1 {
    return Err(ParseError::new(
      "bayes option n_iter may only be supplied once",
    ));
  }
  match matches.first() {
    Some(option) => {
      let UseOptionValue::Number(value) = &option.value else {
        return Err(ParseError::new(
          "bayes option n_iter expects an integer value",
        ));
      };
      let parsed = value.parse::<f64>().ok().filter(|val| val.is_finite());
      let Some(parsed) = parsed.filter(|val| val.fract() == 0.0) else {
        return Err(ParseError::new(
          "bayes option n_iter expects an integer value",
        ));
      };
      if parsed < i64::MIN as f64 || parsed > i64::MAX as f64 {
        return Err(ParseError::new(
          "bayes option n_iter expects an integer value",
        ));
      }
      let parsed = parsed as i64;
      if parsed < 1 {
        return Err(ParseError::new("bayes option n_iter must be at least 1"));
      }
      Ok(parsed)
    }
    None => Ok(300),
  }
}

fn extract_tol_option(options: &[UseOption]) -> Result<String, ParseError> {
  let matches = options
    .iter()
    .filter(|option| option.name == "tol")
    .collect::<Vec<_>>();
  if matches.len() > 1 {
    return Err(ParseError::new(
      "bayes option tol may only be supplied once",
    ));
  }
  match matches.first() {
    Some(option) => {
      let UseOptionValue::Number(value) = &option.value else {
        return Err(ParseError::new("bayes option tol expects a numeric value"));
      };
      let Some(parsed) = value.parse::<f64>().ok().filter(|val| val.is_finite()) else {
        return Err(ParseError::new("bayes option tol expects a numeric value"));
      };
      if parsed <= 0.0 {
        return Err(ParseError::new("bayes option tol must be positive"));
      }
      Ok(value.clone())
    }
    None => Ok("0.001".to_string()),
  }
}

fn parse_bayes_command(body: &str) -> Result<Command, ParseError> {
  let (outcome, predictors, options) = parse_regularized_linear_command("bayes", body)?;

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "n_iter" | "tol" | "noconstant"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "bayes unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noconstant" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "bayes option noconstant does not accept a value",
      ));
    }
  }

  let n_iter = extract_n_iter_option(&options)?;
  let tol = extract_tol_option(&options)?;
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Bayes {
    command: BayesCommand {
      outcome,
      predictors,
      n_iter,
      tol,
      include_intercept,
    },
  })
}

fn parse_predict_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "predict assignment requires a target before =",
    ));
  }

  let syntax = "predict expects syntax: predict <newvar>";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let argument_body = argument_body.trim_matches(is_command_whitespace);
  let simple_parts = parse_simple_body(argument_body, false)?;
  if simple_parts.has_condition
    || simple_parts.has_assignment
    || simple_parts.missing_condition_expression
    || simple_parts.arguments.len() != 1
  {
    return Err(ParseError::new(syntax));
  }

  let target_variable = simple_parts
    .arguments
    .into_iter()
    .next()
    .expect("argument count verified")
    .text;

  let options = match option_body {
    Some(options_str) => parse_use_options(options_str)?,
    None => Vec::new(),
  };

  if options.iter().any(|o| o.name == "equation") {
    return sureg::prediction(target_variable, options);
  }
  parse_predict_options(target_variable, options)
}

fn parse_predict_options(
  target_variable: String,
  options: Vec<UseOption>,
) -> Result<Command, ParseError> {
  // With a category selector, stdp and xb se use the same joint covariance.
  if options.len() == 2
    && options
      .iter()
      .any(|o| o.name == "stdp" && o.value == UseOptionValue::Flag)
    && let Some(code) = options.iter().find(|o| o.name == "outcome")
  {
    return Ok(Command::Predict {
      command: PredictCommand {
        target_variable,
        kind: PredictKind::MultinomialXbStandardError(parse_category_code(
          &code.value,
          "predict outcome()",
        )?),
        count_cutoff_variable: None,
        interval: false,
        level: "95.0".into(),
        std: false,
        saving: None,
      },
    });
  }
  for (name, kind) in [
    ("stdp", PredictKind::LinearIndexStandardError),
    ("positive", PredictKind::HurdlePositiveMean),
  ] {
    if options.iter().any(|o| o.name == name) {
      if options.len() != 1 || options[0].value != UseOptionValue::Flag {
        return Err(ParseError::new(format!(
          "predict {name} takes no value or other options"
        )));
      }
      return Ok(Command::Predict {
        command: PredictCommand {
          target_variable,
          kind,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".into(),
          std: false,
          saving: None,
        },
      });
    }
  }
  let mut unsupported = options
    .iter()
    .filter(|opt| {
      !matches!(
        opt.name.as_str(),
        "xb"
          | "xbu"
          | "u"
          | "e"
          | "theta"
          | "residuals"
          | "pearson"
          | "deviance"
          | "pr"
          | "prcond"
          | "firststage"
          | "class"
          | "n"
          | "mu"
          | "mean"
          | "median"
          | "mills"
          | "ycond"
          | "yexpected"
          | "expcond"
          | "expall"
          | "sigma"
          | "hazjump"
          | "martingale"
          | "hazard"
          | "cumhaz"
          | "survival"
          | "kpsurvival"
          | "pmf"
          | "cdf"
          | "outcome"
          | "spatial_lag"
          | "posterior_predictive"
          | "interval"
          | "level"
          | "std"
          | "se"
          | "saving"
      )
    })
    .map(|opt| opt.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "predict unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(
      option.name.as_str(),
      "xb"
        | "xbu"
        | "u"
        | "e"
        | "theta"
        | "residuals"
        | "pearson"
        | "deviance"
        | "pr"
        | "prcond"
        | "firststage"
        | "class"
        | "n"
        | "mu"
        | "mean"
        | "median"
        | "mills"
        | "ycond"
        | "yexpected"
        | "expcond"
        | "expall"
        | "sigma"
        | "hazjump"
        | "martingale"
        | "hazard"
        | "cumhaz"
        | "survival"
        | "kpsurvival"
        | "spatial_lag"
        | "posterior_predictive"
        | "interval"
        | "std"
        | "se"
    ) && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "predict option {} does not accept a value",
        option.name
      )));
    }
  }

  if options.iter().filter(|o| o.name == "median").count() > 1 {
    return Err(ParseError::new(
      "predict option median may only be supplied once",
    ));
  }
  for flag in ["expcond", "expall", "sigma"] {
    if options.iter().filter(|o| o.name == flag).count() > 1 {
      return Err(ParseError::new(format!(
        "predict option {flag} may only be supplied once"
      )));
    }
  }
  for name in ["prcond", "firststage", "hazjump", "martingale", "mu"] {
    if options.iter().filter(|opt| opt.name == name).count() > 1 {
      return Err(ParseError::new(format!(
        "predict option {name} may only be supplied once"
      )));
    }
  }
  let mut kinds_present = Vec::new();
  for opt in &options {
    if matches!(
      opt.name.as_str(),
      "xb"
        | "xbu"
        | "u"
        | "e"
        | "theta"
        | "residuals"
        | "pearson"
        | "deviance"
        | "pr"
        | "prcond"
        | "firststage"
        | "class"
        | "n"
        | "mu"
        | "mean"
        | "median"
        | "mills"
        | "ycond"
        | "yexpected"
        | "expcond"
        | "expall"
        | "sigma"
        | "hazjump"
        | "martingale"
        | "hazard"
        | "cumhaz"
        | "survival"
        | "kpsurvival"
        | "pmf"
        | "cdf"
        | "spatial_lag"
        | "posterior_predictive"
    ) && !kinds_present.contains(&opt.name.as_str())
    {
      kinds_present.push(opt.name.as_str());
    }
  }
  if kinds_present.len() > 1 {
    return Err(ParseError::new(if kinds_present.contains(&"martingale") {
      "predict martingale cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"hazjump") {
      "predict hazjump cannot be combined with another prediction kind"
    } else if kinds_present
      .iter()
      .any(|k| matches!(*k, "hazard" | "cumhaz" | "survival" | "kpsurvival"))
    {
      "predict hazard, cumhaz, survival and kpsurvival cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"theta") || kinds_present.contains(&"e") {
      "predict cannot combine theta or e with another prediction kind"
    } else if kinds_present.contains(&"xbu") || kinds_present.contains(&"u") {
      "predict cannot combine xbu or u with another prediction kind"
    } else if kinds_present.contains(&"pmf") || kinds_present.contains(&"cdf") {
      "predict pmf()/cdf() cannot be combined with another prediction kind"
    } else if kinds_present.iter().any(|k| {
      matches!(
        *k,
        "mills" | "ycond" | "yexpected" | "expcond" | "expall" | "sigma"
      )
    }) {
      "predict mills, ycond, yexpected, expcond, expall and sigma cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"median") {
      "predict option median cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"mean") {
      "predict option mean cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"mu") {
      "predict option mu cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"n") {
      "predict option n cannot be combined with another prediction kind"
    } else if kinds_present.contains(&"pearson") || kinds_present.contains(&"deviance") {
      "predict count residual options cannot be combined with another prediction kind"
    } else {
      "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined"
    }));
  }

  let probability_options: Vec<_> = options
    .iter()
    .filter(|o| matches!(o.name.as_str(), "pmf" | "cdf"))
    .collect();
  let se_options: Vec<_> = options.iter().filter(|o| o.name == "se").collect();
  if se_options.len() > 1 {
    return Err(ParseError::new(
      "predict option se may only be supplied once",
    ));
  }
  let (mut probability_kind, count_cutoff_variable) = match probability_options.as_slice() {
    [] => (None, None),
    [option] => match &option.value {
      UseOptionValue::Number(value) => {
        let k = value
          .parse::<usize>()
          .ok()
          .filter(|&k| k <= MAX_COUNT_POINT_CUTOFF)
          .ok_or_else(|| {
            ParseError::new(format!(
              "predict pmf()/cdf() requires an integer from 0 to {MAX_COUNT_POINT_CUTOFF} or a cutoff variable"
            ))
          })?;
        (
          Some(if option.name == "pmf" {
            PredictKind::CountPmf(k)
          } else {
            PredictKind::CountCdf(k)
          }),
          None,
        )
      }
      UseOptionValue::Identifiers(values) if values.len() == 1 => (
        Some(if option.name == "pmf" {
          PredictKind::CountPmfVariable
        } else {
          PredictKind::CountCdfVariable
        }),
        Some(values[0].clone()),
      ),
      _ => {
        return Err(ParseError::new(format!(
          "predict pmf()/cdf() requires an integer from 0 to {MAX_COUNT_POINT_CUTOFF} or a cutoff variable"
        )));
      }
    },
    _ => {
      return Err(ParseError::new(
        "predict pmf()/cdf() may only be supplied once",
      ));
    }
  };
  if !se_options.is_empty() {
    probability_kind = Some(match probability_kind {
      Some(PredictKind::CountPmf(count)) => PredictKind::CountPmfStandardError(count),
      Some(PredictKind::CountPmfVariable) => PredictKind::CountPmfVariableStandardError,
      Some(PredictKind::CountCdf(count)) => PredictKind::CountCdfStandardError(count),
      Some(PredictKind::CountCdfVariable) => PredictKind::CountCdfVariableStandardError,
      _ if options.iter().any(|option| option.name == "pr") => PredictKind::PrStandardError,
      _ if options.iter().any(|option| option.name == "prcond") => {
        PredictKind::IvConditionalPrStandardError
      }
      _ if kinds_present.contains(&"mu") => PredictKind::FittedCountMeanStandardError,
      _ if kinds_present.contains(&"xb") => PredictKind::LinearIndexStandardError,
      _ if kinds_present.contains(&"cumhaz") => PredictKind::CoxCumulativeHazardStandardError,
      _ if kinds_present.contains(&"survival") => PredictKind::CoxSurvivalStandardError,
      _ if kinds_present.contains(&"kpsurvival") => PredictKind::CoxKpSurvivalStandardError,
      _ => return Err(ParseError::new("predict option se requires pmf() or cdf()")),
    });
  }
  let mut kind = if let Some(kind) = probability_kind {
    kind
  } else if options.iter().any(|opt| opt.name == "xbu") {
    PredictKind::FixedEffectsResponse
  } else if options.iter().any(|opt| opt.name == "u") {
    PredictKind::FixedEffect
  } else if options.iter().any(|opt| opt.name == "e") {
    PredictKind::IdiosyncraticResidual
  } else if options.iter().any(|opt| opt.name == "theta") {
    PredictKind::RandomEffectsTheta
  } else if options.iter().any(|opt| opt.name == "residuals") {
    PredictKind::Residuals
  } else if options.iter().any(|opt| opt.name == "pearson") {
    PredictKind::PearsonResiduals
  } else if options.iter().any(|opt| opt.name == "deviance") {
    PredictKind::DevianceResiduals
  } else if options.iter().any(|opt| opt.name == "prcond") {
    PredictKind::IvConditionalPr
  } else if options.iter().any(|opt| opt.name == "firststage") {
    PredictKind::IvFirstStage
  } else if options.iter().any(|opt| opt.name == "pr") {
    PredictKind::Pr
  } else if options.iter().any(|opt| opt.name == "class") {
    PredictKind::MaximumScoreClass
  } else if options.iter().any(|opt| opt.name == "hazard") {
    PredictKind::Hazard
  } else if options.iter().any(|opt| opt.name == "hazjump") {
    PredictKind::CoxHazardJump
  } else if options.iter().any(|o| o.name == "martingale") {
    PredictKind::CoxMartingale
  } else if options.iter().any(|opt| opt.name == "cumhaz") {
    PredictKind::CumulativeHazard
  } else if options.iter().any(|opt| opt.name == "survival") {
    PredictKind::Survival
  } else if options.iter().any(|opt| opt.name == "kpsurvival") {
    PredictKind::KpSurvival
  } else if options.iter().any(|opt| opt.name == "median") {
    PredictKind::CensoredMedian
  } else if options.iter().any(|opt| opt.name == "mean") {
    PredictKind::TobitMean
  } else if options.iter().any(|opt| opt.name == "mills") {
    PredictKind::SelectionMills
  } else if options.iter().any(|opt| opt.name == "ycond") {
    PredictKind::SelectionConditionalMean
  } else if options.iter().any(|opt| opt.name == "yexpected") {
    PredictKind::SelectionObservedContribution
  } else if options.iter().any(|opt| opt.name == "expcond") {
    PredictKind::SelectionExpConditional
  } else if options.iter().any(|opt| opt.name == "expall") {
    PredictKind::SelectionExpAll
  } else if options.iter().any(|opt| opt.name == "sigma") {
    PredictKind::SelectionSigma
  } else if options.iter().any(|opt| opt.name == "n") {
    PredictKind::MeanCount
  } else if options.iter().any(|opt| opt.name == "mu") {
    PredictKind::FittedCountMean
  } else if options.iter().any(|opt| opt.name == "spatial_lag") {
    PredictKind::SpatialLag
  } else if options.iter().any(|opt| opt.name == "posterior_predictive") {
    PredictKind::PosteriorPredictive
  } else {
    PredictKind::Xb
  };

  let outcomes = options
    .iter()
    .filter(|o| o.name == "outcome")
    .collect::<Vec<_>>();
  match outcomes.as_slice() {
    [] => {}
    [option] => {
      let category = parse_category_code(&option.value, "predict outcome()")?;
      kind = match kind {
        PredictKind::Pr => PredictKind::MultinomialPr(category),
        PredictKind::PrStandardError => PredictKind::MultinomialPrStandardError(category),
        PredictKind::LinearIndexStandardError => PredictKind::MultinomialXbStandardError(category),
        PredictKind::Xb if kinds_present.contains(&"xb") => PredictKind::MultinomialXb(category),
        _ => {
          return Err(ParseError::new(
            "predict outcome() requires explicit pr or xb; use after mlogit",
          ));
        }
      };
    }
    _ => {
      return Err(ParseError::new(
        "predict outcome() may only be supplied once",
      ));
    }
  }
  let interval = options.iter().any(|opt| opt.name == "interval");
  if !outcomes.is_empty()
    && kinds_present.contains(&"pr")
    && (interval || !se_options.is_empty())
    && ["pr", "interval"]
      .iter()
      .any(|name| options.iter().filter(|o| o.name == *name).count() > 1)
  {
    return Err(ParseError::new(
      "predict pr and interval may only be supplied once",
    ));
  }
  if (interval || !se_options.is_empty()) && kinds_present.contains(&"xb") {
    if options.iter().filter(|o| o.name == "xb").count() > 1
      || options.iter().filter(|o| o.name == "interval").count() > 1
    {
      return Err(ParseError::new(
        "predict xb and interval may only be supplied once",
      ));
    }
    if interval && !se_options.is_empty() {
      return Err(ParseError::new(
        "predict xb intervals cannot be combined with se",
      ));
    }
  }
  if (interval || !se_options.is_empty())
    && kinds_present
      .iter()
      .any(|k| matches!(*k, "cumhaz" | "survival" | "kpsurvival"))
    && ["cumhaz", "survival", "kpsurvival", "interval"]
      .iter()
      .any(|name| options.iter().filter(|o| o.name == *name).count() > 1)
  {
    return Err(ParseError::new(
      "predict baseline options may only be supplied once",
    ));
  }

  let level_options = options
    .iter()
    .filter(|opt| opt.name == "level")
    .collect::<Vec<_>>();
  if level_options.len() > 1 {
    return Err(ParseError::new(
      "predict option level may only be supplied once",
    ));
  }
  let level_opt = level_options.into_iter().next();
  let (level_str, level_supplied) = match level_opt {
    Some(opt) => match &opt.value {
      UseOptionValue::Flag => {
        return Err(ParseError::new(
          "predict option level expects a numeric value",
        ));
      }
      UseOptionValue::Number(num) => (num.clone(), true),
      _ => {
        return Err(ParseError::new(
          "predict option level expects a numeric value",
        ));
      }
    },
    None => ("95.0".to_string(), false),
  };

  let saving_options = options
    .iter()
    .filter(|opt| opt.name == "saving")
    .collect::<Vec<_>>();
  if saving_options.len() > 1 {
    return Err(ParseError::new(
      "predict option saving may only be supplied once",
    ));
  }
  let saving_opt = saving_options.into_iter().next();
  let saving = match saving_opt {
    Some(opt) => match &opt.value {
      UseOptionValue::Flag => {
        return Err(ParseError::new("predict option saving expects a path"));
      }
      UseOptionValue::String(path) => Some(path.clone()),
      _ => return Err(ParseError::new("predict option saving expects a path")),
    },
    None => None,
  };

  if level_supplied && !interval {
    return Err(ParseError::new("predict option level requires interval"));
  }
  if level_supplied {
    let parsed_level = level_str
      .parse::<f64>()
      .map_err(|_| ParseError::new("predict option level expects a numeric value"))?;
    if !parsed_level.is_finite() || parsed_level <= 0.0 || parsed_level >= 100.0 {
      return Err(ParseError::new(
        "predict option level must be between 0 and 100",
      ));
    }
  }

  let count_probability_kind = matches!(
    kind,
    PredictKind::CountPmf(_)
      | PredictKind::CountCdf(_)
      | PredictKind::CountPmfVariable
      | PredictKind::CountCdfVariable
  );
  let count_mean_kind = matches!(kind, PredictKind::MeanCount | PredictKind::FittedCountMean);
  if interval && kind == PredictKind::FittedCountMeanStandardError {
    return Err(ParseError::new(
      "predict mu interval cannot be combined with se",
    ));
  }
  let count_probability_se = matches!(
    kind,
    PredictKind::CountPmfStandardError(_)
      | PredictKind::CountCdfStandardError(_)
      | PredictKind::CountPmfVariableStandardError
      | PredictKind::CountCdfVariableStandardError
  );
  let binary_probability_se = matches!(
    kind,
    PredictKind::PrStandardError
      | PredictKind::IvConditionalPrStandardError
      | PredictKind::MultinomialPrStandardError(_)
  );
  if interval
    && matches!(
      kind,
      PredictKind::CoxCumulativeHazardStandardError
        | PredictKind::CoxSurvivalStandardError
        | PredictKind::CoxKpSurvivalStandardError
    )
  {
    return Err(ParseError::new(
      "predict baseline intervals cannot be combined with se",
    ));
  }
  if interval && count_probability_se {
    return Err(ParseError::new(
      "predict count probability intervals cannot be combined with se",
    ));
  }
  if interval && binary_probability_se {
    return Err(ParseError::new(
      "predict binary probability intervals cannot be combined with se",
    ));
  }
  if interval
    && kind != PredictKind::PosteriorPredictive
    && !count_probability_kind
    && !count_mean_kind
    && !(kind == PredictKind::Xb && kinds_present.contains(&"xb"))
    && !matches!(
      kind,
      PredictKind::Pr
        | PredictKind::MultinomialPr(_)
        | PredictKind::MultinomialXb(_)
        | PredictKind::IvConditionalPr
        | PredictKind::CumulativeHazard
        | PredictKind::Survival
        | PredictKind::KpSurvival
    )
  {
    return Err(ParseError::new(
      "predict interval options require posterior_predictive, n, pr, pmf() or cdf()",
    ));
  }

  let std = options.iter().any(|opt| opt.name == "std");

  if (std || saving.is_some()) && kind != PredictKind::PosteriorPredictive {
    return Err(ParseError::new(
      "predict std and saving options require posterior_predictive",
    ));
  }

  if saving.is_some() && (std || interval) {
    return Err(ParseError::new(
      "predict saving option cannot be combined with std or interval options",
    ));
  }

  Ok(Command::Predict {
    command: PredictCommand {
      target_variable,
      kind,
      count_cutoff_variable,
      interval,
      level: level_str,
      std,
      saving,
    },
  })
}

fn parse_bayes_prefix_command(command: &str, depth: usize) -> Result<Command, ParseError> {
  let Some(colon_index) = first_unquoted_colon(command) else {
    return Err(ParseError::new(
      "bayes prefix expects syntax: bayes [, options]: command",
    ));
  };

  let before = command[..colon_index].trim_matches(is_command_whitespace);
  let after = command[colon_index + 1..].trim_matches(is_command_whitespace);

  let (draws, burnin, chains, thin, seed, priors) = if before.eq_ignore_ascii_case("bayes") {
    (None, None, None, None, None, Vec::new())
  } else {
    if !before.to_ascii_lowercase().starts_with("bayes") {
      return Err(ParseError::new("invalid bayes prefix"));
    }
    let options_part = before[5..].trim_matches(is_command_whitespace);
    if !options_part.starts_with(',') {
      return Err(ParseError::new(
        "bayes prefix options must start with a comma",
      ));
    }

    let parsed_options = parse_use_options(options_part[1..].trim_matches(is_command_whitespace))?;

    let mut draws = None;
    let mut burnin = None;
    let mut chains = None;
    let mut thin = None;
    let mut seed = None;
    let mut priors = Vec::new();

    for option in parsed_options {
      match option.name.as_str() {
        "draws" => parse_bayes_numeric_option(&mut draws, &option.value, "draws")?,
        "burnin" | "tune" => parse_bayes_numeric_option(&mut burnin, &option.value, "burnin")?,
        "chains" => parse_bayes_numeric_option(&mut chains, &option.value, "chains")?,
        "thin" => parse_bayes_numeric_option(&mut thin, &option.value, "thin")?,
        "seed" | "rseed" => parse_bayes_numeric_option(&mut seed, &option.value, "seed")?,
        "prior" => match option.value {
          UseOptionValue::Prior(var, dist) => {
            priors.push((var, dist));
          }
          _ => {
            return Err(ParseError::new("prior expects (variable, distribution)"));
          }
        },
        other => {
          return Err(ParseError::new(format!(
            "unsupported bayes option: {other}"
          )));
        }
      }
    }

    (draws, burnin, chains, thin, seed, priors)
  };

  if after.is_empty() {
    return Err(ParseError::new("bayes expects a command after :"));
  }

  let inner_command = parse_command_with_depth(after, depth + 1)?;
  match &inner_command {
    Command::Regress { .. } | Command::Logit { .. } => {}
    Command::Sureg { command } => {
      if command.corr
        || command.isure
        || command.equations.len() != 2
        || command.equations.iter().any(|eq| eq.predictors.len() != 1)
      {
        return Err(ParseError::new(
          "bayes: sureg expects (y1 x1) (y2 x2) without corr or isure",
        ));
      }
    }
    _ => {
      return Err(ParseError::new(
        "bayes prefix only supports regress, logit and sureg commands",
      ));
    }
  }

  Ok(Command::BayesPrefix {
    command: BayesPrefixCommand {
      command: Box::new(inner_command),
      draws,
      burnin,
      chains,
      thin,
      seed,
      priors,
    },
  })
}

fn parse_bayes_numeric_option(
  slot: &mut Option<i64>,
  value: &UseOptionValue,
  name: &str,
) -> Result<(), ParseError> {
  if slot.is_some() {
    return Err(ParseError::new(format!("duplicate bayes option: {name}")));
  }
  let text = match value {
    UseOptionValue::Number(v) | UseOptionValue::String(v) if v.parse::<f64>().is_ok() => v,
    _ => return Err(ParseError::new(format!("{name} must be a numeric value"))),
  };
  *slot =
    Some(exact_option_integer(text).ok_or_else(|| {
      ParseError::new(format!("{name} must be an integer in signed 64-bit range"))
    })?);
  Ok(())
}

fn parse_ivregress_command(body: &str) -> Result<Command, ParseError> {
  let syntax =
    "ivregress expects syntax: ivregress 2sls|gmm <y> [exog_vars], endog(<vars>) iv(<vars>)";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let estimator = match (
    parts.arguments[0].backtick_quoted,
    parts.arguments[0].text.to_ascii_lowercase().as_str(),
  ) {
    (false, "2sls") => IvEstimator::TwoStageLeastSquares,
    (false, "gmm") => IvEstimator::GeneralizedMethodOfMoments,
    _ => return Err(ParseError::new("ivregress estimator must be 2sls or gmm")),
  };

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "endog" | "iv" | "robust" | "cluster" | "noconstant"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "ivregress unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "ivregress option {} does not accept a value",
        option.name
      )));
    }
  }

  let Some(endogenous) =
    parse_identifier_option("ivregress", &options, "endog")?.filter(|values| !values.is_empty())
  else {
    return Err(ParseError::new(
      "ivregress option endog expects at least one variable",
    ));
  };

  let instrument_values = parse_identifier_option("ivregress", &options, "iv")?;
  let Some(instruments) = instrument_values.filter(|values| !values.is_empty()) else {
    return Err(ParseError::new(
      "ivregress option iv expects at least one variable",
    ));
  };

  let cluster_values = parse_identifier_option("ivregress", &options, "cluster")?;
  if cluster_values
    .as_ref()
    .is_some_and(|values| values.len() != 1)
  {
    return Err(ParseError::new(
      "ivregress option cluster expects one variable",
    ));
  }
  let cluster_variable = cluster_values.and_then(|mut values| values.pop());
  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new(
      "ivregress cannot combine robust and cluster",
    ));
  }

  let outcome = parts.arguments[1].text.clone();
  let exogenous = parts.arguments[2..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect::<Vec<_>>();
  if exogenous
    .iter()
    .any(|variable| endogenous.iter().any(|endogenous| endogenous == variable))
  {
    return Err(ParseError::new(
      "ivregress endog variable must not appear in exogenous variables",
    ));
  }

  Ok(Command::IvRegress {
    command: IvRegressCommand {
      outcome,
      exogenous,
      endogenous,
      instruments,
      robust,
      cluster_variable,
      include_intercept: !options.iter().any(|option| option.name == "noconstant"),
      estimator,
    },
  })
}

fn parse_xtreg_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "xtreg expects syntax: xtreg <y> <xvars>, fe|re|mle|ht|be";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "fe"
          | "be"
          | "re"
          | "mle"
          | "ht"
          | "robust"
          | "cluster"
          | "id"
          | "time"
          | "vcmethod"
          | "correlated"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "xtreg unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(
      option.name.as_str(),
      "fe" | "re" | "mle" | "ht" | "be" | "robust"
    ) && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "xtreg option {} does not accept a value",
        option.name
      )));
    }
  }

  let cluster_values = parse_identifier_option("xtreg", &options, "cluster")?;
  if cluster_values
    .as_ref()
    .is_some_and(|values| values.len() != 1)
  {
    return Err(ParseError::new("xtreg option cluster expects one variable"));
  }
  let cluster_variable = cluster_values.and_then(|mut values| values.pop());
  let single_key = |name: &str| -> Result<Option<String>, ParseError> {
    let values = parse_identifier_option("xtreg", &options, name)?;
    if values.as_ref().is_some_and(|values| values.len() != 1) {
      return Err(ParseError::new(format!(
        "xtreg option {name} expects one variable"
      )));
    }
    Ok(values.and_then(|mut values| values.pop()))
  };
  let id_variable = single_key("id")?;
  let time_variable = single_key("time")?;
  if id_variable.is_some() != time_variable.is_some() {
    return Err(ParseError::new("xtreg requires id() and time() together"));
  }
  if id_variable.is_some() && id_variable == time_variable {
    return Err(ParseError::new("xtreg id() and time() must be distinct"));
  }

  let be_count = options.iter().filter(|option| option.name == "be").count();
  if be_count > 1 {
    return Err(ParseError::new("xtreg option be may only be supplied once"));
  }
  let has_be = be_count == 1;
  let has_fe = options.iter().any(|option| option.name == "fe");
  let has_re = options.iter().any(|option| option.name == "re");
  let has_mle = options.iter().any(|option| option.name == "mle");
  let has_ht = options.iter().any(|option| option.name == "ht");
  if options.iter().filter(|option| option.name == "ht").count() > 1 {
    return Err(ParseError::new("xtreg option ht may only be supplied once"));
  }
  let vc_method = single_key("vcmethod")?;
  if vc_method.is_some() && !has_re {
    return Err(ParseError::new(
      "xtreg vcmethod() requires re, not fe or mle",
    ));
  }
  let equal_group = match vc_method.as_deref() {
    None | Some("swamy_arora") => false,
    Some("equal_group_between") => true,
    _ => {
      return Err(ParseError::new(
        "xtreg vcmethod expects swamy_arora or equal_group_between",
      ));
    }
  };
  if equal_group
    && options
      .iter()
      .any(|o| matches!(o.name.as_str(), "robust" | "cluster"))
  {
    return Err(ParseError::new(
      "xtreg vcmethod(equal_group_between) supports model-based covariance only; omit robust/cluster",
    ));
  }
  if [has_fe, has_re, has_mle, has_ht, has_be]
    .into_iter()
    .filter(|selected| *selected)
    .count()
    != 1
  {
    return Err(ParseError::new(
      "xtreg requires exactly one of fe, re, mle, ht or be",
    ));
  }
  if has_be && cluster_variable.is_some() {
    return Err(ParseError::new(
      "xtreg be supports classical or robust HC1 inference on unit means",
    ));
  }

  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("xtreg cannot combine robust and cluster"));
  }
  if has_ht && (robust || cluster_variable.is_some()) {
    return Err(ParseError::new("xtreg ht supports model-based covariance"));
  }
  let correlated_predictors = parse_identifier_option("xtreg", &options, "correlated")?;
  if correlated_predictors.is_some() && !has_ht {
    return Err(ParseError::new("xtreg correlated() requires ht"));
  }
  let correlated_predictors = correlated_predictors.unwrap_or_default();
  let mut seen = std::collections::BTreeSet::new();
  for predictor in &correlated_predictors {
    if !seen.insert(predictor)
      || !parts.arguments[1..]
        .iter()
        .any(|term| &term.text == predictor)
    {
      return Err(ParseError::new(
        "xtreg correlated() requires distinct predictors in the model",
      ));
    }
  }

  Ok(Command::XtReg {
    command: XtRegCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|argument| argument.text.clone())
        .collect(),
      estimator: if has_be {
        XtRegEstimator::BetweenEffects
      } else if has_fe {
        XtRegEstimator::FixedEffects
      } else if has_ht {
        XtRegEstimator::HausmanTaylor
      } else if has_mle {
        XtRegEstimator::RandomEffectsMl
      } else if equal_group {
        XtRegEstimator::RandomEffectsEqualGroupBetween
      } else {
        XtRegEstimator::RandomEffects
      },
      robust,
      cluster_variable,
      id_variable,
      time_variable,
      correlated_predictors,
    },
  })
}

fn xtabond_integer_option(
  options: &[UseOption],
  name: &str,
  minimum: i64,
) -> Result<Option<i64>, ParseError> {
  let matching = options
    .iter()
    .filter(|option| option.name == name)
    .collect::<Vec<_>>();
  if matching.len() > 1 {
    return Err(ParseError::new(format!(
      "xtabond option {name} may only be supplied once"
    )));
  }
  let Some(option) = matching.first() else {
    return Ok(None);
  };

  let UseOptionValue::Number(value) = &option.value else {
    return Err(ParseError::new(format!(
      "xtabond option {name} expects an integer value"
    )));
  };
  let parsed = value.parse::<f64>().ok().filter(|value| value.is_finite());
  let Some(parsed) = parsed.filter(|value| value.fract() == 0.0) else {
    return Err(ParseError::new(format!(
      "xtabond option {name} expects an integer value"
    )));
  };
  if parsed < i64::MIN as f64 || parsed > i64::MAX as f64 {
    return Err(ParseError::new(format!(
      "xtabond option {name} expects an integer value"
    )));
  }
  let parsed = parsed as i64;
  if parsed < minimum {
    return Err(ParseError::new(format!(
      "xtabond option {name} must be at least {minimum}"
    )));
  }
  Ok(Some(parsed))
}

fn xtabond_predictor_option(options: &[UseOption], name: &str) -> Result<Vec<String>, ParseError> {
  let Some(values) = parse_identifier_option("xtabond", options, name)? else {
    return Ok(Vec::new());
  };
  let mut seen = std::collections::BTreeSet::new();
  for value in &values {
    if !seen.insert(value) {
      return Err(ParseError::new(format!(
        "xtabond option {name} contains duplicate predictor: {value}"
      )));
    }
  }
  Ok(values)
}

fn parse_xtabond_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "xtabond expects syntax: xtabond <y> [xvars] [, robust lags(#) instlag(#)]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.is_empty()
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "robust"
          | "lags"
          | "instlag"
          | "id"
          | "time"
          | "maxlag"
          | "collapse"
          | "twostep"
          | "timeeffects"
          | "system"
          | "predetermined"
          | "endogenous"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "xtabond unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for name in ["timeeffects", "system"] {
    if options.iter().filter(|option| option.name == name).count() > 1 {
      return Err(ParseError::new(format!(
        "xtabond option {name} may only be supplied once"
      )));
    }
  }

  for option in &options {
    if matches!(
      option.name.as_str(),
      "robust" | "collapse" | "twostep" | "timeeffects" | "system"
    ) && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "xtabond option {} does not accept a value",
        option.name
      )));
    }
  }

  let lag_depth = xtabond_integer_option(&options, "lags", 1)?.unwrap_or(1);
  let instrument_lag_start = xtabond_integer_option(&options, "instlag", 2)?.unwrap_or(2);
  if instrument_lag_start <= lag_depth {
    return Err(ParseError::new(
      "xtabond option instlag must be greater than option lags",
    ));
  }
  let instrument_lag_end = xtabond_integer_option(&options, "maxlag", 1)?;
  if instrument_lag_end.is_some_and(|value| value < instrument_lag_start) {
    return Err(ParseError::new(
      "xtabond option maxlag must be at least option instlag",
    ));
  }

  let single_key = |name: &str| -> Result<Option<String>, ParseError> {
    let values = parse_identifier_option("xtabond", &options, name)?;
    if values.as_ref().is_some_and(|values| values.len() != 1) {
      return Err(ParseError::new(format!(
        "xtabond option {name} expects one variable"
      )));
    }
    Ok(values.and_then(|mut values| values.pop()))
  };
  let id_variable = single_key("id")?;
  let time_variable = single_key("time")?;
  if id_variable.is_some() && id_variable == time_variable {
    return Err(ParseError::new("xtabond id() and time() must be distinct"));
  }

  let predictors = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect::<Vec<_>>();
  let predetermined_predictors = xtabond_predictor_option(&options, "predetermined")?;
  let endogenous_predictors = xtabond_predictor_option(&options, "endogenous")?;
  for (kind, typed_predictors) in [
    ("predetermined", &predetermined_predictors),
    ("endogenous", &endogenous_predictors),
  ] {
    for predictor in typed_predictors {
      if !predictors.contains(predictor) {
        return Err(ParseError::new(format!(
          "xtabond {kind} predictor is not in the RHS: {predictor}"
        )));
      }
    }
  }
  for predictor in &predetermined_predictors {
    if endogenous_predictors.contains(predictor) {
      return Err(ParseError::new(format!(
        "xtabond predictor appears in both predetermined() and endogenous(): {predictor}"
      )));
    }
  }

  Ok(Command::XtAbond {
    command: XtAbondCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors,
      robust: options.iter().any(|option| option.name == "robust"),
      lag_depth,
      instrument_lag_start,
      id_variable,
      time_variable,
      instrument_lag_end,
      collapse: options.iter().any(|option| option.name == "collapse"),
      two_step: options.iter().any(|option| option.name == "twostep"),
      time_effects: options.iter().any(|option| option.name == "timeeffects"),
      system: options.iter().any(|option| option.name == "system"),
      predetermined_predictors,
      endogenous_predictors,
    },
  })
}

fn parse_xtlogit_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "xtlogit assignment requires a target before =",
    ));
  }

  let syntax = "xtlogit expects syntax: xtlogit <y> <xvars>, fe [robust]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 2
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "fe" | "robust"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "xtlogit unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "fe" | "robust") && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(format!(
        "xtlogit option {} does not accept a value",
        option.name
      )));
    }
  }

  let has_fe = options.iter().any(|option| option.name == "fe");
  if !has_fe {
    return Err(ParseError::new("xtlogit requires option fe"));
  }

  let robust = options.iter().any(|option| option.name == "robust");

  Ok(Command::XtLogit {
    command: XtLogitCommand {
      outcome: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|argument| argument.text.clone())
        .collect(),
      robust,
    },
  })
}

fn parse_mkspline_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "mkspline expects stub = variable, cubic knots(values)";
  let comma = first_unquoted_comma(body).ok_or_else(|| ParseError::new(syntax))?;
  let terms = tokenize_use_options(&body[..comma])?;
  let [stub, equal, source] = terms.as_slice() else {
    return Err(ParseError::new(syntax));
  };
  if !matches!(stub.kind, UseTokenKind::Identifier { quoted: false })
    || !MksplineCommand::valid_stub(&stub.text)
    || equal.kind != UseTokenKind::Symbol
    || equal.text != "="
    || !matches!(source.kind, UseTokenKind::Identifier { .. })
    || source.text.is_empty()
  {
    return Err(ParseError::new(syntax));
  }
  let mut cubic = false;
  let mut knots = None;
  let mut options = tokenize_use_options(&body[comma + 1..])?;
  for token in &mut options {
    // Exponents may tokenize as a number followed by an identifier.
    // Fold only option names, preserving the numeric spelling on the wire.
    if token.text.eq_ignore_ascii_case("cubic") || token.text.eq_ignore_ascii_case("knots") {
      token.text.make_ascii_lowercase();
    }
  }
  for option in parse_use_option_tokens(options)? {
    match (option.name.as_str(), option.value) {
      ("cubic", UseOptionValue::Flag) if !cubic => cubic = true,
      ("knots", UseOptionValue::Numbers(values)) if knots.is_none() => knots = Some(values),
      _ => return Err(ParseError::new(syntax)),
    }
  }
  let values = knots
    .filter(|_| cubic)
    .ok_or_else(|| ParseError::new(syntax))?;
  let command = MksplineCommand {
    stub: stub.text.clone(),
    source: source.text.clone(),
    knots: values,
  };
  command.basis().map_err(ParseError::new)?;
  Ok(Command::Mkspline { command })
}

fn parse_lowess_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "lowess assignment requires a target before =",
    ));
  }

  let syntax = "lowess expects syntax: lowess <y> <x>, gen(<newvar>) [bandwidth=<0,1>]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() != 2
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "gen" | "bandwidth" | "tiebounds"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "lowess unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let gen_matches = options
    .iter()
    .filter(|option| option.name == "gen")
    .collect::<Vec<_>>();
  if gen_matches.len() > 1 {
    return Err(ParseError::new(
      "lowess option gen may only be supplied once",
    ));
  }
  let target_variable = match gen_matches.first() {
    None => return Err(ParseError::new("lowess option gen expects one variable")),
    Some(option) => match &option.value {
      UseOptionValue::Identifiers(vars) => {
        if vars.len() != 1 {
          return Err(ParseError::new("lowess option gen expects one variable"));
        }
        vars[0].clone()
      }
      _ => return Err(ParseError::new("lowess option gen expects variables")),
    },
  };

  let bandwidth_matches = options
    .iter()
    .filter(|option| option.name == "bandwidth")
    .collect::<Vec<_>>();
  if bandwidth_matches.len() > 1 {
    return Err(ParseError::new(
      "lowess option bandwidth may only be supplied once",
    ));
  }
  let bandwidth = match bandwidth_matches.first() {
    Some(option) => {
      let num_str = match &option.value {
        UseOptionValue::Number(text) => text.as_str(),
        UseOptionValue::String(text) => text.as_str(),
        UseOptionValue::Identifiers(vars) => {
          if vars.len() != 1 {
            return Err(ParseError::new("lowess option bandwidth expects one value"));
          }
          vars[0].as_str()
        }
        _ => {
          return Err(ParseError::new(
            "lowess option bandwidth expects a numeric value",
          ));
        }
      };
      let Ok(val) = num_str.parse::<f64>() else {
        return Err(ParseError::new(
          "lowess option bandwidth expects a numeric value",
        ));
      };
      if !val.is_finite() || val <= 0.0 || val >= 1.0 {
        return Err(ParseError::new(
          "lowess option bandwidth must be between 0 and 1",
        ));
      }
      num_str.to_string()
    }
    None => (2.0f64 / 3.0f64).to_string(),
  };

  let mut tie_bounds = None;
  for option in options.iter().filter(|o| o.name == "tiebounds") {
    if tie_bounds.is_some() {
      return Err(ParseError::new(
        "lowess option tiebounds may only be supplied once",
      ));
    }
    let message = "lowess expects tiebounds(lower upper) with two new variable names";
    let UseOptionValue::Identifiers(names) = &option.value else {
      return Err(ParseError::new(message));
    };
    let [lower, upper] = names.as_slice() else {
      return Err(ParseError::new(message));
    };
    if lower.eq_ignore_ascii_case(upper)
      || names
        .iter()
        .any(|v| v.eq_ignore_ascii_case(&target_variable))
    {
      return Err(ParseError::new("lowess output names must be distinct"));
    }
    tie_bounds = Some([lower.clone(), upper.clone()]);
  }

  Ok(Command::Lowess {
    command: LowessCommand {
      tie_bounds,
      outcome: parts.arguments[0].text.clone(),
      predictor: parts.arguments[1].text.clone(),
      target_variable,
      bandwidth,
    },
  })
}

fn parse_did_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new("did assignment requires a target before ="));
  }

  let syntax = "did expects syntax: did <y> [controls], treat(<var>) post(<var>)";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.is_empty()
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "treat" | "post" | "robust" | "cluster"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "did unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "robust" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new("did option robust does not accept a value"));
    }
  }

  let parse_var_option = |opt_name: &str| -> Result<String, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == opt_name)
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(format!(
        "did option {opt_name} may only be supplied once"
      )));
    }
    let Some(option) = matches.first() else {
      return Err(ParseError::new(format!(
        "did option {opt_name} expects one variable"
      )));
    };
    match &option.value {
      UseOptionValue::Identifiers(vars) => {
        if vars.len() != 1 {
          return Err(ParseError::new(format!(
            "did option {opt_name} expects one variable"
          )));
        }
        Ok(vars[0].clone())
      }
      _ => Err(ParseError::new(format!(
        "did option {opt_name} expects variables"
      ))),
    }
  };

  let treatment_variable = parse_var_option("treat")?;
  let post_variable = parse_var_option("post")?;

  if treatment_variable == post_variable {
    return Err(ParseError::new(
      "did treatment and post variables must be distinct",
    ));
  }

  let outcome = parts.arguments[0].text.clone();
  let controls = parts.arguments[1..]
    .iter()
    .map(|arg| arg.text.clone())
    .collect::<Vec<_>>();

  if treatment_variable == outcome || post_variable == outcome {
    return Err(ParseError::new(
      "did treatment and post variables must differ from outcome",
    ));
  }

  if controls.contains(&treatment_variable) || controls.contains(&post_variable) {
    return Err(ParseError::new(
      "did treatment and post variables must not appear in controls",
    ));
  }

  let robust = options.iter().any(|option| option.name == "robust");

  let cluster_variable = options
    .iter()
    .any(|o| o.name == "cluster")
    .then(|| parse_var_option("cluster"))
    .transpose()?;
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new("did cannot combine robust and cluster"));
  }
  Ok(Command::Did {
    command: DidCommand {
      outcome,
      controls,
      treatment_variable,
      post_variable,
      robust,
      cluster_variable,
    },
  })
}

// Avoid rounding a seed through binary64. Decimal and scientific integer
// spellings retain the same meaning as a plain integer.
fn exact_option_integer(text: &str) -> Option<i64> {
  let (raw, exponent) = match text.split_once(['e', 'E']) {
    Some((raw, e)) => (raw, e.parse::<i32>().ok()?),
    None => (text, 0),
  };
  let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
  let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
  let digits = format!("{whole}{fraction}");
  if digits.is_empty() || !digits.bytes().all(|v| v.is_ascii_digit()) {
    return None;
  }
  let digits = digits.trim_start_matches('0');
  if digits.is_empty() {
    return Some(0);
  }
  let mut power = exponent.checked_sub(i32::try_from(fraction.len()).ok()?)?;
  let significant = digits.trim_end_matches('0');
  power = power.checked_add(i32::try_from(digits.len() - significant.len()).ok()?)?;
  if !(0..=18).contains(&power) {
    return None;
  }
  let sign = if raw.starts_with('-') { "-" } else { "" };
  format!("{sign}{significant}")
    .parse::<i64>()
    .ok()?
    .checked_mul(10i64.pow(power as u32))
}

fn parse_drdid_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(
      "drdid assignment requires a target before =",
    ));
  }

  let syntax = "drdid expects syntax: drdid <y> [covariates], treat(<var>) post(<var>) [method(or|ipw|aipw) robust bootstrap(<n>) seed(<n>)]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.is_empty()
  {
    return Err(ParseError::new(syntax));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "treat" | "post" | "method" | "robust" | "bootstrap" | "seed"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "drdid unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "robust" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "drdid option robust does not accept a value",
      ));
    }
  }

  let parse_var_option = |opt_name: &str| -> Result<String, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == opt_name)
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(format!(
        "drdid option {opt_name} may only be supplied once"
      )));
    }
    let Some(option) = matches.first() else {
      return Err(ParseError::new(format!(
        "drdid option {opt_name} expects one variable"
      )));
    };
    match &option.value {
      UseOptionValue::Identifiers(vars) => {
        if vars.len() != 1 {
          return Err(ParseError::new(format!(
            "drdid option {opt_name} expects one variable"
          )));
        }
        Ok(vars[0].clone())
      }
      _ => Err(ParseError::new(format!(
        "drdid option {opt_name} expects variables"
      ))),
    }
  };

  let treatment_variable = parse_var_option("treat")?;
  let post_variable = parse_var_option("post")?;

  if treatment_variable == post_variable {
    return Err(ParseError::new(
      "drdid treatment and post variables must be distinct",
    ));
  }

  let outcome = parts.arguments[0].text.clone();
  let covariates = parts.arguments[1..]
    .iter()
    .map(|arg| arg.text.clone())
    .collect::<Vec<_>>();

  if treatment_variable == outcome || post_variable == outcome {
    return Err(ParseError::new(
      "drdid treatment and post variables must differ from outcome",
    ));
  }

  if covariates.contains(&treatment_variable) || covariates.contains(&post_variable) {
    return Err(ParseError::new(
      "drdid treatment and post variables must not appear in covariates",
    ));
  }

  let method_matches = options
    .iter()
    .filter(|option| option.name == "method")
    .collect::<Vec<_>>();
  if method_matches.len() > 1 {
    return Err(ParseError::new(
      "drdid option method may only be supplied once",
    ));
  }
  let method = match method_matches.first() {
    None => DrDidMethod::Aipw,
    Some(option) => {
      let raw_val = match &option.value {
        UseOptionValue::Identifiers(vars) => {
          if vars.len() != 1 {
            return Err(ParseError::new("drdid option method expects one value"));
          }
          vars[0].as_str()
        }
        UseOptionValue::String(s) => s.as_str(),
        _ => {
          return Err(ParseError::new("drdid option method expects a value"));
        }
      };
      match raw_val {
        "or" => DrDidMethod::Or,
        "ipw" => DrDidMethod::Ipw,
        "aipw" => DrDidMethod::Aipw,
        _ => {
          return Err(ParseError::new(
            "drdid option method must be one of: or, ipw, aipw",
          ));
        }
      }
    }
  };

  let parse_int_option = |opt_name: &str, minimum: i64| -> Result<Option<i64>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == opt_name)
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(format!(
        "drdid option {opt_name} may only be supplied once"
      )));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    let UseOptionValue::Number(value) = &option.value else {
      return Err(ParseError::new(format!(
        "drdid option {opt_name} expects an integer value"
      )));
    };
    let parsed = exact_option_integer(value).ok_or_else(|| {
      ParseError::new(format!("drdid option {opt_name} expects an integer value"))
    })?;
    if parsed < minimum {
      return Err(ParseError::new(format!(
        "drdid option {opt_name} must be at least {minimum}"
      )));
    }
    Ok(Some(parsed))
  };

  let bootstrap = parse_int_option("bootstrap", 1)?;
  let seed = parse_int_option("seed", 0)?;

  if seed.is_some() && bootstrap.is_none() {
    return Err(ParseError::new(
      "drdid option seed requires option bootstrap",
    ));
  }

  let robust = options.iter().any(|option| option.name == "robust");

  Ok(Command::DrDid {
    command: DrDidCommand {
      outcome,
      covariates,
      treatment_variable,
      post_variable,
      method,
      robust,
      bootstrap,
      seed,
    },
  })
}

fn parse_dml_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new("dml assignment requires a target before ="));
  }

  let syntax = "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.len() < 3
  {
    return Err(ParseError::new(syntax));
  }

  if parts.arguments[0].backtick_quoted || !parts.arguments[0].text.eq_ignore_ascii_case("linear") {
    return Err(ParseError::new("dml model must be linear"));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "treat" | "folds" | "alpha" | "robust" | "seed" | "noconstant"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "dml unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "dml option {} does not accept a value",
        option.name
      )));
    }
  }

  let treat_matches = options
    .iter()
    .filter(|option| option.name == "treat")
    .collect::<Vec<_>>();
  if treat_matches.len() > 1 {
    return Err(ParseError::new(
      "dml option treat may only be supplied once",
    ));
  }
  let Some(treat_option) = treat_matches.first() else {
    return Err(ParseError::new("dml option treat expects one variable"));
  };
  let treatment_variable = match &treat_option.value {
    UseOptionValue::Identifiers(vars) => {
      if vars.len() != 1 {
        return Err(ParseError::new("dml option treat expects one variable"));
      }
      vars[0].clone()
    }
    _ => {
      return Err(ParseError::new("dml option treat expects variables"));
    }
  };

  let outcome = parts.arguments[1].text.clone();
  let controls = parts.arguments[2..]
    .iter()
    .map(|arg| arg.text.clone())
    .collect::<Vec<_>>();

  if treatment_variable == outcome {
    return Err(ParseError::new(
      "dml treatment variable must differ from outcome",
    ));
  }

  if controls.contains(&treatment_variable) {
    return Err(ParseError::new(
      "dml treatment variable must not appear in controls",
    ));
  }

  let parse_int_option = |opt_name: &str, minimum: i64| -> Result<Option<i64>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == opt_name)
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(format!(
        "dml option {opt_name} may only be supplied once"
      )));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    let UseOptionValue::Number(value) = &option.value else {
      return Err(ParseError::new(format!(
        "dml option {opt_name} expects an integer value"
      )));
    };
    let parsed = exact_option_integer(value)
      .ok_or_else(|| ParseError::new(format!("dml option {opt_name} expects an integer value")))?;
    if parsed < minimum {
      return Err(ParseError::new(format!(
        "dml option {opt_name} must be at least {minimum}"
      )));
    }
    Ok(Some(parsed))
  };

  let folds = parse_int_option("folds", 2)?.unwrap_or(5);
  let alpha = extract_alpha_option("dml", &options)?;
  let seed = parse_int_option("seed", 0)?;

  let robust = options.iter().any(|option| option.name == "robust");
  let include_intercept = !options.iter().any(|option| option.name == "noconstant");

  Ok(Command::Dml {
    command: DmlCommand {
      outcome,
      controls,
      treatment_variable,
      folds,
      alpha,
      robust,
      seed,
      include_intercept,
    },
  })
}

fn parse_eivlogit_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "eivlogit expects syntax: eivlogit y w, uniform01 ratio(r) [robust]";
  let Some(comma) = first_top_level_comma(body) else {
    return Err(ParseError::new(syntax));
  };
  let parts = parse_simple_body(&body[..comma], false)?;
  let [y, w] = parts.arguments.as_slice() else {
    return Err(ParseError::new(syntax));
  };
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || y.text.is_empty()
    || w.text.is_empty()
    || y.text == w.text
  {
    return Err(ParseError::new(syntax));
  }
  let mut uniform = false;
  let mut robust = false;
  let mut ratio = None;
  // Options contain only flags and a number. Preserve variable case.
  for option in parse_use_options(&body[comma + 1..].to_ascii_lowercase())? {
    match (option.name.as_str(), option.value) {
      ("uniform01", UseOptionValue::Flag) if !uniform => uniform = true,
      ("robust", UseOptionValue::Flag) if !robust => robust = true,
      ("ratio", UseOptionValue::Number(value)) if ratio.is_none() => {
        if EivLogitCommand::parse_ratio(&value).is_none() {
          return Err(ParseError::new(
            "eivlogit ratio must be zero or in [0.000001,100]",
          ));
        }
        ratio = Some(value);
      }
      _ => {
        return Err(ParseError::new(format!(
          "eivlogit invalid or repeated option: {}",
          option.name
        )));
      }
    }
  }
  let (true, Some(ratio)) = (uniform, ratio) else {
    return Err(ParseError::new(syntax));
  };
  Ok(Command::EivLogit {
    command: EivLogitCommand {
      outcome: y.text.clone(),
      proxy: w.text.clone(),
      ratio,
      robust,
    },
  })
}

fn parse_single_endogenous_command(name: &str, body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_start();
  if trimmed.starts_with("==") {
    return Err(ParseError::new("unsupported token in command: =="));
  }
  if trimmed.starts_with('=') {
    return Err(ParseError::new(format!(
      "{name} assignment requires a target before ="
    )));
  }

  let syntax = if name == "ivprobit" {
    "ivprobit expects syntax: ivprobit <y> [exog_vars], endog(<var>) iv(<var>)"
  } else {
    "cfregress expects syntax: cfregress <y> [exog_vars], endog(<var>) iv(<vars>)"
  };
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(argument_body, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
    || parts.arguments.is_empty()
  {
    return Err(ParseError::new(syntax));
  }

  let mut options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  if name == "ivprobit" {
    for option in &mut options {
      option.name.make_ascii_lowercase();
    }
  }
  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "endog" | "iv" | "robust" | "cluster" | "noconstant"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{name} unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if matches!(option.name.as_str(), "robust" | "noconstant")
      && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "{name} option {} does not accept a value",
        option.name
      )));
    }
  }

  let endog_values = parse_identifier_option(name, &options, "endog")?;
  let Some(endog_values) = endog_values.filter(|values| values.len() == 1) else {
    return Err(ParseError::new(format!(
      "{name} option endog expects one variable"
    )));
  };
  let endogenous = endog_values
    .into_iter()
    .next()
    .expect("endog option arity checked before extracting the variable");

  let instrument_values = parse_identifier_option(name, &options, "iv")?;
  let Some(instruments) = instrument_values.filter(|values| !values.is_empty()) else {
    return Err(ParseError::new(format!(
      "{name} option iv expects at least one variable"
    )));
  };

  let cluster_values = parse_identifier_option(name, &options, "cluster")?;
  if cluster_values
    .as_ref()
    .is_some_and(|values| values.len() != 1)
  {
    return Err(ParseError::new(format!(
      "{name} option cluster expects one variable"
    )));
  }
  let cluster_variable = cluster_values.and_then(|mut values| values.pop());
  let robust = options.iter().any(|option| option.name == "robust");
  if robust && cluster_variable.is_some() {
    return Err(ParseError::new(format!(
      "{name} cannot combine robust and cluster"
    )));
  }

  let outcome = parts.arguments[0].text.clone();
  let exogenous = parts.arguments[1..]
    .iter()
    .map(|argument| argument.text.clone())
    .collect::<Vec<_>>();
  if exogenous.iter().any(|variable| variable == &endogenous) {
    return Err(ParseError::new(format!(
      "{name} endog variable must not appear in exogenous variables"
    )));
  }

  if name == "ivprobit" {
    if instruments.len() != 1 {
      return Err(ParseError::new(
        "ivprobit requires exactly one excluded instrument",
      ));
    }
    for flag in ["robust", "noconstant"] {
      if options.iter().filter(|opt| opt.name == flag).count() > 1 {
        return Err(ParseError::new(format!(
          "ivprobit option {flag} may only be supplied once"
        )));
      }
    }
  }
  let command = CfRegressCommand {
    outcome,
    exogenous,
    endogenous,
    instruments,
    robust,
    cluster_variable,
    include_intercept: !options.iter().any(|option| option.name == "noconstant"),
  };
  Ok(if name == "ivprobit" {
    Command::IvProbit { command }
  } else {
    Command::CfRegress { command }
  })
}

fn parse_hettest_options(body: &str) -> Result<(bool, HetMethod), ParseError> {
  let mut rhs = false;
  let mut method = HetMethod::Normal;
  if let Some(index) = first_top_level_comma(body) {
    let options = parse_use_options(&body[index + 1..])?;
    if options.is_empty() {
      return Err(ParseError::new("hettest expects an option after the comma"));
    }
    for option in options {
      if option.value != UseOptionValue::Flag {
        return Err(ParseError::new("hettest accepts only bare flags"));
      }
      match option.name.as_str() {
        "rhs" if !rhs => rhs = true,
        "iid" if method == HetMethod::Normal => method = HetMethod::Iid,
        "fstat" if method == HetMethod::Normal => method = HetMethod::Fstat,
        _ => {
          return Err(ParseError::new(
            "hettest accepts rhs and at most one of iid or fstat, each once",
          ));
        }
      }
    }
  }
  Ok((rhs, method))
}

fn parse_estat_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "estat expects syntax: estat <residuals|ovtest|vif|condition|hettest|ar|firststage|overid|hausman|endogenous|margins|overdispersion|classification|countprob|countgof|gof|did|drdid|dml|bayes|spatial|report>";
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "estat assignment requires a target before =",
    ));
  }
  if parts.has_assignment {
    return Err(ParseError::new(
      "estat assignment requires an expression after =",
    ));
  }
  if parts.has_condition || parts.arguments.len() != 1 {
    return Err(ParseError::new(syntax));
  }

  let argument = &parts.arguments[0];
  let normalized_subcommand = argument.text.to_ascii_lowercase();
  if !argument.backtick_quoted && normalized_subcommand == "gmmcompare" {
    let syntax = || ParseError::new("estat gmmcompare expects estat gmmcompare [, into(TABLE)]");
    let table_name = first_unquoted_comma(body)
      .map(|comma| {
        let option = body[comma + 1..].trim();
        let (keyword, rest) = option.split_once('(').ok_or_else(syntax)?;
        if !keyword.eq_ignore_ascii_case("into") {
          return Err(syntax());
        }
        let name = rest.strip_suffix(')').ok_or_else(syntax)?;
        tabdat_domain::validate_table_identifier(name).map_err(ParseError::new)?;
        Ok(name.to_owned())
      })
      .transpose()?;
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::GmmCompare { table_name },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "phtest" {
    return stcox::ph_test(body);
  }
  if !argument.backtick_quoted && normalized_subcommand == "hettest" {
    let (rhs, method) = parse_hettest_options(body)?;
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::HetTest { rhs, method },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "classification" {
    let cutoff = match first_unquoted_comma(body) {
      None => "0.5".to_owned(),
      Some(index) => {
        let tokens = tokenize_use_options(&body[index + 1..])?;
        match tokens.as_slice() {
          [
            UseToken {
              kind: UseTokenKind::Identifier { quoted: false },
              text: name,
              ..
            },
            UseToken {
              kind: UseTokenKind::Symbol,
              text: open,
              ..
            },
            UseToken {
              kind: UseTokenKind::Number,
              text: value,
              ..
            },
            UseToken {
              kind: UseTokenKind::Symbol,
              text: close,
              ..
            },
          ] if name == "cutoff" && open == "(" && close == ")" => value
            .parse::<f64>()
            .ok()
            .filter(|cutoff| cutoff.is_finite() && (0.0..=1.0).contains(cutoff))
            .map(|_| value.clone())
            .ok_or_else(|| {
              ParseError::new("estat classification cutoff must be a finite number from 0 to 1")
            })?,
          _ => {
            return Err(ParseError::new(
              "estat classification supports only cutoff(#), a finite number from 0 to 1",
            ));
          }
        }
      }
    };
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::BinaryClassification { cutoff },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "countprob" {
    let options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    let tail_from = match options.as_slice() {
      [] => 10,
      [
        UseOption {
          name,
          value: UseOptionValue::Number(value),
        },
      ] if name == "max" => value
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=100).contains(n))
        .ok_or_else(|| ParseError::new("estat countprob max must be an integer from 1 to 100"))?,
      _ => {
        return Err(ParseError::new(
          "estat countprob supports only max(10), an integer from 1 to 100",
        ));
      }
    };
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::CountProbabilities { tail_from },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "countgof" {
    let options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    let tail_from = match options.as_slice() {
      [] => 10,
      [
        UseOption {
          name,
          value: UseOptionValue::Number(value),
        },
      ] if name == "max" => value
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=10).contains(n))
        .ok_or_else(|| ParseError::new("estat countgof max must be an integer from 1 to 10"))?,
      _ => {
        return Err(ParseError::new(
          "estat countgof supports only max(10), an integer from 1 to 10",
        ));
      }
    };
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::CountGoodnessOfFit { tail_from },
      },
    });
  }
  if !argument.backtick_quoted
    && normalized_subcommand == "gof"
    && let Some(comma) = first_unquoted_comma(body)
  {
    let tokens = tokenize_use_options(&body[comma + 1..])?;
    match tokens.as_slice() {
      [
        UseToken {
          kind: UseTokenKind::Identifier { quoted: false },
          text: name,
          ..
        },
        UseToken {
          kind: UseTokenKind::Symbol,
          text: open,
          ..
        },
        UseToken {
          kind: UseTokenKind::Number,
          text: value,
          ..
        },
        UseToken {
          kind: UseTokenKind::Symbol,
          text: close,
          ..
        },
      ] if name == "group" && open == "(" && close == ")" => {
        let group_count = value
          .parse::<usize>()
          .ok()
          .filter(|n| (3..=20).contains(n))
          .ok_or_else(|| ParseError::new("estat gof group must be an integer from 3 to 20"))?;
        return Ok(Command::Estat {
          command: EstatCommand {
            subcommand: EstatSubcommand::BinaryGoodnessOfFit { group_count },
          },
        });
      }
      _ => {
        return Err(ParseError::new(
          "estat gof supports only group(#), an integer from 3 to 20",
        ));
      }
    }
  }
  if !argument.backtick_quoted && normalized_subcommand == "ar" {
    let mut options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    let subset = if let Some(index) = options.iter().position(|o| o.name == "subset") {
      let UseOptionValue::Identifiers(names) = options.remove(index).value else {
        return Err(ParseError::new(
          "estat ar subset() expects endogenous variable names",
        ));
      };
      if names.is_empty()
        || names
          .iter()
          .collect::<std::collections::BTreeSet<_>>()
          .len()
          != names.len()
        || options
          .iter()
          .any(|o| matches!(o.name.as_str(), "subset" | "coefficient"))
      {
        return Err(ParseError::new(
          "estat ar accepts one subset() of distinct variables without coefficient()",
        ));
      }
      Some(names)
    } else {
      None
    };
    if options.iter().any(|option| option.name == "ci") {
      if options.iter().filter(|option| option.name == "ci").count() != 1
        || options
          .iter()
          .any(|option| !matches!(option.name.as_str(), "ci" | "level" | "coefficient"))
        || options
          .iter()
          .find(|option| option.name == "ci")
          .unwrap()
          .value
          != UseOptionValue::Flag
        || options
          .iter()
          .filter(|option| option.name == "level")
          .count()
          > 1
        || options
          .iter()
          .filter(|option| option.name == "coefficient")
          .count()
          > 1
      {
        return Err(ParseError::new(
          "estat ar confidence sets expect ci [coefficient(name)] [level(95)], without null() or other options",
        ));
      }
      let level = match options
        .iter()
        .find(|option| option.name == "level")
        .map(|option| &option.value)
      {
        None => "95".to_owned(),
        Some(UseOptionValue::Number(value))
          if value
            .parse::<f64>()
            .is_ok_and(|level| level.is_finite() && level > 0.0 && level < 100.0) =>
        {
          value.clone()
        }
        _ => {
          return Err(ParseError::new(
            "estat ar level must be finite and strictly between 0 and 100",
          ));
        }
      };
      if let Some(names) = subset {
        let [coefficient] = names.as_slice() else {
          return Err(ParseError::new(
            "estat ar subset() ci expects exactly one tested coefficient",
          ));
        };
        return Ok(Command::Estat {
          command: EstatCommand {
            subcommand: EstatSubcommand::SubsetAndersonRubinConfidenceSet {
              coefficient: coefficient.clone(),
              level,
            },
          },
        });
      }
      let coefficient = match options
        .iter()
        .find(|option| option.name == "coefficient")
        .map(|option| &option.value)
      {
        None => None,
        Some(UseOptionValue::Identifiers(values)) if values.len() == 1 => Some(values[0].clone()),
        _ => {
          return Err(ParseError::new(
            "estat ar coefficient() requires one endogenous variable name",
          ));
        }
      };
      return Ok(Command::Estat {
        command: EstatCommand {
          subcommand: match coefficient {
            Some(coefficient) => {
              EstatSubcommand::AndersonRubinProjectedConfidenceSet { coefficient, level }
            }
            None => EstatSubcommand::AndersonRubinConfidenceSet { level },
          },
        },
      });
    }
    let [option] = options.as_slice() else {
      return Err(ParseError::new(
        "estat ar requires null(b1 b2 ...) or ci [level(95)]",
      ));
    };
    if option.name != "null" {
      return Err(ParseError::new("estat ar supports only null(b1 b2 ...)"));
    }
    let null_values = match &option.value {
      UseOptionValue::Number(value) => vec![value.clone()],
      UseOptionValue::Numbers(values) => values.clone(),
      _ => {
        return Err(ParseError::new(
          "estat ar null() requires finite numeric values",
        ));
      }
    };
    if null_values.is_empty()
      || null_values
        .iter()
        .any(|value| !value.parse::<f64>().is_ok_and(|number| number.is_finite()))
    {
      return Err(ParseError::new(
        "estat ar null() requires finite numeric values",
      ));
    }
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: if let Some(coefficients) = subset {
          if coefficients.len() != null_values.len() {
            return Err(ParseError::new(
              "estat ar needs one null value per subset coefficient",
            ));
          }
          EstatSubcommand::SubsetAndersonRubin {
            coefficients,
            null_values,
          }
        } else {
          EstatSubcommand::AndersonRubin { null_values }
        },
      },
    });
  }
  if !argument.backtick_quoted && matches!(normalized_subcommand.as_str(), "report" | "spatial") {
    let options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    return parse_estat_options(&normalized_subcommand, &options);
  }
  if !argument.backtick_quoted && normalized_subcommand == "iia" {
    let syntax = || ParseError::new("estat iia expects: estat iia, exclude(integer)");
    let delimiter = first_unquoted_comma(body).ok_or_else(syntax)?;
    let tokens = tokenize_use_options(&body[delimiter + 1..])?;
    let [name, open, value @ .., close] = tokens.as_slice() else {
      return Err(syntax());
    };
    if name.kind != (UseTokenKind::Identifier { quoted: false })
      || !name.text.eq_ignore_ascii_case("exclude")
      || open.kind != UseTokenKind::Symbol
      || open.text != "("
      || close.kind != UseTokenKind::Symbol
      || close.text != ")"
    {
      return Err(syntax());
    }
    let spelling = match value {
      [number] if number.kind == UseTokenKind::Number => number.text.clone(),
      [sign, number]
        if sign.kind == UseTokenKind::Symbol
          && matches!(sign.text.as_str(), "+" | "-")
          && number.kind == UseTokenKind::Number =>
      {
        format!("{}{}", sign.text, number.text)
      }
      _ => return Err(syntax()),
    };
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::MultinomialIia {
          excluded_category: parse_category_code(
            &UseOptionValue::Number(spelling),
            "estat iia exclude()",
          )?,
        },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "margins" && parts.has_options {
    let options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    let [option] = options.as_slice() else {
      return Err(ParseError::new(
        "estat margins supports only discrete(variable) or factor(variable)",
      ));
    };
    if option.name == "atmeans" {
      if option.value != UseOptionValue::Flag {
        return Err(ParseError::new(
          "estat margins atmeans does not accept a value",
        ));
      }
      return Ok(Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::MarginsAtMeans,
        },
      });
    }
    if !matches!(option.name.as_str(), "discrete" | "factor") {
      return Err(ParseError::new("estat margins does not support options"));
    }
    let variable = match &option.value {
      UseOptionValue::Identifiers(values) if values.len() == 1 => values[0].clone(),
      UseOptionValue::Identifiers(_) => {
        return Err(ParseError::new(format!(
          "estat margins {}() requires exactly one predictor",
          option.name
        )));
      }
      _ => {
        return Err(ParseError::new(format!(
          "estat margins {}() requires one predictor name",
          option.name
        )));
      }
    };
    return Ok(Command::Estat {
      command: EstatCommand {
        subcommand: if option.name == "discrete" {
          EstatSubcommand::DiscreteMargins { variable }
        } else {
          EstatSubcommand::FactorMargins { variable }
        },
      },
    });
  }
  if !argument.backtick_quoted && normalized_subcommand == "overdispersion" && parts.has_options {
    let options = first_unquoted_comma(body)
      .map(|index| parse_use_options(&body[index + 1..]))
      .transpose()?
      .unwrap_or_default();
    if matches!(
      options.as_slice(),
      [option] if option.name == "nb1" && option.value == UseOptionValue::Flag
    ) {
      return Ok(Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::OverdispersionNb1,
        },
      });
    }
  }
  let subcommand = match (normalized_subcommand.as_str(), argument.backtick_quoted) {
    ("residuals", false) => EstatSubcommand::Residuals,
    ("ovtest", false) => EstatSubcommand::Ovtest,
    ("margins", false) => EstatSubcommand::Margins,
    ("proportionalodds", false) => EstatSubcommand::ProportionalOdds,
    ("overdispersion", false) => EstatSubcommand::Overdispersion,
    ("gof", false) => EstatSubcommand::Gof,
    ("did", false) => EstatSubcommand::Did,
    ("drdid", false) => EstatSubcommand::Drdid,
    ("dml", false) => EstatSubcommand::Dml,
    ("bayes", false) => EstatSubcommand::Bayes,
    ("condition", false) => EstatSubcommand::Condition,
    ("vif", false) => EstatSubcommand::Vif,
    ("firststage", false) => EstatSubcommand::FirstStage,
    ("overid", false) => EstatSubcommand::Overid,
    ("abond", false) => EstatSubcommand::DynamicPanelSerialCorrelation,
    ("endogenous", false) => EstatSubcommand::Endogenous,
    ("hausman", false) => EstatSubcommand::Hausman,
    _ => {
      return Err(ParseError::new(
        "estat subcommand must be residuals, ovtest, vif, condition, hettest, ar, firststage, overid, hausman, endogenous, margins, overdispersion, classification, countprob, countgof, gof, did, drdid, dml, bayes, spatial, or report",
      ));
    }
  };
  if parts.has_options {
    return Err(ParseError::new(format!(
      "estat {} does not support options",
      normalized_subcommand
    )));
  }

  Ok(Command::Estat {
    command: EstatCommand { subcommand },
  })
}

fn parse_estat_options(name: &str, options: &[UseOption]) -> Result<Command, ParseError> {
  let context = format!("estat {name}");
  let supported: &[&str] = if name == "report" {
    &["saving", "noopen"]
  } else {
    &["coord", "knn", "weights", "id", "contiguity"]
  };
  let mut unsupported = options
    .iter()
    .map(|option| option.name.as_str())
    .filter(|name| !supported.contains(name))
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{context} unsupported option: {}",
      unsupported.join(", ")
    )));
  }
  let has = |name: &str| options.iter().any(|option| option.name == name);
  let one = |name: &str| -> Result<Option<&UseOptionValue>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == name)
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(format!(
        "{context} option {name} may only be supplied once"
      )));
    }
    Ok(matches.first().map(|option| &option.value))
  };
  let text = |name: &str| -> Result<Option<String>, ParseError> {
    match one(name)? {
      None => Ok(None),
      Some(UseOptionValue::Identifiers(values)) if values.len() == 1 => Ok(Some(values[0].clone())),
      Some(UseOptionValue::String(value)) => Ok(Some(value.clone())),
      Some(UseOptionValue::Identifiers(_)) => Err(ParseError::new(format!(
        "{context} option {name} expects one value"
      ))),
      _ => Err(ParseError::new(format!(
        "{context} option {name} expects a value"
      ))),
    }
  };
  let path = |name: &str| -> Result<Option<String>, ParseError> {
    match one(name)? {
      None => Ok(None),
      Some(UseOptionValue::String(value)) => Ok(Some(value.clone())),
      _ => Err(ParseError::new(format!(
        "{context} option {name} expects a path"
      ))),
    }
  };
  let subcommand = if name == "report" {
    if options
      .iter()
      .any(|option| option.name == "noopen" && option.value != UseOptionValue::Flag)
    {
      return Err(ParseError::new(
        "estat report option noopen does not accept a value",
      ));
    }
    EstatSubcommand::Report {
      saving: path("saving")?,
      open_artifact: !has("noopen"),
    }
  } else if has("coord") {
    if has("weights") {
      return Err(ParseError::new(
        "estat spatial option coord and weights are mutually exclusive",
      ));
    }
    for name in ["id", "contiguity"] {
      if has(name) {
        return Err(ParseError::new(format!(
          "estat spatial option {name} can only be used with weights() option"
        )));
      }
    }
    let Some(UseOptionValue::Identifiers(values)) = one("coord")? else {
      return Err(ParseError::new(
        "estat spatial option coord expects variables",
      ));
    };
    if values.len() != 2 {
      return Err(ParseError::new(
        "estat spatial option coord expects exactly two variables representing latitude and longitude coordinates",
      ));
    }
    let knn = match one("knn")? {
      None => 5,
      Some(UseOptionValue::Number(value)) => value
        .parse::<i64>()
        .map_err(|_| ParseError::new("estat spatial option knn expects an integer value"))?,
      _ => {
        return Err(ParseError::new(
          "estat spatial option knn expects an integer value",
        ));
      }
    };
    if knn < 1 {
      return Err(ParseError::new(
        "estat spatial option knn must be at least 1",
      ));
    }
    EstatSubcommand::SpatialCoordinates {
      latitude: values[0].clone(),
      longitude: values[1].clone(),
      knn,
    }
  } else if has("weights") {
    if has("knn") {
      return Err(ParseError::new(
        "estat spatial option knn/coord can only be used with coord() option",
      ));
    }
    let path = path("weights")?
      .ok_or_else(|| ParseError::new("estat spatial option weights() expects a path"))?;
    let id_variable = text("id")?.ok_or_else(|| {
      ParseError::new("estat spatial option id() is required when weights() is specified")
    })?;
    let contiguity = match text("contiguity")?.as_deref().unwrap_or("queen") {
      "queen" => SpregressContiguity::Queen,
      "rook" => SpregressContiguity::Rook,
      _ => {
        return Err(ParseError::new(
          "estat spatial option contiguity must be 'queen' or 'rook'",
        ));
      }
    };
    EstatSubcommand::SpatialWeights {
      path,
      id_variable,
      contiguity,
    }
  } else {
    return Err(ParseError::new(
      "estat spatial requires either coord() or weights() option",
    ));
  };
  Ok(Command::Estat {
    command: EstatCommand { subcommand },
  })
}

fn parse_lincom_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_matches(is_command_whitespace);
  if trimmed.is_empty() {
    return Err(ParseError::new(
      "lincom command expects a linear combination expression",
    ));
  }

  let (expression_text, hazard_ratio) = match first_unquoted_comma(trimmed) {
    Some(i) if trimmed[i + 1..].trim().eq_ignore_ascii_case("hr") => (&trimmed[..i], true),
    _ => (trimmed, false),
  };
  let tokens = tokenize(expression_text)?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "lincom command expects a linear combination expression",
    ));
  }

  let expression = GenerateExpressionParser::new(tokens).parse()?;
  Ok(Command::Lincom {
    command: LincomCommand {
      expression,
      hazard_ratio,
    },
  })
}

fn parse_test_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_matches(is_command_whitespace);
  if trimmed.is_empty() {
    return Err(ParseError::new(
      "test command expects a list of variables or constraints",
    ));
  }

  let tokens = tokenize(trimmed)?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "test command expects a list of variables or constraints",
    ));
  }

  let has_parens = tokens
    .iter()
    .any(|t| matches!(t.kind, TokenKind::Symbol) && t.text == "(");
  let mut constraints = Vec::new();

  if has_parens {
    let mut groups: Vec<Vec<Token>> = Vec::new();
    let mut current_group: Vec<Token> = Vec::new();
    let mut depth: isize = 0;

    for token in tokens {
      if matches!(token.kind, TokenKind::Symbol) && token.text == "(" {
        if depth == 0 {
          current_group.clear();
        } else {
          current_group.push(token);
        }
        depth += 1;
      } else if matches!(token.kind, TokenKind::Symbol) && token.text == ")" {
        depth -= 1;
        if depth == 0 {
          groups.push(std::mem::take(&mut current_group));
        } else {
          current_group.push(token);
        }
      } else if depth > 0 {
        current_group.push(token);
      } else {
        return Err(ParseError::new(
          "test command: unexpected tokens outside parentheses",
        ));
      }
    }

    if depth != 0 {
      return Err(ParseError::new("test command: mismatched parentheses"));
    }

    for group_tokens in groups {
      if group_tokens.is_empty() {
        return Err(ParseError::new(
          "test command: empty constraint inside parentheses",
        ));
      }
      constraints.push(parse_single_constraint(group_tokens)?);
    }
  } else {
    let equal_indices: Vec<usize> = tokens
      .iter()
      .enumerate()
      .filter(|(_, t)| matches!(t.kind, TokenKind::Symbol) && (t.text == "=" || t.text == "=="))
      .map(|(i, _)| i)
      .collect();

    if !equal_indices.is_empty() {
      if equal_indices.len() > 1 {
        return Err(ParseError::new(
          "test command: multiple '=' in a single constraint (use parentheses for multiple constraints)",
        ));
      }
      let eq_idx = equal_indices[0];
      let lhs_tokens = tokens[..eq_idx].to_vec();
      let rhs_tokens = tokens[eq_idx + 1..].to_vec();
      if lhs_tokens.is_empty() {
        return Err(ParseError::new(
          "test command: missing left-hand side of constraint",
        ));
      }
      if rhs_tokens.is_empty() {
        return Err(ParseError::new(
          "test command: missing right-hand side of constraint",
        ));
      }
      let lhs = GenerateExpressionParser::new(lhs_tokens).parse()?;
      let rhs = GenerateExpressionParser::new(rhs_tokens).parse()?;
      constraints.push(GenerateExpression::Binary {
        left: Box::new(lhs),
        operator: GenerateBinaryOperator::Subtract,
        right: Box::new(rhs),
      });
    } else {
      for token in tokens {
        if !matches!(token.kind, TokenKind::Identifier { .. }) {
          return Err(ParseError::new(format!(
            "test command: expected variable name, got '{}'",
            token.text
          )));
        }
        constraints.push(GenerateExpression::Identifier(token.text));
      }
    }
  }

  Ok(Command::Test {
    command: TestCommand { constraints },
  })
}

fn parse_single_constraint(tokens: Vec<Token>) -> Result<GenerateExpression, ParseError> {
  let equal_indices: Vec<usize> = tokens
    .iter()
    .enumerate()
    .filter(|(_, t)| matches!(t.kind, TokenKind::Symbol) && (t.text == "=" || t.text == "=="))
    .map(|(i, _)| i)
    .collect();

  if !equal_indices.is_empty() {
    if equal_indices.len() > 1 {
      return Err(ParseError::new(
        "test command: multiple '=' in a constraint",
      ));
    }
    let eq_idx = equal_indices[0];
    let lhs_tokens = tokens[..eq_idx].to_vec();
    let rhs_tokens = tokens[eq_idx + 1..].to_vec();
    if lhs_tokens.is_empty() || rhs_tokens.is_empty() {
      return Err(ParseError::new("test command: malformed constraint"));
    }
    let lhs = GenerateExpressionParser::new(lhs_tokens).parse()?;
    let rhs = GenerateExpressionParser::new(rhs_tokens).parse()?;
    Ok(GenerateExpression::Binary {
      left: Box::new(lhs),
      operator: GenerateBinaryOperator::Subtract,
      right: Box::new(rhs),
    })
  } else {
    GenerateExpressionParser::new(tokens).parse()
  }
}

fn parse_histogram_command(body: &str) -> Result<Command, ParseError> {
  let (path_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(path_body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "histogram assignment requires a target before =",
    ));
  }
  if parts.has_assignment && path_body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "histogram assignment requires an expression after =",
    ));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  if parts.has_condition || parts.has_assignment {
    return Err(ParseError::new(
      "histogram does not accept if clauses or assignment syntax",
    ));
  }
  if parts.arguments.len() != 1 {
    return Err(ParseError::new("histogram expects exactly one variable"));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "bins" | "saving" | "noopen" | "density" | "discrete" | "kdensity"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "histogram unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for flag in ["density", "discrete", "kdensity"] {
    if options.iter().filter(|option| option.name == flag).count() > 1 {
      return Err(ParseError::new(format!(
        "histogram option {flag} may only be supplied once"
      )));
    }
  }

  for option in &options {
    if matches!(
      option.name.as_str(),
      "noopen" | "density" | "discrete" | "kdensity"
    ) && option.value != UseOptionValue::Flag
    {
      return Err(ParseError::new(format!(
        "histogram option {} does not accept a value",
        option.name
      )));
    }
  }

  let parse_bins_option = || -> Result<Option<i64>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == "bins")
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(
        "histogram option bins may only be supplied once",
      ));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    let parsed = match &option.value {
      UseOptionValue::Number(value) => {
        let parsed = value.parse::<f64>().ok().filter(|val| val.is_finite());
        let Some(parsed) = parsed.filter(|val| val.fract() == 0.0) else {
          return Err(ParseError::new(
            "histogram option bins expects an integer value",
          ));
        };
        if parsed < i64::MIN as f64 || parsed > i64::MAX as f64 {
          return Err(ParseError::new(
            "histogram option bins expects an integer value",
          ));
        }
        parsed as i64
      }
      UseOptionValue::Identifiers(ids) => {
        if ids.len() != 1 {
          return Err(ParseError::new(
            "histogram option bins expects one integer value",
          ));
        }
        if !ids[0].is_ascii() || !ids[0].chars().all(|c| c.is_ascii_digit()) {
          return Err(ParseError::new(
            "histogram option bins expects an integer value",
          ));
        }
        let Ok(val) = ids[0].parse::<i64>() else {
          return Err(ParseError::new(
            "histogram option bins expects an integer value",
          ));
        };
        val
      }
      _ => {
        return Err(ParseError::new(
          "histogram option bins expects an integer value",
        ));
      }
    };
    if parsed < 1 {
      return Err(ParseError::new("histogram option bins must be at least 1"));
    }
    Ok(Some(parsed))
  };

  let parse_saving_option = || -> Result<Option<String>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == "saving")
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(
        "histogram option saving may only be supplied once",
      ));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    match &option.value {
      UseOptionValue::String(s) => Ok(Some(s.clone())),
      _ => Err(ParseError::new("histogram option saving expects a path")),
    }
  };

  let bins = parse_bins_option()?;
  let saving = parse_saving_option()?;
  let open_artifact = !options.iter().any(|option| option.name == "noopen");
  let density = options.iter().any(|option| option.name == "density");
  let discrete = options.iter().any(|option| option.name == "discrete");
  let kdensity = options.iter().any(|option| option.name == "kdensity");
  if discrete && bins.is_some() {
    return Err(ParseError::new(
      "histogram discrete cannot be combined with bins",
    ));
  }

  let variable = parts.arguments.into_iter().next().unwrap().text;

  Ok(Command::Histogram {
    command: HistogramCommand {
      variable,
      bins,
      saving,
      open_artifact,
      density,
      discrete,
      kdensity,
    },
  })
}

fn parse_line_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "line expects one to four y variables followed by x, saving(file.svg) noopen";
  let comma = first_top_level_comma(body).ok_or_else(|| ParseError::new(syntax))?;
  let parts = parse_simple_body(&body[..comma], false)?;
  if parts.has_options
    || parts.has_assignment
    || parts.has_condition
    || parts.missing_condition_expression
    || !(2..=5).contains(&parts.arguments.len())
  {
    return Err(ParseError::new(syntax));
  }
  let mut line_variables = parts
    .arguments
    .into_iter()
    .map(|arg| arg.text)
    .collect::<Vec<_>>();
  let x_variable = line_variables.pop().unwrap();
  if line_variables
    .iter()
    .collect::<std::collections::BTreeSet<_>>()
    .len()
    != line_variables.len()
  {
    return Err(ParseError::new("line requires unique y variables"));
  }
  let mut saving = None;
  let mut title = None;
  let mut noopen = false;
  let mut seen = std::collections::BTreeSet::new();
  for option in parse_use_options(&body[comma + 1..])? {
    if !seen.insert(option.name.clone()) {
      return Err(ParseError::new(format!(
        "line option {} may only be supplied once",
        option.name
      )));
    }
    match (option.name.as_str(), option.value) {
      ("saving", UseOptionValue::String(s)) if !s.is_empty() => saving = Some(s),
      ("title", UseOptionValue::String(s)) if !s.is_empty() => title = Some(s),
      ("noopen", UseOptionValue::Flag) => noopen = true,
      ("saving", _) => return Err(ParseError::new("line saving expects a path")),
      ("title", _) => return Err(ParseError::new("line title expects nonempty text")),
      ("noopen", _) => return Err(ParseError::new("line noopen does not accept a value")),
      (name, _) => return Err(ParseError::new(format!("line unsupported option: {name}"))),
    }
  }
  if !noopen {
    return Err(ParseError::new("line requires noopen"));
  }
  let saving = saving.ok_or_else(|| ParseError::new("line requires saving(file.svg)"))?;
  Ok(Command::Line {
    command: LineCommand {
      x_variable,
      line_variables,
      saving,
      title,
    },
  })
}

fn parse_scatter_command(body: &str) -> Result<Command, ParseError> {
  let (path_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(path_body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "scatter assignment requires a target before =",
    ));
  }
  if parts.has_assignment && path_body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "scatter assignment requires an expression after =",
    ));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  if parts.has_condition || parts.has_assignment {
    return Err(ParseError::new(
      "scatter does not accept if clauses or assignment syntax",
    ));
  }
  if parts.arguments.len() != 2 {
    return Err(ParseError::new(
      "scatter expects syntax: scatter y_var x_var",
    ));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| {
      !matches!(
        option.name.as_str(),
        "saving" | "noopen" | "lines" | "jitter" | "title"
      )
    })
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "scatter unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noopen" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "scatter option noopen does not accept a value",
      ));
    }
  }

  let parse_saving_option = || -> Result<Option<String>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == "saving")
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(
        "scatter option saving may only be supplied once",
      ));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    match &option.value {
      UseOptionValue::String(s) => Ok(Some(s.clone())),
      _ => Err(ParseError::new("scatter option saving expects a path")),
    }
  };

  let saving = parse_saving_option()?;
  let open_artifact = !options.iter().any(|option| option.name == "noopen");
  for name in ["lines", "jitter", "title"] {
    if options.iter().filter(|option| option.name == name).count() > 1 {
      return Err(ParseError::new(format!(
        "scatter option {name} may only be supplied once"
      )));
    }
  }
  let value = |name: &str| {
    options
      .iter()
      .find(|option| option.name == name)
      .map(|option| &option.value)
  };
  let line_variables = match value("lines") {
    None => Vec::new(),
    Some(UseOptionValue::Identifiers(variables))
      if !variables.is_empty()
        && variables.len() <= 3
        && variables
          .iter()
          .collect::<std::collections::BTreeSet<_>>()
          .len()
          == variables.len() =>
    {
      variables.clone()
    }
    _ => {
      return Err(ParseError::new(
        "scatter option lines expects one to three unique variables",
      ));
    }
  };
  let jitter_y = match value("jitter") {
    None => None,
    Some(UseOptionValue::Number(text))
      if text
        .parse::<f64>()
        .is_ok_and(|number| number.is_finite() && number >= 0.0) =>
    {
      Some(text.clone())
    }
    _ => {
      return Err(ParseError::new(
        "scatter option jitter expects a finite nonnegative number",
      ));
    }
  };
  let title = match value("title") {
    None => None,
    Some(UseOptionValue::String(text)) if !text.is_empty() => Some(text.clone()),
    _ => {
      return Err(ParseError::new(
        "scatter option title expects nonempty text",
      ));
    }
  };

  let mut args = parts.arguments.into_iter();
  let y_variable = args.next().unwrap().text;
  let x_variable = args.next().unwrap().text;

  Ok(Command::Scatter {
    command: ScatterCommand {
      y_variable,
      x_variable,
      line_variables,
      jitter_y,
      title,
      saving,
      open_artifact,
    },
  })
}

fn parse_bar_command(body: &str) -> Result<Command, ParseError> {
  let (path_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(path_body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new("bar assignment requires a target before ="));
  }
  if parts.has_assignment && path_body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "bar assignment requires an expression after =",
    ));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  if parts.has_condition || parts.has_assignment {
    return Err(ParseError::new(
      "bar does not accept if clauses or assignment syntax",
    ));
  }
  if parts.arguments.len() != 1 {
    return Err(ParseError::new("bar expects exactly one variable"));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "saving" | "missing" | "noopen"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "bar unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "missing" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "bar option missing does not accept a value",
      ));
    }
    if option.name == "noopen" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new("bar option noopen does not accept a value"));
    }
  }

  let parse_saving_option = || -> Result<Option<String>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == "saving")
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(
        "bar option saving may only be supplied once",
      ));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    match &option.value {
      UseOptionValue::String(s) => Ok(Some(s.clone())),
      _ => Err(ParseError::new("bar option saving expects a path")),
    }
  };

  let saving = parse_saving_option()?;
  let include_missing = options.iter().any(|option| option.name == "missing");
  let open_artifact = !options.iter().any(|option| option.name == "noopen");

  let variable = parts.arguments.into_iter().next().unwrap().text;

  Ok(Command::Bar {
    command: BarCommand {
      variable,
      saving,
      include_missing,
      open_artifact,
    },
  })
}

fn parse_bayesplot_command(body: &str) -> Result<Command, ParseError> {
  let (path_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(path_body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "bayesplot assignment requires a target before =",
    ));
  }
  if parts.has_assignment && path_body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(
      "bayesplot assignment requires an expression after =",
    ));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  if parts.has_condition || parts.has_assignment {
    return Err(ParseError::new(
      "bayesplot does not accept if clauses or assignment syntax",
    ));
  }
  if parts.arguments.len() != 1 {
    return Err(ParseError::new(
      "bayesplot expects syntax: bayesplot <trace|density|autocorrelation>",
    ));
  }

  let kind_str = &parts.arguments[0].text;
  let kind = match kind_str.as_str() {
    "trace" => BayesPlotKind::Trace,
    "density" => BayesPlotKind::Density,
    "autocorrelation" => BayesPlotKind::Autocorrelation,
    _ => {
      return Err(ParseError::new(
        "bayesplot kind must be trace, density, or autocorrelation",
      ));
    }
  };

  let mut unsupported = options
    .iter()
    .filter(|option| !matches!(option.name.as_str(), "saving" | "noopen"))
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "bayesplot unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  for option in &options {
    if option.name == "noopen" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "bayesplot option noopen does not accept a value",
      ));
    }
  }

  let parse_saving_option = || -> Result<Option<String>, ParseError> {
    let matches = options
      .iter()
      .filter(|option| option.name == "saving")
      .collect::<Vec<_>>();
    if matches.len() > 1 {
      return Err(ParseError::new(
        "bayesplot option saving may only be supplied once",
      ));
    }
    let Some(option) = matches.first() else {
      return Ok(None);
    };
    match &option.value {
      UseOptionValue::String(s) => Ok(Some(s.clone())),
      _ => Err(ParseError::new("bayesplot option saving expects a path")),
    }
  };

  let saving = parse_saving_option()?;
  let open_artifact = !options.iter().any(|option| option.name == "noopen");

  Ok(Command::BayesPlot {
    command: BayesPlotCommand {
      kind,
      saving,
      open_artifact,
    },
  })
}

fn parse_ttest_command(body: &str) -> Result<Command, ParseError> {
  let tokens = tokenize_use_options(body.trim_matches(is_command_whitespace))?;
  if tokens.is_empty() {
    return Err(ParseError::new(
      "ttest command expects a variable comparison or a variable with by() option",
    ));
  }

  let comma_indices = tokens
    .iter()
    .enumerate()
    .filter(|(_, token)| token.kind == UseTokenKind::Symbol && token.text == ",")
    .map(|(index, _)| index)
    .collect::<Vec<_>>();
  if comma_indices.len() > 1 {
    return Err(ParseError::new("ttest command: duplicate comma"));
  }

  if let Some(&comma_index) = comma_indices.first() {
    let variable_tokens = &tokens[..comma_index];
    if variable_tokens.len() != 1
      || !matches!(variable_tokens[0].kind, UseTokenKind::Identifier { .. })
    {
      return Err(ParseError::new(
        "ttest command: expects a single variable name before comma",
      ));
    }

    let options = parse_use_option_tokens(tokens[comma_index + 1..].to_vec())?;
    let by_options = options
      .iter()
      .filter(|option| option.name == "by")
      .collect::<Vec<_>>();
    if by_options.len() > 1 {
      return Err(ParseError::new("ttest option by may only be supplied once"));
    }
    let Some(by_option) = by_options.first() else {
      return Err(ParseError::new(
        "ttest command requires option by(<variable>)",
      ));
    };
    let by_variable = match &by_option.value {
      UseOptionValue::Identifiers(values) if values.len() == 1 => values[0].clone(),
      UseOptionValue::Identifiers(_) => {
        return Err(ParseError::new(
          "ttest command requires option by(<variable>)",
        ));
      }
      _ => return Err(ParseError::new("ttest option by expects variables")),
    };

    let mut unsupported = options
      .iter()
      .filter(|option| !matches!(option.name.as_str(), "by" | "welch" | "unequal"))
      .map(|option| option.name.clone())
      .collect::<Vec<_>>();
    unsupported.sort_unstable();
    unsupported.dedup();
    if !unsupported.is_empty() {
      return Err(ParseError::new(format!(
        "ttest unsupported option: {}",
        unsupported.join(", ")
      )));
    }

    for option in &options {
      if matches!(option.name.as_str(), "welch" | "unequal") && option.value != UseOptionValue::Flag
      {
        return Err(ParseError::new(format!(
          "ttest option {} does not accept a value",
          option.name
        )));
      }
    }

    return Ok(Command::Ttest {
      command: TtestCommand {
        varname1: variable_tokens[0].text.clone(),
        varname2: None,
        value: None,
        by_variable: Some(by_variable),
        welch: options
          .iter()
          .any(|option| matches!(option.name.as_str(), "welch" | "unequal")),
      },
    });
  }

  let comparison_indices = tokens
    .iter()
    .enumerate()
    .filter(|(_, token)| {
      token.kind == UseTokenKind::Symbol && matches!(token.text.as_str(), "=" | "==")
    })
    .map(|(index, _)| index)
    .collect::<Vec<_>>();
  if comparison_indices.is_empty() {
    return Err(ParseError::new(
      "ttest command expects comparison (e.g. ttest var == value) or by() option",
    ));
  }
  if comparison_indices.len() > 1 {
    return Err(ParseError::new("ttest command: multiple comparisons"));
  }

  let comparison_index = comparison_indices[0];
  let left = &tokens[..comparison_index];
  if left.len() != 1 || !matches!(left[0].kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(
      "ttest command: LHS must be a single variable name",
    ));
  }

  let right = &tokens[comparison_index + 1..];
  let (varname2, value) = match right {
    [token] if matches!(token.kind, UseTokenKind::Number) => (None, Some(token.text.clone())),
    [token] if matches!(token.kind, UseTokenKind::Identifier { .. }) => {
      (Some(token.text.clone()), None)
    }
    [token]
      if !matches!(
        token.kind,
        UseTokenKind::Identifier { .. } | UseTokenKind::Number
      ) =>
    {
      return Err(ParseError::new(
        "ttest command: RHS must be a variable name or a numeric value",
      ));
    }
    [sign, token]
      if sign.kind == UseTokenKind::Symbol
        && matches!(sign.text.as_str(), "+" | "-")
        && matches!(token.kind, UseTokenKind::Number) =>
    {
      (None, Some(format!("{}{}", sign.text, token.text)))
    }
    _ => {
      return Err(ParseError::new(
        "ttest command: RHS must be a single variable name or a numeric value",
      ));
    }
  };

  Ok(Command::Ttest {
    command: TtestCommand {
      varname1: left[0].text.clone(),
      varname2,
      value,
      by_variable: None,
      welch: false,
    },
  })
}

fn parse_join_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "join expects syntax: join <table> on <keylist>";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let argument_body = argument_body.trim_matches(is_command_whitespace);
  let simple_parts = parse_simple_body(argument_body, false)?;
  if simple_parts.has_condition
    || simple_parts.has_assignment
    || simple_parts.missing_condition_expression
  {
    return Err(ParseError::new(syntax));
  }

  let tokens = tokenize_use_options(argument_body)?;
  if tokens.len() < 3 {
    return Err(ParseError::new(syntax));
  }
  if !is_join_argument_token(&tokens[0])
    || !matches!(&tokens[1].kind, UseTokenKind::Identifier { quoted: false })
    || !tokens[1].text.eq_ignore_ascii_case("on")
  {
    return Err(ParseError::new(syntax));
  }

  let table_name = tokens[0].text.clone();
  validate_named_table_name(&table_name)?;
  let keys = tokens[2..]
    .iter()
    .map(|token| {
      if is_join_argument_token(token) {
        Ok(token.text.clone())
      } else {
        Err(ParseError::new(syntax))
      }
    })
    .collect::<Result<Vec<_>, _>>()?;
  if keys
    .iter()
    .enumerate()
    .any(|(index, key)| keys[..index].iter().any(|previous| previous == key))
  {
    return Err(ParseError::new("join key list contains duplicates"));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let mut unsupported = options
    .iter()
    .map(|option| option.name.to_ascii_lowercase())
    .filter(|name| name != "how" && name != "suffix")
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "join unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let how = match join_single_text_option(&options, "how")?.as_deref() {
    None | Some("inner") => JoinHow::Inner,
    Some("left") => JoinHow::Left,
    Some(_) => return Err(ParseError::new("join how must be inner or left")),
  };
  let suffix = join_single_text_option(&options, "suffix")?.unwrap_or_else(|| "_right".to_owned());
  if suffix.is_empty() {
    return Err(ParseError::new("join suffix cannot be empty"));
  }

  Ok(Command::Join {
    command: JoinCommand {
      table_name,
      keys,
      how,
      suffix,
    },
  })
}

fn is_join_argument_token(token: &UseToken) -> bool {
  !matches!(token.kind, UseTokenKind::Symbol)
}

/// Validate a named SQL table identifier at the typed execution boundary.
pub fn validate_named_table_name(table_name: &str) -> Result<(), ParseError> {
  tabdat_domain::validate_table_identifier(table_name).map_err(ParseError::new)
}

fn parse_sql_command(body: &str) -> Result<Command, ParseError> {
  let trimmed = body.trim_matches(is_command_whitespace);
  if trimmed.is_empty() {
    return Err(ParseError::new("sql expects a query"));
  }

  let (query, remainder) = if trimmed.starts_with("\"\"\"") {
    parse_triple_quoted_sql(trimmed)?
  } else {
    split_sql_into(trimmed)?
  };

  let normalized_query = query.trim_matches(is_command_whitespace);
  if normalized_query.is_empty() {
    return Err(ParseError::new("sql expects a query"));
  }

  let into = parse_sql_into_remainder(remainder)?;
  if let Some(ref target) = into {
    validate_named_table_name(target)?;
  }

  Ok(Command::Sql {
    command: SqlCommand {
      query: normalized_query.to_owned(),
      into,
    },
  })
}

fn parse_triple_quoted_sql(body: &str) -> Result<(&str, &str), ParseError> {
  let closing = body[3..]
    .find("\"\"\"")
    .map(|offset| offset + 3)
    .ok_or_else(|| ParseError::new(script::UNCLOSED_SQL))?;
  let query = &body[3..closing];
  let remainder = body[closing + 3..].trim_matches(is_command_whitespace);
  Ok((query, remainder))
}

fn split_sql_into(body: &str) -> Result<(&str, &str), ParseError> {
  let stripped_body = body.trim_end_matches(is_command_whitespace);
  let words = split_whitespace_words(stripped_body);
  if words
    .last()
    .is_some_and(|last| last.text.eq_ignore_ascii_case("into"))
  {
    return Err(ParseError::new(
      "sql into expects syntax: sql <query> into <table>",
    ));
  }
  if words.len() >= 3 {
    let second_to_last = &words[words.len() - 2];
    if second_to_last.text.eq_ignore_ascii_case("into") {
      let into_start = second_to_last.start;
      let query = stripped_body[..into_start].trim_end_matches(is_command_whitespace);
      let remainder = &stripped_body[into_start..];
      return Ok((query, remainder));
    }
  }
  Ok((body, ""))
}

fn parse_sql_into_remainder(remainder: &str) -> Result<Option<String>, ParseError> {
  let trimmed = remainder.trim_matches(is_command_whitespace);
  if trimmed.is_empty() {
    return Ok(None);
  }
  let parts: Vec<&str> = trimmed
    .split(is_command_whitespace)
    .filter(|part| !part.is_empty())
    .collect();
  if parts.len() != 2 || !parts[0].eq_ignore_ascii_case("into") {
    return Err(ParseError::new(
      "sql into expects syntax: sql <query> into <table>",
    ));
  }
  Ok(Some(parts[1].to_owned()))
}

#[derive(Debug)]
struct WordSpan<'a> {
  text: &'a str,
  start: usize,
  #[allow(dead_code)]
  end: usize,
}

fn split_whitespace_words(text: &str) -> Vec<WordSpan<'_>> {
  let mut spans = Vec::new();
  let mut start = None;
  for (index, character) in text.char_indices() {
    if is_command_whitespace(character) {
      if let Some(word_start) = start.take() {
        spans.push(WordSpan {
          text: &text[word_start..index],
          start: word_start,
          end: index,
        });
      }
    } else if start.is_none() {
      start = Some(index);
    }
  }
  if let Some(word_start) = start {
    spans.push(WordSpan {
      text: &text[word_start..],
      start: word_start,
      end: text.len(),
    });
  }
  spans
}

fn join_single_text_option(
  options: &[UseOption],
  name: &str,
) -> Result<Option<String>, ParseError> {
  let matches = options
    .iter()
    .filter(|option| option.name.eq_ignore_ascii_case(name))
    .collect::<Vec<_>>();
  if matches.len() > 1 {
    return Err(ParseError::new(format!(
      "join option {name} may only be supplied once"
    )));
  }
  let Some(option) = matches.first() else {
    return Ok(None);
  };
  match &option.value {
    UseOptionValue::String(value) => Ok(Some(value.clone())),
    UseOptionValue::Identifiers(values) if values.len() == 1 => Ok(Some(values[0].clone())),
    _ => Err(ParseError::new(format!(
      "join option {name} expects a value"
    ))),
  }
}

fn parse_by_command(body: &str, depth: usize) -> Result<Command, ParseError> {
  let syntax = "by expects syntax: by group_vars: command";
  let Some(colon_index) = first_unquoted_colon(body) else {
    return Err(ParseError::new(syntax));
  };

  let group_body = body[..colon_index].trim_matches(is_command_whitespace);
  let group_tokens = tokenize_use_options(group_body)?;
  if group_tokens.is_empty()
    || group_tokens
      .iter()
      .any(|token| !matches!(token.kind, UseTokenKind::Identifier { .. }))
  {
    return Err(ParseError::new("by expects at least one grouping variable"));
  }
  let groups = group_tokens
    .into_iter()
    .map(|token| token.text)
    .collect::<Vec<_>>();

  let command_body = body[colon_index + 1..].trim_matches(is_command_whitespace);
  if command_body.is_empty() {
    return Err(ParseError::new("by expects a command after :"));
  }
  let command = parse_command_with_depth(command_body, depth + 1)?;
  match &command {
    Command::By { .. } => return Err(ParseError::new("nested by commands are not supported")),
    Command::Help { .. } => {
      return Err(ParseError::new("help is not supported inside by commands"));
    }
    Command::Status => {
      return Err(ParseError::new(
        "status is not supported inside by commands",
      ));
    }
    Command::Doctor => {
      return Err(ParseError::new(
        "doctor is not supported inside by commands",
      ));
    }
    _ => {}
  }

  Ok(Command::By {
    command: ByCommand {
      groups,
      command: Box::new(command),
    },
  })
}

fn parse_collapse_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "collapse expects syntax: collapse stat varlist, by(group_vars)";
  let Some(comma_index) = first_unquoted_comma(body) else {
    return Err(ParseError::new(
      "collapse expects exactly one by(group_vars) option",
    ));
  };
  let variable_body = body[..comma_index].trim_matches(is_command_whitespace);
  let simple_parts = parse_simple_body(variable_body, false)?;
  if simple_parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if simple_parts.has_condition || simple_parts.has_assignment {
    return Err(ParseError::new(
      "collapse does not accept if clauses or assignment syntax",
    ));
  }
  let variable_tokens = tokenize_use_options(variable_body)?;
  if variable_tokens.len() < 2 {
    return Err(ParseError::new(syntax));
  }

  let statistic_text = variable_tokens[0].text.clone();
  if !matches!(
    &variable_tokens[0].kind,
    UseTokenKind::Identifier { quoted: false }
  ) {
    return Err(ParseError::new(format!(
      "collapse unsupported statistic: {statistic_text}"
    )));
  }
  let statistic = match statistic_text.to_ascii_lowercase().as_str() {
    "count" => CollapseStatistic::Count,
    "mean" => CollapseStatistic::Mean,
    "sum" => CollapseStatistic::Sum,
    "min" => CollapseStatistic::Min,
    "max" => CollapseStatistic::Max,
    _ => {
      return Err(ParseError::new(format!(
        "collapse unsupported statistic: {statistic_text}"
      )));
    }
  };

  let variables = variable_tokens[1..]
    .iter()
    .map(|token| {
      if matches!(&token.kind, UseTokenKind::Identifier { .. }) {
        Ok(token.text.clone())
      } else {
        Err(ParseError::new(syntax))
      }
    })
    .collect::<Result<Vec<_>, _>>()?;

  let options = parse_use_options(&body[comma_index + 1..])?;
  let by_options = options
    .iter()
    .filter(|option| option.name.eq_ignore_ascii_case("by"))
    .collect::<Vec<_>>();
  if options.len() != 1 || by_options.len() != 1 {
    return Err(ParseError::new(
      "collapse expects exactly one by(group_vars) option",
    ));
  }
  let groups = match &by_options[0].value {
    UseOptionValue::Identifiers(groups) if !groups.is_empty() => groups.clone(),
    _ => {
      return Err(ParseError::new(
        "collapse by() expects at least one grouping variable",
      ));
    }
  };

  Ok(Command::Collapse {
    command: CollapseCommand {
      statistic,
      variables,
      groups,
    },
  })
}

fn parse_tabulate_command(body: &str) -> Result<Command, ParseError> {
  tabulate::parse(body)
}

// Retained frequency constructor after the full syntax validator has checked
// predicates and richer forms. Never receives syntax-only aggregate queries.
fn parse_frequency_tabulate(body: &str) -> Result<Command, ParseError> {
  let syntax = "tabulate expects one or two variables or rows()/columns() options";
  let (variable_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let variable_tokens = tokenize_use_options(variable_body.trim_matches(is_command_whitespace))?;
  let variables = variable_tokens
    .iter()
    .map(|token| match &token.kind {
      UseTokenKind::Identifier { .. } => Ok(token.text.clone()),
      _ => Err(ParseError::new(syntax)),
    })
    .collect::<Result<Vec<_>, _>>()?;
  if !matches!(variables.len(), 1 | 2) {
    return Err(ParseError::new(syntax));
  }

  for (index, variable) in variables.iter().enumerate() {
    if variables[..index]
      .iter()
      .any(|previous| previous == variable)
    {
      return Err(ParseError::new(format!(
        "tabulate duplicate variable: {variable}"
      )));
    }
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();
  let supported = ["row", "col", "missing", "nolabel"];
  let mut unsupported = options
    .iter()
    .map(|option| option.name.to_ascii_lowercase())
    .filter(|name| !supported.contains(&name.as_str()))
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "tabulate unsupported option: {}",
      unsupported.join(", ")
    )));
  }

  let mut option_names = Vec::with_capacity(options.len());
  for option in &options {
    let name = option.name.to_ascii_lowercase();
    if option.value != UseOptionValue::Flag {
      return Err(ParseError::new(format!(
        "tabulate option {name} does not accept a value"
      )));
    }
    option_names.push(name);
  }

  let row_percent = option_names.iter().any(|name| name == "row");
  let column_percent = option_names.iter().any(|name| name == "col");
  if variables.len() == 1 && (row_percent || column_percent) {
    return Err(ParseError::new(
      "one-way tabulate does not accept row or col options",
    ));
  }

  Ok(Command::Tabulate {
    command: TabulateCommand {
      row_variables: vec![variables[0].clone()],
      column_variables: variables.get(1).cloned().into_iter().collect(),
      row_percent,
      column_percent,
      include_missing: option_names.iter().any(|name| name == "missing"),
      nolabel: option_names.iter().any(|name| name == "nolabel"),
    },
  })
}

fn parse_label_command(body: &str) -> Result<Command, ParseError> {
  let syntax = "label expects syntax: label variable|define|values|list|drop|save|use ...";
  let (argument_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let tokens = tokenize_use_options(argument_body.trim_matches(is_command_whitespace))?;
  let Some(action_token) = tokens.first() else {
    return Err(ParseError::new(syntax));
  };
  let UseTokenKind::Identifier { quoted: false } = action_token.kind else {
    return Err(ParseError::new(
      "label subcommand must be an unquoted identifier",
    ));
  };
  let action = action_token.text.to_ascii_lowercase();
  let arguments = &tokens[1..];
  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  match action.as_str() {
    "variable" => parse_label_variable(arguments, &options),
    "define" => parse_label_define(arguments, &options),
    "values" => parse_label_values(arguments, &options),
    "list" => {
      if !options.is_empty() {
        return Err(ParseError::new("label list does not accept options"));
      }
      let names = arguments
        .iter()
        .map(|token| label_identifier(token, "label list"))
        .collect::<Result<Vec<_>, _>>()?;
      Ok(Command::Label {
        command: LabelCommand::List { names },
      })
    }
    "drop" => {
      if !options.is_empty() {
        return Err(ParseError::new("label drop does not accept options"));
      }
      if arguments.is_empty() {
        return Err(ParseError::new(
          "label drop expects at least one label set name",
        ));
      }
      let names = arguments
        .iter()
        .map(|token| label_identifier(token, "label drop"))
        .collect::<Result<Vec<_>, _>>()?;
      Ok(Command::Label {
        command: LabelCommand::Drop { names },
      })
    }
    _ => Err(ParseError::new(syntax)),
  }
}

fn parse_label_variable(tokens: &[UseToken], options: &[UseOption]) -> Result<Command, ParseError> {
  let clear = label_flag_option(options, "clear", "label variable")?;
  if options
    .iter()
    .any(|option| !option.name.eq_ignore_ascii_case("clear"))
  {
    return Err(ParseError::new(format!(
      "label variable unsupported option: {}",
      unsupported_label_options(options, &["clear"])
    )));
  }
  if clear {
    if tokens.len() != 1 {
      return Err(ParseError::new(
        "label variable, clear expects syntax: label variable <varname>, clear",
      ));
    }
    return Ok(Command::Label {
      command: LabelCommand::Variable {
        variable: label_identifier(&tokens[0], "label variable")?,
        text: None,
      },
    });
  }
  if tokens.len() != 2 || !matches!(tokens[1].kind, UseTokenKind::String) {
    return Err(ParseError::new(
      "label variable expects syntax: label variable <varname> \"text\"",
    ));
  }
  Ok(Command::Label {
    command: LabelCommand::Variable {
      variable: label_identifier(&tokens[0], "label variable")?,
      text: Some(tokens[1].text.clone()),
    },
  })
}

fn parse_label_define(tokens: &[UseToken], options: &[UseOption]) -> Result<Command, ParseError> {
  if options
    .iter()
    .any(|option| !option.name.eq_ignore_ascii_case("replace"))
  {
    return Err(ParseError::new(format!(
      "label define unsupported option: {}",
      unsupported_label_options(options, &["replace"])
    )));
  }
  let replace = label_flag_option(options, "replace", "label define")?;
  let Some(name_token) = tokens.first() else {
    return Err(ParseError::new(
      "label define expects syntax: label define <lblname> <value> \"text\" [<value> \"text\" ...]",
    ));
  };
  let name = label_identifier(name_token, "label define")?;
  let mut mappings = Vec::new();
  let mut index = 1;
  while index < tokens.len() {
    let (value, consumed) = parse_label_value(&tokens[index..])?;
    index += consumed;
    let Some(text_token) = tokens.get(index) else {
      return Err(ParseError::new("label define text must be a quoted string"));
    };
    if !matches!(text_token.kind, UseTokenKind::String) {
      return Err(ParseError::new("label define text must be a quoted string"));
    }
    index += 1;
    if mappings.iter().any(|(existing, _)| existing == &value) {
      return Err(ParseError::new(format!(
        "label define duplicate value: {}",
        format_label_value(&value)
      )));
    }
    mappings.push((value, text_token.text.clone()));
  }
  if mappings.is_empty() {
    return Err(ParseError::new(
      "label define expects syntax: label define <lblname> <value> \"text\" [<value> \"text\" ...]",
    ));
  }
  Ok(Command::Label {
    command: LabelCommand::Define {
      name,
      mappings,
      replace,
    },
  })
}

fn parse_label_values(tokens: &[UseToken], options: &[UseOption]) -> Result<Command, ParseError> {
  if options
    .iter()
    .any(|option| !option.name.eq_ignore_ascii_case("clear"))
  {
    return Err(ParseError::new(format!(
      "label values unsupported option: {}",
      unsupported_label_options(options, &["clear"])
    )));
  }
  let clear = label_flag_option(options, "clear", "label values")?;
  if tokens.len() != if clear { 1 } else { 2 } {
    if clear {
      return Err(ParseError::new(
        "label values, clear expects syntax: label values <varname>, clear",
      ));
    }
    return Err(ParseError::new(
      "label values expects syntax: label values <varname> <lblname>",
    ));
  }
  let variable = label_identifier(&tokens[0], "label values")?;
  let set_name = if clear {
    None
  } else {
    Some(label_identifier(&tokens[1], "label values")?)
  };
  Ok(Command::Label {
    command: LabelCommand::Values { variable, set_name },
  })
}

fn label_identifier(token: &UseToken, command_name: &str) -> Result<String, ParseError> {
  if !matches!(token.kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(format!(
      "{command_name} expects identifier arguments"
    )));
  }
  Ok(token.text.clone())
}

fn label_flag_option(
  options: &[UseOption],
  name: &str,
  command_name: &str,
) -> Result<bool, ParseError> {
  let matching = options
    .iter()
    .filter(|option| option.name.eq_ignore_ascii_case(name))
    .collect::<Vec<_>>();
  if matching.len() > 1 {
    return Err(ParseError::new(format!(
      "{command_name} option {name} can only be specified once"
    )));
  }
  if let Some(option) = matching.first()
    && option.value != UseOptionValue::Flag
  {
    return Err(ParseError::new(format!(
      "{command_name} option {name} does not accept a value"
    )));
  }
  Ok(!matching.is_empty())
}

fn unsupported_label_options(options: &[UseOption], allowed: &[&str]) -> String {
  let mut names = options
    .iter()
    .filter(|option| {
      !allowed
        .iter()
        .any(|allowed| option.name.eq_ignore_ascii_case(allowed))
    })
    .map(|option| option.name.to_ascii_lowercase())
    .collect::<Vec<_>>();
  names.sort_unstable();
  names.dedup();
  names.join(", ")
}

fn parse_label_value(tokens: &[UseToken]) -> Result<(LabelValue, usize), ParseError> {
  let Some(token) = tokens.first() else {
    return Err(ParseError::new(
      "label define expects a value before each quoted label",
    ));
  };
  match &token.kind {
    UseTokenKind::String | UseTokenKind::Identifier { .. } => {
      Ok((LabelValue::Text(token.text.clone()), 1))
    }
    UseTokenKind::Number => Ok((parse_label_number(&token.text)?, 1)),
    UseTokenKind::Symbol if token.text == "+" || token.text == "-" => {
      let Some(number) = tokens.get(1) else {
        return Err(ParseError::new(
          "label define expects a value before each quoted label",
        ));
      };
      if !matches!(number.kind, UseTokenKind::Number) {
        return Err(ParseError::new(
          "label define expects a value before each quoted label",
        ));
      }
      Ok((
        parse_label_number(&format!("{}{}", token.text, number.text))?,
        2,
      ))
    }
    _ => Err(ParseError::new(
      "label define expects a value before each quoted label",
    )),
  }
}

fn parse_label_number(text: &str) -> Result<LabelValue, ParseError> {
  if text
    .chars()
    .any(|character| matches!(character, '.' | 'e' | 'E'))
  {
    if text.parse::<f64>().is_err() {
      return Err(ParseError::new("label define expects numeric values"));
    }
    return Ok(LabelValue::Number(text.to_owned()));
  }
  text
    .parse::<i64>()
    .map(LabelValue::Integer)
    .map_err(|_| ParseError::new("label define expects numeric values"))
}

fn format_label_value(value: &LabelValue) -> String {
  match value {
    LabelValue::Integer(value) => value.to_string(),
    LabelValue::Number(value) => value.clone(),
    LabelValue::Text(value) => format!("\"{value}\""),
  }
}

fn parse_encode_command(body: &str) -> Result<Command, ParseError> {
  let (source_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let source_tokens = tokenize_use_options(source_body.trim_matches(is_command_whitespace))?;
  let Some(source_token) = source_tokens.first() else {
    return Err(ParseError::new(
      "encode expects syntax: encode <strvar>, generate(<newvar>)",
    ));
  };
  if source_tokens.len() != 1 || !matches!(source_token.kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(
      "encode expects syntax: encode <strvar>, generate(<newvar>)",
    ));
  }

  let Some(option_body) = option_body else {
    return Err(ParseError::new("encode requires generate(<newvar>)"));
  };
  let options = parse_use_options(option_body)?;
  let mut generate = None;
  let mut label = None;
  let mut unsupported = Vec::new();
  for option in options {
    let name = option.name.clone();
    match name.as_str() {
      "generate" => {
        if generate.is_some() {
          return Err(ParseError::new(
            "encode option generate can only be specified once",
          ));
        }
        generate = Some(parse_encode_identifier_option(&name, &option.value)?);
      }
      "label" => {
        if label.is_some() {
          return Err(ParseError::new(
            "encode option label can only be specified once",
          ));
        }
        label = Some(parse_encode_identifier_option(&name, &option.value)?);
      }
      _ => unsupported.push(name),
    }
  }
  if !unsupported.is_empty() {
    unsupported.sort_unstable();
    unsupported.dedup();
    return Err(ParseError::new(format!(
      "encode unsupported option: {}",
      unsupported.join(", ")
    )));
  }
  let Some(generate) = generate else {
    return Err(ParseError::new("encode requires generate(<newvar>)"));
  };
  Ok(Command::Encode {
    source: source_token.text.clone(),
    generate,
    label,
  })
}

fn parse_encode_identifier_option(
  name: &str,
  value: &UseOptionValue,
) -> Result<String, ParseError> {
  let UseOptionValue::Identifiers(values) = value else {
    return Err(ParseError::new(format!(
      "encode option {name} expects identifiers in parentheses"
    )));
  };
  if values.len() != 1 {
    return Err(ParseError::new(format!(
      "encode option {name} expects exactly one variable"
    )));
  }
  Ok(values[0].clone())
}

fn parse_decode_command(body: &str) -> Result<Command, ParseError> {
  let (source_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let source_tokens = tokenize_use_options(source_body.trim_matches(is_command_whitespace))?;
  let Some(source_token) = source_tokens.first() else {
    return Err(ParseError::new(
      "decode expects syntax: decode <numvar>, generate(<newvar>)",
    ));
  };
  if source_tokens.len() != 1 || !matches!(source_token.kind, UseTokenKind::Identifier { .. }) {
    return Err(ParseError::new(
      "decode expects syntax: decode <numvar>, generate(<newvar>)",
    ));
  }

  let Some(option_body) = option_body else {
    return Err(ParseError::new("decode requires generate(<newvar>)"));
  };
  let options = parse_use_options(option_body)?;
  let mut generate = None;
  let mut unsupported = Vec::new();
  for option in options {
    let name = option.name.clone();
    match name.as_str() {
      "generate" => {
        if generate.is_some() {
          return Err(ParseError::new(
            "decode option generate can only be specified once",
          ));
        }
        generate = Some(parse_decode_identifier_option(&name, &option.value)?);
      }
      _ => unsupported.push(name),
    }
  }
  if !unsupported.is_empty() {
    unsupported.sort_unstable();
    unsupported.dedup();
    return Err(ParseError::new(format!(
      "decode unsupported option: {}",
      unsupported.join(", ")
    )));
  }
  let Some(generate) = generate else {
    return Err(ParseError::new("decode requires generate(<newvar>)"));
  };
  Ok(Command::Decode {
    source: source_token.text.clone(),
    generate,
  })
}

fn parse_decode_identifier_option(
  name: &str,
  value: &UseOptionValue,
) -> Result<String, ParseError> {
  let UseOptionValue::Identifiers(values) = value else {
    return Err(ParseError::new(format!(
      "decode option {name} expects identifiers in parentheses"
    )));
  };
  if values.len() != 1 {
    return Err(ParseError::new(format!(
      "decode option {name} expects exactly one variable"
    )));
  }
  Ok(values[0].clone())
}

fn parse_run_command(body: &str) -> Result<Command, ParseError> {
  let body = body.trim_matches(is_command_whitespace);
  if let Some(quote @ ('\'' | '"')) = body.chars().next() {
    let closing = body
      .char_indices()
      .skip(1)
      .find(|(_, character)| *character == quote)
      .map(|(index, _)| index)
      .ok_or_else(|| ParseError::new("unterminated quoted string"))?;
    let path = &body[1..closing];
    if path.is_empty()
      || !body[closing + 1..]
        .trim_matches(is_command_whitespace)
        .is_empty()
    {
      return Err(ParseError::new(
        "run expects exactly one path: run <script>",
      ));
    }
    return Ok(Command::Run {
      path: path.to_owned(),
    });
  }
  let mut path_parts = body
    .split(is_command_whitespace)
    .filter(|part| !part.is_empty());
  let Some(path) = path_parts.next() else {
    return Err(ParseError::new(
      "run expects exactly one path: run <script>",
    ));
  };
  if path_parts.next().is_some() {
    return Err(ParseError::new(
      "run expects exactly one path: run <script>",
    ));
  }
  Ok(Command::Run {
    path: path.to_owned(),
  })
}

fn parse_save_export_command(command_name: &str, body: &str) -> Result<Command, ParseError> {
  let (path_body, option_body) = match first_unquoted_comma(body) {
    Some(index) => (&body[..index], Some(&body[index + 1..])),
    None => (body, None),
  };
  let parts = parse_simple_body(path_body, true)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(format!(
      "{command_name} assignment requires a target before ="
    )));
  }
  if parts.has_assignment && path_body.trim_matches(is_command_whitespace).ends_with('=') {
    return Err(ParseError::new(format!(
      "{command_name} assignment requires an expression after ="
    )));
  }

  let options = option_body
    .map(parse_use_options)
    .transpose()?
    .unwrap_or_default();

  if parts.has_condition || parts.has_assignment {
    return Err(ParseError::new(format!(
      "{command_name} does not accept if clauses or assignment syntax"
    )));
  }
  if parts.arguments.len() != 1 {
    return Err(ParseError::new(format!(
      "{command_name} expects exactly one path"
    )));
  }

  let mut unsupported = options
    .iter()
    .filter(|option| option.name != "replace")
    .map(|option| option.name.as_str())
    .collect::<Vec<_>>();
  unsupported.sort_unstable();
  unsupported.dedup();
  if !unsupported.is_empty() {
    return Err(ParseError::new(format!(
      "{command_name} unsupported option: {}",
      unsupported.join(", ")
    )));
  }
  if options
    .iter()
    .any(|option| option.name == "replace" && option.value != UseOptionValue::Flag)
  {
    return Err(ParseError::new(format!(
      "{command_name} option replace does not accept a value"
    )));
  }

  let path = parts
    .arguments
    .into_iter()
    .next()
    .expect("save/export arity checked before extracting the path")
    .text;
  let replace = options.iter().any(|option| option.name == "replace");
  Ok(match command_name {
    "save" => Command::Save { path, replace },
    "export" => Command::Export { path, replace },
    _ => unreachable!("save/export parser only handles save and export"),
  })
}

fn parse_rename_command(body: &str) -> Result<Command, ParseError> {
  let parts = parse_simple_body(body, false)?;
  if parts.missing_condition_expression {
    return Err(ParseError::new("missing expression after if"));
  }
  if parts.assignment_target_missing {
    return Err(ParseError::new(
      "rename assignment requires a target before =",
    ));
  }
  if parts.has_options || parts.has_assignment || parts.has_condition || parts.arguments.len() != 2
  {
    return Err(ParseError::new(
      "rename expects exactly two variables: rename old new",
    ));
  }
  let mut arguments = parts.arguments.into_iter();
  let old_name = arguments
    .next()
    .expect("rename arity checked before extracting arguments")
    .text;
  let new_name = arguments
    .next()
    .expect("rename arity checked before extracting arguments")
    .text;
  Ok(Command::Rename { old_name, new_name })
}

fn first_unquoted_comma(text: &str) -> Option<usize> {
  first_unquoted_delimiter(text, b',')
}

fn first_unquoted_colon(text: &str) -> Option<usize> {
  first_unquoted_delimiter(text, b':')
}

// Delimiters are ASCII, so returned byte offsets remain valid UTF-8 boundaries.
// Backtick identifiers escape a backtick by doubling it; strings are literal.
fn first_unquoted_delimiter(text: &str, delimiter: u8) -> Option<usize> {
  let bytes = text.as_bytes();
  let mut quote = None;
  let mut index = 0;
  while index < bytes.len() {
    let character = bytes[index];
    if let Some(active_quote) = quote {
      if character == active_quote {
        if active_quote == b'`' && bytes.get(index + 1) == Some(&active_quote) {
          index += 2;
          continue;
        }
        quote = None;
      }
      index += 1;
      continue;
    }
    match character {
      b'\'' | b'"' | b'`' => {
        quote = Some(character);
        index += 1;
      }
      byte if byte == delimiter => return Some(index),
      _ => index += 1,
    }
  }
  None
}

type UseTokenKind = TokenKind;
type UseToken = Token;

#[derive(Debug, Clone, PartialEq, Eq)]
enum UseOptionValue {
  Flag,
  String(String),
  Number(String),
  Boolean(bool),
  Identifiers(Vec<String>),
  Numbers(Vec<String>),
  Prior(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UseOption {
  name: String,
  value: UseOptionValue,
}

fn split_use_source(body: &str) -> Result<(&str, Option<&str>), ParseError> {
  let body = body.trim_matches(is_command_whitespace);
  if let Some(quote @ ('\'' | '"')) = body.chars().next() {
    // Paths are literals, not shell strings: preserve backslashes and commas
    // inside quotes, and split options only after the matching closing quote.
    let closing = body
      .char_indices()
      .skip(1)
      .find(|(_, character)| *character == quote)
      .map(|(index, _)| index)
      .ok_or_else(|| ParseError::new("unterminated quoted string"))?;
    let path = &body[1..closing];
    let remainder = body[closing + 1..].trim_matches(is_command_whitespace);
    if path.is_empty() || (!remainder.is_empty() && !remainder.starts_with(',')) {
      return Err(ParseError::new("use expects exactly one path: use <path>"));
    }
    return Ok((path, remainder.strip_prefix(',')));
  }

  let (path_text, option_text) = match body.split_once(',') {
    Some((path, options)) => (path, Some(options)),
    None => (body, None),
  };
  let path_parts: Vec<&str> = path_text
    .split(is_command_whitespace)
    .filter(|part| !part.is_empty())
    .collect();
  if path_parts.len() != 1 {
    return Err(ParseError::new("use expects exactly one path: use <path>"));
  }

  Ok((path_parts[0], option_text))
}

fn parse_use_command(body: &str) -> Result<Command, ParseError> {
  let (path_text, option_text) = split_use_source(body)?;
  let source_text = path_text.to_owned();
  let source = if source_text.contains("://") {
    DataSource::Uri(source_text)
  } else {
    DataSource::LocalPath(source_text)
  };

  let Some(option_text) = option_text else {
    return Ok(Command::Use {
      source,
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
      delimiter: None,
      has_header: None,
    });
  };

  let options = parse_use_options(option_text)?;
  let mut names: Vec<&str> = Vec::with_capacity(options.len());
  for option in &options {
    if names.contains(&option.name.as_str()) {
      return Err(ParseError::new("use option specified more than once"));
    }
    names.push(option.name.as_str());
  }

  let mut is_lazy = false;
  let mut engine: Option<String> = None;
  let mut delimiter: Option<String> = None;
  let mut has_header: Option<bool> = None;

  for option in options {
    match option.name.as_str() {
      "lazy" => {
        if option.value != UseOptionValue::Flag {
          return Err(ParseError::new("use lazy option does not accept a value"));
        }
        is_lazy = true;
      }
      "engine" => match option.value {
        UseOptionValue::String(value) => engine = Some(value.to_lowercase()),
        _ => {
          return Err(ParseError::new("use engine option expects a string value"));
        }
      },
      "delimiter" => match option.value {
        UseOptionValue::String(value) => delimiter = Some(value),
        _ => {
          return Err(ParseError::new(
            "use delimiter option expects a string value",
          ));
        }
      },
      "has_header" => match option.value {
        UseOptionValue::Boolean(value) => has_header = Some(value),
        UseOptionValue::Flag => has_header = Some(true),
        _ => {
          return Err(ParseError::new(
            "use has_header option expects a boolean value",
          ));
        }
      },
      name => return Err(ParseError::new(format!("unknown use option: {name}"))),
    }
  }

  let lazy_engine = if let Some(engine) = engine {
    let engine = match engine.as_str() {
      "duckdb" => LazyEngine::DuckDb,
      "polars" => LazyEngine::Polars,
      _ => return Err(ParseError::new("use engine must be duckdb or polars")),
    };
    if !is_lazy {
      return Err(ParseError::new("use engine option requires lazy mode"));
    }
    Some(engine)
  } else if is_lazy {
    Some(LazyEngine::DuckDb)
  } else {
    None
  };

  Ok(Command::Use {
    source,
    execution_mode: if is_lazy {
      ExecutionMode::Lazy
    } else {
      ExecutionMode::Eager
    },
    lazy_engine,
    delimiter,
    has_header,
  })
}

fn parse_use_options(text: &str) -> Result<Vec<UseOption>, ParseError> {
  let tokens = tokenize_use_options(text)?;
  parse_use_option_tokens(tokens)
}

fn parse_use_option_tokens(tokens: Vec<UseToken>) -> Result<Vec<UseOption>, ParseError> {
  if tokens.is_empty() {
    return Err(ParseError::new(
      "comma must be followed by at least one option",
    ));
  }

  let mut stream = UseTokenStream { tokens, index: 0 };
  let mut options = Vec::new();
  while !stream.at_end() {
    let token = stream.consume().expect("stream is not at end");
    let UseTokenKind::Identifier { quoted: false } = token.kind else {
      return Err(ParseError::new("option names must be identifiers"));
    };
    let name = token.text;
    let mut value = UseOptionValue::Flag;

    if stream.peek_is_symbol("(") {
      stream.consume();
      let mut value_tokens = Vec::new();
      let mut depth = 1;
      while !stream.at_end() && depth > 0 {
        let token = stream.consume().expect("stream is not at end");
        if token.kind == UseTokenKind::Symbol && token.text == "(" {
          depth += 1;
        } else if token.kind == UseTokenKind::Symbol && token.text == ")" {
          depth -= 1;
          if depth == 0 {
            break;
          }
        }
        value_tokens.push(token);
      }
      if depth > 0 {
        return Err(ParseError::new(format!(
          "option {name} is missing closing )"
        )));
      }
      if value_tokens.is_empty() {
        return Err(ParseError::new(format!(
          "option {name} expects at least one value"
        )));
      }
      value = parse_use_parenthesized_value(&name, value_tokens)?;
    }

    if stream.peek_is_symbol("=") {
      stream.consume();
      let Some(value_token) = stream.consume() else {
        return Err(ParseError::new(format!(
          "option {name} requires a value after ="
        )));
      };
      if value_token.kind == UseTokenKind::Symbol
        && matches!(value_token.text.as_str(), "," | "=" | "(" | ")")
      {
        return Err(ParseError::new(format!(
          "option {name} has malformed value"
        )));
      }
      value = match value_token.kind {
        UseTokenKind::Number => UseOptionValue::Number(value_token.text),
        _ => UseOptionValue::String(value_token.text),
      };
    } else if stream.peek_is_kind(&UseTokenKind::Number)
      || stream.peek_is_kind(&UseTokenKind::String)
    {
      return Err(ParseError::new(format!(
        "option {name} value must use option=value syntax"
      )));
    }

    options.push(UseOption { name, value });
  }
  Ok(options)
}

fn parse_use_parenthesized_value(
  name: &str,
  tokens: Vec<UseToken>,
) -> Result<UseOptionValue, ParseError> {
  if name == "title" {
    if tokens.len() != 1
      || !matches!(
        tokens[0].kind,
        UseTokenKind::String | UseTokenKind::Identifier { .. }
      )
    {
      return Err(ParseError::new(
        "option title expects a single text value; quote text containing spaces",
      ));
    }
    return Ok(UseOptionValue::String(tokens[0].text.clone()));
  }
  if name == "delimiter" {
    if tokens.len() != 1
      || !matches!(
        tokens[0].kind,
        UseTokenKind::String | UseTokenKind::Identifier { .. }
      )
    {
      return Err(ParseError::new(
        "option delimiter expects a single string or identifier value",
      ));
    }
    return Ok(UseOptionValue::String(tokens[0].text.clone()));
  }

  if name == "has_header" {
    if tokens.len() != 1 {
      return Err(ParseError::new("option has_header expects true or false"));
    }
    let UseTokenKind::Identifier { quoted: false } = tokens[0].kind else {
      return Err(ParseError::new("option has_header expects true or false"));
    };
    return match tokens[0].text.to_lowercase().as_str() {
      "true" => Ok(UseOptionValue::Boolean(true)),
      "false" => Ok(UseOptionValue::Boolean(false)),
      _ => Err(ParseError::new("option has_header expects true or false")),
    };
  }

  if matches!(name, "saving" | "weights") {
    return Ok(UseOptionValue::String(
      tokens.into_iter().map(|token| token.text).collect(),
    ));
  }

  if matches!(name, "lag" | "lead" | "diff")
    && tokens.len() == 1
    && tokens[0].kind == UseTokenKind::Number
  {
    return Ok(UseOptionValue::Number(tokens[0].text.clone()));
  }

  // Cox takes one strata variable. Matching and its bootstrap still
  // require the numeric count form in their own command parsers.
  if name == "strata"
    && let [token] = tokens.as_slice()
    && matches!(token.kind, UseTokenKind::Identifier { .. })
  {
    return Ok(UseOptionValue::Identifiers(vec![token.text.clone()]));
  }
  if matches!(name, "pmf" | "cdf")
    && tokens.len() == 1
    && matches!(tokens[0].kind, UseTokenKind::Identifier { .. })
    && !(matches!(tokens[0].kind, UseTokenKind::Identifier { quoted: false })
      && matches!(
        tokens[0].text.to_ascii_lowercase().as_str(),
        "true" | "false"
      ))
  {
    return Ok(UseOptionValue::Identifiers(vec![tokens[0].text.clone()]));
  }

  if matches!(
    name,
    "alpha"
      | "blocks"
      | "radius"
      | "kernel"
      | "strata"
      | "baseoutcome"
      | "outcome"
      | "pmf"
      | "cdf"
      | "ll"
      | "ul"
      | "quantile"
      | "lags"
      | "instlag"
      | "maxlag"
      | "n_iter"
      | "ratio"
      | "tol"
      | "knn"
      | "cv"
      | "bootstrap"
      | "seed"
      | "reps"
      | "rseed"
      | "patterns"
      | "folds"
      | "level"
      | "draws"
      | "burnin"
      | "tune"
      | "chains"
      | "thin"
      | "imputations"
      | "diagnostics"
      | "jitter"
      | "max"
  ) {
    let numeric_text: String = tokens.iter().map(|token| token.text.as_str()).collect();
    if numeric_text.parse::<f64>().is_ok() {
      return Ok(UseOptionValue::Number(numeric_text));
    }
    return Err(ParseError::new(format!(
      "option {name} expects a numeric value"
    )));
  }

  if name == "prior" {
    let comma_index = tokens
      .iter()
      .position(|token| token.kind == UseTokenKind::Symbol && token.text == ",");
    let Some(comma_index) = comma_index else {
      return Err(ParseError::new(
        "prior option expects prior(variable, distribution) syntax",
      ));
    };
    if comma_index == 0 || comma_index + 1 == tokens.len() {
      return Err(ParseError::new(
        "prior option expects prior(variable, distribution) syntax",
      ));
    }
    let var_name = tokens[..comma_index]
      .iter()
      .map(|token| token.text.as_str())
      .collect::<String>()
      .trim()
      .to_string();
    let dist_expr = tokens[comma_index + 1..]
      .iter()
      .map(|token| token.text.as_str())
      .collect::<String>()
      .trim()
      .to_string();
    return Ok(UseOptionValue::Prior(var_name, dist_expr));
  }

  if name == "l1_ratio" {
    let mut values = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
      if tokens[index].kind == UseTokenKind::Number {
        values.push(tokens[index].text.clone());
        index += 1;
        continue;
      }
      if tokens[index].kind == UseTokenKind::Symbol
        && matches!(tokens[index].text.as_str(), "-" | "+")
        && tokens
          .get(index + 1)
          .is_some_and(|token| token.kind == UseTokenKind::Number)
      {
        values.push(format!("{}{}", tokens[index].text, tokens[index + 1].text));
        index += 2;
        continue;
      }
      return Err(ParseError::new("option l1_ratio values must be numeric"));
    }
    if values.len() == 1 {
      return Ok(UseOptionValue::Number(values.remove(0)));
    }
    return Ok(UseOptionValue::Numbers(values));
  }

  if matches!(name, "null" | "quantiles" | "radii" | "knots") {
    // Preserve adjacent exponent/sign tokens without changing the shared lexer.
    // Whitespace separates numeric values. Quoted values are not numbers.
    let mut values = Vec::<String>::new();
    let mut previous_end = None;
    for token in tokens {
      if matches!(
        token.kind,
        UseTokenKind::String | UseTokenKind::Identifier { quoted: true }
      ) {
        return Err(ParseError::new(format!(
          "option {name} values must be numeric"
        )));
      }
      if previous_end != Some(token.start) {
        values.push(String::new());
      }
      values
        .last_mut()
        .expect("a numeric token group")
        .push_str(&token.text);
      previous_end = Some(token.end);
    }
    if values.iter().any(|value| value.parse::<f64>().is_err()) {
      return Err(ParseError::new(format!(
        "option {name} values must be numeric"
      )));
    }
    return Ok(UseOptionValue::Numbers(values));
  }

  if name == "start" {
    let mut values = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
      if tokens[index].kind == UseTokenKind::Number {
        values.push(tokens[index].text.clone());
        index += 1;
        continue;
      }
      if tokens[index].kind == UseTokenKind::Symbol
        && matches!(tokens[index].text.as_str(), "-" | "+")
        && tokens
          .get(index + 1)
          .is_some_and(|token| token.kind == UseTokenKind::Number)
      {
        values.push(format!("{}{}", tokens[index].text, tokens[index + 1].text));
        index += 2;
        continue;
      }
      return Err(ParseError::new("option start values must be numeric"));
    }
    return Ok(UseOptionValue::Numbers(values));
  }

  if tokens
    .iter()
    .all(|token| matches!(token.kind, UseTokenKind::Identifier { .. }))
  {
    return Ok(UseOptionValue::Identifiers(
      tokens.into_iter().map(|token| token.text).collect(),
    ));
  }
  Err(ParseError::new(format!(
    "option {name} values must be identifiers"
  )))
}

#[derive(Debug)]
struct UseTokenStream {
  tokens: Vec<UseToken>,
  index: usize,
}

impl UseTokenStream {
  fn at_end(&self) -> bool {
    self.index >= self.tokens.len()
  }

  fn peek_is_symbol(&self, symbol: &str) -> bool {
    self
      .tokens
      .get(self.index)
      .is_some_and(|token| token.kind == UseTokenKind::Symbol && token.text == symbol)
  }

  fn peek_is_kind(&self, kind: &UseTokenKind) -> bool {
    self
      .tokens
      .get(self.index)
      .is_some_and(|token| &token.kind == kind)
  }

  fn consume(&mut self) -> Option<UseToken> {
    let token = self.tokens.get(self.index).cloned();
    self.index += usize::from(token.is_some());
    token
  }
}

/// Tokenize a command using the pinned Python parser's lexical rules.
///
/// Token offsets are Unicode-scalar offsets, matching Python string indexing
/// rather than Rust UTF-8 byte offsets.
pub fn tokenize(text: &str) -> Result<Vec<Token>, ParseError> {
  let characters: Vec<char> = text.chars().collect();
  let mut tokens = Vec::new();
  let mut index = 0;
  while index < characters.len() {
    let character = characters[index];
    if is_command_whitespace(character) {
      index += 1;
      continue;
    }
    if character.is_alphabetic() || character == '_' {
      let start = index;
      index += 1;
      while index < characters.len()
        && (characters[index].is_alphanumeric() || characters[index] == '_')
      {
        index += 1;
      }
      tokens.push(Token {
        kind: TokenKind::Identifier { quoted: false },
        text: characters[start..index].iter().collect(),
        start,
        end: index,
      });
      continue;
    }
    if character == '`' {
      let start = index;
      index += 1;
      let mut value = String::new();
      let mut content_nonempty = false;
      let mut closed = false;
      while index < characters.len() {
        if characters[index] != '`' {
          value.push(characters[index]);
          content_nonempty = true;
          index += 1;
          continue;
        }
        if characters.get(index + 1) == Some(&'`') {
          value.push('`');
          content_nonempty = true;
          index += 2;
          continue;
        }
        index += 1;
        closed = true;
        break;
      }
      if !closed {
        return Err(ParseError::new("unterminated quoted identifier"));
      }
      if !content_nonempty {
        return Err(ParseError::new("quoted identifier cannot be empty"));
      }
      tokens.push(Token {
        kind: TokenKind::Identifier { quoted: true },
        text: value,
        start,
        end: index,
      });
      continue;
    }
    if character.is_numeric()
      || (character == '.'
        && characters
          .get(index + 1)
          .is_some_and(|next| next.is_numeric()))
    {
      let start = index;
      index += 1;
      while index < characters.len() && (characters[index].is_numeric() || characters[index] == '.')
      {
        index += 1;
      }
      let text: String = characters[start..index].iter().collect();
      if text.chars().filter(|character| *character == '.').count() > 1 {
        return Err(ParseError::new(format!("malformed number: {text}")));
      }
      tokens.push(Token {
        kind: TokenKind::Number,
        text,
        start,
        end: index,
      });
      continue;
    }
    if matches!(character, '\'' | '"') {
      let quote = character;
      index += 1;
      let value_start = index;
      while index < characters.len() && characters[index] != quote {
        index += 1;
      }
      if index >= characters.len() {
        return Err(ParseError::new("unterminated quoted string"));
      }
      let text: String = characters[value_start..index].iter().collect();
      index += 1;
      tokens.push(Token {
        kind: TokenKind::String,
        text,
        // Preserve the Python tokenizer's recovered string-token start,
        // which points just after the opening quote.
        start: value_start,
        end: index,
      });
      continue;
    }
    let two_char: String = characters[index..].iter().take(2).collect();
    if matches!(two_char.as_str(), "==" | "!=" | "<=" | ">=") {
      tokens.push(Token {
        kind: TokenKind::Symbol,
        text: two_char,
        start: index,
        end: index + 2,
      });
      index += 2;
      continue;
    }
    if matches!(
      character,
      ',' | '=' | '<' | '>' | '+' | '-' | '*' | '/' | '(' | ')' | ':' | '.' | '#'
    ) {
      tokens.push(Token {
        kind: TokenKind::Symbol,
        text: character.to_string(),
        start: index,
        end: index + 1,
      });
      index += 1;
      continue;
    }
    return Err(ParseError::new(format!(
      "unsupported token in command: {character}"
    )));
  }
  Ok(tokens)
}

fn tokenize_use_options(text: &str) -> Result<Vec<UseToken>, ParseError> {
  tokenize(text)
}

fn parse_row_limit(text: &str, name: &str) -> Result<RowLimit, ParseError> {
  if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
    return Err(ParseError::new(format!(
      "{name} row limit must be a non-negative integer"
    )));
  }
  let canonical = text.trim_start_matches('0');
  let canonical = if canonical.is_empty() { "0" } else { canonical };
  RowLimit::new(canonical).map_err(ParseError::new)
}

fn parse_simple_body(body: &str, allow_symbols: bool) -> Result<SimpleBody, ParseError> {
  parse_simple_body_with_factor_terms(body, allow_symbols, false)
}

fn parse_simple_body_with_factor_terms(
  body: &str,
  allow_symbols: bool,
  allow_factor_terms: bool,
) -> Result<SimpleBody, ParseError> {
  let characters: Vec<char> = body.chars().collect();
  let mut parts = SimpleBody::default();
  let mut index = 0;
  while index < characters.len() {
    while characters
      .get(index)
      .is_some_and(|character| is_command_whitespace(*character))
    {
      index += 1;
    }
    if index >= characters.len() {
      break;
    }

    match characters[index] {
      ',' => {
        index += 1;
        while characters
          .get(index)
          .is_some_and(|character| is_command_whitespace(*character))
        {
          index += 1;
        }
        if index >= characters.len() {
          return Err(ParseError::new(
            "comma must be followed by at least one option",
          ));
        }
        parts.has_options = true;
        break;
      }
      '=' if !(allow_symbols && characters.get(index + 1) == Some(&'=')) => {
        if characters.get(index + 1) == Some(&'=') {
          return Err(ParseError::new("unsupported token in command: =="));
        }
        parts.has_assignment = true;
        parts.assignment_target_missing = parts.arguments.is_empty();
        break;
      }
      _ if is_unsupported_simple_symbol(characters[index], allow_symbols) => {
        return Err(ParseError::new(format!(
          "unsupported token in command: {}",
          characters[index]
        )));
      }
      _ => {
        let mut text = String::new();
        let mut quoted = false;
        let mut backtick_quoted = false;
        loop {
          if index >= characters.len() || is_command_whitespace(characters[index]) {
            break;
          }
          if characters[index] == ',' {
            break;
          }
          if characters[index] == '=' {
            if allow_symbols && characters.get(index + 1) == Some(&'=') {
              text.push_str("==");
              index += 2;
              continue;
            }
            if allow_symbols && matches!(text.chars().last(), Some('<' | '>')) {
              text.push('=');
              index += 1;
              continue;
            }
            break;
          }
          if characters[index] == '!' && allow_symbols && characters.get(index + 1) == Some(&'=') {
            text.push_str("!=");
            index += 2;
            continue;
          }
          if characters[index] == '!' {
            return Err(ParseError::new("unsupported token in command: !"));
          }
          if characters[index].is_alphabetic() || characters[index] == '_' {
            let identifier_start = index;
            index += 1;
            while index < characters.len()
              && (characters[index].is_alphanumeric() || characters[index] == '_')
            {
              index += 1;
            }
            let identifier_is_if = index - identifier_start == 2
              && characters[identifier_start].eq_ignore_ascii_case(&'i')
              && characters[identifier_start + 1].eq_ignore_ascii_case(&'f');
            if identifier_is_if {
              if !text.is_empty() || quoted {
                index = identifier_start;
                break;
              }
              text.push_str("if");
              continue;
            }
            text.extend(&characters[identifier_start..index]);
            continue;
          }
          if allow_factor_terms
            && !quoted
            && characters[index] == '('
            && text.rsplit('#').next() == Some("ib")
          {
            let base_start = index + 1;
            let mut close = base_start;
            while close < characters.len() && characters[close] != ')' {
              close += 1;
            }
            if close >= characters.len() {
              return Err(ParseError::new(
                "factor reference syntax ib(...) is missing closing )",
              ));
            }
            let base = characters[base_start..close]
              .iter()
              .collect::<String>()
              .trim()
              .to_string();
            if base.is_empty() {
              return Err(ParseError::new(
                "factor reference syntax ib(...) requires a level",
              ));
            }
            text.push('(');
            text.push_str(&base);
            text.push(')');
            index = close + 1;
            if characters.get(index) != Some(&'.') {
              return Err(ParseError::new(
                "factor reference syntax ib(...) must be followed by .variable",
              ));
            }
            text.push('.');
            index += 1;
            let variable_start = index;
            if index >= characters.len()
              || !(characters[index].is_alphabetic() || characters[index] == '_')
            {
              return Err(ParseError::new(
                "factor reference syntax ib(...) requires a variable after .",
              ));
            }
            index += 1;
            while index < characters.len()
              && (characters[index].is_alphanumeric() || characters[index] == '_')
            {
              index += 1;
            }
            text.extend(&characters[variable_start..index]);
            continue;
          }
          if allow_factor_terms
            && !quoted
            && characters[index] == '.'
            && text
              .rsplit('#')
              .next()
              .is_some_and(|part| part.eq_ignore_ascii_case("i"))
          {
            if characters
              .get(index + 1)
              .is_some_and(|character| character.is_alphabetic() || *character == '_')
            {
              text.push('.');
              index += 1;
              continue;
            }
            return Err(ParseError::new(
              "factor term syntax i. requires a variable after the dot",
            ));
          }
          if allow_factor_terms
            && !quoted
            && characters[index] == '.'
            && text
              .rsplit('#')
              .next()
              .is_some_and(|part| part.eq_ignore_ascii_case("c"))
          {
            if characters
              .get(index + 1)
              .is_some_and(|character| character.is_alphabetic() || *character == '_')
            {
              text.push('.');
              index += 1;
              continue;
            }
            return Err(ParseError::new(
              "continuous term syntax c. requires a variable after the dot",
            ));
          }
          if allow_factor_terms && !quoted && characters[index] == '#' {
            let width = if characters.get(index + 1) == Some(&'#') {
              2
            } else {
              1
            };
            let right = &characters[index + width..];
            let typed = |value: &str| {
              value.starts_with("ib(")
                || value.get(..2).is_some_and(|prefix| {
                  prefix.eq_ignore_ascii_case("c.") || prefix.eq_ignore_ascii_case("i.")
                })
            };
            if !typed(&text)
              || text.contains('#')
              || !typed(&right.iter().take(3).collect::<String>())
            {
              return Err(ParseError::new(
                "interactions require two typed variables, e.g. i.group##c.x or c.x#c.z",
              ));
            }
            text.push_str(if width == 2 { "##" } else { "#" });
            index += width;
            continue;
          }
          if is_unsupported_simple_symbol(characters[index], allow_symbols) {
            return Err(ParseError::new(format!(
              "unsupported token in command: {}",
              characters[index]
            )));
          }
          if matches!(
            characters[index],
            '+' | '-' | ':' | '/' | '(' | ')' | '*' | '<' | '>'
          ) {
            if allow_symbols {
              text.push(characters[index]);
              index += 1;
              continue;
            }
            return Err(ParseError::new(format!(
              "unsupported token in command: {}",
              characters[index]
            )));
          }
          if characters[index] == '.' && !allow_symbols {
            let numeric_start = text.is_empty()
              && characters
                .get(index + 1)
                .is_some_and(|character| character.is_numeric());
            let numeric_continuation = !text.is_empty()
              && text
                .chars()
                .next()
                .is_some_and(|character| character.is_numeric());
            if !numeric_start && !numeric_continuation {
              return Err(ParseError::new("unsupported token in command: ."));
            }
          }
          if matches!(characters[index], '\'' | '"' | '`') {
            let if_boundary_before_backtick =
              characters[index] == '`' && !quoted && text.eq_ignore_ascii_case("if");
            if ((!text.is_empty() || quoted) && characters[index] != '`')
              || if_boundary_before_backtick
            {
              break;
            }
            let quote = characters[index];
            quoted = true;
            backtick_quoted = backtick_quoted || quote == '`';
            let piece = parse_quoted_piece(&characters, &mut index, quote)?;
            text.push_str(&piece);
            if allow_symbols
              && quote != '`'
              && characters
                .get(index)
                .is_some_and(|next| matches!(next, '\'' | '"'))
            {
              break;
            }
          } else {
            text.push(characters[index]);
            index += 1;
          }
        }
        if !text.is_empty() || quoted {
          let is_if = !quoted && text.eq_ignore_ascii_case("if");
          if is_if {
            parts.has_condition = true;
            let mut lookahead = index;
            while characters
              .get(lookahead)
              .is_some_and(|character| is_command_whitespace(*character))
            {
              lookahead += 1;
            }
            parts.missing_condition_expression = characters
              .get(lookahead)
              .is_none_or(|character| matches!(character, ',' | '='));
            break;
          }
          parts.arguments.push(SimpleArgument {
            text,
            quoted,
            backtick_quoted,
          });
        }
      }
    }
  }
  Ok(parts)
}

fn is_unsupported_simple_symbol(character: char, allow_symbols: bool) -> bool {
  if !allow_symbols {
    return !character.is_alphanumeric()
      && character != '_'
      && character != '.'
      && !matches!(character, '\'' | '"' | '`' | ',' | '=');
  }
  if allow_symbols
    && !character.is_alphanumeric()
    && character != '_'
    && character != '.'
    && !matches!(character, '\'' | '"' | '`' | ',' | '=')
    && !matches!(
      character,
      '+' | '-' | ':' | '/' | '(' | ')' | '*' | '<' | '>' | '!'
    )
  {
    return true;
  }
  let always_unsupported = matches!(
    character,
    '?' | '[' | ']' | '{' | '}' | '%' | '&' | '|' | '^' | '~' | '#'
  );
  let symbol_allowed_for_set = matches!(
    character,
    '+' | '-' | ':' | '/' | '(' | ')' | '*' | '<' | '>'
  );
  let unsupported_known_symbol = matches!(
    character,
    '+' | '-' | ':' | '/' | '(' | ')' | '*' | '<' | '>' | '='
  );
  always_unsupported
    || (unsupported_known_symbol && character != '=' && !(allow_symbols && symbol_allowed_for_set))
    || (character == '=' && !allow_symbols)
}

fn parse_quoted_piece(
  characters: &[char],
  index: &mut usize,
  quote: char,
) -> Result<String, ParseError> {
  *index += 1;
  let mut text = String::new();
  let mut content_nonempty = false;
  while *index < characters.len() {
    if characters[*index] == quote {
      if characters.get(*index + 1) == Some(&quote) && quote == '`' {
        if quote == '`' && !content_nonempty && *index + 2 == characters.len() {
          return Err(ParseError::new("quoted identifier cannot be empty"));
        }
        text.push(quote);
        content_nonempty = true;
        *index += 2;
        continue;
      }
      *index += 1;
      if quote == '`' && !content_nonempty {
        return Err(ParseError::new("quoted identifier cannot be empty"));
      }
      return Ok(text);
    }
    text.push(characters[*index]);
    content_nonempty = true;
    *index += 1;
  }
  Err(ParseError::new(if quote == '`' {
    "unterminated quoted identifier"
  } else {
    "unterminated quoted string"
  }))
}

fn parse_help(body: &str) -> Result<Command, ParseError> {
  let mut words = body
    .split(is_command_whitespace)
    .filter(|word| !word.is_empty());
  let topic = words.next().map(str::to_lowercase);
  if words.next().is_some() {
    return Err(ParseError::new(
      "help expects at most one command name: help <command>",
    ));
  }
  Ok(Command::Help { topic })
}

#[cfg(test)]
mod tests {
  use super::{
    BarCommand, BayesCommand, BayesPlotCommand, BayesPlotKind, BayesPrefixCommand, ByCommand,
    CfRegressCommand, Command, CvelasticnetCommand, CvelasticnetL1Ratio, CvlassoCommand,
    CvridgeCommand, DataSource, DidCommand, DmlCommand, DrDidCommand, DrDidMethod,
    ElasticnetCommand, ExecutionMode, GaussianImputationCommand,
    GaussianImputationDiagnosticsRequest, GenerateBinaryOperator, GenerateExpression,
    HeckmanCommand, HistogramCommand, LassoCommand, LazyEngine, LincomCommand, LogitCommand,
    LowessCommand, NbregCommand, NlCommand, ParseError, PoissonCommand, PostlassoCommand,
    PredictCommand, PredictKind, ProbitCommand, QregCommand, RegressCommand, RegressEstimator,
    RidgeCommand, RowLimit, ScatterCommand, SettingName, SortKey, SpregressCommand,
    SpregressContiguity, SpregressModelType, SqlCommand, StregCommand, StregDistribution,
    StregFrailty, TabulateCommand, TestCommand, TobitCommand, XtLogitCommand, ZinbCommand,
    ZipCommand, parse_command,
  };

  #[test]
  fn unquoted_delimiters_preserve_byte_offsets_and_literal_quoting() {
    for delimiter in *b",:" {
      for prefix in ["λ", "'λ,:篇'", "\"λ,:篇\"", "`λ``,:篇`"] {
        let text = format!("{prefix}{}rest", char::from(delimiter));
        assert_eq!(
          super::first_unquoted_delimiter(&text, delimiter),
          Some(prefix.len())
        );
      }
      for text in [
        "plain λ",
        "'λ,:篇'",
        "\"λ,:篇\"",
        "`λ``,:篇`",
        "'unterminated,:λ",
      ] {
        assert_eq!(
          super::first_unquoted_delimiter(text, delimiter),
          None,
          "{text}"
        );
      }
    }
  }

  #[test]
  fn parses_help_aliases_and_topics() {
    assert_eq!(
      parse_command("help").unwrap(),
      Command::Help { topic: None }
    );
    assert_eq!(parse_command("?").unwrap(), Command::Help { topic: None });
    assert_eq!(
      parse_command("help summarize").unwrap(),
      Command::Help {
        topic: Some("summarize".to_owned()),
      }
    );
    assert_eq!(
      parse_command("? SUMMARIZE").unwrap(),
      Command::Help {
        topic: Some("summarize".to_owned()),
      }
    );
    assert_eq!(
      parse_command("?foo").unwrap(),
      Command::Help {
        topic: Some("foo".to_owned()),
      }
    );
  }

  #[test]
  fn normalizes_command_case_and_whitespace() {
    assert_eq!(
      parse_command("  HELP   SUMMARIZE  ").unwrap(),
      Command::Help {
        topic: Some("summarize".to_owned()),
      }
    );
    assert_eq!(parse_command("\tSTATUS\n").unwrap(), Command::Status);
    assert_eq!(parse_command(" qUiT ").unwrap(), Command::Exit);
  }

  #[test]
  fn parses_status_and_exit_aliases() {
    assert_eq!(parse_command("status").unwrap(), Command::Status);
    assert_eq!(parse_command("exit").unwrap(), Command::Exit);
    assert_eq!(parse_command("quit").unwrap(), Command::Exit);
  }

  #[test]
  fn parses_describe_with_case_and_whitespace_normalization() {
    assert_eq!(parse_command("describe").unwrap(), Command::Describe);
    assert_eq!(
      parse_command("  DESCRIBE\u{1c}").unwrap(),
      Command::Describe
    );
  }

  #[test]
  fn parses_doctor_with_case_and_whitespace_normalization() {
    assert_eq!(parse_command("doctor").unwrap(), Command::Doctor);
    assert_eq!(parse_command("\tDOCTOR\u{1c}").unwrap(), Command::Doctor);
  }

  #[test]
  fn parses_summarize_variables_without_execution() {
    assert_eq!(
      parse_command(" SUMMARIZE ").unwrap(),
      Command::Summarize { variables: vec![] }
    );
    assert_eq!(
      parse_command("summarize age bmi").unwrap(),
      Command::Summarize {
        variables: vec!["age".to_owned(), "bmi".to_owned()],
      }
    );
    assert_eq!(
      parse_command("summarize\u{1c}`bmi-zscore`\u{1d}\"value col\"").unwrap(),
      Command::Summarize {
        variables: vec!["bmi-zscore".to_owned(), "value col".to_owned()],
      }
    );
    assert_eq!(
      parse_command("summarize `x``y` \"report\"").unwrap(),
      Command::Summarize {
        variables: vec!["x`y".to_owned(), "report".to_owned()],
      }
    );
    assert_eq!(
      parse_command("summarize age age").unwrap(),
      Command::Summarize {
        variables: vec!["age".to_owned(), "age".to_owned()],
      }
    );
  }

  #[test]
  fn rejects_invalid_summarize_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "summarize age = other",
        "summarize does not accept assignment syntax",
      ),
      (
        "summarize = age",
        "summarize assignment requires a target before =",
      ),
      (
        "summarize age,",
        "comma must be followed by at least one option",
      ),
      (
        "summarize,",
        "comma must be followed by at least one option",
      ),
      ("summarize if", "missing expression after if"),
      ("summarize age if", "missing expression after if"),
      ("summarize age==x", "unsupported token in command: =="),
      ("summarize age-1", "unsupported token in command: -"),
      ("summarize age+1", "unsupported token in command: +"),
      ("summarize age!x", "unsupported token in command: !"),
      ("summarize age@x", "unsupported token in command: @"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_datasignature_with_case_and_whitespace_normalization() {
    assert_eq!(
      parse_command("datasignature").unwrap(),
      Command::Datasignature
    );
    assert_eq!(
      parse_command("\tDATASIGNATURE\u{1c}").unwrap(),
      Command::Datasignature
    );
  }

  #[test]
  fn parses_codebook_variables_without_execution() {
    assert_eq!(
      parse_command(" CODEBOOK ").unwrap(),
      Command::Codebook { variables: vec![] }
    );
    assert_eq!(
      parse_command("codebook age sex").unwrap(),
      Command::Codebook {
        variables: vec!["age".to_owned(), "sex".to_owned()],
      }
    );
    assert_eq!(
      parse_command("codebook `bmi-zscore` `cost.2024` `x/y`").unwrap(),
      Command::Codebook {
        variables: vec![
          "bmi-zscore".to_owned(),
          "cost.2024".to_owned(),
          "x/y".to_owned(),
        ],
      }
    );
    assert_eq!(
      parse_command("codebook\u{1c}`x y`\u{1d}sex").unwrap(),
      Command::Codebook {
        variables: vec!["x y".to_owned(), "sex".to_owned()],
      }
    );
    assert_eq!(
      parse_command("codebook foo\"bar\"").unwrap(),
      Command::Codebook {
        variables: vec!["foo".to_owned(), "bar".to_owned()],
      }
    );
    assert_eq!(
      parse_command("codebook \"foo\"\"bar\"").unwrap(),
      Command::Codebook {
        variables: vec!["foo".to_owned(), "bar".to_owned()],
      }
    );
    assert_eq!(
      parse_command("codebook \"\"\"\"").unwrap(),
      Command::Codebook {
        variables: vec![String::new(), String::new()],
      }
    );
  }

  #[test]
  fn parses_missing_variables_without_execution() {
    assert_eq!(
      parse_command(" MISSING ").unwrap(),
      Command::Missing { variables: vec![] }
    );
    assert_eq!(
      parse_command("missing cost age").unwrap(),
      Command::Missing {
        variables: vec!["cost".to_owned(), "age".to_owned()],
      }
    );
    assert_eq!(
      parse_command("missing\u{1c}`bmi-zscore`\u{1d}\"value col\"").unwrap(),
      Command::Missing {
        variables: vec!["bmi-zscore".to_owned(), "value col".to_owned()],
      }
    );
  }

  #[test]
  fn parses_duplicates_variables_without_execution() {
    assert_eq!(
      parse_command(" DUPLICATES ").unwrap(),
      Command::Duplicates { variables: vec![] }
    );
    assert_eq!(
      parse_command("duplicates report id label").unwrap(),
      Command::Duplicates {
        variables: vec!["id".to_owned(), "label".to_owned()],
      }
    );
    assert_eq!(
      parse_command("duplicates id label").unwrap(),
      Command::Duplicates {
        variables: vec!["id".to_owned(), "label".to_owned()],
      }
    );
    assert_eq!(
      parse_command("duplicates \"report\"").unwrap(),
      Command::Duplicates { variables: vec![] }
    );
    assert_eq!(
      parse_command("duplicates\u{1c}`report`\u{1d}cost").unwrap(),
      Command::Duplicates {
        variables: vec!["report".to_owned(), "cost".to_owned()],
      }
    );
  }

  #[test]
  fn rejects_invalid_duplicates_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "duplicates id if id > 0",
        "duplicates does not accept if clauses or options",
      ),
      (
        "duplicates id, missing",
        "duplicates does not accept if clauses or options",
      ),
      (
        "duplicates id = other",
        "duplicates does not accept assignment syntax",
      ),
      (
        "duplicates = id",
        "duplicates assignment requires a target before =",
      ),
      (
        "duplicates id,",
        "comma must be followed by at least one option",
      ),
      (
        "duplicates,",
        "comma must be followed by at least one option",
      ),
      ("duplicates if", "missing expression after if"),
      ("duplicates id if", "missing expression after if"),
      ("duplicates id==x", "unsupported token in command: =="),
      ("duplicates id-1", "unsupported token in command: -"),
      ("duplicates id+1", "unsupported token in command: +"),
      ("duplicates id!x", "unsupported token in command: !"),
      ("duplicates id@x", "unsupported token in command: @"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_isid_variables_and_missok_without_execution() {
    assert_eq!(
      parse_command(" ISID patient_id visit ").unwrap(),
      Command::Isid {
        variables: vec!["patient_id".to_owned(), "visit".to_owned()],
        missok: false,
      }
    );
    assert_eq!(
      parse_command("isid\u{1c}`a,b`\u{1d}visit, missok missok").unwrap(),
      Command::Isid {
        variables: vec!["a,b".to_owned(), "visit".to_owned()],
        missok: true,
      }
    );
    assert_eq!(
      parse_command("isid a a").unwrap(),
      Command::Isid {
        variables: vec!["a".to_owned(), "a".to_owned()],
        missok: false,
      }
    );
    assert_eq!(
      parse_command("isid `a``b`").unwrap(),
      Command::Isid {
        variables: vec!["a`b".to_owned()],
        missok: false,
      }
    );
    assert_eq!(
      parse_command("isid \"\"").unwrap(),
      Command::Isid {
        variables: vec![String::new()],
        missok: false,
      }
    );
  }

  #[test]
  fn rejects_invalid_isid_syntax_with_exact_diagnostics() {
    let cases = [
      ("isid", "isid expects at least one key variable"),
      ("isid, missok", "isid expects at least one key variable"),
      ("isid,", "comma must be followed by at least one option"),
      (
        "isid patient_id if visit > 0",
        "isid only accepts a variable list and missok option",
      ),
      (
        "isid patient_id = other",
        "isid only accepts a variable list and missok option",
      ),
      (
        "isid patient_id =",
        "isid assignment requires an expression after =",
      ),
      (
        "isid = patient_id",
        "isid assignment requires a target before =",
      ),
      ("isid patient_id, report", "isid unsupported option: report"),
      (
        "isid patient_id, foo bar",
        "isid unsupported option: bar, foo",
      ),
      (
        "isid patient_id, missok(true)",
        "isid option missok does not accept a value",
      ),
      (
        "isid patient_id, missok 1",
        "option missok value must use option=value syntax",
      ),
      ("isid patient_id if", "missing expression after if"),
      ("isid patient_id==x", "unsupported token in command: =="),
      ("isid patient_id-x", "unsupported token in command: -"),
      ("isid patient_id+x", "unsupported token in command: +"),
      ("isid patient_id!x", "unsupported token in command: !"),
      ("isid patient_id@x", "unsupported token in command: @"),
      ("isid patient_id, MISSOK", "isid unsupported option: MISSOK"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_select_variables_without_execution() {
    assert_eq!(
      parse_command(" SELECT age sex ").unwrap(),
      Command::Select {
        variables: vec!["age".to_owned(), "sex".to_owned()],
      }
    );
    assert_eq!(
      parse_command("select\u{1c}`a,b`\u{1d}\"old name\"").unwrap(),
      Command::Select {
        variables: vec!["a,b".to_owned(), "old name".to_owned()],
      }
    );
    assert_eq!(
      parse_command("select age age").unwrap(),
      Command::Select {
        variables: vec!["age".to_owned(), "age".to_owned()],
      }
    );
  }

  #[test]
  fn rejects_invalid_select_syntax_with_exact_diagnostics() {
    let cases = [
      ("select", "select expects at least one variable"),
      (
        "select age if age > 0",
        "select only accepts a variable list",
      ),
      ("select age, stable", "select only accepts a variable list"),
      ("select age = x", "select only accepts a variable list"),
      ("select = x", "select assignment requires a target before ="),
      (
        "select age =",
        "select assignment requires an expression after =",
      ),
      (
        "select age,",
        "comma must be followed by at least one option",
      ),
      ("select if", "missing expression after if"),
      ("select age==x", "unsupported token in command: =="),
      ("select age-1", "unsupported token in command: -"),
      ("select age+1", "unsupported token in command: +"),
      ("select age!x", "unsupported token in command: !"),
      ("select age@x", "unsupported token in command: @"),
      ("select:age", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_sort_variables_without_execution() {
    assert_eq!(
      parse_command(" SORT age label ").unwrap(),
      Command::Sort {
        variables: vec!["age".to_owned(), "label".to_owned()],
      }
    );
    assert_eq!(
      parse_command("sort\u{1c}`a,b`\u{1d}\"old name\"").unwrap(),
      Command::Sort {
        variables: vec!["a,b".to_owned(), "old name".to_owned()],
      }
    );
    assert_eq!(
      parse_command("sort age age").unwrap(),
      Command::Sort {
        variables: vec!["age".to_owned(), "age".to_owned()],
      }
    );
    assert_eq!(
      parse_command("sort age label now").unwrap(),
      Command::Sort {
        variables: vec!["age".to_owned(), "label".to_owned(), "now".to_owned()],
      }
    );
  }

  #[test]
  fn rejects_invalid_sort_syntax_with_exact_diagnostics() {
    let cases = [
      ("sort", "sort expects at least one variable"),
      ("sort age if age > 0", "sort only accepts a variable list"),
      ("sort age, stable", "sort only accepts a variable list"),
      ("sort age = x", "sort only accepts a variable list"),
      ("sort = x", "sort assignment requires a target before ="),
      (
        "sort age =",
        "sort assignment requires an expression after =",
      ),
      ("sort age,", "comma must be followed by at least one option"),
      ("sort if", "missing expression after if"),
      ("sort age==x", "unsupported token in command: =="),
      ("sort age-1", "unsupported token in command: -"),
      ("sort age+1", "unsupported token in command: +"),
      ("sort age!x", "unsupported token in command: !"),
      ("sort age@x", "unsupported token in command: @"),
      ("sort:age", "unsupported token in command: :"),
      ("sort age:label", "unsupported token in command: :"),
      ("sort age/label", "unsupported token in command: /"),
      ("sort age.label", "unsupported token in command: ."),
      ("sort +age", "unsupported token in command: +"),
      ("sort -age", "unsupported token in command: -"),
      ("sort !age", "unsupported token in command: !"),
      ("sort @age", "unsupported token in command: @"),
      ("sort ``", "quoted identifier cannot be empty"),
      ("sort \"unterminated", "unterminated quoted string"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_gsort_keys_without_execution() {
    assert_eq!(
      parse_command(" GSORT group_id -label ").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: "group_id".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "label".to_owned(),
            descending: true,
          },
        ],
      }
    );
    assert_eq!(
      parse_command("gsort\u{1c}+group_id\u{1d}-label").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: "group_id".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "label".to_owned(),
            descending: true,
          },
        ],
      }
    );
    assert_eq!(
      parse_command("gsort `-score` \"old name\"").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: "-score".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "old name".to_owned(),
            descending: false,
          },
        ],
      }
    );
    assert_eq!(
      parse_command("gsort \"-score\"").unwrap(),
      Command::Gsort {
        keys: vec![SortKey {
          variable: "score".to_owned(),
          descending: true,
        }],
      }
    );
    assert_eq!(
      parse_command("gsort group_id group_id").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: "group_id".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "group_id".to_owned(),
            descending: false,
          },
        ],
      }
    );
    assert_eq!(
      parse_command("gsort+age").unwrap(),
      Command::Gsort {
        keys: vec![SortKey {
          variable: "age".to_owned(),
          descending: false,
        }],
      }
    );
    assert_eq!(
      parse_command("gsort-age").unwrap(),
      Command::Gsort {
        keys: vec![SortKey {
          variable: "age".to_owned(),
          descending: true,
        }],
      }
    );
    assert_eq!(
      parse_command("gsort +age -age").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: "age".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "age".to_owned(),
            descending: true,
          },
        ],
      }
    );
    assert_eq!(
      parse_command("gsort:age age==x").unwrap(),
      Command::Gsort {
        keys: vec![
          SortKey {
            variable: ":age".to_owned(),
            descending: false,
          },
          SortKey {
            variable: "age==x".to_owned(),
            descending: false,
          },
        ],
      }
    );
  }

  #[test]
  fn rejects_invalid_gsort_syntax_with_exact_diagnostics() {
    let cases = [
      ("gsort", "gsort expects at least one variable"),
      (
        "gsort group_id if x > 0",
        "gsort only accepts a signed variable list",
      ),
      (
        "gsort group_id, stable",
        "gsort only accepts a signed variable list",
      ),
      (
        "gsort group_id = x",
        "gsort only accepts a signed variable list",
      ),
      ("gsort = x", "gsort assignment requires a target before ="),
      (
        "gsort group_id =",
        "gsort assignment requires an expression after =",
      ),
      (
        "gsort group_id,",
        "comma must be followed by at least one option",
      ),
      ("gsort,", "comma must be followed by at least one option"),
      ("gsort if", "missing expression after if"),
      (
        "gsort --group_id",
        "gsort keys must use at most one + or - prefix",
      ),
      (
        "gsort ++label",
        "gsort keys must use at most one + or - prefix",
      ),
      (
        "gsort +-label",
        "gsort keys must use at most one + or - prefix",
      ),
      (
        "gsort -",
        "gsort expects a variable after each direction prefix",
      ),
      (
        "gsort +",
        "gsort expects a variable after each direction prefix",
      ),
      (
        "gsort group_id -",
        "gsort expects a variable after each direction prefix",
      ),
      ("gsort age!x", "unsupported token in command: !"),
      ("gsort age@x", "unsupported token in command: @"),
      ("gsort!age", "unsupported token in command: !"),
      ("gsort@age", "unsupported token in command: @"),
      ("gsort?age", "unsupported token in command: ?"),
      ("gsort ``", "quoted identifier cannot be empty"),
      ("gsort \"unterminated", "unterminated quoted string"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_rename_names_without_execution() {
    assert_eq!(
      parse_command(" rename sex gender ").unwrap(),
      Command::Rename {
        old_name: "sex".to_owned(),
        new_name: "gender".to_owned(),
      }
    );
    assert_eq!(
      parse_command("RENAME\u{1c}  `old-name`\u{1d}\"new name\"").unwrap(),
      Command::Rename {
        old_name: "old-name".to_owned(),
        new_name: "new name".to_owned(),
      }
    );
    assert_eq!(
      parse_command("rename old old").unwrap(),
      Command::Rename {
        old_name: "old".to_owned(),
        new_name: "old".to_owned(),
      }
    );
  }

  #[test]
  fn rejects_invalid_rename_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "rename",
        "rename expects exactly two variables: rename old new",
      ),
      (
        "rename old",
        "rename expects exactly two variables: rename old new",
      ),
      (
        "rename old new now",
        "rename expects exactly two variables: rename old new",
      ),
      ("rename if", "missing expression after if"),
      ("rename old if", "missing expression after if"),
      ("rename old new if", "missing expression after if"),
      (
        "rename old if x > 0",
        "rename expects exactly two variables: rename old new",
      ),
      (
        "rename old new if x > 0",
        "rename expects exactly two variables: rename old new",
      ),
      (
        "rename old new, replace",
        "rename expects exactly two variables: rename old new",
      ),
      (
        "rename old new,",
        "comma must be followed by at least one option",
      ),
      (
        "rename=old new",
        "rename assignment requires a target before =",
      ),
      (
        "rename = old",
        "rename assignment requires a target before =",
      ),
      ("rename==old new", "unsupported token in command: =="),
      ("rename:old new", "unsupported token in command: :"),
      ("rename old-new new", "unsupported token in command: -"),
      ("rename old+new new", "unsupported token in command: +"),
      ("rename old@new new", "unsupported token in command: @"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_run_path_without_execution() {
    assert_eq!(
      parse_command(" run analysis.td ").unwrap(),
      Command::Run {
        path: "analysis.td".to_owned(),
      }
    );
    assert_eq!(
      parse_command("RUN\u{1c}analysis.td").unwrap(),
      Command::Run {
        path: "analysis.td".to_owned(),
      }
    );
    assert_eq!(
      parse_command("run \"analysis.td\"").unwrap(),
      Command::Run {
        path: "analysis.td".to_owned(),
      }
    );
    assert_eq!(
      parse_command("run `analysis.td`").unwrap(),
      Command::Run {
        path: "`analysis.td`".to_owned(),
      }
    );
    assert_eq!(
      parse_command("run analysis.td,").unwrap(),
      Command::Run {
        path: "analysis.td,".to_owned(),
      }
    );
  }

  #[test]
  fn parses_run_quoted_paths_as_literals() {
    for (input, expected) in [
      ("run \"a b.td\"", "a b.td"),
      ("run '目录,é script.td'", "目录,é script.td"),
      ("run \"owner's script.td\"", "owner's script.td"),
      (r"run 'C:\new\script.td'", r"C:\new\script.td"),
      ("run 'if = #, script.td'", "if = #, script.td"),
      ("run ' analysis.td '\u{1c}", " analysis.td "),
    ] {
      assert_eq!(
        parse_command(input).unwrap(),
        Command::Run {
          path: expected.into()
        }
      );
    }
    for input in [
      "run ''",
      "run \"\"",
      "run 'a.td', replace",
      "run 'a.td'junk",
    ] {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        "run expects exactly one path: run <script>"
      );
    }
    for input in ["run 'a.td", "run \"a.td"] {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        "unterminated quoted string"
      );
    }
  }

  #[test]
  fn rejects_invalid_run_syntax_with_exact_diagnostics() {
    let cases = [
      ("run", "run expects exactly one path: run <script>"),
      ("run   ", "run expects exactly one path: run <script>"),
      (
        "run a.td b.td",
        "run expects exactly one path: run <script>",
      ),
      (
        "run \"a b.td\" extra",
        "run expects exactly one path: run <script>",
      ),
      (
        "run a.td if x > 0",
        "run expects exactly one path: run <script>",
      ),
      ("run,", "comma must be followed by at least one option"),
      ("run,foo", "unknown command: run"),
      ("run=foo", "run assignment requires a target before ="),
      ("run==foo", "unsupported token in command: =="),
      ("run:foo", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_save_and_export_paths_without_execution() {
    assert_eq!(
      parse_command(" SAVE output.parquet ").unwrap(),
      Command::Save {
        path: "output.parquet".to_owned(),
        replace: false,
      }
    );
    assert_eq!(
      parse_command("export \"my output.parquet\", replace").unwrap(),
      Command::Export {
        path: "my output.parquet".to_owned(),
        replace: true,
      }
    );
    assert_eq!(
      parse_command("save `a,b`, replace replace").unwrap(),
      Command::Save {
        path: "a,b".to_owned(),
        replace: true,
      }
    );
    assert_eq!(
      parse_command("export a==b").unwrap(),
      Command::Export {
        path: "a==b".to_owned(),
        replace: false,
      }
    );
    assert_eq!(
      parse_command("save:out.parquet").unwrap(),
      Command::Save {
        path: ":out.parquet".to_owned(),
        replace: false,
      }
    );
    assert_eq!(
      parse_command("export/out.csv").unwrap(),
      Command::Export {
        path: "/out.csv".to_owned(),
        replace: false,
      }
    );
    assert_eq!(
      parse_command("save \"\"").unwrap(),
      Command::Save {
        path: String::new(),
        replace: false,
      }
    );
  }

  #[test]
  fn rejects_invalid_save_and_export_syntax_with_exact_diagnostics() {
    let cases = [
      ("save", "save expects exactly one path"),
      ("save one two", "save expects exactly one path"),
      ("export", "export expects exactly one path"),
      ("export one two", "export expects exactly one path"),
      (
        "save out if x > 0",
        "save does not accept if clauses or assignment syntax",
      ),
      (
        "export out = x",
        "export does not accept if clauses or assignment syntax",
      ),
      ("save if", "missing expression after if"),
      ("save = out", "save assignment requires a target before ="),
      (
        "export out =",
        "export assignment requires an expression after =",
      ),
      ("save out,", "comma must be followed by at least one option"),
      ("save out, force", "save unsupported option: force"),
      ("export out, REPLACE", "export unsupported option: REPLACE"),
      (
        "save out, replace=true",
        "save option replace does not accept a value",
      ),
      (
        "export out, replace(foo)",
        "export option replace does not accept a value",
      ),
      ("save out@x", "unsupported token in command: @"),
      ("export@out", "unsupported token in command: @"),
      (
        "save out, replace, replace",
        "option names must be identifiers",
      ),
      ("save ``, replace", "quoted identifier cannot be empty"),
      ("export \"unterminated", "unterminated quoted string"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_set_values_without_executing_configuration() {
    assert_eq!(
      parse_command(" SET GRAPH_FORMAT PnG ").unwrap(),
      Command::Set {
        name: SettingName::GraphFormat,
        value: "PnG".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set artifact_dir artifacts/custom").unwrap(),
      Command::Set {
        name: SettingName::ArtifactDir,
        value: "artifacts/custom".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set graph_open \"Off\"").unwrap(),
      Command::Set {
        name: SettingName::GraphOpen,
        value: "Off".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set artifact_dir 'my plots'").unwrap(),
      Command::Set {
        name: SettingName::ArtifactDir,
        value: "my plots".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set graph_format `svg`").unwrap(),
      Command::Set {
        name: SettingName::GraphFormat,
        value: "svg".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set artifact_dir \"\"").unwrap(),
      Command::Set {
        name: SettingName::ArtifactDir,
        value: String::new(),
      }
    );
    assert_eq!(
      parse_command("set graph_open maybe").unwrap(),
      Command::Set {
        name: SettingName::GraphOpen,
        value: "maybe".to_owned(),
      }
    );
    assert_eq!(
      parse_command("set graph_format foo==bar").unwrap(),
      Command::Set {
        name: SettingName::GraphFormat,
        value: "foo==bar".to_owned(),
      }
    );
    for value in ["foo<=bar", "foo>=bar", "<=foo", ">=foo"] {
      assert_eq!(
        parse_command(&format!("set graph_format {value}")).unwrap(),
        Command::Set {
          name: SettingName::GraphFormat,
          value: value.to_owned(),
        },
        "{value:?}"
      );
    }
    for (input, value) in [
      ("set graph_format foo`bar`", "foobar"),
      ("set graph_format \"a\"`b`", "ab"),
      ("set graph_format foo`bar`+x", "foobar+x"),
      ("set graph_format `foo`bar`baz`", "foobarbaz"),
    ] {
      assert_eq!(
        parse_command(input).unwrap(),
        Command::Set {
          name: SettingName::GraphFormat,
          value: value.to_owned(),
        },
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_inspection_commands_and_canonical_limits() {
    assert_eq!(parse_command("count").unwrap(), Command::Count);
    assert_eq!(parse_command(" COUNT ").unwrap(), Command::Count);
    assert_eq!(
      parse_command("head").unwrap(),
      Command::Head {
        limit: RowLimit::default(),
      }
    );
    assert_eq!(
      parse_command("TAIL 000").unwrap(),
      Command::Tail {
        limit: RowLimit::new("0").unwrap(),
      }
    );
    let head = parse_command("head 00018446744073709551616").unwrap();
    assert_eq!(
      head,
      Command::Head {
        limit: RowLimit::new("18446744073709551616").unwrap(),
      }
    );
    let huge = "9".repeat(100);
    let tail = parse_command(&format!("tail {huge}")).unwrap();
    assert_eq!(
      tail,
      Command::Tail {
        limit: RowLimit::new(&huge).unwrap(),
      }
    );
    assert_eq!(
      match parse_command("head 0007").unwrap() {
        Command::Head { limit } => limit.as_decimal().to_owned(),
        other => panic!("unexpected command: {other:?}"),
      },
      "7"
    );
  }

  #[test]
  fn parses_use_sources_modes_and_options() {
    assert_eq!(
      parse_command("use data.parquet").unwrap(),
      Command::Use {
        source: DataSource::LocalPath("data.parquet".to_owned()),
        execution_mode: ExecutionMode::Eager,
        lazy_engine: None,
        delimiter: None,
        has_header: None,
      }
    );
    assert_eq!(
      parse_command("  USE\u{1c}s3://bucket/data.parquet, lazy  ").unwrap(),
      Command::Use {
        source: DataSource::Uri("s3://bucket/data.parquet".to_owned()),
        execution_mode: ExecutionMode::Lazy,
        lazy_engine: Some(LazyEngine::DuckDb),
        delimiter: None,
        has_header: None,
      }
    );
    assert_eq!(
      parse_command("use file.csv, lazy engine=POLARS delimiter=\";\" has_header(false)").unwrap(),
      Command::Use {
        source: DataSource::LocalPath("file.csv".to_owned()),
        execution_mode: ExecutionMode::Lazy,
        lazy_engine: Some(LazyEngine::Polars),
        delimiter: Some(";".to_owned()),
        has_header: Some(false),
      }
    );
    assert_eq!(
      parse_command("use file.csv, has_header(TRUE) delimiter(\"\")").unwrap(),
      Command::Use {
        source: DataSource::LocalPath("file.csv".to_owned()),
        execution_mode: ExecutionMode::Eager,
        lazy_engine: None,
        delimiter: Some(String::new()),
        has_header: Some(true),
      }
    );
    assert_eq!(
      parse_command("use file.csv, has_header").unwrap(),
      Command::Use {
        source: DataSource::LocalPath("file.csv".to_owned()),
        execution_mode: ExecutionMode::Eager,
        lazy_engine: None,
        delimiter: None,
        has_header: Some(true),
      }
    );
  }

  #[test]
  fn rejects_invalid_use_syntax_with_exact_diagnostics() {
    let cases = [
      ("use", "use expects exactly one path: use <path>"),
      (
        "use one.parquet two.parquet",
        "use expects exactly one path: use <path>",
      ),
      (
        "use data.parquet,",
        "comma must be followed by at least one option",
      ),
      (
        "use data.parquet, lazy=true",
        "use lazy option does not accept a value",
      ),
      (
        "use data.parquet, lazy lazy",
        "use option specified more than once",
      ),
      (
        "use data.parquet, engine=duckdb",
        "use engine option requires lazy mode",
      ),
      (
        "use data.parquet, lazy engine=spark",
        "use engine must be duckdb or polars",
      ),
      (
        "use data.parquet, engine",
        "use engine option expects a string value",
      ),
      (
        "use data.parquet, engine=١",
        "use engine option expects a string value",
      ),
      (
        "use data.parquet, delimiter",
        "use delimiter option expects a string value",
      ),
      (
        "use data.parquet, has_header(1)",
        "option has_header expects true or false",
      ),
      ("use data.parquet, unknown", "unknown use option: unknown"),
      (
        "use data.parquet, delimiter()",
        "option delimiter expects at least one value",
      ),
      (
        "use data.parquet, engine()",
        "option engine expects at least one value",
      ),
      (
        "use data.parquet, has_header=",
        "option has_header requires a value after =",
      ),
      (
        "use data.parquet, delimiter(,)",
        "option delimiter expects a single string or identifier value",
      ),
      ("use data.parquet, alpha(1)", "unknown use option: alpha"),
      (
        "use data.parquet, alpha(foo)",
        "option alpha expects a numeric value",
      ),
      ("use data.parquet, saving(1)", "unknown use option: saving"),
      (
        "use data.parquet, prior(x)",
        "prior option expects prior(variable, distribution) syntax",
      ),
      (
        "use data.parquet, prior(x,normal)",
        "unknown use option: prior",
      ),
      (
        "use data.parquet, l1_ratio(foo)",
        "option l1_ratio values must be numeric",
      ),
      (
        "use data.parquet, unknown(1)",
        "option unknown values must be identifiers",
      ),
      (
        "use data.parquet, delimiter=;",
        "unsupported token in command: ;",
      ),
      (
        "use data.parquet, lazy,",
        "option names must be identifiers",
      ),
      ("use, lazy", "unknown command: use"),
      ("use,", "comma must be followed by at least one option"),
      ("use,,", "option names must be identifiers"),
      ("use=data", "use assignment requires a target before ="),
      ("use==data", "unsupported token in command: =="),
      ("use:data", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn accepts_quoted_numeric_limits() {
    for (input, expected) in [
      ("head \"10\"", "10"),
      ("tail '0010'", "10"),
      ("head `0`", "0"),
    ] {
      let command = parse_command(input).unwrap();
      let actual = match command {
        Command::Head { limit } | Command::Tail { limit } => limit.as_decimal().to_owned(),
        other => panic!("unexpected command: {other:?}"),
      };
      assert_eq!(actual, expected);
    }
  }

  #[test]
  fn rejects_invalid_inspection_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "count 1",
        "count does not accept arguments, options, or assignment syntax",
      ),
      ("count if", "missing expression after if"),
      (
        "count, detail",
        "count does not accept arguments, options, or assignment syntax",
      ),
      ("count = 1", "count assignment requires a target before ="),
      ("count == 1", "unsupported token in command: =="),
      ("count -1", "unsupported token in command: -"),
      ("head 5 6", "head accepts at most one row limit"),
      ("head 1.0", "head row limit must be a non-negative integer"),
      ("head 1e2", "head row limit must be a non-negative integer"),
      ("head foo", "head row limit must be a non-negative integer"),
      ("head ١", "head row limit must be a non-negative integer"),
      ("head -1", "unsupported token in command: -"),
      ("head +1", "unsupported token in command: +"),
      (
        "head 1 if x",
        "head does not accept if clauses, options, or assignment syntax",
      ),
      (
        "head 1, detail",
        "head does not accept if clauses, options, or assignment syntax",
      ),
      ("head = 1", "head assignment requires a target before ="),
      ("head == 1", "unsupported token in command: =="),
      ("head,", "comma must be followed by at least one option"),
      ("head 5,", "comma must be followed by at least one option"),
      ("tail 5 6", "tail accepts at most one row limit"),
      ("tail 1.0", "tail row limit must be a non-negative integer"),
      ("tail -1", "unsupported token in command: -"),
      ("tail +1", "unsupported token in command: +"),
      (
        "tail 1 if x",
        "tail does not accept if clauses, options, or assignment syntax",
      ),
      (
        "tail 1, detail",
        "tail does not accept if clauses, options, or assignment syntax",
      ),
      ("tail = 1", "tail assignment requires a target before ="),
      ("tail == 1", "unsupported token in command: =="),
      ("tail,", "comma must be followed by at least one option"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
    assert_eq!(
      parse_command("head \"\"").unwrap_err().to_string(),
      "head row limit must be a non-negative integer"
    );
    assert_eq!(
      parse_command("head ``").unwrap_err().to_string(),
      "quoted identifier cannot be empty"
    );
    assert_eq!(
      parse_command("head \"unterminated")
        .unwrap_err()
        .to_string(),
      "unterminated quoted string"
    );
  }

  #[test]
  fn rejects_invalid_describe_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "describe age",
        "describe does not accept arguments, if clauses, or options",
      ),
      (
        "describe if age > 18",
        "describe does not accept arguments, if clauses, or options",
      ),
      (
        "describe, detail",
        "describe does not accept arguments, if clauses, or options",
      ),
      ("describe,", "comma must be followed by at least one option"),
      (
        "describe age,",
        "comma must be followed by at least one option",
      ),
      (
        "describe=now",
        "describe assignment requires a target before =",
      ),
      ("describe == now", "unsupported token in command: =="),
      ("describe -1", "unsupported token in command: -"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_invalid_doctor_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "doctor foo",
        "doctor does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "doctor if age > 18",
        "doctor does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "doctor, detail",
        "doctor does not accept arguments, if clauses, options, or assignment syntax",
      ),
      ("doctor if", "missing expression after if"),
      ("doctor,", "comma must be followed by at least one option"),
      (
        "doctor foo,",
        "comma must be followed by at least one option",
      ),
      ("doctor=now", "doctor assignment requires a target before ="),
      ("doctor == now", "unsupported token in command: =="),
      ("doctor -1", "unsupported token in command: -"),
      ("doctor +1", "unsupported token in command: +"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_invalid_datasignature_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "datasignature age",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "datasignature if age > 0",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "datasignature if age==x",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "datasignature if age+x",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      (
        "datasignature if age-x",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      ("datasignature age if", "missing expression after if"),
      ("datasignature if, fast", "missing expression after if"),
      ("datasignature if,", "missing expression after if"),
      (
        "datasignature, fast",
        "datasignature does not accept arguments, if clauses, options, or assignment syntax",
      ),
      ("datasignature if", "missing expression after if"),
      (
        "datasignature,",
        "comma must be followed by at least one option",
      ),
      (
        "datasignature age,",
        "comma must be followed by at least one option",
      ),
      (
        "datasignature = value",
        "datasignature assignment requires a target before =",
      ),
      (
        "datasignature=value",
        "datasignature assignment requires a target before =",
      ),
      ("datasignature == now", "unsupported token in command: =="),
      ("datasignature -1", "unsupported token in command: -"),
      ("datasignature +1", "unsupported token in command: +"),
      ("datasignature age==x", "unsupported token in command: =="),
      ("datasignature age-1", "unsupported token in command: -"),
      ("datasignature age+1", "unsupported token in command: +"),
      ("datasignature age!x", "unsupported token in command: !"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_invalid_codebook_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "codebook age if age > 18",
        "codebook does not accept if clauses or options",
      ),
      (
        "codebook age, detail",
        "codebook does not accept if clauses or options",
      ),
      (
        "codebook age = 1",
        "codebook does not accept assignment syntax",
      ),
      (
        "codebook = 1",
        "codebook assignment requires a target before =",
      ),
      (
        "codebook age,",
        "comma must be followed by at least one option",
      ),
      ("codebook if", "missing expression after if"),
      ("codebook -1", "unsupported token in command: -"),
      ("codebook +1", "unsupported token in command: +"),
      ("codebook .", "unsupported token in command: ."),
      ("codebook age@x", "unsupported token in command: @"),
      ("codebook age#x", "unsupported token in command: #"),
      (
        "codebook if`foo`",
        "codebook does not accept if clauses or options",
      ),
      ("codebook age==x", "unsupported token in command: =="),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().message(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_invalid_missing_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "missing age if age > 0",
        "missing does not accept if clauses or options",
      ),
      (
        "missing age, detail",
        "missing does not accept if clauses or options",
      ),
      (
        "missing age = other",
        "missing does not accept assignment syntax",
      ),
      (
        "missing = age",
        "missing assignment requires a target before =",
      ),
      (
        "missing age,",
        "comma must be followed by at least one option",
      ),
      ("missing,", "comma must be followed by at least one option"),
      ("missing if", "missing expression after if"),
      ("missing age==x", "unsupported token in command: =="),
      ("missing age-1", "unsupported token in command: -"),
      ("missing age+1", "unsupported token in command: +"),
      ("missing age!x", "unsupported token in command: !"),
      ("missing age@x", "unsupported token in command: @"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_invalid_set_syntax_with_exact_diagnostics() {
    let cases = [
      ("set", "set expects syntax: set name value"),
      ("set graph_format", "set expects syntax: set name value"),
      (
        "set graph_format png extra",
        "set expects syntax: set name value",
      ),
      (
        "set graph_format png, detail",
        "set expects syntax: set name value",
      ),
      (
        "set graph_format, detail",
        "set expects syntax: set name value",
      ),
      (
        "set graph_format png,",
        "comma must be followed by at least one option",
      ),
      ("set unknown on", "unknown setting: unknown"),
      ("set `graph_format` png", "unknown setting: graph_format"),
      ("set = png", "set assignment requires a target before ="),
      ("set=png", "set assignment requires a target before ="),
      (
        "set graph_format = png",
        "set expects syntax: set name value",
      ),
      ("set if", "missing expression after if"),
      ("set graph_format if", "missing expression after if"),
      (
        "set graph_format foo?bar",
        "unsupported token in command: ?",
      ),
      (
        "set graph_format foo\\bar",
        "unsupported token in command: \\",
      ),
      (
        "set graph_format foo;bar",
        "unsupported token in command: ;",
      ),
      (
        "set graph_format foo@bar",
        "unsupported token in command: @",
      ),
      (
        "set graph_format foo$bar",
        "unsupported token in command: $",
      ),
      (
        "set graph_format foo😀bar",
        "unsupported token in command: 😀",
      ),
      (
        "set graph_format \"a\"\"b\"",
        "set expects syntax: set name value",
      ),
      (
        "set graph_format 'a''b'",
        "set expects syntax: set name value",
      ),
      (
        "set graph_format foo\"bar\"",
        "set expects syntax: set name value",
      ),
      ("set graph_format foo-if", "missing expression after if"),
      ("set graph_format foo.if", "missing expression after if"),
      ("set graph_format \"foo\"if", "missing expression after if"),
      ("set graph_format `foo`if", "missing expression after if"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn rejects_empty_unknown_and_quoted_commands() {
    assert_eq!(
      parse_command("  ").unwrap_err().to_string(),
      "empty command"
    );
    assert_eq!(
      parse_command("unknown").unwrap_err().to_string(),
      "unknown command: unknown"
    );
    assert_eq!(
      parse_command("ÄBC").unwrap_err().to_string(),
      "unknown command: äbc"
    );
    assert_eq!(
      parse_command("ΣTATUS").unwrap_err().to_string(),
      "unknown command: σtatus"
    );
    assert_eq!(
      parse_command("`help`").unwrap_err().to_string(),
      "command must start with an unquoted command name"
    );
  }

  #[test]
  fn rejects_extra_help_words() {
    assert_eq!(
      parse_command("help one two").unwrap_err(),
      ParseError::new("help expects at most one command name: help <command>")
    );
    assert_eq!(
      parse_command("? one two").unwrap_err(),
      ParseError::new("help expects at most one command name: help <command>")
    );
  }

  #[test]
  fn rejects_arguments_for_read_only_and_exit_commands() {
    assert_eq!(
      parse_command("status now").unwrap_err().to_string(),
      "status does not accept arguments, if clauses, options, or assignment syntax"
    );
    assert_eq!(
      parse_command("status, verbose").unwrap_err().to_string(),
      "status does not accept arguments, if clauses, options, or assignment syntax"
    );
    for (input, expected) in [
      ("status -1", "unsupported token in command: -"),
      ("status +1", "unsupported token in command: +"),
      ("status-1", "unsupported token in command: -"),
      ("status+1", "unsupported token in command: +"),
      ("status -", "unsupported token in command: -"),
      ("status +", "unsupported token in command: +"),
      ("status --1", "unsupported token in command: -"),
      ("status ++1", "unsupported token in command: +"),
      ("status -1,", "unsupported token in command: -"),
      ("status +1,", "unsupported token in command: +"),
      (
        "status if x",
        "status does not accept arguments, if clauses, options, or assignment syntax",
      ),
    ] {
      assert_eq!(parse_command(input).unwrap_err().to_string(), expected);
    }
    assert_eq!(
      parse_command("status if").unwrap_err().to_string(),
      "missing expression after if"
    );
    assert_eq!(
      parse_command("exit foo").unwrap_err().to_string(),
      "exit does not accept arguments, if clauses, or options"
    );
    assert_eq!(
      parse_command("quit, now").unwrap_err().to_string(),
      "quit does not accept arguments, if clauses, or options"
    );
    assert_eq!(
      parse_command("status=now").unwrap_err().to_string(),
      "status assignment requires a target before ="
    );
    assert_eq!(
      parse_command("exit=now").unwrap_err().to_string(),
      "exit assignment requires a target before ="
    );
    assert_eq!(
      parse_command("quit=now").unwrap_err().to_string(),
      "quit assignment requires a target before ="
    );
    assert_eq!(
      parse_command("status == now").unwrap_err().to_string(),
      "unsupported token in command: =="
    );
    assert_eq!(
      parse_command("exit == now").unwrap_err().to_string(),
      "unsupported token in command: =="
    );
    for input in ["status,", "status now,", "exit,", "quit ,"] {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        "comma must be followed by at least one option"
      );
    }
    assert_eq!(
      parse_command("help,verbose").unwrap_err().to_string(),
      "unknown command: help"
    );
    assert_eq!(
      parse_command("help , verbose").unwrap_err().to_string(),
      "help expects at most one command name: help <command>"
    );
  }

  #[test]
  fn matches_python_whitespace_and_malformed_quote_diagnostics() {
    assert_eq!(
      parse_command("\u{1c}").unwrap_err().to_string(),
      "empty command"
    );
    assert_eq!(
      parse_command("status\u{1c}now").unwrap_err().to_string(),
      "status does not accept arguments, if clauses, options, or assignment syntax"
    );
    assert_eq!(
      parse_command("help\u{1c},foo").unwrap(),
      Command::Help {
        topic: Some(",foo".to_owned()),
      }
    );
    assert_eq!(
      parse_command("\"").unwrap_err().to_string(),
      "unterminated quoted string"
    );
    assert_eq!(
      parse_command("'").unwrap_err().to_string(),
      "unterminated quoted string"
    );
    assert_eq!(
      parse_command("`").unwrap_err().to_string(),
      "unterminated quoted identifier"
    );
    assert_eq!(
      parse_command("``").unwrap_err().to_string(),
      "quoted identifier cannot be empty"
    );
    assert_eq!(
      parse_command("`foo``").unwrap_err().to_string(),
      "unterminated quoted identifier"
    );
    assert_eq!(
      parse_command("\"foo\"\"").unwrap_err().to_string(),
      "unterminated quoted string"
    );
  }

  #[test]
  fn parses_by_grouped_read_only_children() {
    assert_eq!(
      parse_command("BY sex: summarize age cost").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["sex".to_owned()],
          command: Box::new(Command::Summarize {
            variables: vec!["age".to_owned(), "cost".to_owned()],
          }),
        },
      }
    );
    assert_eq!(
      parse_command("by sex age: count").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["sex".to_owned(), "age".to_owned()],
          command: Box::new(Command::Count),
        },
      }
    );
    assert_eq!(
      parse_command("by `group:key`: summarize `value col`").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["group:key".to_owned()],
          command: Box::new(Command::Summarize {
            variables: vec!["value col".to_owned()],
          }),
        },
      }
    );
    assert_eq!(
      parse_command("by sex: tabulate outcome").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["sex".to_owned()],
          command: Box::new(Command::Tabulate {
            command: TabulateCommand {
              row_variables: vec!["outcome".to_owned()],
              column_variables: Vec::new(),
              row_percent: false,
              column_percent: false,
              include_missing: false,
              nolabel: false,
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_by_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "by sex summarize age",
        "by expects syntax: by group_vars: command",
      ),
      (
        "by : summarize age",
        "by expects at least one grouping variable",
      ),
      (
        "by sex, age: count",
        "by expects at least one grouping variable",
      ),
      ("by sex:", "by expects a command after :"),
      (
        "by sex: by age: count",
        "nested by commands are not supported",
      ),
      ("by sex: help", "help is not supported inside by commands"),
      (
        "by sex: status",
        "status is not supported inside by commands",
      ),
      (
        "by sex: doctor",
        "doctor is not supported inside by commands",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_sql_syntax() {
    assert_eq!(
      parse_command("sql select sex, avg(bmi) as mean_bmi from active group by sex").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select sex, avg(bmi) as mean_bmi from active group by sex".to_owned(),
          into: None,
        },
      }
    );
    assert_eq!(
      parse_command("sql select sex, avg(bmi) from active group by sex into summary").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select sex, avg(bmi) from active group by sex".to_owned(),
          into: Some("summary".to_owned()),
        },
      }
    );
    assert_eq!(
      parse_command("sql select * from active   into summary").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select * from active".to_owned(),
          into: Some("summary".to_owned()),
        },
      }
    );
    assert_eq!(
      parse_command("sql \"\"\"\nselect sex, count(*) as n\nfrom active\n\"\"\"").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select sex, count(*) as n\nfrom active".to_owned(),
          into: None,
        },
      }
    );
    assert_eq!(
      parse_command("sql \"\"\"\nselect sex, count(*) as n\nfrom active\n\"\"\" into grouped")
        .unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select sex, count(*) as n\nfrom active".to_owned(),
          into: Some("grouped".to_owned()),
        },
      }
    );
    assert_eq!(
      parse_command(
        "sql \"\"\"\nselect value, label\nfrom active\norder by value desc, label\n\"\"\" into ordered"
      )
      .unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select value, label\nfrom active\norder by value desc, label".to_owned(),
          into: Some("ordered".to_owned()),
        },
      }
    );
    assert_eq!(
      parse_command("sql select * from active INTO summary").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select * from active".to_owned(),
          into: Some("summary".to_owned()),
        },
      }
    );
    assert_eq!(
      parse_command("sql into active").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "into active".to_owned(),
          into: None,
        },
      }
    );
    assert_eq!(
      parse_command("sql select 1 - 1").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select 1 - 1".to_owned(),
          into: None,
        },
      }
    );
    assert_eq!(
      parse_command("sql select 1; into foo").unwrap(),
      Command::Sql {
        command: SqlCommand {
          query: "select 1;".to_owned(),
          into: Some("foo".to_owned()),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_sql_syntax_with_exact_diagnostics() {
    let cases = [
      ("sql", "sql expects a query"),
      ("sql   ", "sql expects a query"),
      (
        "sql \"\"\"select * from active",
        "sql multiline query is missing closing \"\"\"",
      ),
      ("sql \"\"\"\"\"\"", "sql expects a query"),
      ("sql   \"\"\"   \"\"\"", "sql expects a query"),
      (
        "sql select * from active into",
        "sql into expects syntax: sql <query> into <table>",
      ),
      (
        "sql select * from into",
        "sql into expects syntax: sql <query> into <table>",
      ),
      (
        "sql select * from active into active",
        "sql into cannot use reserved table name: active",
      ),
      (
        "sql select * from active into __tabdat_next",
        "sql into cannot use reserved table name: __tabdat_next",
      ),
      (
        "sql select * from active into bad-name",
        "sql into table name must be an identifier",
      ),
      ("sql:select 1", "unsupported token in command: :"),
      ("sql,foo", "unknown command: sql"),
      ("sql=1", "sql assignment requires a target before ="),
      ("sql==1", "unsupported token in command: =="),
      (
        "sql \"\"\"select * from active\"\"\" extra",
        "sql into expects syntax: sql <query> into <table>",
      ),
      (
        "sql \"\"\"select * from active\"\"\" into",
        "sql into expects syntax: sql <query> into <table>",
      ),
      (
        "sql \"\"\"select * from active\"\"\" into foo bar",
        "sql into expects syntax: sql <query> into <table>",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_regress_syntax() {
    assert_eq!(
      parse_command("regress cost age bmi").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("regress cost age, robust").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("regress cost age, cluster(sex)").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: false,
          cluster_variable: Some("sex".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("regress cost age, noconstant").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("regress cost age, wls(weight) cluster(firm)").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          estimator: RegressEstimator::Wls,
          weight_variable: Some("weight".to_owned()),
          robust: false,
          cluster_variable: Some("firm".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("regress cost age, gls(sigma) robust").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          estimator: RegressEstimator::Gls,
          weight_variable: Some("sigma".to_owned()),
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("REGRESS `total cost` `age value` 'bmi value', noconstant robust").unwrap(),
      Command::Regress {
        command: RegressCommand {
          outcome: "total cost".to_owned(),
          predictors: vec!["age value".to_owned(), "bmi value".to_owned()],
          estimator: RegressEstimator::Ols,
          weight_variable: None,
          robust: true,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_regress_syntax_with_exact_diagnostics() {
    let cases = [
      ("regress", "regress expects syntax: regress <y> <xvars>"),
      (
        "regress cost",
        "regress expects syntax: regress <y> <xvars>",
      ),
      ("regress cost age if", "missing expression after if"),
      (
        "regress cost age, robust cluster(sex)",
        "regress cannot combine robust and cluster",
      ),
      (
        "regress cost age, cluster",
        "regress option cluster expects variables",
      ),
      (
        "regress cost age, cluster()",
        "option cluster expects at least one value",
      ),
      (
        "regress cost age, cluster(sex firm)",
        "regress option cluster expects one variable",
      ),
      (
        "regress cost age, cluster(a) cluster(b)",
        "regress option cluster may only be supplied once",
      ),
      (
        "regress cost age, wls",
        "regress option wls expects variables",
      ),
      (
        "regress cost age, wls()",
        "option wls expects at least one value",
      ),
      (
        "regress cost age, wls(age bmi)",
        "regress option wls expects one variable",
      ),
      (
        "regress cost age, wls(a) wls(b)",
        "regress option wls may only be supplied once",
      ),
      (
        "regress cost age, gls",
        "regress option gls expects variables",
      ),
      (
        "regress cost age, gls()",
        "option gls expects at least one value",
      ),
      (
        "regress cost age, gls(age bmi)",
        "regress option gls expects one variable",
      ),
      (
        "regress cost age, gls(a) gls(b)",
        "regress option gls may only be supplied once",
      ),
      (
        "regress cost age, wls(age) gls(sigma)",
        "regress cannot combine wls and gls",
      ),
      (
        "regress cost age, robust=true",
        "regress option robust does not accept a value",
      ),
      (
        "regress cost age, noconstant=true",
        "regress option noconstant does not accept a value",
      ),
      (
        "regress cost age, invalid",
        "regress unsupported option: invalid",
      ),
      (
        "regress cost age,",
        "comma must be followed by at least one option",
      ),
      ("regress,", "comma must be followed by at least one option"),
      ("regress=", "regress assignment requires a target before ="),
      ("regress==", "unsupported token in command: =="),
      ("regress:cost age", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_logit_and_probit_syntax() {
    assert_eq!(
      parse_command("logit outcome x1 x2").unwrap(),
      Command::Logit {
        command: LogitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("logit outcome x1, robust").unwrap(),
      Command::Logit {
        command: LogitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("LOGIT outcome x1, cluster(group_id)").unwrap(),
      Command::Logit {
        command: LogitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("logit outcome x1, noconstant").unwrap(),
      Command::Logit {
        command: LogitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("probit outcome x1 x2").unwrap(),
      Command::Probit {
        command: ProbitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("probit outcome x1, robust").unwrap(),
      Command::Probit {
        command: ProbitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("PROBIT outcome x1, cluster(group_id)").unwrap(),
      Command::Probit {
        command: ProbitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("probit outcome x1, noconstant").unwrap(),
      Command::Probit {
        command: ProbitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_logit_and_probit_syntax_with_exact_diagnostics() {
    let cases = [
      ("logit", "logit expects syntax: logit <y> <xvars>"),
      ("logit y", "logit expects syntax: logit <y> <xvars>"),
      (
        "logit y x if y == 1",
        "logit expects syntax: logit <y> <xvars>",
      ),
      (
        "logit y x, robust cluster(group)",
        "logit cannot combine robust and cluster",
      ),
      (
        "logit y x, cluster",
        "logit option cluster expects variables",
      ),
      (
        "logit y x, cluster()",
        "option cluster expects at least one value",
      ),
      (
        "logit y x, cluster(group firm)",
        "logit option cluster expects one variable",
      ),
      (
        "logit y x, cluster(a) cluster(b)",
        "logit option cluster may only be supplied once",
      ),
      (
        "logit y x, robust=true",
        "logit option robust does not accept a value",
      ),
      (
        "logit y x, noconstant=true",
        "logit option noconstant does not accept a value",
      ),
      ("logit y x, invalid", "logit unsupported option: invalid"),
      (
        "logit y x,",
        "comma must be followed by at least one option",
      ),
      ("logit,", "comma must be followed by at least one option"),
      ("logit=", "logit assignment requires a target before ="),
      ("logit==", "unsupported token in command: =="),
      ("logit:y x", "unsupported token in command: :"),
      ("probit", "probit expects syntax: probit <y> <xvars>"),
      ("probit y", "probit expects syntax: probit <y> <xvars>"),
      (
        "probit y x if y == 1",
        "probit expects syntax: probit <y> <xvars>",
      ),
      (
        "probit y x, robust cluster(group)",
        "probit cannot combine robust and cluster",
      ),
      (
        "probit y x, cluster",
        "probit option cluster expects variables",
      ),
      (
        "probit y x, cluster()",
        "option cluster expects at least one value",
      ),
      (
        "probit y x, cluster(group firm)",
        "probit option cluster expects one variable",
      ),
      (
        "probit y x, cluster(a) cluster(b)",
        "probit option cluster may only be supplied once",
      ),
      (
        "probit y x, robust=true",
        "probit option robust does not accept a value",
      ),
      (
        "probit y x, noconstant=true",
        "probit option noconstant does not accept a value",
      ),
      ("probit y x, invalid", "probit unsupported option: invalid"),
      (
        "probit y x,",
        "comma must be followed by at least one option",
      ),
      ("probit,", "comma must be followed by at least one option"),
      ("probit=", "probit assignment requires a target before ="),
      ("probit==", "unsupported token in command: =="),
      ("probit:y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_poisson_and_nbreg_syntax() {
    assert_eq!(
      parse_command("poisson outcome x1 x2").unwrap(),
      Command::Poisson {
        command: PoissonCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("poisson outcome x1, robust").unwrap(),
      Command::Poisson {
        command: PoissonCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("POISSON outcome x1, cluster(group_id)").unwrap(),
      Command::Poisson {
        command: PoissonCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("poisson outcome x1, noconstant").unwrap(),
      Command::Poisson {
        command: PoissonCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("poisson `y var` 'x var', cluster(`firm id`)").unwrap(),
      Command::Poisson {
        command: PoissonCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: Some("firm id".to_owned()),
          include_intercept: true,
        },
      }
    );
    let Command::Poisson { command } =
      parse_command("poisson y x, exposure(`person time`) cluster(person)").unwrap()
    else {
      panic!("Poisson exposure option")
    };
    assert_eq!(command.exposure_variable.as_deref(), Some("person time"));
    assert_eq!(command.offset_variable, None);

    assert_eq!(
      parse_command("nbreg outcome x1 x2").unwrap(),
      Command::Nbreg {
        command: NbregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("nbreg outcome x1, robust").unwrap(),
      Command::Nbreg {
        command: NbregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("NBREG outcome x1, cluster(group_id)").unwrap(),
      Command::Nbreg {
        command: NbregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("nbreg outcome x1, noconstant").unwrap(),
      Command::Nbreg {
        command: NbregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("nbreg `y var` 'x var', cluster(`firm id`)").unwrap(),
      Command::Nbreg {
        command: NbregCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          offset_variable: None,
          exposure_variable: None,
          robust: false,
          cluster_variable: Some("firm id".to_owned()),
          include_intercept: true,
        },
      }
    );
    let Command::Nbreg { command } = parse_command("nbreg y x, exposure(time) robust").unwrap()
    else {
      panic!("NB2 exposure option")
    };
    assert_eq!(command.exposure_variable.as_deref(), Some("time"));
    assert_eq!(command.offset_variable, None);
  }

  #[test]
  fn rejects_invalid_poisson_and_nbreg_syntax_with_exact_diagnostics() {
    let cases = [
      ("poisson", "poisson expects syntax: poisson <y> [<xvars>]"),
      (
        "poisson y x if y > 0",
        "poisson expects syntax: poisson <y> [<xvars>]",
      ),
      (
        "poisson y x, robust cluster(group)",
        "poisson cannot combine robust and cluster",
      ),
      (
        "poisson y x, cluster",
        "poisson option cluster expects variables",
      ),
      (
        "poisson y x, cluster()",
        "option cluster expects at least one value",
      ),
      (
        "poisson y x, cluster(group firm)",
        "poisson option cluster expects one variable",
      ),
      (
        "poisson y x, cluster(a) cluster(b)",
        "poisson option cluster may only be supplied once",
      ),
      (
        "poisson y x, exposure(a) exposure(b)",
        "poisson option exposure may only be supplied once",
      ),
      (
        "poisson y x, exposure(a b)",
        "poisson option exposure expects one variable",
      ),
      (
        "poisson y x, offset(log_time) exposure(time)",
        "poisson cannot combine offset and exposure",
      ),
      (
        "poisson y x, robust=true",
        "poisson option robust does not accept a value",
      ),
      (
        "poisson y x, noconstant=true",
        "poisson option noconstant does not accept a value",
      ),
      (
        "poisson y x, invalid",
        "poisson unsupported option: invalid",
      ),
      (
        "poisson y x,",
        "comma must be followed by at least one option",
      ),
      ("poisson,", "comma must be followed by at least one option"),
      ("poisson=", "poisson assignment requires a target before ="),
      ("poisson==", "unsupported token in command: =="),
      ("poisson:y x", "unsupported token in command: :"),
      ("nbreg", "nbreg expects syntax: nbreg <y> [<xvars>]"),
      (
        "nbreg y x if y > 0",
        "nbreg expects syntax: nbreg <y> [<xvars>]",
      ),
      (
        "nbreg y x, robust cluster(group)",
        "nbreg cannot combine robust and cluster",
      ),
      (
        "nbreg y x, cluster",
        "nbreg option cluster expects variables",
      ),
      (
        "nbreg y x, cluster()",
        "option cluster expects at least one value",
      ),
      (
        "nbreg y x, cluster(group firm)",
        "nbreg option cluster expects one variable",
      ),
      (
        "nbreg y x, cluster(a) cluster(b)",
        "nbreg option cluster may only be supplied once",
      ),
      (
        "nbreg y x, exposure(a) exposure(b)",
        "nbreg option exposure may only be supplied once",
      ),
      (
        "nbreg y x, exposure(a b)",
        "nbreg option exposure expects one variable",
      ),
      (
        "nbreg y x, offset(log_time) exposure(time)",
        "nbreg cannot combine offset and exposure",
      ),
      (
        "nbreg y x, robust=true",
        "nbreg option robust does not accept a value",
      ),
      (
        "nbreg y x, noconstant=true",
        "nbreg option noconstant does not accept a value",
      ),
      ("nbreg y x, invalid", "nbreg unsupported option: invalid"),
      (
        "nbreg y x,",
        "comma must be followed by at least one option",
      ),
      ("nbreg,", "comma must be followed by at least one option"),
      ("nbreg=", "nbreg assignment requires a target before ="),
      ("nbreg==", "unsupported token in command: =="),
      ("nbreg:y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_zip_and_zinb_syntax() {
    assert_eq!(
      parse_command("zip outcome x1 x2, inflate(z1 z2)").unwrap(),
      Command::Zip {
        command: ZipCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          inflate_predictors: vec!["z1".to_owned(), "z2".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("zip outcome x1, inflate(z1) robust").unwrap(),
      Command::Zip {
        command: ZipCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("ZIP outcome x1, inflate(z1) cluster(group_id)").unwrap(),
      Command::Zip {
        command: ZipCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("zip outcome x1, inflate(z1) noconstant").unwrap(),
      Command::Zip {
        command: ZipCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("zip `y var` 'x var', inflate(`z var`) cluster(`firm id`)").unwrap(),
      Command::Zip {
        command: ZipCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          inflate_predictors: vec!["z var".to_owned()],
          robust: false,
          cluster_variable: Some("firm id".to_owned()),
          include_intercept: true,
        },
      }
    );

    assert_eq!(
      parse_command("zinb outcome x1 x2, inflate(z1 z2)").unwrap(),
      Command::Zinb {
        command: ZinbCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          inflate_predictors: vec!["z1".to_owned(), "z2".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("zinb outcome x1, inflate(z1) robust").unwrap(),
      Command::Zinb {
        command: ZinbCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("ZINB outcome x1, inflate(z1) cluster(group_id)").unwrap(),
      Command::Zinb {
        command: ZinbCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("zinb outcome x1, inflate(z1) noconstant").unwrap(),
      Command::Zinb {
        command: ZinbCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          inflate_predictors: vec!["z1".to_owned()],
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("zinb `y var` 'x var', inflate(`z var`) cluster(`firm id`)").unwrap(),
      Command::Zinb {
        command: ZinbCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          inflate_predictors: vec!["z var".to_owned()],
          robust: false,
          cluster_variable: Some("firm id".to_owned()),
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_zip_and_zinb_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "zip",
        "zip expects syntax: zip <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zip y",
        "zip expects syntax: zip <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zip y x",
        "zip option inflate expects one-or-more variables",
      ),
      (
        "zip y x if y > 0",
        "zip expects syntax: zip <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zip y x if y > 0, inflate(z)",
        "zip expects syntax: zip <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zip y x = 1",
        "zip expects syntax: zip <y> <xvars>, inflate(<zvars>)",
      ),
      ("zip y x, inflate", "zip option inflate expects variables"),
      (
        "zip y x, inflate()",
        "option inflate expects at least one value",
      ),
      (
        "zip y x, inflate(z1) inflate(z2)",
        "zip option inflate may only be supplied once",
      ),
      (
        "zip y x, inflate(z) robust cluster(group)",
        "zip cannot combine robust and cluster",
      ),
      (
        "zip y x, inflate(z) cluster",
        "zip option cluster expects variables",
      ),
      (
        "zip y x, inflate(z) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "zip y x, inflate(z) cluster(group firm)",
        "zip option cluster expects one variable",
      ),
      (
        "zip y x, inflate(z) cluster(a) cluster(b)",
        "zip option cluster may only be supplied once",
      ),
      (
        "zip y x, inflate(z) robust=true",
        "zip option robust does not accept a value",
      ),
      (
        "zip y x, inflate(z) noconstant=true",
        "zip option noconstant does not accept a value",
      ),
      (
        "zip y x, inflate(z) invalid",
        "zip unsupported option: invalid",
      ),
      ("zip y x,", "comma must be followed by at least one option"),
      ("zip,", "comma must be followed by at least one option"),
      ("zip=", "zip assignment requires a target before ="),
      ("zip==", "unsupported token in command: =="),
      ("zip:y x", "unsupported token in command: :"),
      (
        "zinb",
        "zinb expects syntax: zinb <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zinb y",
        "zinb expects syntax: zinb <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zinb y x",
        "zinb option inflate expects one-or-more variables",
      ),
      (
        "zinb y x if y > 0",
        "zinb expects syntax: zinb <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zinb y x if y > 0, inflate(z)",
        "zinb expects syntax: zinb <y> <xvars>, inflate(<zvars>)",
      ),
      (
        "zinb y x = 1",
        "zinb expects syntax: zinb <y> <xvars>, inflate(<zvars>)",
      ),
      ("zinb y x, inflate", "zinb option inflate expects variables"),
      (
        "zinb y x, inflate()",
        "option inflate expects at least one value",
      ),
      (
        "zinb y x, inflate(z1) inflate(z2)",
        "zinb option inflate may only be supplied once",
      ),
      (
        "zinb y x, inflate(z) robust cluster(group)",
        "zinb cannot combine robust and cluster",
      ),
      (
        "zinb y x, inflate(z) cluster",
        "zinb option cluster expects variables",
      ),
      (
        "zinb y x, inflate(z) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "zinb y x, inflate(z) cluster(group firm)",
        "zinb option cluster expects one variable",
      ),
      (
        "zinb y x, inflate(z) cluster(a) cluster(b)",
        "zinb option cluster may only be supplied once",
      ),
      (
        "zinb y x, inflate(z) robust=true",
        "zinb option robust does not accept a value",
      ),
      (
        "zinb y x, inflate(z) noconstant=true",
        "zinb option noconstant does not accept a value",
      ),
      (
        "zinb y x, inflate(z) invalid",
        "zinb unsupported option: invalid",
      ),
      ("zinb y x,", "comma must be followed by at least one option"),
      ("zinb,", "comma must be followed by at least one option"),
      ("zinb=", "zinb assignment requires a target before ="),
      ("zinb==", "unsupported token in command: =="),
      ("zinb:y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_qreg_syntax() {
    assert_eq!(
      parse_command("qreg outcome x1 x2").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          quantile: "0.5".to_owned(),
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("qreg outcome x1, quantile(0.25)").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          quantile: "0.25".to_owned(),
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("qreg outcome x1, quantile=0.75").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          quantile: "0.75".to_owned(),
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("qreg outcome x1, robust").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          quantile: "0.5".to_owned(),
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("qreg outcome x1, noconstant").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          quantile: "0.5".to_owned(),
          robust: false,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("QREG `y var` 'x var', quantile(0.1) robust noconstant").unwrap(),
      Command::Qreg {
        command: QregCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          quantile: "0.1".to_owned(),
          robust: true,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
  }

  #[test]
  fn qreg_cluster_is_one_explicit_alternative_to_independent_scores() {
    let Command::Qreg { command } =
      parse_command("qreg y x z, cluster(unit) noconstant quantile(.75)").unwrap()
    else {
      panic!("expected qreg")
    };
    assert_eq!(command.cluster_variable.as_deref(), Some("unit"));
    assert_eq!(command.quantile, ".75");
    assert!(!command.robust);
    assert!(!command.include_intercept);
    let mut json = serde_json::to_value(&command).unwrap();
    json.as_object_mut().unwrap().remove("cluster_variable");
    let legacy: QregCommand = serde_json::from_value(json).unwrap();
    assert_eq!(legacy.cluster_variable, None);
    assert!(
      serde_json::to_value(legacy)
        .unwrap()
        .get("cluster_variable")
        .is_none()
    );
  }

  #[test]
  fn rejects_invalid_qreg_syntax_with_exact_diagnostics() {
    let cases = [
      ("qreg", "qreg expects syntax: qreg <y> <xvars>"),
      ("qreg y", "qreg expects syntax: qreg <y> <xvars>"),
      ("qreg y x if y > 0", "qreg expects syntax: qreg <y> <xvars>"),
      ("qreg y x = 1", "qreg expects syntax: qreg <y> <xvars>"),
      ("qreg y x, weight(group)", "qreg unsupported option: weight"),
      ("qreg y x, cluster", "qreg option cluster expects variables"),
      (
        "qreg y x, cluster(a b)",
        "qreg option cluster expects one variable",
      ),
      (
        "qreg y x, robust robust",
        "qreg option robust may only be supplied once",
      ),
      (
        "qreg y x, cluster(a) cluster(b)",
        "qreg option cluster may only be supplied once",
      ),
      (
        "qreg y x, cluster(group) robust",
        "qreg cannot combine robust and cluster",
      ),
      (
        "qreg y x, quantile()",
        "option quantile expects at least one value",
      ),
      (
        "qreg y x, quantile",
        "qreg option quantile expects a numeric value",
      ),
      (
        "qreg y x, quantile(abc)",
        "option quantile expects a numeric value",
      ),
      (
        "qreg y x, quantile=abc",
        "qreg option quantile expects a numeric value",
      ),
      (
        "qreg y x, quantile(0)",
        "qreg option quantile must be between 0 and 1",
      ),
      (
        "qreg y x, quantile(1)",
        "qreg option quantile must be between 0 and 1",
      ),
      (
        "qreg y x, quantile(1.2)",
        "qreg option quantile must be between 0 and 1",
      ),
      (
        "qreg y x, quantile(-0.1)",
        "qreg option quantile must be between 0 and 1",
      ),
      (
        "qreg y x, quantile=1.2",
        "qreg option quantile must be between 0 and 1",
      ),
      (
        "qreg y x, quantile(0.25) quantile(0.5)",
        "qreg option quantile may only be supplied once",
      ),
      (
        "qreg y x, robust=true",
        "qreg option robust does not accept a value",
      ),
      (
        "qreg y x, noconstant=true",
        "qreg option noconstant does not accept a value",
      ),
      ("qreg y x, invalid", "qreg unsupported option: invalid"),
      ("qreg y x,", "comma must be followed by at least one option"),
      ("qreg,", "comma must be followed by at least one option"),
      ("qreg=", "qreg assignment requires a target before ="),
      ("qreg==", "unsupported token in command: =="),
      ("qreg:y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_tobit_syntax() {
    assert_eq!(
      parse_command("tobit outcome x1, ll(0)").unwrap(),
      Command::Tobit {
        command: TobitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          lower_limit: "0".to_owned(),
          upper_limit: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("tobit outcome x1 x2, ll(-1) ul(10) robust").unwrap(),
      Command::Tobit {
        command: TobitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          lower_limit: "-1".to_owned(),
          upper_limit: Some("10".to_owned()),
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("tobit outcome x1, ll(0) cluster(group_id) noconstant").unwrap(),
      Command::Tobit {
        command: TobitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          lower_limit: "0".to_owned(),
          upper_limit: None,
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("tobit outcome x1, ll=0 ul=10").unwrap(),
      Command::Tobit {
        command: TobitCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          lower_limit: "0".to_owned(),
          upper_limit: Some("10".to_owned()),
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("TOBIT `y var` 'x var', ll(0.5) ul(9.5) robust noconstant").unwrap(),
      Command::Tobit {
        command: TobitCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          lower_limit: "0.5".to_owned(),
          upper_limit: Some("9.5".to_owned()),
          robust: true,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_tobit_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "tobit",
        "tobit expects syntax: tobit <y> <xvars>, ll(<num>) [ul(<num>)]",
      ),
      (
        "tobit y",
        "tobit expects syntax: tobit <y> <xvars>, ll(<num>) [ul(<num>)]",
      ),
      ("tobit y x", "tobit option ll expects one numeric value"),
      (
        "tobit y x if y > 0",
        "tobit expects syntax: tobit <y> <xvars>, ll(<num>) [ul(<num>)]",
      ),
      (
        "tobit y x = 1",
        "tobit expects syntax: tobit <y> <xvars>, ll(<num>) [ul(<num>)]",
      ),
      ("tobit y x, ll()", "option ll expects at least one value"),
      ("tobit y x, ll(low)", "option ll expects a numeric value"),
      (
        "tobit y x, ul(1)",
        "tobit option ll expects one numeric value",
      ),
      (
        "tobit y x, ll(0) robust cluster(group)",
        "tobit cannot combine robust and cluster",
      ),
      (
        "tobit y x, ll(0) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "tobit y x, ll(0) cluster(group firm)",
        "tobit option cluster expects one variable",
      ),
      (
        "tobit y x, ll(0) robust=true",
        "tobit option robust does not accept a value",
      ),
      (
        "tobit y x, ll(0) noconstant=true",
        "tobit option noconstant does not accept a value",
      ),
      ("tobit y x, ll", "tobit option ll expects a numeric value"),
      (
        "tobit y x, ll(0) ul",
        "tobit option ul expects a numeric value",
      ),
      (
        "tobit y x, ll(0) ul()",
        "option ul expects at least one value",
      ),
      (
        "tobit y x, ll(0) ul(high)",
        "option ul expects a numeric value",
      ),
      (
        "tobit y x, ll(0) ll(1)",
        "tobit option ll may only be supplied once",
      ),
      (
        "tobit y x, ll(0) ul(1) ul(2)",
        "tobit option ul may only be supplied once",
      ),
      (
        "tobit y x, ll(0) cluster(c1) cluster(c2)",
        "tobit option cluster may only be supplied once",
      ),
      (
        "tobit y x, ll(0) cluster",
        "tobit option cluster expects variables",
      ),
      ("tobit y x, ll(0) foo", "tobit unsupported option: foo"),
      ("tobit:", "unsupported token in command: :"),
      ("tobit=", "tobit assignment requires a target before ="),
      ("tobit==", "unsupported token in command: =="),
      ("tobit,", "comma must be followed by at least one option"),
      (
        "tobit y x,",
        "comma must be followed by at least one option",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_heckman_syntax() {
    assert_eq!(
      parse_command("heckman outcome x1, selectdep(selected) select(z1)").unwrap(),
      Command::Heckman {
        command: HeckmanCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          selection_dependent: "selected".to_owned(),
          selection_predictors: vec!["z1".to_owned()],
          twostep: false,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("heckman outcome x1 x2, selectdep(selected) select(z1 z2) robust").unwrap(),
      Command::Heckman {
        command: HeckmanCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          selection_dependent: "selected".to_owned(),
          selection_predictors: vec!["z1".to_owned(), "z2".to_owned()],
          twostep: false,
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command(
        "heckman outcome x1, selectdep(selected) select(z1) cluster(group_id) noconstant"
      )
      .unwrap(),
      Command::Heckman {
        command: HeckmanCommand {
          outcome: "outcome".to_owned(),
          predictors: vec!["x1".to_owned()],
          selection_dependent: "selected".to_owned(),
          selection_predictors: vec!["z1".to_owned()],
          twostep: false,
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command(
        "HECKMAN `y var` 'x var', selectdep(`sel var`) select(`z var`) robust noconstant"
      )
      .unwrap(),
      Command::Heckman {
        command: HeckmanCommand {
          outcome: "y var".to_owned(),
          predictors: vec!["x var".to_owned()],
          selection_dependent: "sel var".to_owned(),
          selection_predictors: vec!["z var".to_owned()],
          twostep: false,
          robust: true,
          cluster_variable: None,
          include_intercept: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_heckman_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "heckman",
        "heckman expects syntax: heckman <y> <xvars>, selectdep(<var>) select(<vars>)",
      ),
      (
        "heckman y",
        "heckman expects syntax: heckman <y> <xvars>, selectdep(<var>) select(<vars>)",
      ),
      (
        "heckman y x",
        "heckman option selectdep expects one variable",
      ),
      (
        "heckman y x if y > 0",
        "heckman expects syntax: heckman <y> <xvars>, selectdep(<var>) select(<vars>)",
      ),
      (
        "heckman y x = 1",
        "heckman expects syntax: heckman <y> <xvars>, selectdep(<var>) select(<vars>)",
      ),
      (
        "heckman y x, selectdep() select(z)",
        "option selectdep expects at least one value",
      ),
      (
        "heckman y x, selectdep(s t) select(z)",
        "heckman option selectdep expects one variable",
      ),
      (
        "heckman y x, selectdep(s)",
        "heckman option select expects at least one variable",
      ),
      (
        "heckman y x, select(s)",
        "heckman option selectdep expects one variable",
      ),
      (
        "heckman y x, selectdep(s) select()",
        "option select expects at least one value",
      ),
      (
        "heckman y x, selectdep(s) select(z) robust cluster(group)",
        "heckman cannot combine robust and cluster",
      ),
      (
        "heckman y x, selectdep(s) select(z) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "heckman y x, selectdep(s) select(z) cluster(group firm)",
        "heckman option cluster expects one variable",
      ),
      (
        "heckman y x, selectdep(s) select(z) robust=true",
        "heckman option robust does not accept a value",
      ),
      (
        "heckman y x, selectdep(s) select(z) noconstant=true",
        "heckman option noconstant does not accept a value",
      ),
      (
        "heckman y x, selectdep select(z)",
        "heckman option selectdep expects variables",
      ),
      (
        "heckman y x, selectdep(s) select",
        "heckman option select expects variables",
      ),
      (
        "heckman y x, selectdep(s) select(z) cluster",
        "heckman option cluster expects variables",
      ),
      (
        "heckman y x, selectdep(s) selectdep(s2) select(z)",
        "heckman option selectdep may only be supplied once",
      ),
      (
        "heckman y x, selectdep(s) select(z) select(z2)",
        "heckman option select may only be supplied once",
      ),
      (
        "heckman y x, selectdep(s) select(z) cluster(c1) cluster(c2)",
        "heckman option cluster may only be supplied once",
      ),
      (
        "heckman y x, selectdep(s) select(z) foo",
        "heckman unsupported option: foo",
      ),
      (
        "heckman y x, selectdep('s var') select(z)",
        "option selectdep values must be identifiers",
      ),
      (
        "heckman y x, selectdep(s) select('z var')",
        "option select values must be identifiers",
      ),
      (
        "heckman y x, selectdep(s) select(z) cluster('c var')",
        "option cluster values must be identifiers",
      ),
      ("heckman:", "unsupported token in command: :"),
      ("heckman=", "heckman assignment requires a target before ="),
      ("heckman==", "unsupported token in command: =="),
      ("heckman,", "comma must be followed by at least one option"),
      (
        "heckman y x,",
        "comma must be followed by at least one option",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_nl_syntax() {
    assert_eq!(
      parse_command("nl y = a + b*x, params(a b) start(1 2)").unwrap(),
      Command::Nl {
        command: NlCommand {
          gaussian: false,
          outcome: "y".to_owned(),
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("a".to_owned())),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("b".to_owned())),
              operator: GenerateBinaryOperator::Multiply,
              right: Box::new(GenerateExpression::Identifier("x".to_owned())),
            }),
          },
          parameter_names: vec!["a".to_owned(), "b".to_owned()],
          start_values: vec!["1".to_owned(), "2".to_owned()],
          robust: false,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("nl outcome = -b0 + b1*x1, params(b0 b1) start(-0.5 1.5) robust noconstant")
        .unwrap(),
      Command::Nl {
        command: NlCommand {
          gaussian: false,
          outcome: "outcome".to_owned(),
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::UnaryMinus(Box::new(
              GenerateExpression::Identifier("b0".to_owned())
            ))),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("b1".to_owned())),
              operator: GenerateBinaryOperator::Multiply,
              right: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            }),
          },
          parameter_names: vec!["b0".to_owned(), "b1".to_owned()],
          start_values: vec!["-0.5".to_owned(), "1.5".to_owned()],
          robust: true,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("NL `y var` = exp(a + b*`x var`), params(a b) start(1 2) robust").unwrap(),
      Command::Nl {
        command: NlCommand {
          gaussian: false,
          outcome: "y var".to_owned(),
          expression: GenerateExpression::FunctionCall {
            name: "exp".to_owned(),
            arguments: vec![GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("a".to_owned())),
              operator: GenerateBinaryOperator::Add,
              right: Box::new(GenerateExpression::Binary {
                left: Box::new(GenerateExpression::Identifier("b".to_owned())),
                operator: GenerateBinaryOperator::Multiply,
                right: Box::new(GenerateExpression::Identifier("x var".to_owned())),
              }),
            }],
          },
          parameter_names: vec!["a".to_owned(), "b".to_owned()],
          start_values: vec!["1".to_owned(), "2".to_owned()],
          robust: true,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("nl y = a, start(1) params(a)").unwrap(),
      Command::Nl {
        command: NlCommand {
          gaussian: false,
          outcome: "y".to_owned(),
          expression: GenerateExpression::Identifier("a".to_owned()),
          parameter_names: vec!["a".to_owned()],
          start_values: vec!["1".to_owned()],
          robust: false,
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn nl_gaussian_accepts_one_bare_flag_and_preserves_explicit_mean_order() {
    let Command::Nl { command } =
      parse_command("nl y = a+b*x, robust gaussian params(b a) start(0 1)").unwrap()
    else {
      panic!("nl command expected")
    };
    assert!(command.gaussian && command.robust);
    assert_eq!(command.parameter_names, ["b", "a"]);
    assert_eq!(command.start_values, ["0", "1"]);
  }

  #[test]
  fn rejects_invalid_nl_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "nl y = a, params(a) start(0) gaussian gaussian",
        "nl option gaussian may only be supplied once",
      ),
      (
        "nl y = a, params(a) start(0) gaussian(true)",
        "nl option gaussian does not accept a value",
      ),
      (
        "nl",
        "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)",
      ),
      (
        "nl y x",
        "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)",
      ),
      (
        "nl y",
        "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)",
      ),
      (
        "nl if y > 0",
        "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)",
      ),
      (
        "nl y if y > 0",
        "nl expects syntax: nl <y> = <expr>, params(<params>) start(<values>)",
      ),
      (
        "nl y = x",
        "nl option params expects one-or-more parameter names",
      ),
      (
        "nl y = a + b*x, params(a b)",
        "nl option start expects one-or-more numeric values",
      ),
      (
        "nl y = a + b*x, start(1 2)",
        "nl option params expects one-or-more parameter names",
      ),
      (
        "nl y = a + b*x, params(a b) start(1)",
        "nl option start count must match params count",
      ),
      (
        "nl y = a + b*x, params(a b) start(1 two)",
        "option start values must be numeric",
      ),
      (
        "nl y = a + b*x, params(a a) start(1 2)",
        "nl option params must not repeat parameter names",
      ),
      (
        "nl y = a + b*x if y > 0, params(a b) start(1 2)",
        "duplicate if clause",
      ),
      (
        "nl y = a + b*x, robust=true params(a b) start(1 2)",
        "nl option robust does not accept a value",
      ),
      (
        "nl y = a + b*x, noconstant=true params(a b) start(1 2)",
        "nl option noconstant does not accept a value",
      ),
      (
        "nl y = a + b*x, params() start(1)",
        "option params expects at least one value",
      ),
      (
        "nl y = a + b*x, params(a) start()",
        "option start expects at least one value",
      ),
      (
        "nl y = a + b*x, params(a) start(1) cluster(c)",
        "nl unsupported option: cluster",
      ),
      (
        "nl y = a + b*x, params(a) start(1) params(b)",
        "nl option params may only be supplied once",
      ),
      (
        "nl y = a + b*x, params(a) start(1) start(2)",
        "nl option start may only be supplied once",
      ),
      ("nl:", "unsupported token in command: :"),
      ("nl=", "nl assignment requires a target before ="),
      ("nl==", "unsupported token in command: =="),
      ("nl = x", "nl assignment requires a target before ="),
      ("nl y =", "nl assignment requires an expression after ="),
      ("nl == x", "unsupported token in command: =="),
      ("nl y == x", "unsupported token in command: =="),
      (
        "nl y = a + b*x,",
        "nl option params expects one-or-more parameter names",
      ),
      (
        "nl y = a + b*x, params",
        "nl option params expects variables",
      ),
      (
        "nl y = a + b*x, params=a start=1",
        "nl option params expects variables",
      ),
      (
        "nl y = a + b*x, params(a) start",
        "nl option start expects variables",
      ),
      (
        "nl y = a + b*x, params('a') start(1)",
        "option params values must be identifiers",
      ),
      (
        "nl y = a + b*x, params(a) start(1) foo",
        "nl unsupported option: foo",
      ),
      (
        "nl y = a + b*x, params(a) start(1) foo bar",
        "nl unsupported option: bar, foo",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_streg_syntax() {
    assert_eq!(
      parse_command("streg time age income, failure(died) dist(weibull)").unwrap(),
      Command::Streg {
        command: StregCommand {
          hazard_ratios: false,
          time_variable: "time".to_owned(),
          predictors: vec!["age".to_owned(), "income".to_owned()],
          failure_variable: "died".to_owned(),
          distribution: StregDistribution::Weibull,
          frailty: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("streg time age, failure(died) dist(exponential) robust").unwrap(),
      Command::Streg {
        command: StregCommand {
          hazard_ratios: false,
          time_variable: "time".to_owned(),
          predictors: vec!["age".to_owned()],
          failure_variable: "died".to_owned(),
          distribution: StregDistribution::Exponential,
          frailty: None,
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("streg time age, failure(died) dist(weibull) cluster(group_id) noconstant")
        .unwrap(),
      Command::Streg {
        command: StregCommand {
          hazard_ratios: false,
          time_variable: "time".to_owned(),
          predictors: vec!["age".to_owned()],
          failure_variable: "died".to_owned(),
          distribution: StregDistribution::Weibull,
          frailty: None,
          robust: false,
          cluster_variable: Some("group_id".to_owned()),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("STREG `time var` `age var`, failure(`event var`) dist(Weibull)").unwrap(),
      Command::Streg {
        command: StregCommand {
          hazard_ratios: false,
          time_variable: "time var".to_owned(),
          predictors: vec!["age var".to_owned()],
          failure_variable: "event var".to_owned(),
          distribution: StregDistribution::Weibull,
          frailty: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("streg time age, dist(EXPONENTIAL) failure(died)").unwrap(),
      Command::Streg {
        command: StregCommand {
          hazard_ratios: false,
          time_variable: "time".to_owned(),
          predictors: vec!["age".to_owned()],
          failure_variable: "died".to_owned(),
          distribution: StregDistribution::Exponential,
          frailty: None,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    let Command::Streg { command } =
      parse_command("streg time age, failure(died) dist(weibull) frailty(invgauss)").unwrap()
    else {
      panic!("streg")
    };
    assert_eq!(command.frailty, Some(StregFrailty::InverseGaussian));
    let Command::Streg { command } =
      parse_command("streg time age, failure(died) dist(exponential) frailty(invgauss) robust")
        .unwrap()
    else {
      panic!("streg")
    };
    assert_eq!(command.distribution, StregDistribution::Exponential);
    assert_eq!(command.frailty, Some(StregFrailty::InverseGaussian));
    assert!(command.robust);
    let Command::Streg { command } =
      parse_command("streg time age, failure(died) dist(weibull) frailty(gamma)").unwrap()
    else {
      panic!("streg")
    };
    assert_eq!(command.frailty, Some(StregFrailty::Gamma));
    let Command::Streg { command } =
      parse_command("streg time age, failure(died) dist(exponential) frailty(gamma) cluster(id)")
        .unwrap()
    else {
      panic!("streg")
    };
    assert_eq!(command.distribution, StregDistribution::Exponential);
    assert_eq!(command.frailty, Some(StregFrailty::Gamma));
    assert_eq!(command.cluster_variable.as_deref(), Some("id"));
  }

  #[test]
  fn rejects_invalid_streg_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "streg",
        "streg expects syntax: streg <time_var> <xvars>, failure(<event>) dist(...)",
      ),
      (
        "streg time",
        "streg expects syntax: streg <time_var> <xvars>, failure(<event>) dist(...)",
      ),
      (
        "streg time age",
        "streg option failure expects one variable",
      ),
      (
        "streg time age if time > 0, failure(event) dist(weibull)",
        "streg expects syntax: streg <time_var> <xvars>, failure(<event>) dist(...)",
      ),
      (
        "streg time = age",
        "streg expects syntax: streg <time_var> <xvars>, failure(<event>) dist(...)",
      ),
      (
        "streg time age, failure() dist(weibull)",
        "option failure expects at least one value",
      ),
      (
        "streg time age, failure(event event2) dist(weibull)",
        "streg option failure expects one variable",
      ),
      (
        "streg time age, failure(event) dist()",
        "option dist expects at least one value",
      ),
      (
        "streg time age, failure(event) dist(loglogistic)",
        "streg option dist must be weibull, gompertz or exponential",
      ),
      (
        "streg time age, failure(event) dist(weibull) robust cluster(group)",
        "streg cannot combine robust and cluster",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster(group firm)",
        "streg option cluster expects one variable",
      ),
      (
        "streg time age, failure(event) dist(weibull) robust=true",
        "streg option robust does not accept a value",
      ),
      (
        "streg time age, failure(event) dist(weibull) noconstant=true",
        "streg option noconstant does not accept a value",
      ),
      (
        "streg time age, failure(event) dist(weibull) failure(event2)",
        "streg option failure may only be supplied once",
      ),
      (
        "streg time age, failure(event) dist(weibull) dist(exponential)",
        "streg option dist may only be supplied once",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster(a) cluster(b)",
        "streg option cluster may only be supplied once",
      ),
      (
        "streg time age, failure(event) dist(weibull) frailty(lognormal)",
        "streg option frailty must be invgauss or gamma",
      ),
      (
        "streg time age, failure(event) dist(gompertz) frailty(invgauss)",
        "streg option frailty requires dist(exponential) or dist(weibull)",
      ),
      (
        "streg time age, failure(event) dist(weibull) frailty(invgauss) frailty(invgauss)",
        "streg option frailty may only be supplied once",
      ),
      (
        "streg time age, failure(event) dist(weibull) foo",
        "streg unsupported option: foo",
      ),
      (
        "streg time age, failure(event) dist(weibull) foo bar",
        "streg unsupported option: bar, foo",
      ),
      ("streg:", "unsupported token in command: :"),
      ("streg=", "streg assignment requires a target before ="),
      ("streg==", "unsupported token in command: =="),
      ("streg=foo", "streg assignment requires a target before ="),
      ("streg = foo", "streg assignment requires a target before ="),
      ("streg,", "comma must be followed by at least one option"),
      (
        "streg time age,",
        "comma must be followed by at least one option",
      ),
      (
        "streg time age, failure",
        "streg option failure expects variables",
      ),
      (
        "streg time age, failure=event dist=weibull",
        "streg option failure expects variables",
      ),
      (
        "streg time age, failure(event) dist",
        "streg option dist expects variables",
      ),
      (
        "streg time age, failure(event) dist=weibull",
        "streg option dist expects variables",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster",
        "streg option cluster expects variables",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster=group",
        "streg option cluster expects variables",
      ),
      (
        "streg time age, failure('event') dist(weibull)",
        "option failure values must be identifiers",
      ),
      (
        "streg time age, failure(event) dist('weibull')",
        "option dist values must be identifiers",
      ),
      (
        "streg time age, failure(event) dist(weibull) cluster('group')",
        "option cluster values must be identifiers",
      ),
      (
        "streg time age, failure(event)",
        "streg option dist expects one value",
      ),
      (
        "streg time age, robust",
        "streg option failure expects one variable",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_spregress_syntax() {
    assert_eq!(
      parse_command("spregress y x1 x2, coord(lat lon)").unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "y".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          model_type: SpregressModelType::Lag,
          coord_variables: Some(("lat".to_owned(), "lon".to_owned())),
          knn: Some(5),
          weights_file: None,
          id_variable: None,
          contiguity: None,
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command("spregress y x, coord(lat lon) model(error) knn(3) robust").unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "y".to_owned(),
          predictors: vec!["x".to_owned()],
          model_type: SpregressModelType::Error,
          coord_variables: Some(("lat".to_owned(), "lon".to_owned())),
          knn: Some(3),
          weights_file: None,
          id_variable: None,
          contiguity: None,
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("spregress y x, coord(lat lon) model(sarar) knn(3) robust").unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "y".to_owned(),
          predictors: vec!["x".to_owned()],
          model_type: SpregressModelType::Sarar,
          coord_variables: Some(("lat".to_owned(), "lon".to_owned())),
          knn: Some(3),
          weights_file: None,
          id_variable: None,
          contiguity: None,
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("spregress y x1 x2, weights(path/to/w.gal) id(station)").unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "y".to_owned(),
          predictors: vec!["x1".to_owned(), "x2".to_owned()],
          model_type: SpregressModelType::Lag,
          coord_variables: None,
          knn: None,
          weights_file: Some("path/to/w.gal".to_owned()),
          id_variable: Some("station".to_owned()),
          contiguity: Some(SpregressContiguity::Queen),
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command(
        "spregress y x, weights(w.shp) id(station) contiguity(rook) model(error) robust"
      )
      .unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "y".to_owned(),
          predictors: vec!["x".to_owned()],
          model_type: SpregressModelType::Error,
          coord_variables: None,
          knn: None,
          weights_file: Some("w.shp".to_owned()),
          id_variable: Some("station".to_owned()),
          contiguity: Some(SpregressContiguity::Rook),
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("SPREGRESS `outcome var` `pred var`, coord(`lat var` `lon var`)").unwrap(),
      Command::Spregress {
        command: SpregressCommand {
          outcome: "outcome var".to_owned(),
          predictors: vec!["pred var".to_owned()],
          model_type: SpregressModelType::Lag,
          coord_variables: Some(("lat var".to_owned(), "lon var".to_owned())),
          knn: Some(5),
          weights_file: None,
          id_variable: None,
          contiguity: None,
          robust: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_spregress_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "spregress",
        "spregress expects syntax: spregress <y> <xvars>, [coord(<lat_var> <lon_var>) [knn(<k>)] | weights(<path_to_file>) id(<id_var>) [contiguity(queen|rook)]] [model(<lag|error|sarar>) robust]",
      ),
      (
        "spregress y",
        "spregress expects syntax: spregress <y> <xvars>, [coord(<lat_var> <lon_var>) [knn(<k>)] | weights(<path_to_file>) id(<id_var>) [contiguity(queen|rook)]] [model(<lag|error|sarar>) robust]",
      ),
      (
        "spregress y x",
        "spregress requires either coord() or weights() option",
      ),
      (
        "spregress y x if y > 0, coord(lat lon)",
        "spregress expects syntax: spregress <y> <xvars>, [coord(<lat_var> <lon_var>) [knn(<k>)] | weights(<path_to_file>) id(<id_var>) [contiguity(queen|rook)]] [model(<lag|error|sarar>) robust]",
      ),
      (
        "spregress y = x, coord(lat lon)",
        "spregress expects syntax: spregress <y> <xvars>, [coord(<lat_var> <lon_var>) [knn(<k>)] | weights(<path_to_file>) id(<id_var>) [contiguity(queen|rook)]] [model(<lag|error|sarar>) robust]",
      ),
      ("spregress:", "unsupported token in command: :"),
      (
        "spregress=",
        "spregress assignment requires a target before =",
      ),
      ("spregress==", "unsupported token in command: =="),
      (
        "spregress=foo",
        "spregress assignment requires a target before =",
      ),
      (
        "spregress = foo",
        "spregress assignment requires a target before =",
      ),
      (
        "spregress,",
        "comma must be followed by at least one option",
      ),
      (
        "spregress y x,",
        "comma must be followed by at least one option",
      ),
      (
        "spregress y x, coord(lat lon) weights(w.gal) id(station)",
        "spregress option coord and weights are mutually exclusive",
      ),
      (
        "spregress y x, coord(lat)",
        "spregress option coord expects exactly two variables representing latitude and longitude coordinates",
      ),
      (
        "spregress y x, coord(lat lon alt)",
        "spregress option coord expects exactly two variables representing latitude and longitude coordinates",
      ),
      (
        "spregress y x, coord",
        "spregress option coord expects variables",
      ),
      (
        "spregress y x, coord()",
        "option coord expects at least one value",
      ),
      (
        "spregress y x, coord(lat lon) coord(lat2 lon2)",
        "spregress option coord may only be supplied once",
      ),
      (
        "spregress y x, coord(lat lon) id(station)",
        "spregress option id can only be used with weights() option",
      ),
      (
        "spregress y x, coord(lat lon) contiguity(queen)",
        "spregress option contiguity can only be used with weights() option",
      ),
      (
        "spregress y x, coord(lat lon) knn(-1)",
        "spregress option knn must be at least 1",
      ),
      (
        "spregress y x, coord(lat lon) knn(0)",
        "spregress option knn must be at least 1",
      ),
      (
        "spregress y x, coord(lat lon) knn(3.5)",
        "spregress option knn expects an integer value",
      ),
      (
        "spregress y x, coord(lat lon) knn",
        "spregress option knn expects an integer value",
      ),
      (
        "spregress y x, coord(lat lon) knn()",
        "option knn expects at least one value",
      ),
      (
        "spregress y x, coord(lat lon) knn(3) knn(4)",
        "spregress option knn may only be supplied once",
      ),
      (
        "spregress y x, coord(lat lon) model(invalid)",
        "spregress option model must be 'lag', 'error', or 'sarar'",
      ),
      (
        "spregress y x, coord(lat lon) model(LAG)",
        "spregress option model must be 'lag', 'error', or 'sarar'",
      ),
      (
        "spregress y x, coord(lat lon) model",
        "spregress option model expects a value",
      ),
      (
        "spregress y x, coord(lat lon) model()",
        "option model expects at least one value",
      ),
      (
        "spregress y x, coord(lat lon) model(lag error)",
        "spregress option model expects one value",
      ),
      (
        "spregress y x, coord(lat lon) model(lag) model(error)",
        "spregress option model may only be supplied once",
      ),
      (
        "spregress y x, weights(w.shp)",
        "spregress option id() is required when weights() is specified",
      ),
      (
        "spregress y x, weights(w.shp) id(station) knn(3)",
        "spregress option knn/coord can only be used with coord() option",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity(invalid)",
        "spregress option contiguity must be 'queen' or 'rook'",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity(QUEEN)",
        "spregress option contiguity must be 'queen' or 'rook'",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity",
        "spregress option contiguity expects a value",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity()",
        "option contiguity expects at least one value",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity(queen rook)",
        "spregress option contiguity expects one value",
      ),
      (
        "spregress y x, weights(w.shp) id(station) contiguity(queen) contiguity(rook)",
        "spregress option contiguity may only be supplied once",
      ),
      (
        "spregress y x, weights(w.shp) id",
        "spregress option id expects a value",
      ),
      (
        "spregress y x, weights(w.shp) id()",
        "option id expects at least one value",
      ),
      (
        "spregress y x, weights(w.shp) id(station1 station2)",
        "spregress option id expects one value",
      ),
      (
        "spregress y x, weights(w.shp) id(station1) id(station2)",
        "spregress option id may only be supplied once",
      ),
      (
        "spregress y x, weights id(station)",
        "spregress option weights expects a path",
      ),
      (
        "spregress y x, weights() id(station)",
        "option weights expects at least one value",
      ),
      (
        "spregress y x, weights(w1) weights(w2) id(station)",
        "spregress option weights may only be supplied once",
      ),
      (
        "spregress y x, coord(lat lon) robust=true",
        "spregress option robust does not accept a value",
      ),
      (
        "spregress y x, coord(lat lon) robust(foo)",
        "spregress option robust does not accept a value",
      ),
      (
        "spregress y x, coord(lat lon) invalid_opt",
        "spregress unsupported option: invalid_opt",
      ),
      (
        "spregress y x, coord(lat lon) invalid_opt2 invalid_opt1",
        "spregress unsupported option: invalid_opt1, invalid_opt2",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_bayes_prefix_syntax() {
    assert_eq!(
      parse_command("bayes: regress y x").unwrap(),
      Command::BayesPrefix {
        command: BayesPrefixCommand {
          command: Box::new(Command::Regress {
            command: RegressCommand {
              outcome: "y".to_string(),
              predictors: vec!["x".to_string()],
              estimator: RegressEstimator::Ols,
              weight_variable: None,
              robust: false,
              cluster_variable: None,
              include_intercept: true,
            },
          }),
          draws: None,
          burnin: None,
          chains: None,
          thin: None,
          seed: None,
          priors: Vec::new(),
        },
      }
    );

    let cmd1 = "bayes, draws(500) burnin(200) chains(2) thin(2) seed(123): regress y x";
    assert_eq!(
      parse_command(cmd1).unwrap(),
      Command::BayesPrefix {
        command: BayesPrefixCommand {
          command: Box::new(Command::Regress {
            command: RegressCommand {
              outcome: "y".to_string(),
              predictors: vec!["x".to_string()],
              estimator: RegressEstimator::Ols,
              weight_variable: None,
              robust: false,
              cluster_variable: None,
              include_intercept: true,
            },
          }),
          draws: Some(500),
          burnin: Some(200),
          chains: Some(2),
          thin: Some(2),
          seed: Some(123),
          priors: Vec::new(),
        },
      }
    );

    let cmd2 = "bayes, prior(x, normal(0, 10)) prior(intercept, uniform(-5, 5)): logit y x";
    assert_eq!(
      parse_command(cmd2).unwrap(),
      Command::BayesPrefix {
        command: BayesPrefixCommand {
          command: Box::new(Command::Logit {
            command: LogitCommand {
              outcome: "y".to_string(),
              predictors: vec!["x".to_string()],
              robust: false,
              cluster_variable: None,
              include_intercept: true,
            },
          }),
          draws: None,
          burnin: None,
          chains: None,
          thin: None,
          seed: None,
          priors: vec![
            ("x".to_string(), "normal(0,10)".to_string()),
            ("intercept".to_string(), "uniform(-5,5)".to_string()),
          ],
        },
      }
    );
  }

  #[test]
  fn parses_gaussian_multiple_imputation_command_with_options_in_any_order() {
    let command = parse_command(
      "mi gaussian y x1 x2, thin(1000) into(completed summaries) id(source_row) burnin(500) seed(1401) imputations(10)",
    )
    .unwrap();
    assert_eq!(
      command,
      Command::GaussianImputation {
        command: GaussianImputationCommand {
          outcome: "y".to_string(),
          predictors: ["x1".to_string(), "x2".to_string()],
          id: "source_row".to_string(),
          seed: 1401,
          imputations: 10,
          burnin: 500,
          thin: 1000,
          completed_table: "completed".to_string(),
          estimates_table: "summaries".to_string(),
          analysis: tabdat_domain::GaussianImputationAnalysis::Ols,
          joint: false,
          diagnostics: None,
        },
      }
    );
    let parsed = parse_command(
      "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries) analysis(logit) joint",
    )
    .unwrap();
    let Command::GaussianImputation { command } = parsed else {
      panic!("expected imputation command");
    };
    assert_eq!(
      command.analysis,
      tabdat_domain::GaussianImputationAnalysis::Logit
    );
    assert!(command.joint);

    let diagnostics = parse_command(
      "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries trace) analysis(logit) joint diagnostics(1000)",
    )
    .unwrap();
    let Command::GaussianImputation { command } = diagnostics else {
      panic!("expected imputation command");
    };
    assert_eq!(
      command.diagnostics,
      Some(GaussianImputationDiagnosticsRequest {
        draws: 1000,
        trace_table: "trace".to_owned(),
      })
    );
  }

  #[test]
  fn rejects_invalid_gaussian_multiple_imputation_scope() {
    let valid_options =
      "id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries)";
    let cases = [
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries) joint(yes)",
        "mi gaussian joint is a flag without a value",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries) analysis(probit)",
        "mi gaussian analysis() expects ols or logit",
      ),
      (
        "mi gaussian y x1 x2",
        "mi gaussian expects syntax: mi gaussian y x1 x2, id(source_row) seed(integer) imputations(integer) burnin(integer) thin(integer) into(completed estimates)",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(1) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian imputations() must be from 2 to 100",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(10001) thin(1000) into(completed summaries)",
        "mi gaussian burnin() must be from 0 to 10000",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(0) into(completed summaries)",
        "mi gaussian thin() must be from 1 to 10000",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1.0) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian seed() expects an integer",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1 401) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian seed() expects an integer",
      ),
      (
        "mi gaussian y x1 x2, id(imputation) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian variable name imputation is reserved for generated output",
      ),
      (
        "mi gaussian y intercept x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian predictor name intercept is reserved for fit summaries",
      ),
      (
        "mi gaussian y x1 x1, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian outcome, predictors, and id must be distinct",
      ),
      (
        "mi gaussian 1 x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries)",
        "mi gaussian expects syntax: mi gaussian y x1 x2, id(source_row) seed(integer) imputations(integer) burnin(integer) thin(integer) into(completed estimates)",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed completed)",
        "mi gaussian into() table identifiers must be distinct",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000)",
        "mi gaussian requires into()",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) diagnostics(1000) into(completed summaries)",
        "mi gaussian diagnostics requires into(completed estimates trace)",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed summaries trace)",
        "mi gaussian into() expects completed and estimates table identifiers",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) diagnostics(99) into(completed summaries trace)",
        "mi gaussian diagnostics() must be from 100 to 2000",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) diagnostics(2001) into(completed summaries trace)",
        "mi gaussian diagnostics() must be from 100 to 2000",
      ),
      (
        "mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(active summaries)",
        "sql into cannot use reserved table name: active",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }

    assert!(parse_command(&format!("mi gaussian y x1 x2, {valid_options}")).is_ok());
  }

  #[test]
  fn rejects_invalid_bayes_prefix_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "bayes: codebook",
        "bayes prefix only supports regress, logit and sureg commands",
      ),
      (
        "bayes: summarize",
        "bayes prefix only supports regress, logit and sureg commands",
      ),
      (
        "bayes: probit y x",
        "bayes prefix only supports regress, logit and sureg commands",
      ),
      ("bayes:", "bayes expects a command after :"),
      ("bayes: ", "bayes expects a command after :"),
      (
        "bayes, draws(100)",
        "bayes prefix expects syntax: bayes [, options]: command",
      ),
      (
        "bayes draws(100): regress y x",
        "bayes prefix options must start with a comma",
      ),
      (
        "bayes, invalid(1): regress y x",
        "option invalid values must be identifiers",
      ),
      (
        "bayes, invalid: regress y x",
        "unsupported bayes option: invalid",
      ),
      (
        "bayes, draws(abc): regress y x",
        "option draws expects a numeric value",
      ),
      (
        "bayes, draws=abc: regress y x",
        "draws must be a numeric value",
      ),
      (
        "bayes, prior(x): regress y x",
        "prior option expects prior(variable, distribution) syntax",
      ),
      (
        "bayes, prior: regress y x",
        "prior expects (variable, distribution)",
      ),
      (
        "bayes, prior(x, normal): codebook",
        "bayes prefix only supports regress, logit and sureg commands",
      ),
      (
        "bayes,",
        "bayes prefix expects syntax: bayes [, options]: command",
      ),
      (
        "bayes, : regress y x",
        "comma must be followed by at least one option",
      ),
      ("bayes", "bayes expects syntax: bayes linear <y> <xvars>"),
      (
        "bayes linear",
        "bayes expects syntax: bayes linear <y> <xvars>",
      ),
      ("bayes = 1", "bayes assignment requires a target before ="),
      ("bayes == 1", "unsupported token in command: =="),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_regularized_regression_syntax() {
    assert_eq!(
      parse_command("lasso linear cost age bmi").unwrap(),
      Command::Lasso {
        command: LassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          alpha: "1.0".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("lasso linear cost age, alpha(0.25)").unwrap(),
      Command::Lasso {
        command: LassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "0.25".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("lasso linear cost age, noconstant").unwrap(),
      Command::Lasso {
        command: LassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("LASSO linear `cost var` `age var`, alpha(0.5) noconstant").unwrap(),
      Command::Lasso {
        command: LassoCommand {
          outcome: "cost var".to_owned(),
          predictors: vec!["age var".to_owned()],
          alpha: "0.5".to_owned(),
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("postlasso linear cost age bmi").unwrap(),
      Command::Postlasso {
        command: PostlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          alpha: "1.0".to_owned(),
          robust: false,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("postlasso linear cost age, alpha(0.25)").unwrap(),
      Command::Postlasso {
        command: PostlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "0.25".to_owned(),
          robust: false,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("postlasso linear cost age, robust").unwrap(),
      Command::Postlasso {
        command: PostlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          robust: true,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("postlasso linear cost age, noconstant").unwrap(),
      Command::Postlasso {
        command: PostlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          robust: false,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("postlasso linear cost age, robust alpha(0.1) noconstant").unwrap(),
      Command::Postlasso {
        command: PostlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "0.1".to_owned(),
          robust: true,
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("ridge linear cost age bmi").unwrap(),
      Command::Ridge {
        command: RidgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          alpha: "1.0".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("ridge linear cost age, alpha(0.25)").unwrap(),
      Command::Ridge {
        command: RidgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "0.25".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("ridge linear cost age, noconstant").unwrap(),
      Command::Ridge {
        command: RidgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("elasticnet linear cost age bmi").unwrap(),
      Command::Elasticnet {
        command: ElasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          alpha: "1.0".to_owned(),
          l1_ratio: "0.5".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("elasticnet linear cost age, alpha(0.25) l1_ratio(0.75)").unwrap(),
      Command::Elasticnet {
        command: ElasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "0.25".to_owned(),
          l1_ratio: "0.75".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("elasticnet linear cost age, noconstant").unwrap(),
      Command::Elasticnet {
        command: ElasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          l1_ratio: "0.5".to_owned(),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("elasticnet linear cost age, l1_ratio(0.0)").unwrap(),
      Command::Elasticnet {
        command: ElasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          l1_ratio: "0.0".to_owned(),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("elasticnet linear cost age, l1_ratio(1.0)").unwrap(),
      Command::Elasticnet {
        command: ElasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          alpha: "1.0".to_owned(),
          l1_ratio: "1.0".to_owned(),
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_regularized_regression_syntax_with_exact_diagnostics() {
    let cases = [
      ("lasso", "lasso expects syntax: lasso linear <y> <xvars>"),
      (
        "lasso linear",
        "lasso expects syntax: lasso linear <y> <xvars>",
      ),
      (
        "lasso linear y",
        "lasso expects syntax: lasso linear <y> <xvars>",
      ),
      ("lasso logistic y x", "lasso model must be linear"),
      ("lasso `linear` y x", "lasso model must be linear"),
      (
        "lasso linear y x if y > 0",
        "lasso expects syntax: lasso linear <y> <xvars>",
      ),
      (
        "lasso linear y x, alpha()",
        "option alpha expects at least one value",
      ),
      (
        "lasso linear y x, alpha(0)",
        "lasso option alpha must be positive",
      ),
      (
        "lasso linear y x, alpha(-1)",
        "lasso option alpha must be positive",
      ),
      (
        "lasso linear y x, alpha(foo)",
        "option alpha expects a numeric value",
      ),
      (
        "lasso linear y x, alpha",
        "lasso option alpha expects a numeric value",
      ),
      (
        "lasso linear y x, alpha(1) alpha(2)",
        "lasso option alpha may only be supplied once",
      ),
      (
        "lasso linear y x, robust",
        "lasso unsupported option: robust",
      ),
      (
        "lasso linear y x, noconstant(1)",
        "option noconstant values must be identifiers",
      ),
      (
        "lasso linear y x, noconstant(foo)",
        "lasso option noconstant does not accept a value",
      ),
      ("lasso:", "unsupported token in command: :"),
      ("lasso=", "lasso assignment requires a target before ="),
      ("lasso==", "unsupported token in command: =="),
      ("lasso = y x", "lasso assignment requires a target before ="),
      (
        "postlasso",
        "postlasso expects syntax: postlasso linear <y> <xvars>",
      ),
      (
        "postlasso linear",
        "postlasso expects syntax: postlasso linear <y> <xvars>",
      ),
      (
        "postlasso linear y",
        "postlasso expects syntax: postlasso linear <y> <xvars>",
      ),
      ("postlasso logistic y x", "postlasso model must be linear"),
      (
        "postlasso linear y x if y > 0",
        "postlasso expects syntax: postlasso linear <y> <xvars>",
      ),
      (
        "postlasso linear y x, alpha()",
        "option alpha expects at least one value",
      ),
      (
        "postlasso linear y x, alpha(-1)",
        "postlasso option alpha must be positive",
      ),
      (
        "postlasso linear y x, robust(1)",
        "option robust values must be identifiers",
      ),
      (
        "postlasso linear y x, robust(foo)",
        "postlasso option robust does not accept a value",
      ),
      (
        "postlasso linear y x, cv(5)",
        "postlasso unsupported option: cv",
      ),
      ("postlasso:", "unsupported token in command: :"),
      (
        "postlasso=",
        "postlasso assignment requires a target before =",
      ),
      ("postlasso==", "unsupported token in command: =="),
      ("ridge", "ridge expects syntax: ridge linear <y> <xvars>"),
      (
        "ridge linear",
        "ridge expects syntax: ridge linear <y> <xvars>",
      ),
      (
        "ridge linear y",
        "ridge expects syntax: ridge linear <y> <xvars>",
      ),
      ("ridge logistic y x", "ridge model must be linear"),
      (
        "ridge linear y x if y > 0",
        "ridge expects syntax: ridge linear <y> <xvars>",
      ),
      (
        "ridge linear y x, alpha()",
        "option alpha expects at least one value",
      ),
      (
        "ridge linear y x, alpha(-1)",
        "ridge option alpha must be positive",
      ),
      (
        "ridge linear y x, robust",
        "ridge unsupported option: robust",
      ),
      ("ridge:", "unsupported token in command: :"),
      ("ridge=", "ridge assignment requires a target before ="),
      ("ridge==", "unsupported token in command: =="),
      (
        "elasticnet",
        "elasticnet expects syntax: elasticnet linear <y> <xvars>",
      ),
      (
        "elasticnet linear",
        "elasticnet expects syntax: elasticnet linear <y> <xvars>",
      ),
      (
        "elasticnet linear y",
        "elasticnet expects syntax: elasticnet linear <y> <xvars>",
      ),
      ("elasticnet logistic y x", "elasticnet model must be linear"),
      (
        "elasticnet linear y x if y > 0",
        "elasticnet expects syntax: elasticnet linear <y> <xvars>",
      ),
      (
        "elasticnet linear y x, alpha()",
        "option alpha expects at least one value",
      ),
      (
        "elasticnet linear y x, alpha(-1)",
        "elasticnet option alpha must be positive",
      ),
      (
        "elasticnet linear y x, l1_ratio()",
        "option l1_ratio expects at least one value",
      ),
      (
        "elasticnet linear y x, l1_ratio(-0.1)",
        "elasticnet option l1_ratio must be between 0 and 1 inclusive",
      ),
      (
        "elasticnet linear y x, l1_ratio(1.1)",
        "elasticnet option l1_ratio must be between 0 and 1 inclusive",
      ),
      (
        "elasticnet linear y x, l1_ratio(foo)",
        "option l1_ratio values must be numeric",
      ),
      (
        "elasticnet linear y x, l1_ratio",
        "elasticnet option l1_ratio expects a numeric value",
      ),
      (
        "elasticnet linear y x, l1_ratio(0.2) l1_ratio(0.4)",
        "elasticnet option l1_ratio may only be supplied once",
      ),
      (
        "elasticnet linear y x, l1_ratio(0.2 0.5)",
        "elasticnet option l1_ratio expects one value",
      ),
      (
        "elasticnet linear y x, robust",
        "elasticnet unsupported option: robust",
      ),
      ("elasticnet:", "unsupported token in command: :"),
      (
        "elasticnet=",
        "elasticnet assignment requires a target before =",
      ),
      ("elasticnet==", "unsupported token in command: =="),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_cv_regularized_regression_syntax() {
    assert_eq!(
      parse_command("cvlasso linear cost age bmi").unwrap(),
      Command::Cvlasso {
        command: CvlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          cv: 5,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvlasso linear cost age, cv(10)").unwrap(),
      Command::Cvlasso {
        command: CvlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 10,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvlasso linear cost age, cv(2.0)").unwrap(),
      Command::Cvlasso {
        command: CvlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 2,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvlasso linear cost age, noconstant").unwrap(),
      Command::Cvlasso {
        command: CvlassoCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 5,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("CVLASSO linear `cost var` `age var`, cv(3) noconstant").unwrap(),
      Command::Cvlasso {
        command: CvlassoCommand {
          outcome: "cost var".to_owned(),
          predictors: vec!["age var".to_owned()],
          cv: 3,
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("cvridge linear cost age bmi").unwrap(),
      Command::Cvridge {
        command: CvridgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          cv: 5,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvridge linear cost age, cv(4)").unwrap(),
      Command::Cvridge {
        command: CvridgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 4,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvridge linear cost age, noconstant").unwrap(),
      Command::Cvridge {
        command: CvridgeCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 5,
          include_intercept: false,
        },
      }
    );

    assert_eq!(
      parse_command("cvelasticnet linear cost age bmi").unwrap(),
      Command::Cvelasticnet {
        command: CvelasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned(), "bmi".to_owned()],
          cv: 5,
          l1_ratio: CvelasticnetL1Ratio::Multiple(vec![
            "0.1".to_owned(),
            "0.5".to_owned(),
            "0.7".to_owned(),
            "0.9".to_owned(),
            "0.95".to_owned(),
            "0.99".to_owned(),
            "1.0".to_owned(),
          ]),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvelasticnet linear cost age, cv(8) l1_ratio(0.5)").unwrap(),
      Command::Cvelasticnet {
        command: CvelasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 8,
          l1_ratio: CvelasticnetL1Ratio::Single("0.5".to_owned()),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvelasticnet linear cost age, l1_ratio(0.2 0.4 0.6 0.8)").unwrap(),
      Command::Cvelasticnet {
        command: CvelasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 5,
          l1_ratio: CvelasticnetL1Ratio::Multiple(vec![
            "0.2".to_owned(),
            "0.4".to_owned(),
            "0.6".to_owned(),
            "0.8".to_owned(),
          ]),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cvelasticnet linear cost age, l1_ratio(0.0) noconstant").unwrap(),
      Command::Cvelasticnet {
        command: CvelasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 5,
          l1_ratio: CvelasticnetL1Ratio::Single("0.0".to_owned()),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("cvelasticnet linear cost age, l1_ratio(1.0)").unwrap(),
      Command::Cvelasticnet {
        command: CvelasticnetCommand {
          outcome: "cost".to_owned(),
          predictors: vec!["age".to_owned()],
          cv: 5,
          l1_ratio: CvelasticnetL1Ratio::Single("1.0".to_owned()),
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_cv_regularized_regression_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "cvlasso",
        "cvlasso expects syntax: cvlasso linear <y> <xvars>",
      ),
      (
        "cvlasso linear",
        "cvlasso expects syntax: cvlasso linear <y> <xvars>",
      ),
      (
        "cvlasso linear y",
        "cvlasso expects syntax: cvlasso linear <y> <xvars>",
      ),
      ("cvlasso logistic y x", "cvlasso model must be linear"),
      ("cvlasso `linear` y x", "cvlasso model must be linear"),
      (
        "cvlasso linear y x if y > 0",
        "cvlasso expects syntax: cvlasso linear <y> <xvars>",
      ),
      (
        "cvlasso linear y x, cv()",
        "option cv expects at least one value",
      ),
      (
        "cvlasso linear y x, cv(1)",
        "cvlasso option cv must be at least 2",
      ),
      (
        "cvlasso linear y x, cv(0)",
        "cvlasso option cv must be at least 2",
      ),
      (
        "cvlasso linear y x, cv(-1)",
        "cvlasso option cv must be at least 2",
      ),
      (
        "cvlasso linear y x, cv(2.5)",
        "cvlasso option cv expects an integer value",
      ),
      (
        "cvlasso linear y x, cv(foo)",
        "option cv expects a numeric value",
      ),
      (
        "cvlasso linear y x, cv",
        "cvlasso option cv expects an integer value",
      ),
      (
        "cvlasso linear y x, cv(3) cv(5)",
        "cvlasso option cv may only be supplied once",
      ),
      (
        "cvlasso linear y x, noconstant(1)",
        "option noconstant values must be identifiers",
      ),
      (
        "cvlasso linear y x, noconstant(foo)",
        "cvlasso option noconstant does not accept a value",
      ),
      (
        "cvlasso linear y x, alpha(1)",
        "cvlasso unsupported option: alpha",
      ),
      ("cvlasso:", "unsupported token in command: :"),
      ("cvlasso=", "cvlasso assignment requires a target before ="),
      ("cvlasso==", "unsupported token in command: =="),
      (
        "cvlasso = y x",
        "cvlasso assignment requires a target before =",
      ),
      (
        "cvridge",
        "cvridge expects syntax: cvridge linear <y> <xvars>",
      ),
      (
        "cvridge linear",
        "cvridge expects syntax: cvridge linear <y> <xvars>",
      ),
      (
        "cvridge linear y",
        "cvridge expects syntax: cvridge linear <y> <xvars>",
      ),
      ("cvridge logistic y x", "cvridge model must be linear"),
      (
        "cvridge linear y x if y > 0",
        "cvridge expects syntax: cvridge linear <y> <xvars>",
      ),
      (
        "cvridge linear y x, cv(1)",
        "cvridge option cv must be at least 2",
      ),
      (
        "cvridge linear y x, cv(2.5)",
        "cvridge option cv expects an integer value",
      ),
      (
        "cvridge linear y x, cv",
        "cvridge option cv expects an integer value",
      ),
      (
        "cvridge linear y x, cv(3) cv(5)",
        "cvridge option cv may only be supplied once",
      ),
      (
        "cvridge linear y x, alpha(1)",
        "cvridge unsupported option: alpha",
      ),
      ("cvridge:", "unsupported token in command: :"),
      ("cvridge=", "cvridge assignment requires a target before ="),
      ("cvridge==", "unsupported token in command: =="),
      (
        "cvelasticnet",
        "cvelasticnet expects syntax: cvelasticnet linear <y> <xvars>",
      ),
      (
        "cvelasticnet linear",
        "cvelasticnet expects syntax: cvelasticnet linear <y> <xvars>",
      ),
      (
        "cvelasticnet linear y",
        "cvelasticnet expects syntax: cvelasticnet linear <y> <xvars>",
      ),
      (
        "cvelasticnet logistic y x",
        "cvelasticnet model must be linear",
      ),
      (
        "cvelasticnet linear y x if y > 0",
        "cvelasticnet expects syntax: cvelasticnet linear <y> <xvars>",
      ),
      (
        "cvelasticnet linear y x, cv(1)",
        "cvelasticnet option cv must be at least 2",
      ),
      (
        "cvelasticnet linear y x, cv(2.5)",
        "cvelasticnet option cv expects an integer value",
      ),
      (
        "cvelasticnet linear y x, cv",
        "cvelasticnet option cv expects an integer value",
      ),
      (
        "cvelasticnet linear y x, cv(3) cv(5)",
        "cvelasticnet option cv may only be supplied once",
      ),
      (
        "cvelasticnet linear y x, l1_ratio()",
        "option l1_ratio expects at least one value",
      ),
      (
        "cvelasticnet linear y x, l1_ratio(-0.1)",
        "cvelasticnet option l1_ratio values must be between 0 and 1 inclusive",
      ),
      (
        "cvelasticnet linear y x, l1_ratio(1.1)",
        "cvelasticnet option l1_ratio values must be between 0 and 1 inclusive",
      ),
      (
        "cvelasticnet linear y x, l1_ratio(0.2 1.5)",
        "cvelasticnet option l1_ratio values must be between 0 and 1 inclusive",
      ),
      (
        "cvelasticnet linear y x, l1_ratio(foo)",
        "option l1_ratio values must be numeric",
      ),
      (
        "cvelasticnet linear y x, l1_ratio",
        "cvelasticnet option l1_ratio expects a numeric value or list of numeric values",
      ),
      (
        "cvelasticnet linear y x, l1_ratio(0.2) l1_ratio(0.4)",
        "cvelasticnet option l1_ratio may only be supplied once",
      ),
      (
        "cvelasticnet linear y x, alpha(1)",
        "cvelasticnet unsupported option: alpha",
      ),
      ("cvelasticnet:", "unsupported token in command: :"),
      (
        "cvelasticnet=",
        "cvelasticnet assignment requires a target before =",
      ),
      ("cvelasticnet==", "unsupported token in command: =="),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_bayes_linear_command_syntax() {
    assert_eq!(
      parse_command("bayes linear cost age bmi").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "cost".to_string(),
          predictors: vec!["age".to_string(), "bmi".to_string()],
          n_iter: 300,
          tol: "0.001".to_string(),
          include_intercept: true,
        },
      }
    );

    assert_eq!(
      parse_command("bayes linear cost age, n_iter(500)").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "cost".to_string(),
          predictors: vec!["age".to_string()],
          n_iter: 500,
          tol: "0.001".to_string(),
          include_intercept: true,
        },
      }
    );

    assert_eq!(
      parse_command("bayes linear cost age, tol(1e-4)").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "cost".to_string(),
          predictors: vec!["age".to_string()],
          n_iter: 300,
          tol: "1e-4".to_string(),
          include_intercept: true,
        },
      }
    );

    assert_eq!(
      parse_command("bayes linear cost age, n_iter(100) tol(1e-5) noconstant").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "cost".to_string(),
          predictors: vec!["age".to_string()],
          n_iter: 100,
          tol: "1e-5".to_string(),
          include_intercept: false,
        },
      }
    );

    // Case insensitivity
    assert_eq!(
      parse_command("BAYES LINEAR cost age").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "cost".to_string(),
          predictors: vec!["age".to_string()],
          n_iter: 300,
          tol: "0.001".to_string(),
          include_intercept: true,
        },
      }
    );

    // Backtick quoting
    assert_eq!(
      parse_command("bayes linear `total cost` `patient age`").unwrap(),
      Command::Bayes {
        command: BayesCommand {
          outcome: "total cost".to_string(),
          predictors: vec!["patient age".to_string()],
          n_iter: 300,
          tol: "0.001".to_string(),
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_bayes_linear_syntax() {
    let cases = [
      ("bayes", "bayes expects syntax: bayes linear <y> <xvars>"),
      (
        "bayes linear",
        "bayes expects syntax: bayes linear <y> <xvars>",
      ),
      (
        "bayes linear y",
        "bayes expects syntax: bayes linear <y> <xvars>",
      ),
      ("bayes logistic y x", "bayes model must be linear"),
      (
        "bayes linear y x if y > 0",
        "bayes expects syntax: bayes linear <y> <xvars>",
      ),
      (
        "bayes linear y x, n_iter()",
        "option n_iter expects at least one value",
      ),
      (
        "bayes linear y x, n_iter(-10)",
        "bayes option n_iter must be at least 1",
      ),
      (
        "bayes linear y x, n_iter(0)",
        "bayes option n_iter must be at least 1",
      ),
      (
        "bayes linear y x, n_iter(1.5)",
        "bayes option n_iter expects an integer value",
      ),
      (
        "bayes linear y x, n_iter(foo)",
        "option n_iter expects a numeric value",
      ),
      (
        "bayes linear y x, n_iter",
        "bayes option n_iter expects an integer value",
      ),
      (
        "bayes linear y x, n_iter(100) n_iter(200)",
        "bayes option n_iter may only be supplied once",
      ),
      (
        "bayes linear y x, tol()",
        "option tol expects at least one value",
      ),
      (
        "bayes linear y x, tol(-0.5)",
        "bayes option tol must be positive",
      ),
      (
        "bayes linear y x, tol(0)",
        "bayes option tol must be positive",
      ),
      (
        "bayes linear y x, tol(foo)",
        "option tol expects a numeric value",
      ),
      (
        "bayes linear y x, tol",
        "bayes option tol expects a numeric value",
      ),
      (
        "bayes linear y x, tol(0.01) tol(0.02)",
        "bayes option tol may only be supplied once",
      ),
      (
        "bayes linear y x, noconstant(1)",
        "option noconstant values must be identifiers",
      ),
      (
        "bayes linear y x, noconstant=true",
        "bayes option noconstant does not accept a value",
      ),
      (
        "bayes linear y x, alpha(1)",
        "bayes unsupported option: alpha",
      ),
      (
        "bayes linear y x, robust",
        "bayes unsupported option: robust",
      ),
      ("bayes=", "bayes assignment requires a target before ="),
      ("bayes = 1", "bayes assignment requires a target before ="),
      ("bayes==", "unsupported token in command: =="),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_predict_command_syntax() {
    assert_eq!(
      parse_command("predict cost_hat").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "cost_hat".to_string(),
          kind: PredictKind::Xb,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict resid, residuals").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "resid".to_string(),
          kind: PredictKind::Residuals,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict p_hat, pr").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "p_hat".to_string(),
          kind: PredictKind::Pr,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict kp_hat, kpsurvival").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "kp_hat".to_string(),
          kind: PredictKind::KpSurvival,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict spatial_hat, spatial_lag").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "spatial_hat".to_string(),
          kind: PredictKind::SpatialLag,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive interval").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: true,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive interval level(90)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: true,
          level: "90".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive interval level(95.5)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: true,
          level: "95.5".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive std").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: true,
          saving: None,
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive saving(draws.parquet)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: Some("draws.parquet".to_string()),
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive saving(subdir/draws.parquet)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: Some("subdir/draws.parquet".to_string()),
        },
      }
    );

    assert_eq!(
      parse_command("predict y_pp, posterior_predictive std interval level(90)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "y_pp".to_string(),
          kind: PredictKind::PosteriorPredictive,
          count_cutoff_variable: None,
          interval: true,
          level: "90".to_string(),
          std: true,
          saving: None,
        },
      }
    );

    // Case insensitivity
    assert_eq!(
      parse_command("PREDICT cost_hat").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "cost_hat".to_string(),
          kind: PredictKind::Xb,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    // Backtick quoting
    assert_eq!(
      parse_command("predict `cost hat`, residuals").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "cost hat".to_string(),
          kind: PredictKind::Residuals,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    // Double quotes
    assert_eq!(
      parse_command("predict \"cost hat\", pr").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "cost hat".to_string(),
          kind: PredictKind::Pr,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );

    // Repeated allowed flags
    assert_eq!(
      parse_command("predict cost_hat, xb xb").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "cost_hat".to_string(),
          kind: PredictKind::Xb,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".to_string(),
          std: false,
          saving: None,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_predict_syntax() {
    let cases = [
      ("predict", "predict expects syntax: predict <newvar>"),
      ("predict a b", "predict expects syntax: predict <newvar>"),
      (
        "predict cost_hat if age > 18",
        "predict expects syntax: predict <newvar>",
      ),
      (
        "predict cost_hat if age > 18, residuals",
        "predict expects syntax: predict <newvar>",
      ),
      (
        "predict cost_hat = 1",
        "predict expects syntax: predict <newvar>",
      ),
      ("predict,", "predict expects syntax: predict <newvar>"),
      (
        "predict, residuals",
        "predict expects syntax: predict <newvar>",
      ),
      (
        "predict cost_hat,",
        "comma must be followed by at least one option",
      ),
      ("predict=", "predict assignment requires a target before ="),
      (
        "predict = 1",
        "predict assignment requires a target before =",
      ),
      ("predict==", "unsupported token in command: =="),
      ("predict == 1", "unsupported token in command: =="),
      ("predict:", "unsupported token in command: :"),
      ("predict: cost_hat", "unsupported token in command: :"),
      ("predict cost_hat, foo", "predict unsupported option: foo"),
      (
        "predict cost_hat, foo bar",
        "predict unsupported option: bar, foo",
      ),
      (
        "predict cost_hat, RESIDUALS",
        "predict unsupported option: RESIDUALS",
      ),
      (
        "predict cost_hat, xb=true",
        "predict option xb does not accept a value",
      ),
      (
        "predict cost_hat, residuals=true",
        "predict option residuals does not accept a value",
      ),
      (
        "predict cost_hat, pr=true",
        "predict option pr does not accept a value",
      ),
      (
        "predict cost_hat, spatial_lag=true",
        "predict option spatial_lag does not accept a value",
      ),
      (
        "predict cost_hat, posterior_predictive=true",
        "predict option posterior_predictive does not accept a value",
      ),
      (
        "predict cost_hat, interval=true",
        "predict option interval does not accept a value",
      ),
      (
        "predict cost_hat, std=true",
        "predict option std does not accept a value",
      ),
      (
        "predict cost_hat, xb residuals",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, xb spatial_lag",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, xb posterior_predictive",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, pr residuals",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, pr spatial_lag",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, pr posterior_predictive",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, residuals spatial_lag",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, residuals posterior_predictive",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, kpsurvival xb",
        "predict hazard, cumhaz, survival and kpsurvival cannot be combined with another prediction kind",
      ),
      (
        "predict cost_hat, spatial_lag posterior_predictive",
        "predict options xb, residuals, pr, spatial_lag, and posterior_predictive cannot be combined",
      ),
      (
        "predict cost_hat, interval",
        "predict interval options require posterior_predictive, n, pr, pmf() or cdf()",
      ),
      (
        "predict cost_hat, xb level(90)",
        "predict option level requires interval",
      ),
      (
        "predict cost_hat, residuals interval",
        "predict interval options require posterior_predictive, n, pr, pmf() or cdf()",
      ),
      (
        "predict cost_hat, posterior_predictive level(90)",
        "predict option level requires interval",
      ),
      (
        "predict cost_hat, posterior_predictive interval level(0)",
        "predict option level must be between 0 and 100",
      ),
      (
        "predict cost_hat, posterior_predictive interval level(100)",
        "predict option level must be between 0 and 100",
      ),
      (
        "predict cost_hat, posterior_predictive interval level(-5)",
        "predict option level must be between 0 and 100",
      ),
      (
        "predict cost_hat, posterior_predictive interval level",
        "predict option level expects a numeric value",
      ),
      (
        "predict cost_hat, posterior_predictive interval level(abc)",
        "option level expects a numeric value",
      ),
      (
        "predict cost_hat, posterior_predictive interval level()",
        "option level expects at least one value",
      ),
      (
        "predict cost_hat, posterior_predictive interval level(90) level(95)",
        "predict option level may only be supplied once",
      ),
      (
        "predict cost_hat, xb std",
        "predict std and saving options require posterior_predictive",
      ),
      (
        "predict cost_hat, xb saving(draws.parquet)",
        "predict std and saving options require posterior_predictive",
      ),
      (
        "predict cost_hat, residuals saving(draws.parquet)",
        "predict std and saving options require posterior_predictive",
      ),
      (
        "predict cost_hat, posterior_predictive saving",
        "predict option saving expects a path",
      ),
      (
        "predict cost_hat, posterior_predictive saving()",
        "option saving expects at least one value",
      ),
      (
        "predict cost_hat, posterior_predictive saving(a) saving(b)",
        "predict option saving may only be supplied once",
      ),
      (
        "predict cost_hat, posterior_predictive std saving(draws.parquet)",
        "predict saving option cannot be combined with std or interval options",
      ),
      (
        "predict cost_hat, posterior_predictive interval saving(draws.parquet)",
        "predict saving option cannot be combined with std or interval options",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_binary_probability_uncertainty_requests() {
    assert_eq!(
      parse_command("predict probability_se, pr se").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "probability_se".into(),
          kind: PredictKind::PrStandardError,
          count_cutoff_variable: None,
          interval: false,
          level: "95.0".into(),
          std: false,
          saving: None,
        },
      }
    );
    assert_eq!(
      parse_command("predict probability, pr interval level(90)").unwrap(),
      Command::Predict {
        command: PredictCommand {
          target_variable: "probability".into(),
          kind: PredictKind::Pr,
          count_cutoff_variable: None,
          interval: true,
          level: "90".into(),
          std: false,
          saving: None,
        },
      }
    );
    for command in [
      "predict unused, pr se interval",
      "predict unused, pr se level(90)",
      "predict unused, interval level(90)",
      "predict unused, se",
    ] {
      assert!(parse_command(command).is_err(), "{command:?}");
    }
  }

  #[test]
  fn parses_valid_xtlogit_syntax() {
    assert_eq!(
      parse_command("xtlogit y x, fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x".to_string()],
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit y x1 x2, fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x1".to_string(), "x2".to_string()],
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit y x, fe robust").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x".to_string()],
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit y x, robust fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x".to_string()],
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit y x, fe fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x".to_string()],
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command("XTLOGIT y x, fe robust").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y".to_string(),
          predictors: vec!["x".to_string()],
          robust: true,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit `y var` `x var`, fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y var".to_string(),
          predictors: vec!["x var".to_string()],
          robust: false,
        },
      }
    );
    assert_eq!(
      parse_command("xtlogit \"y var\" \"x var\", fe").unwrap(),
      Command::XtLogit {
        command: XtLogitCommand {
          outcome: "y var".to_string(),
          predictors: vec!["x var".to_string()],
          robust: false,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_xtlogit_syntax() {
    let cases = [
      (
        "xtlogit",
        "xtlogit expects syntax: xtlogit <y> <xvars>, fe [robust]",
      ),
      (
        "xtlogit, fe",
        "xtlogit expects syntax: xtlogit <y> <xvars>, fe [robust]",
      ),
      (
        "xtlogit y, fe",
        "xtlogit expects syntax: xtlogit <y> <xvars>, fe [robust]",
      ),
      ("xtlogit y x", "xtlogit requires option fe"),
      ("xtlogit y x, robust", "xtlogit requires option fe"),
      (
        "xtlogit y x,",
        "comma must be followed by at least one option",
      ),
      (
        "xtlogit y x if y > 0, fe",
        "xtlogit expects syntax: xtlogit <y> <xvars>, fe [robust]",
      ),
      ("xtlogit y x, fe extra", "xtlogit unsupported option: extra"),
      (
        "xtlogit y x, fe foo bar",
        "xtlogit unsupported option: bar, foo",
      ),
      (
        "xtlogit y x, FE ROBUST",
        "xtlogit unsupported option: FE, ROBUST",
      ),
      ("xtlogit y x, fe(1)", "option fe values must be identifiers"),
      (
        "xtlogit y x, fe(a)",
        "xtlogit option fe does not accept a value",
      ),
      (
        "xtlogit y x, fe=1",
        "xtlogit option fe does not accept a value",
      ),
      (
        "xtlogit y x, fe=a",
        "xtlogit option fe does not accept a value",
      ),
      (
        "xtlogit y x, fe robust(1)",
        "option robust values must be identifiers",
      ),
      (
        "xtlogit y x, fe robust(a)",
        "xtlogit option robust does not accept a value",
      ),
      (
        "xtlogit y x, fe robust=1",
        "xtlogit option robust does not accept a value",
      ),
      ("xtlogit=", "xtlogit assignment requires a target before ="),
      (
        "xtlogit = 1",
        "xtlogit assignment requires a target before =",
      ),
      ("xtlogit==", "unsupported token in command: =="),
      ("xtlogit == 1", "unsupported token in command: =="),
      ("xtlogit:", "unsupported token in command: :"),
      ("xtlogit: regress y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_lowess_syntax() {
    assert_eq!(
      parse_command("lowess y x, gen(y_hat)").unwrap(),
      Command::Lowess {
        command: LowessCommand {
          tie_bounds: None,
          outcome: "y".to_string(),
          predictor: "x".to_string(),
          target_variable: "y_hat".to_string(),
          bandwidth: (2.0f64 / 3.0f64).to_string(),
        },
      }
    );
    assert_eq!(
      parse_command("lowess y x, gen(y_hat) bandwidth=0.5").unwrap(),
      Command::Lowess {
        command: LowessCommand {
          tie_bounds: None,
          outcome: "y".to_string(),
          predictor: "x".to_string(),
          target_variable: "y_hat".to_string(),
          bandwidth: "0.5".to_string(),
        },
      }
    );
    assert_eq!(
      parse_command("LOWESS y x, gen(y_hat) bandwidth=0.8").unwrap(),
      Command::Lowess {
        command: LowessCommand {
          tie_bounds: None,
          outcome: "y".to_string(),
          predictor: "x".to_string(),
          target_variable: "y_hat".to_string(),
          bandwidth: "0.8".to_string(),
        },
      }
    );
    assert_eq!(
      parse_command("lowess `y var` `x var`, gen(y_hat)").unwrap(),
      Command::Lowess {
        command: LowessCommand {
          tie_bounds: None,
          outcome: "y var".to_string(),
          predictor: "x var".to_string(),
          target_variable: "y_hat".to_string(),
          bandwidth: (2.0f64 / 3.0f64).to_string(),
        },
      }
    );
    assert_eq!(
      parse_command("lowess \"y var\" \"x var\", gen(y_hat)").unwrap(),
      Command::Lowess {
        command: LowessCommand {
          tie_bounds: None,
          outcome: "y var".to_string(),
          predictor: "x var".to_string(),
          target_variable: "y_hat".to_string(),
          bandwidth: (2.0f64 / 3.0f64).to_string(),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_lowess_syntax() {
    let cases = [
      (
        "lowess",
        "lowess expects syntax: lowess <y> <x>, gen(<newvar>) [bandwidth=<0,1>]",
      ),
      (
        "lowess y",
        "lowess expects syntax: lowess <y> <x>, gen(<newvar>) [bandwidth=<0,1>]",
      ),
      (
        "lowess y x z, gen(y_hat)",
        "lowess expects syntax: lowess <y> <x>, gen(<newvar>) [bandwidth=<0,1>]",
      ),
      (
        "lowess y x if y > 0, gen(y_hat)",
        "lowess expects syntax: lowess <y> <x>, gen(<newvar>) [bandwidth=<0,1>]",
      ),
      ("lowess y x", "lowess option gen expects one variable"),
      (
        "lowess y x,",
        "comma must be followed by at least one option",
      ),
      ("lowess y x, gen", "lowess option gen expects variables"),
      ("lowess y x, gen()", "option gen expects at least one value"),
      (
        "lowess y x, gen(y1 y2)",
        "lowess option gen expects one variable",
      ),
      (
        "lowess y x, gen(y1) gen(y2)",
        "lowess option gen may only be supplied once",
      ),
      (
        "lowess y x, gen(y_hat) extra",
        "lowess unsupported option: extra",
      ),
      (
        "lowess y x, GEN(y_hat) BANDWIDTH=0.8",
        "lowess unsupported option: BANDWIDTH, GEN",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth",
        "lowess option bandwidth expects a numeric value",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth=0",
        "lowess option bandwidth must be between 0 and 1",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth=1",
        "lowess option bandwidth must be between 0 and 1",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth=1.5",
        "lowess option bandwidth must be between 0 and 1",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth=abc",
        "lowess option bandwidth expects a numeric value",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth(0.5)",
        "option bandwidth values must be identifiers",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth(abc)",
        "lowess option bandwidth expects a numeric value",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth(a b)",
        "lowess option bandwidth expects one value",
      ),
      (
        "lowess y x, gen(y_hat) bandwidth=0.5 bandwidth=0.6",
        "lowess option bandwidth may only be supplied once",
      ),
      ("lowess=", "lowess assignment requires a target before ="),
      ("lowess = 1", "lowess assignment requires a target before ="),
      ("lowess==", "unsupported token in command: =="),
      ("lowess == 1", "unsupported token in command: =="),
      ("lowess:", "unsupported token in command: :"),
      ("lowess: regress y x", "unsupported token in command: :"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_did_syntax() {
    assert_eq!(
      parse_command("did y, treat(d) post(t)").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y".to_string(),
          controls: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          robust: false,
          cluster_variable: None,
        },
      }
    );
    assert_eq!(
      parse_command("did y x1 x2, treat(d) post(t) robust").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string(), "x2".to_string()],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          robust: true,
          cluster_variable: None,
        },
      }
    );
    assert_eq!(
      parse_command("did y, post(t) treat(d)").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y".to_string(),
          controls: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          robust: false,
          cluster_variable: None,
        },
      }
    );
    assert_eq!(
      parse_command("DID y, treat(d) post(t)").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y".to_string(),
          controls: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          robust: false,
          cluster_variable: None,
        },
      }
    );
    assert_eq!(
      parse_command("did `y var` `x var`, treat(`d var`) post(`t var`)").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y var".to_string(),
          controls: vec!["x var".to_string()],
          treatment_variable: "d var".to_string(),
          post_variable: "t var".to_string(),
          robust: false,
          cluster_variable: None,
        },
      }
    );
    assert_eq!(
      parse_command("did \"y var\" \"x var\", treat(d) post(t)").unwrap(),
      Command::Did {
        command: DidCommand {
          outcome: "y var".to_string(),
          controls: vec!["x var".to_string()],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          robust: false,
          cluster_variable: None,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_did_syntax() {
    let cases = [
      (
        "did",
        "did expects syntax: did <y> [controls], treat(<var>) post(<var>)",
      ),
      (
        "did if x > 0, treat(d) post(t)",
        "did expects syntax: did <y> [controls], treat(<var>) post(<var>)",
      ),
      (
        "did = 1, treat(d) post(t)",
        "did assignment requires a target before =",
      ),
      (
        "did y = 1, treat(d) post(t)",
        "did expects syntax: did <y> [controls], treat(<var>) post(<var>)",
      ),
      (
        "did y if x > 0, treat(d) post(t)",
        "did expects syntax: did <y> [controls], treat(<var>) post(<var>)",
      ),
      ("did y", "did option treat expects one variable"),
      ("did y,", "comma must be followed by at least one option"),
      ("did y, treat", "did option treat expects variables"),
      ("did y, treat()", "option treat expects at least one value"),
      (
        "did y, treat(d1 d2) post(t)",
        "did option treat expects one variable",
      ),
      (
        "did y, treat(d) treat(d2) post(t)",
        "did option treat may only be supplied once",
      ),
      ("did y, treat(d)", "did option post expects one variable"),
      ("did y, treat(d) post", "did option post expects variables"),
      (
        "did y, treat(d) post()",
        "option post expects at least one value",
      ),
      (
        "did y, treat(d) post(t1 t2)",
        "did option post expects one variable",
      ),
      (
        "did y, treat(d) post(t) post(t2)",
        "did option post may only be supplied once",
      ),
      (
        "did y, treat(d) post(t) extra",
        "did unsupported option: extra",
      ),
      (
        "did y, TREAT(d) POST(t)",
        "did unsupported option: POST, TREAT",
      ),
      (
        "did y, treat(d) post(t) robust=1",
        "did option robust does not accept a value",
      ),
      (
        "did y, treat(d) post(t) robust(1)",
        "option robust values must be identifiers",
      ),
      (
        "did y, treat(d) post(t) robust(foo)",
        "did option robust does not accept a value",
      ),
      (
        "did y, treat(d) post(d)",
        "did treatment and post variables must be distinct",
      ),
      (
        "did y, treat(y) post(t)",
        "did treatment and post variables must differ from outcome",
      ),
      (
        "did y, treat(d) post(y)",
        "did treatment and post variables must differ from outcome",
      ),
      (
        "did y d, treat(d) post(t)",
        "did treatment and post variables must not appear in controls",
      ),
      (
        "did y t, treat(d) post(t)",
        "did treatment and post variables must not appear in controls",
      ),
      ("did=", "did assignment requires a target before ="),
      ("did = 1", "did assignment requires a target before ="),
      ("did==", "unsupported token in command: =="),
      ("did == 1", "unsupported token in command: =="),
      ("did:", "unsupported token in command: :"),
      (
        "did: y, treat(d) post(t)",
        "unsupported token in command: :",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_drdid_syntax() {
    assert_eq!(
      parse_command("drdid y, treat(d) post(t)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y x1 x2, treat(d) post(t)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec!["x1".to_string(), "x2".to_string()],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) method(or)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Or,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) method(ipw)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Ipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) method(aipw)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) method=or").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Or,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) robust").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: true,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) bootstrap(100)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: Some(100),
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid y, treat(d) post(t) bootstrap(100) seed(42)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y".to_string(),
          covariates: vec![],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: Some(100),
          seed: Some(42),
        },
      }
    );
    assert_eq!(
      parse_command("drdid `y var` `x var`, treat(`d var`) post(`t var`)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y var".to_string(),
          covariates: vec!["x var".to_string()],
          treatment_variable: "d var".to_string(),
          post_variable: "t var".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
    assert_eq!(
      parse_command("drdid \"y var\" \"x var\", treat(d) post(t)").unwrap(),
      Command::DrDid {
        command: DrDidCommand {
          outcome: "y var".to_string(),
          covariates: vec!["x var".to_string()],
          treatment_variable: "d".to_string(),
          post_variable: "t".to_string(),
          method: DrDidMethod::Aipw,
          robust: false,
          bootstrap: None,
          seed: None,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_drdid_syntax() {
    let cases = [
      (
        "drdid",
        "drdid expects syntax: drdid <y> [covariates], treat(<var>) post(<var>) [method(or|ipw|aipw) robust bootstrap(<n>) seed(<n>)]",
      ),
      (
        "drdid if x > 0, treat(d) post(t)",
        "drdid expects syntax: drdid <y> [covariates], treat(<var>) post(<var>) [method(or|ipw|aipw) robust bootstrap(<n>) seed(<n>)]",
      ),
      (
        "drdid = 1, treat(d) post(t)",
        "drdid assignment requires a target before =",
      ),
      (
        "drdid y = 1, treat(d) post(t)",
        "drdid expects syntax: drdid <y> [covariates], treat(<var>) post(<var>) [method(or|ipw|aipw) robust bootstrap(<n>) seed(<n>)]",
      ),
      (
        "drdid y if x > 0, treat(d) post(t)",
        "drdid expects syntax: drdid <y> [covariates], treat(<var>) post(<var>) [method(or|ipw|aipw) robust bootstrap(<n>) seed(<n>)]",
      ),
      ("drdid y", "drdid option treat expects one variable"),
      ("drdid y,", "comma must be followed by at least one option"),
      ("drdid y, treat", "drdid option treat expects variables"),
      (
        "drdid y, treat()",
        "option treat expects at least one value",
      ),
      (
        "drdid y, treat(d1 d2) post(t)",
        "drdid option treat expects one variable",
      ),
      (
        "drdid y, treat(d) treat(d2) post(t)",
        "drdid option treat may only be supplied once",
      ),
      (
        "drdid y, treat(d)",
        "drdid option post expects one variable",
      ),
      (
        "drdid y, treat(d) post",
        "drdid option post expects variables",
      ),
      (
        "drdid y, treat(d) post()",
        "option post expects at least one value",
      ),
      (
        "drdid y, treat(d) post(t1 t2)",
        "drdid option post expects one variable",
      ),
      (
        "drdid y, treat(d) post(t) post(t2)",
        "drdid option post may only be supplied once",
      ),
      (
        "drdid y, treat(d) post(t) method(bad)",
        "drdid option method must be one of: or, ipw, aipw",
      ),
      (
        "drdid y, treat(d) post(t) method",
        "drdid option method expects a value",
      ),
      (
        "drdid y, treat(d) post(t) method()",
        "option method expects at least one value",
      ),
      (
        "drdid y, treat(d) post(t) method(or ipw)",
        "drdid option method expects one value",
      ),
      (
        "drdid y, treat(d) post(t) method(or) method(ipw)",
        "drdid option method may only be supplied once",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(0)",
        "drdid option bootstrap must be at least 1",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(-1)",
        "drdid option bootstrap must be at least 1",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(abc)",
        "option bootstrap expects a numeric value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap",
        "drdid option bootstrap expects an integer value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap()",
        "option bootstrap expects at least one value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) bootstrap(20)",
        "drdid option bootstrap may only be supplied once",
      ),
      (
        "drdid y, treat(d) post(t) seed(42)",
        "drdid option seed requires option bootstrap",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) seed(-1)",
        "drdid option seed must be at least 0",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) seed(abc)",
        "option seed expects a numeric value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) seed",
        "drdid option seed expects an integer value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) seed()",
        "option seed expects at least one value",
      ),
      (
        "drdid y, treat(d) post(t) bootstrap(10) seed(10) seed(20)",
        "drdid option seed may only be supplied once",
      ),
      (
        "drdid y, treat(d) post(t) robust=1",
        "drdid option robust does not accept a value",
      ),
      (
        "drdid y, treat(d) post(t) robust(1)",
        "option robust values must be identifiers",
      ),
      (
        "drdid y, treat(d) post(t) robust(foo)",
        "drdid option robust does not accept a value",
      ),
      (
        "drdid y, treat(d) post(t) extra",
        "drdid unsupported option: extra",
      ),
      (
        "drdid y, TREAT(d) POST(t)",
        "drdid unsupported option: POST, TREAT",
      ),
      (
        "drdid y, treat(d) post(d)",
        "drdid treatment and post variables must be distinct",
      ),
      (
        "drdid y, treat(y) post(t)",
        "drdid treatment and post variables must differ from outcome",
      ),
      (
        "drdid y, treat(d) post(y)",
        "drdid treatment and post variables must differ from outcome",
      ),
      (
        "drdid y d, treat(d) post(t)",
        "drdid treatment and post variables must not appear in covariates",
      ),
      (
        "drdid y t, treat(d) post(t)",
        "drdid treatment and post variables must not appear in covariates",
      ),
      ("drdid=", "drdid assignment requires a target before ="),
      ("drdid = 1", "drdid assignment requires a target before ="),
      ("drdid==", "unsupported token in command: =="),
      ("drdid == 1", "unsupported token in command: =="),
      ("drdid:", "unsupported token in command: :"),
      (
        "drdid: y, treat(d) post(t)",
        "unsupported token in command: :",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_dml_syntax() {
    assert_eq!(
      parse_command("dml linear y x1 x2, treat(d)").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string(), "x2".to_string()],
          treatment_variable: "d".to_string(),
          folds: 5,
          alpha: "1.0".to_string(),
          robust: false,
          seed: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear y x1, treat(d) folds(3)").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string()],
          treatment_variable: "d".to_string(),
          folds: 3,
          alpha: "1.0".to_string(),
          robust: false,
          seed: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear y x1 x2, treat(d) alpha(0.5)").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string(), "x2".to_string()],
          treatment_variable: "d".to_string(),
          folds: 5,
          alpha: "0.5".to_string(),
          robust: false,
          seed: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear y x1, treat(d) robust").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string()],
          treatment_variable: "d".to_string(),
          folds: 5,
          alpha: "1.0".to_string(),
          robust: true,
          seed: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear y x1, treat(d) seed(42)").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string()],
          treatment_variable: "d".to_string(),
          folds: 5,
          alpha: "1.0".to_string(),
          robust: false,
          seed: Some(42),
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear y x1, treat(d) noconstant").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string()],
          treatment_variable: "d".to_string(),
          folds: 5,
          alpha: "1.0".to_string(),
          robust: false,
          seed: None,
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command(
        "dml LINEAR y x1 x2, treat(d) folds(10) alpha(0.1) robust seed(123) noconstant"
      )
      .unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y".to_string(),
          controls: vec!["x1".to_string(), "x2".to_string()],
          treatment_variable: "d".to_string(),
          folds: 10,
          alpha: "0.1".to_string(),
          robust: true,
          seed: Some(123),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("dml linear `y var` `x var`, treat(`d var`)").unwrap(),
      Command::Dml {
        command: DmlCommand {
          outcome: "y var".to_string(),
          controls: vec!["x var".to_string()],
          treatment_variable: "d var".to_string(),
          folds: 5,
          alpha: "1.0".to_string(),
          robust: false,
          seed: None,
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_dml_syntax() {
    let cases = [
      (
        "dml",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      (
        "dml linear",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      (
        "dml linear y",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      (
        "dml linear y, treat(d)",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      (
        "dml linear y x if y > 0, treat(d)",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      ("dml logistic y x, treat(d)", "dml model must be linear"),
      ("dml `linear` y x, treat(d)", "dml model must be linear"),
      (
        "dml linear y x = 1, treat(d)",
        "dml expects syntax: dml linear <y> <controls>, treat(<var>) [folds(<int>) alpha(<num>) robust seed(<int>) noconstant]",
      ),
      (
        "dml linear y x == 1, treat(d)",
        "unsupported token in command: ==",
      ),
      (
        "dml linear y x,",
        "comma must be followed by at least one option",
      ),
      ("dml linear y x", "dml option treat expects one variable"),
      (
        "dml linear y x, treat",
        "dml option treat expects variables",
      ),
      (
        "dml linear y x, treat()",
        "option treat expects at least one value",
      ),
      (
        "dml linear y x, treat(d1 d2)",
        "dml option treat expects one variable",
      ),
      (
        "dml linear y x, treat(d) treat(d2)",
        "dml option treat may only be supplied once",
      ),
      (
        "dml linear y x, treat(y)",
        "dml treatment variable must differ from outcome",
      ),
      (
        "dml linear y x, treat(x)",
        "dml treatment variable must not appear in controls",
      ),
      (
        "dml linear y x, treat(d) folds(1)",
        "dml option folds must be at least 2",
      ),
      (
        "dml linear y x, treat(d) folds(0)",
        "dml option folds must be at least 2",
      ),
      (
        "dml linear y x, treat(d) folds(-1)",
        "dml option folds must be at least 2",
      ),
      (
        "dml linear y x, treat(d) folds(1.5)",
        "dml option folds expects an integer value",
      ),
      (
        "dml linear y x, treat(d) folds(abc)",
        "option folds expects a numeric value",
      ),
      (
        "dml linear y x, treat(d) folds",
        "dml option folds expects an integer value",
      ),
      (
        "dml linear y x, treat(d) folds()",
        "option folds expects at least one value",
      ),
      (
        "dml linear y x, treat(d) folds(5) folds(10)",
        "dml option folds may only be supplied once",
      ),
      (
        "dml linear y x, treat(d) alpha(-1)",
        "dml option alpha must be positive",
      ),
      (
        "dml linear y x, treat(d) alpha(0)",
        "dml option alpha must be positive",
      ),
      (
        "dml linear y x, treat(d) alpha(abc)",
        "option alpha expects a numeric value",
      ),
      (
        "dml linear y x, treat(d) alpha",
        "dml option alpha expects a numeric value",
      ),
      (
        "dml linear y x, treat(d) alpha()",
        "option alpha expects at least one value",
      ),
      (
        "dml linear y x, treat(d) alpha(1) alpha(2)",
        "dml option alpha may only be supplied once",
      ),
      (
        "dml linear y x, treat(d) seed(-1)",
        "dml option seed must be at least 0",
      ),
      (
        "dml linear y x, treat(d) seed(1.5)",
        "dml option seed expects an integer value",
      ),
      (
        "dml linear y x, treat(d) seed(abc)",
        "option seed expects a numeric value",
      ),
      (
        "dml linear y x, treat(d) seed",
        "dml option seed expects an integer value",
      ),
      (
        "dml linear y x, treat(d) seed()",
        "option seed expects at least one value",
      ),
      (
        "dml linear y x, treat(d) seed(1) seed(2)",
        "dml option seed may only be supplied once",
      ),
      (
        "dml linear y x, treat(d) robust=true",
        "dml option robust does not accept a value",
      ),
      (
        "dml linear y x, treat(d) robust(foo)",
        "dml option robust does not accept a value",
      ),
      (
        "dml linear y x, treat(d) noconstant=true",
        "dml option noconstant does not accept a value",
      ),
      (
        "dml linear y x, treat(d) noconstant(foo)",
        "dml option noconstant does not accept a value",
      ),
      (
        "dml linear y x, treat(d) extra",
        "dml unsupported option: extra",
      ),
      (
        "dml linear y x, treat(d) extra2 extra1",
        "dml unsupported option: extra1, extra2",
      ),
      ("dml linear y x, TREAT(d)", "dml unsupported option: TREAT"),
      ("dml=", "dml assignment requires a target before ="),
      ("dml = 1", "dml assignment requires a target before ="),
      ("dml==", "unsupported token in command: =="),
      ("dml == 1", "unsupported token in command: =="),
      ("dml:", "unsupported token in command: :"),
      (
        "dml: linear y x, treat(d)",
        "unsupported token in command: :",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_cfregress_syntax() {
    assert_eq!(
      parse_command("cfregress cost age bmi, endog(hours) iv(distance policy)").unwrap(),
      Command::CfRegress {
        command: CfRegressCommand {
          outcome: "cost".to_string(),
          exogenous: vec!["age".to_string(), "bmi".to_string()],
          endogenous: "hours".to_string(),
          instruments: vec!["distance".to_string(), "policy".to_string()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cfregress cost, endog(hours) iv(distance) robust").unwrap(),
      Command::CfRegress {
        command: CfRegressCommand {
          outcome: "cost".to_string(),
          exogenous: vec![],
          endogenous: "hours".to_string(),
          instruments: vec!["distance".to_string()],
          robust: true,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cfregress cost age, endog(hours) iv(distance) cluster(group_id) noconstant")
        .unwrap(),
      Command::CfRegress {
        command: CfRegressCommand {
          outcome: "cost".to_string(),
          exogenous: vec!["age".to_string()],
          endogenous: "hours".to_string(),
          instruments: vec!["distance".to_string()],
          robust: false,
          cluster_variable: Some("group_id".to_string()),
          include_intercept: false,
        },
      }
    );
    assert_eq!(
      parse_command("cfregress `cost var` `age var`, endog(`hours var`) iv(`dist var`)").unwrap(),
      Command::CfRegress {
        command: CfRegressCommand {
          outcome: "cost var".to_string(),
          exogenous: vec!["age var".to_string()],
          endogenous: "hours var".to_string(),
          instruments: vec!["dist var".to_string()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
    assert_eq!(
      parse_command("cfregress \"cost var\" \"age var\", endog(hours) iv(distance)").unwrap(),
      Command::CfRegress {
        command: CfRegressCommand {
          outcome: "cost var".to_string(),
          exogenous: vec!["age var".to_string()],
          endogenous: "hours".to_string(),
          instruments: vec!["distance".to_string()],
          robust: false,
          cluster_variable: None,
          include_intercept: true,
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_cfregress_syntax() {
    let cases = [
      (
        "cfregress",
        "cfregress expects syntax: cfregress <y> [exog_vars], endog(<var>) iv(<vars>)",
      ),
      (
        "cfregress if x > 0, endog(d) iv(z)",
        "cfregress expects syntax: cfregress <y> [exog_vars], endog(<var>) iv(<vars>)",
      ),
      (
        "cfregress y = 1, endog(d) iv(z)",
        "cfregress expects syntax: cfregress <y> [exog_vars], endog(<var>) iv(<vars>)",
      ),
      (
        "cfregress y == 1, endog(d) iv(z)",
        "unsupported token in command: ==",
      ),
      (
        "cfregress y,",
        "comma must be followed by at least one option",
      ),
      ("cfregress y", "cfregress option endog expects one variable"),
      (
        "cfregress y, endog(d)",
        "cfregress option iv expects at least one variable",
      ),
      (
        "cfregress y, iv(z)",
        "cfregress option endog expects one variable",
      ),
      (
        "cfregress y, endog() iv(z)",
        "option endog expects at least one value",
      ),
      (
        "cfregress y, endog(d1 d2) iv(z)",
        "cfregress option endog expects one variable",
      ),
      (
        "cfregress y, endog iv(z)",
        "cfregress option endog expects variables",
      ),
      (
        "cfregress y, endog(d) iv()",
        "option iv expects at least one value",
      ),
      (
        "cfregress y, endog(d) iv",
        "cfregress option iv expects variables",
      ),
      (
        "cfregress y, endog(d) iv(z) cluster",
        "cfregress option cluster expects variables",
      ),
      (
        "cfregress y, endog(d) iv(z) cluster()",
        "option cluster expects at least one value",
      ),
      (
        "cfregress y, endog(d) iv(z) cluster(c1 c2)",
        "cfregress option cluster expects one variable",
      ),
      (
        "cfregress y, endog(d) iv(z) robust cluster(c)",
        "cfregress cannot combine robust and cluster",
      ),
      (
        "cfregress y, endog(d) endog(d2) iv(z)",
        "cfregress option endog may only be supplied once",
      ),
      (
        "cfregress y, endog(d) iv(z) iv(z2)",
        "cfregress option iv may only be supplied once",
      ),
      (
        "cfregress y, endog(d) iv(z) cluster(c1) cluster(c2)",
        "cfregress option cluster may only be supplied once",
      ),
      (
        "cfregress y d, endog(d) iv(z)",
        "cfregress endog variable must not appear in exogenous variables",
      ),
      (
        "cfregress y, endog(d) iv(z) robust=true",
        "cfregress option robust does not accept a value",
      ),
      (
        "cfregress y, endog(d) iv(z) robust(foo)",
        "cfregress option robust does not accept a value",
      ),
      (
        "cfregress y, endog(d) iv(z) noconstant=true",
        "cfregress option noconstant does not accept a value",
      ),
      (
        "cfregress y, endog(d) iv(z) noconstant(foo)",
        "cfregress option noconstant does not accept a value",
      ),
      (
        "cfregress y, endog(d) iv(z) extra",
        "cfregress unsupported option: extra",
      ),
      (
        "cfregress y, endog(d) iv(z) extra2 extra1",
        "cfregress unsupported option: extra1, extra2",
      ),
      (
        "cfregress y, ENDOG(d) IV(z)",
        "cfregress unsupported option: ENDOG, IV",
      ),
      (
        "cfregress=",
        "cfregress assignment requires a target before =",
      ),
      (
        "cfregress = 1",
        "cfregress assignment requires a target before =",
      ),
      ("cfregress==", "unsupported token in command: =="),
      ("cfregress == 1", "unsupported token in command: =="),
      ("cfregress:", "unsupported token in command: :"),
      (
        "cfregress: y, endog(d) iv(z)",
        "unsupported token in command: :",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_lincom_command_forms() {
    assert_eq!(
      parse_command("lincom x1 - x2").unwrap(),
      Command::Lincom {
        command: LincomCommand {
          hazard_ratio: false,
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          },
        },
      }
    );

    assert_eq!(
      parse_command("lincom x1 + 2 * x2").unwrap(),
      Command::Lincom {
        command: LincomCommand {
          hazard_ratio: false,
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Number("2".to_owned())),
              operator: GenerateBinaryOperator::Multiply,
              right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
            }),
          },
        },
      }
    );

    assert_eq!(
      parse_command("lincom (x1 + x2) * 3").unwrap(),
      Command::Lincom {
        command: LincomCommand {
          hazard_ratio: false,
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
              operator: GenerateBinaryOperator::Add,
              right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
            }),
            operator: GenerateBinaryOperator::Multiply,
            right: Box::new(GenerateExpression::Number("3".to_owned())),
          },
        },
      }
    );

    assert_eq!(
      parse_command("lincom -x1 + x2").unwrap(),
      Command::Lincom {
        command: LincomCommand {
          hazard_ratio: false,
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::UnaryMinus(Box::new(
              GenerateExpression::Identifier("x1".to_owned())
            ))),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          },
        },
      }
    );

    assert_eq!(
      parse_command("LINCOM `wage rate` + 2 * `hours worked`").unwrap(),
      Command::Lincom {
        command: LincomCommand {
          hazard_ratio: false,
          expression: GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("wage rate".to_owned())),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Number("2".to_owned())),
              operator: GenerateBinaryOperator::Multiply,
              right: Box::new(GenerateExpression::Identifier("hours worked".to_owned())),
            }),
          },
        },
      }
    );

    assert_eq!(
      parse_command("by group: lincom x1 + x2").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["group".to_owned()],
          command: Box::new(Command::Lincom {
            command: LincomCommand {
              hazard_ratio: false,
              expression: GenerateExpression::Binary {
                left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
                operator: GenerateBinaryOperator::Add,
                right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
              },
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_lincom_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "lincom",
        "lincom command expects a linear combination expression",
      ),
      (
        "lincom   ",
        "lincom command expects a linear combination expression",
      ),
      ("lincom:", "unsupported token in command: :"),
      ("lincom: x1 + x2", "unsupported token in command: :"),
      ("lincom;", "unknown command: lincom;"),
      ("lincom x1;", "unsupported token in command: ;"),
      ("lincom=", "lincom assignment requires a target before ="),
      ("lincom=1", "lincom assignment requires a target before ="),
      ("lincom==", "unsupported token in command: =="),
      ("lincom==1", "unsupported token in command: =="),
      ("lincom,", "comma must be followed by at least one option"),
      ("lincom, level(95)", "unknown command: lincom"),
      ("lincom ,", "unsupported token in expression: ,"),
      ("lincom , level(95)", "unsupported token in expression: ,"),
      ("lincom = 1", "unsupported token in expression: ="),
      ("lincom == 1", "unsupported token in expression: =="),
      ("lincom x1 +", "incomplete expression after +"),
      ("lincom x1 *", "incomplete expression after *"),
      ("lincom (x1 + x2", "missing closing ) in expression"),
      ("lincom x1 + x2)", "unsupported token in expression: )"),
      ("lincom x1 + + x2", "unsupported token in expression: +"),
      ("lincom x1.x2", "unsupported token in expression: ."),
      ("lincom x1[0]", "unsupported token in command: ["),
      ("lincom x1 if x2 > 0", "unsupported token in expression: if"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_test_command_forms() {
    assert_eq!(
      parse_command("test x1").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Identifier("x1".to_owned())],
        },
      }
    );

    assert_eq!(
      parse_command("test x1 x2").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![
            GenerateExpression::Identifier("x1".to_owned()),
            GenerateExpression::Identifier("x2".to_owned()),
          ],
        },
      }
    );

    assert_eq!(
      parse_command("test x1 = x2").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test x1 == x2").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test x1 + 2 * x2 = 0").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
              operator: GenerateBinaryOperator::Add,
              right: Box::new(GenerateExpression::Binary {
                left: Box::new(GenerateExpression::Number("2".to_owned())),
                operator: GenerateBinaryOperator::Multiply,
                right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
              }),
            }),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Number("0".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test (x1 = x2) (x3 = 0)").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![
            GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
              operator: GenerateBinaryOperator::Subtract,
              right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
            },
            GenerateExpression::Binary {
              left: Box::new(GenerateExpression::Identifier("x3".to_owned())),
              operator: GenerateBinaryOperator::Subtract,
              right: Box::new(GenerateExpression::Number("0".to_owned())),
            },
          ],
        },
      }
    );

    assert_eq!(
      parse_command("test (x1 = x2)").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test (x1)").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Identifier("x1".to_owned())],
        },
      }
    );

    assert_eq!(
      parse_command("test (x1 + x2)").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Add,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test (x1 == 1)").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Number("1".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("test ( (x1) = 0 )").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Number("0".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("TEST x1 = x2").unwrap(),
      Command::Test {
        command: TestCommand {
          constraints: vec![GenerateExpression::Binary {
            left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
            operator: GenerateBinaryOperator::Subtract,
            right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
          }],
        },
      }
    );

    assert_eq!(
      parse_command("by group: test x1 = x2").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["group".to_owned()],
          command: Box::new(Command::Test {
            command: TestCommand {
              constraints: vec![GenerateExpression::Binary {
                left: Box::new(GenerateExpression::Identifier("x1".to_owned())),
                operator: GenerateBinaryOperator::Subtract,
                right: Box::new(GenerateExpression::Identifier("x2".to_owned())),
              }],
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_test_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "test",
        "test command expects a list of variables or constraints",
      ),
      (
        "test   ",
        "test command expects a list of variables or constraints",
      ),
      ("test:", "unsupported token in command: :"),
      ("test: x1", "unsupported token in command: :"),
      ("test;", "unknown command: test;"),
      ("test x1;", "unsupported token in command: ;"),
      ("test=", "test assignment requires a target before ="),
      ("test=1", "test assignment requires a target before ="),
      ("test==", "unsupported token in command: =="),
      ("test==1", "unsupported token in command: =="),
      ("test,", "comma must be followed by at least one option"),
      ("test, replace", "unknown command: test"),
      (
        "test ()",
        "test command: empty constraint inside parentheses",
      ),
      ("test (x1 = )", "test command: malformed constraint"),
      ("test ( = x1)", "test command: malformed constraint"),
      (
        "test (x1 = x2 = x3)",
        "test command: multiple '=' in a constraint",
      ),
      (
        "test x1 = x2 = x3",
        "test command: multiple '=' in a single constraint (use parentheses for multiple constraints)",
      ),
      (
        "test x1 =",
        "test command: missing right-hand side of constraint",
      ),
      (
        "test = x2",
        "test command: missing left-hand side of constraint",
      ),
      (
        "test (x1) extra",
        "test command: unexpected tokens outside parentheses",
      ),
      ("test (x1) (x2", "test command: mismatched parentheses"),
      ("test (x1))", "test command: mismatched parentheses"),
      (
        "test 123",
        "test command: expected variable name, got '123'",
      ),
      (
        "test x1, replace",
        "test command: expected variable name, got ','",
      ),
      (
        "test x1 if y > 0",
        "test command: expected variable name, got '>'",
      ),
      (
        "test (x1 = x2, replace)",
        "unsupported token in expression: ,",
      ),
      ("test ((x1 = 0))", "missing closing ) in expression"),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_histogram_syntax() {
    assert_eq!(
      parse_command("histogram x").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: None,
          saving: None,
          open_artifact: true,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, density").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: None,
          saving: None,
          open_artifact: true,
          density: true,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram price, bins=20").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "price".into(),
          bins: Some(20),
          saving: None,
          open_artifact: true,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram weight, bins = 15").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "weight".into(),
          bins: Some(15),
          saving: None,
          open_artifact: true,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, saving(plot.png)").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: None,
          saving: Some("plot.png".into()),
          open_artifact: true,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, saving(\"my plot.png\")").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: None,
          saving: Some("my plot.png".into()),
          open_artifact: true,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, noopen").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: None,
          saving: None,
          open_artifact: false,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, bins=25 saving(out.png) noopen").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: Some(25),
          saving: Some("out.png".into()),
          open_artifact: false,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("histogram x, noopen bins=10 saving(\"path/to/plot.png\")").unwrap(),
      Command::Histogram {
        command: HistogramCommand {
          variable: "x".into(),
          bins: Some(10),
          saving: Some("path/to/plot.png".into()),
          open_artifact: false,
          density: false,
          discrete: false,
          kdensity: false,
        },
      }
    );
    assert_eq!(
      parse_command("by foreign: histogram mpg, bins=10").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["foreign".into()],
          command: Box::new(Command::Histogram {
            command: HistogramCommand {
              variable: "mpg".into(),
              bins: Some(10),
              saving: None,
              open_artifact: true,
              density: false,
              discrete: false,
              kdensity: false,
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_histogram_syntax_with_exact_diagnostics() {
    let cases = [
      ("histogram", "histogram expects exactly one variable"),
      ("histogram   ", "histogram expects exactly one variable"),
      ("histogram x y", "histogram expects exactly one variable"),
      ("histogram x y z", "histogram expects exactly one variable"),
      ("histogram:", "unsupported token in command: :"),
      ("histogram: x", "unsupported token in command: :"),
      (
        "histogram=",
        "histogram assignment requires a target before =",
      ),
      (
        "histogram=1",
        "histogram assignment requires a target before =",
      ),
      (
        "histogram = 1",
        "histogram assignment requires a target before =",
      ),
      ("histogram==", "unsupported token in command: =="),
      ("histogram==1", "unsupported token in command: =="),
      (
        "histogram,",
        "comma must be followed by at least one option",
      ),
      (
        "histogram, bins=10",
        "histogram expects exactly one variable",
      ),
      (
        "histogram x = 2",
        "histogram does not accept if clauses or assignment syntax",
      ),
      (
        "histogram x =",
        "histogram assignment requires an expression after =",
      ),
      (
        "histogram x if x > 0",
        "histogram does not accept if clauses or assignment syntax",
      ),
      ("histogram x, foo", "histogram unsupported option: foo"),
      (
        "histogram x, zebra apple",
        "histogram unsupported option: apple, zebra",
      ),
      (
        "histogram x, bins=0",
        "histogram option bins must be at least 1",
      ),
      (
        "histogram x, bins=1.5",
        "histogram option bins expects an integer value",
      ),
      (
        "histogram x, bins=abc",
        "histogram option bins expects an integer value",
      ),
      (
        "histogram x, bins=10 bins=20",
        "histogram option bins may only be supplied once",
      ),
      (
        "histogram x, saving",
        "histogram option saving expects a path",
      ),
      (
        "histogram x, saving(a) saving(b)",
        "histogram option saving may only be supplied once",
      ),
      (
        "histogram x, noopen=1",
        "histogram option noopen does not accept a value",
      ),
      (
        "histogram x, noopen(true)",
        "histogram option noopen does not accept a value",
      ),
      (
        "histogram x, density density",
        "histogram option density may only be supplied once",
      ),
      (
        "histogram x, density=1",
        "histogram option density does not accept a value",
      ),
      (
        "histogram x, density(true)",
        "histogram option density does not accept a value",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_scatter_syntax() {
    assert_eq!(
      parse_command("scatter y x").unwrap(),
      Command::Scatter {
        command: ScatterCommand {
          y_variable: "y".into(),
          x_variable: "x".into(),
          line_variables: Vec::new(),
          jitter_y: None,
          title: None,
          saving: None,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("scatter price weight, saving(plot.png)").unwrap(),
      Command::Scatter {
        command: ScatterCommand {
          y_variable: "price".into(),
          x_variable: "weight".into(),
          line_variables: Vec::new(),
          jitter_y: None,
          title: None,
          saving: Some("plot.png".into()),
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("scatter price weight, saving(\"my plot.png\")").unwrap(),
      Command::Scatter {
        command: ScatterCommand {
          y_variable: "price".into(),
          x_variable: "weight".into(),
          line_variables: Vec::new(),
          jitter_y: None,
          title: None,
          saving: Some("my plot.png".into()),
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("scatter price weight, noopen").unwrap(),
      Command::Scatter {
        command: ScatterCommand {
          y_variable: "price".into(),
          x_variable: "weight".into(),
          line_variables: Vec::new(),
          jitter_y: None,
          title: None,
          saving: None,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("scatter price weight, saving(out.png) noopen").unwrap(),
      Command::Scatter {
        command: ScatterCommand {
          y_variable: "price".into(),
          x_variable: "weight".into(),
          line_variables: Vec::new(),
          jitter_y: None,
          title: None,
          saving: Some("out.png".into()),
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("by foreign: scatter price weight, noopen").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["foreign".into()],
          command: Box::new(Command::Scatter {
            command: ScatterCommand {
              y_variable: "price".into(),
              x_variable: "weight".into(),
              line_variables: Vec::new(),
              jitter_y: None,
              title: None,
              saving: None,
              open_artifact: false,
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_scatter_syntax_with_exact_diagnostics() {
    let cases = [
      ("scatter", "scatter expects syntax: scatter y_var x_var"),
      (
        "scatter price",
        "scatter expects syntax: scatter y_var x_var",
      ),
      (
        "scatter price weight extra",
        "scatter expects syntax: scatter y_var x_var",
      ),
      (
        "scatter, noopen",
        "scatter expects syntax: scatter y_var x_var",
      ),
      ("scatter:", "unsupported token in command: :"),
      ("scatter: price weight", "unsupported token in command: :"),
      ("scatter=", "scatter assignment requires a target before ="),
      ("scatter=1", "scatter assignment requires a target before ="),
      (
        "scatter = 1",
        "scatter assignment requires a target before =",
      ),
      ("scatter==", "unsupported token in command: =="),
      ("scatter==1", "unsupported token in command: =="),
      ("scatter,", "comma must be followed by at least one option"),
      (
        "scatter price weight = 2",
        "scatter does not accept if clauses or assignment syntax",
      ),
      (
        "scatter price weight =",
        "scatter assignment requires an expression after =",
      ),
      (
        "scatter price weight if price > 0",
        "scatter does not accept if clauses or assignment syntax",
      ),
      (
        "scatter price weight, foo",
        "scatter unsupported option: foo",
      ),
      (
        "scatter price weight, zebra apple",
        "scatter unsupported option: apple, zebra",
      ),
      (
        "scatter price weight, saving",
        "scatter option saving expects a path",
      ),
      (
        "scatter price weight, saving(a) saving(b)",
        "scatter option saving may only be supplied once",
      ),
      (
        "scatter price weight, noopen=1",
        "scatter option noopen does not accept a value",
      ),
      (
        "scatter price weight, noopen(true)",
        "scatter option noopen does not accept a value",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_valid_bar_syntax() {
    assert_eq!(
      parse_command("bar sex").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: false,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, missing noopen").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: true,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, saving(out.png)").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: Some("out.png".into()),
          include_missing: false,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, saving(\"my bar.png\")").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: Some("my bar.png".into()),
          include_missing: false,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, missing").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: true,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, noopen").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: false,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, saving(out.png) missing noopen").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: Some("out.png".into()),
          include_missing: true,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, missing missing").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: true,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bar sex, noopen noopen").unwrap(),
      Command::Bar {
        command: BarCommand {
          variable: "sex".into(),
          saving: None,
          include_missing: false,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("by foreign: bar sex, missing noopen").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["foreign".into()],
          command: Box::new(Command::Bar {
            command: BarCommand {
              variable: "sex".into(),
              saving: None,
              include_missing: true,
              open_artifact: false,
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_bar_syntax_with_exact_diagnostics() {
    let cases = [
      ("bar", "bar expects exactly one variable"),
      ("bar sex age", "bar expects exactly one variable"),
      ("bar, missing", "bar expects exactly one variable"),
      ("bar:", "unsupported token in command: :"),
      ("bar: sex", "unsupported token in command: :"),
      ("bar=", "bar assignment requires a target before ="),
      ("bar=1", "bar assignment requires a target before ="),
      ("bar = 1", "bar assignment requires a target before ="),
      ("bar==", "unsupported token in command: =="),
      ("bar==1", "unsupported token in command: =="),
      ("bar,", "comma must be followed by at least one option"),
      (
        "bar sex = 1",
        "bar does not accept if clauses or assignment syntax",
      ),
      ("bar sex =", "bar assignment requires an expression after ="),
      (
        "bar sex if age > 18",
        "bar does not accept if clauses or assignment syntax",
      ),
      ("bar sex, foo", "bar unsupported option: foo"),
      (
        "bar sex, zebra apple",
        "bar unsupported option: apple, zebra",
      ),
      ("bar sex, bins=20", "bar unsupported option: bins"),
      ("bar sex, saving", "bar option saving expects a path"),
      (
        "bar sex, saving(a) saving(b)",
        "bar option saving may only be supplied once",
      ),
      (
        "bar sex, missing=true",
        "bar option missing does not accept a value",
      ),
      (
        "bar sex, missing(a)",
        "bar option missing does not accept a value",
      ),
      (
        "bar sex, noopen=1",
        "bar option noopen does not accept a value",
      ),
      (
        "bar sex, noopen(true)",
        "bar option noopen does not accept a value",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }

  #[test]
  fn parses_supported_bayesplot_commands() {
    assert_eq!(
      parse_command("bayesplot trace").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Trace,
          saving: None,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bayesplot density").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Density,
          saving: None,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bayesplot autocorrelation").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Autocorrelation,
          saving: None,
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bayesplot trace, noopen").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Trace,
          saving: None,
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("bayesplot density, saving(figures/posterior.svg)").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Density,
          saving: Some("figures/posterior.svg".into()),
          open_artifact: true,
        },
      }
    );
    assert_eq!(
      parse_command("bayesplot autocorrelation, saving(\"my plot.png\") noopen").unwrap(),
      Command::BayesPlot {
        command: BayesPlotCommand {
          kind: BayesPlotKind::Autocorrelation,
          saving: Some("my plot.png".into()),
          open_artifact: false,
        },
      }
    );
    assert_eq!(
      parse_command("by foreign: bayesplot trace, noopen").unwrap(),
      Command::By {
        command: ByCommand {
          groups: vec!["foreign".into()],
          command: Box::new(Command::BayesPlot {
            command: BayesPlotCommand {
              kind: BayesPlotKind::Trace,
              saving: None,
              open_artifact: false,
            },
          }),
        },
      }
    );
  }

  #[test]
  fn rejects_invalid_bayesplot_syntax_with_exact_diagnostics() {
    let cases = [
      (
        "bayesplot",
        "bayesplot expects syntax: bayesplot <trace|density|autocorrelation>",
      ),
      (
        "bayesplot trace density",
        "bayesplot expects syntax: bayesplot <trace|density|autocorrelation>",
      ),
      (
        "bayesplot, noopen",
        "bayesplot expects syntax: bayesplot <trace|density|autocorrelation>",
      ),
      ("bayesplot:", "unsupported token in command: :"),
      ("bayesplot: trace", "unsupported token in command: :"),
      (
        "bayesplot=",
        "bayesplot assignment requires a target before =",
      ),
      (
        "bayesplot=1",
        "bayesplot assignment requires a target before =",
      ),
      (
        "bayesplot = 1",
        "bayesplot assignment requires a target before =",
      ),
      ("bayesplot==", "unsupported token in command: =="),
      ("bayesplot==1", "unsupported token in command: =="),
      (
        "bayesplot,",
        "comma must be followed by at least one option",
      ),
      (
        "bayesplot foo",
        "bayesplot kind must be trace, density, or autocorrelation",
      ),
      (
        "bayesplot TRACE",
        "bayesplot kind must be trace, density, or autocorrelation",
      ),
      (
        "bayesplot trace = 1",
        "bayesplot does not accept if clauses or assignment syntax",
      ),
      (
        "bayesplot trace =",
        "bayesplot assignment requires an expression after =",
      ),
      (
        "bayesplot trace if x > 0",
        "bayesplot does not accept if clauses or assignment syntax",
      ),
      ("bayesplot trace, foo", "bayesplot unsupported option: foo"),
      (
        "bayesplot trace, zebra apple",
        "bayesplot unsupported option: apple, zebra",
      ),
      (
        "bayesplot trace, bins=20",
        "bayesplot unsupported option: bins",
      ),
      (
        "bayesplot trace, saving",
        "bayesplot option saving expects a path",
      ),
      (
        "bayesplot trace, saving(a) saving(b)",
        "bayesplot option saving may only be supplied once",
      ),
      (
        "bayesplot trace, noopen=1",
        "bayesplot option noopen does not accept a value",
      ),
      (
        "bayesplot trace, noopen(yes)",
        "bayesplot option noopen does not accept a value",
      ),
    ];
    for (input, expected) in cases {
      assert_eq!(
        parse_command(input).unwrap_err().to_string(),
        expected,
        "{input:?}"
      );
    }
  }
}
