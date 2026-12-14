use super::*;

pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let syntax = || {
    ParseError::new(
      "stset expects time [, failure(event) enter(start) id(subject)], no arguments, or stset, clear",
    )
  };
  let body = body.trim();
  let command = if body.is_empty() {
    StsetCommand::Show
  } else if body
    .strip_prefix(',')
    .is_some_and(|o| o.trim().eq_ignore_ascii_case("clear"))
  {
    StsetCommand::Clear
  } else {
    let tokens = tokenize(body)?;
    let Some((time, mut rest)) = tokens.split_first() else {
      return Err(syntax());
    };
    if !matches!(time.kind, TokenKind::Identifier { .. }) {
      return Err(syntax());
    }
    let symbol = |token: &Token, s: &str| token.kind == TokenKind::Symbol && token.text == s;
    let (mut failure, mut entry, mut id) = (None, None, None);
    if !rest.is_empty() {
      if !symbol(&rest[0], ",") || rest.len() == 1 {
        return Err(syntax());
      }
      rest = &rest[1..];
      while let [key, tail @ ..] = rest {
        let [left, value, tail @ ..] = tail else {
          return Err(syntax());
        };
        if !matches!(key.kind, TokenKind::Identifier { quoted: false })
          || !symbol(left, "(")
          || !matches!(value.kind, TokenKind::Identifier { .. })
        {
          return Err(syntax());
        }
        let (field, is_event) = match key.text.to_ascii_lowercase().as_str() {
          "failure" | "fail" => (&mut failure, true),
          "enter" => (&mut entry, false),
          "id" => (&mut id, false),
          _ => return Err(syntax()),
        };
        if field.replace(value.text.clone()).is_some() {
          return Err(syntax());
        }
        let tail = if let [equal, one, tail @ ..] = tail
          && is_event
          && symbol(equal, "=")
          && one.kind == TokenKind::Number
          && one.text == "1"
        {
          tail
        } else {
          tail
        };
        let Some((right, remaining)) = tail.split_first() else {
          return Err(syntax());
        };
        if !symbol(right, ")") {
          return Err(syntax());
        }
        rest = remaining;
      }
    }
    let declaration = SurvivalDeclaration {
      time_variable: time.text.clone(),
      failure_variable: failure,
      entry_variable: entry,
      id_variable: id,
    };
    if !declaration.valid() {
      return Err(ParseError::new(
        "stset roles require distinct nonempty variables",
      ));
    }
    StsetCommand::Set { declaration }
  };
  Ok(Command::Stset { command })
}
