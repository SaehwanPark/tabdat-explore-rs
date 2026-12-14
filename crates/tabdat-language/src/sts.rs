use super::*;

const USAGE: &str = "sts list [, failure | na] [by(group) level(95)] or sts generate name = s | f | na | h | se(s) | lb(s) | ub(s) [, by(group) level(95)]";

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
  let (mut by, mut level, mut kind) = (None, None, None);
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
      name => {
        let [left, value, right, remaining @ ..] = tail else {
          return Err(usage());
        };
        if !symbol(left, "(") || !symbol(right, ")") {
          return Err(usage());
        }
        match name {
          "by" if by.is_none() => by = Some(variable(value)?),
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
