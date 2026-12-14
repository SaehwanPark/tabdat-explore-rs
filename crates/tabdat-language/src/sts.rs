use super::*;

const USAGE: &str = "sts test group [, logrank | wilcoxon | tware | peto] [strata(variable)], sts graph [, failure | na] [ci by(group) saving(path) noopen], sts list [, failure | na] [by(group) level(95)] or sts generate name = s | f | na | h | se(s) | lb(s) | ub(s) [, by(group) level(95)]";

fn usage() -> ParseError {
  ParseError::new(USAGE)
}
fn word(t: &Token) -> Result<String, ParseError> {
  if matches!(t.kind, TokenKind::Identifier { quoted: false }) {
    Ok(t.text.to_ascii_lowercase())
  } else {
    Err(usage())
  }
}
fn symbol(t: &Token, s: &str) -> bool {
  t.kind == TokenKind::Symbol && t.text == s
}
fn variable(t: &Token) -> Result<String, ParseError> {
  if matches!(t.kind, TokenKind::Identifier { .. }) && !t.text.trim().is_empty() {
    Ok(t.text.clone())
  } else {
    Err(usage())
  }
}
fn curve(t: &Token) -> Result<StsCurve, ParseError> {
  match word(t)?.as_str() {
    "s" => Ok(StsCurve::Survival),
    "f" => Ok(StsCurve::Failure),
    "na" => Ok(StsCurve::CumulativeHazard),
    _ => Err(usage()),
  }
}
fn measure(tokens: &[Token]) -> Result<StsStatistic, ParseError> {
  match tokens {
    [t] if word(t)? == "h" => Ok(StsStatistic::HazardIncrement),
    [t] => Ok(StsStatistic::Estimate {
      curve: curve(t)?,
      field: StsField::Value,
    }),
    [key, left, arg, right] if symbol(left, "(") && symbol(right, ")") => {
      let field = match word(key)?.as_str() {
        "lb" => StsField::Lower,
        "ub" => StsField::Upper,
        "se" => StsField::StandardError,
        _ => return Err(usage()),
      };
      Ok(StsStatistic::Estimate {
        curve: curve(arg)?,
        field,
      })
    }
    _ => Err(usage()),
  }
}
pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let (args, options) = match first_unquoted_comma(body) {
    None => (tokenize(body)?, Vec::new()),
    Some(i) if body[i + 1..].trim().is_empty() => return Err(usage()),
    Some(i) => (tokenize(&body[..i])?, tokenize(&body[i + 1..])?),
  };
  if let [verb, group] = args.as_slice()
    && word(verb)? == "test"
  {
    return comparison(group, &options);
  }
  let (mut by, mut level, mut kind) = (None, None, None);
  let graph = matches!(args.as_slice(), [v] if word(v)?=="graph");
  let (mut ci, mut gwood, mut cna, mut noopen) = (false, false, false, false);
  let (mut saving, mut title, mut xtitle, mut ytitle) = (None, None, None, None);
  let mut rest = options.as_slice();
  while let [key, tail @ ..] = rest {
    match word(key)?.as_str() {
      "na" | "cumhaz" if kind.is_none() => {
        kind = Some(StsCurve::CumulativeHazard);
        rest = tail;
      }
      "failure" if kind.is_none() => {
        kind = Some(StsCurve::Failure);
        rest = tail;
      }
      "survival" if kind.is_none() => {
        kind = Some(StsCurve::Survival);
        rest = tail;
      }
      flag @ ("ci" | "gwood" | "cna" | "noopen") if graph => {
        let switch = match flag {
          "ci" => &mut ci,
          "gwood" => &mut gwood,
          "cna" => &mut cna,
          _ => &mut noopen,
        };
        if std::mem::replace(switch, true) {
          return Err(usage());
        }
        rest = tail;
      }
      name => {
        let [left, value, right, remaining @ ..] = tail else {
          return Err(usage());
        };
        if !symbol(left, "(") || !symbol(right, ")") {
          return Err(usage());
        }
        match name {
          "by" if by.is_none() => by = Some(variable(value)?),
          "saving" | "title" | "xtitle" | "ytitle" if graph && value.kind == TokenKind::String => {
            let field = match name {
              "saving" => &mut saving,
              "title" => &mut title,
              "xtitle" => &mut xtitle,
              _ => &mut ytitle,
            };
            if value.text.trim().is_empty() || field.replace(value.text.clone()).is_some() {
              return Err(usage());
            }
          }
          "level" if level.is_none() && value.kind == TokenKind::Number => {
            level = Some(value.text.clone())
          }
          _ => return Err(usage()),
        }
        rest = remaining;
      }
    }
  }
  let action = match args.as_slice() {
    [_] if graph => {
      let curve = kind.unwrap_or(if cna {
        StsCurve::CumulativeHazard
      } else {
        StsCurve::Survival
      });
      if usize::from(ci) + usize::from(gwood) + usize::from(cna) > 1
        || (cna && curve != StsCurve::CumulativeHazard)
        || (gwood && curve == StsCurve::CumulativeHazard)
      {
        return Err(ParseError::new(
          "choose ci, gwood for Kaplan-Meier, or cna for cumulative hazard",
        ));
      }
      if saving.is_some() != noopen {
        return Err(ParseError::new(
          r#"use saving("file.svg") and noopen together, or omit both for a terminal graph"#,
        ));
      }
      let confidence = ci || gwood || cna;
      if level.is_some() && !confidence {
        return Err(ParseError::new("a graph level requires ci, gwood or cna"));
      }
      StsAction::Graph {
        options: StsGraphOptions {
          curve,
          confidence,
          saving,
          title,
          xtitle,
          ytitle,
        },
      }
    }
    [verb] if word(verb)? == "list" => StsAction::List {
      curve: kind.unwrap_or(StsCurve::Survival),
    },
    [verb, target, eq, values @ ..]
      if matches!(word(verb)?.as_str(), "gen" | "generate")
        && symbol(eq, "=")
        && kind.is_none() =>
    {
      StsAction::Generate {
        target: variable(target)?,
        measure: measure(values)?,
      }
    }
    _ => return Err(usage()),
  };
  let command = StsCommand {
    action,
    by,
    level: level.unwrap_or_else(|| "95".into()),
  };
  command.checked_level().map_err(ParseError::new)?;
  Ok(Command::Sts { command })
}

fn comparison(group: &Token, options: &[Token]) -> Result<Command, ParseError> {
  let mut method = None;
  let mut strata = None;
  let mut rest = options;
  let invalid =
    || ParseError::new("sts test group [, logrank | wilcoxon | tware | peto] [strata(variable)]");
  while let [key, tail @ ..] = rest {
    let name = word(key)?;
    if name == "strata" && strata.is_none() {
      let [left, variable_name, right, remaining @ ..] = tail else {
        return Err(invalid());
      };
      if !symbol(left, "(") || !symbol(right, ")") {
        return Err(invalid());
      }
      strata = Some(variable(variable_name)?);
      rest = remaining;
      continue;
    }
    if method.is_some() {
      return Err(invalid());
    }
    method = Some(match name.as_str() {
      "logrank" => SurvivalTestMethod::Logrank,
      "wilcoxon" => SurvivalTestMethod::Wilcoxon,
      "tware" => SurvivalTestMethod::Tware,
      "peto" => SurvivalTestMethod::Peto,
      _ => return Err(invalid()),
    });
    rest = tail;
  }
  let command = StsCommand {
    action: StsAction::Test {
      method: method.unwrap_or(SurvivalTestMethod::Logrank),
      strata,
    },
    by: Some(variable(group)?),
    level: "95".into(),
  };
  command.checked_level().map_err(ParseError::new)?;
  Ok(Command::Sts { command })
}
