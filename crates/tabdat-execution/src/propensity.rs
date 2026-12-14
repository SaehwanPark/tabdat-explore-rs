use crate::*;
use tabdat_stats::matching::MatchMethod;
use tabdat_stats::propensity::{MAX_COVARIATES, MAX_ROWS, balance};

fn failed(message: String) -> RuntimeError {
  RuntimeError::PsBalanceFailed { message }
}

enum Target<'a> {
  Score(&'a str),
  Outcome(&'a str),
}

fn match_method(
  method: PsMatchMethod,
  failed: fn(String) -> RuntimeError,
) -> Result<MatchMethod, RuntimeError> {
  let parse = |s: String| {
    s.parse::<f64>()
      .map_err(|_| failed("invalid numeric option".into()))
  };
  Ok(match method {
    PsMatchMethod::Nearest => MatchMethod::Nearest,
    PsMatchMethod::NearestFirst => MatchMethod::NearestFirst,
    PsMatchMethod::Radius { radius } => MatchMethod::Radius {
      radius: parse(radius)?,
    },
    PsMatchMethod::RadiusWithNearestFallback { radius, ties } => {
      MatchMethod::RadiusWithNearestFallback {
        ties,
        radius: parse(radius)?,
      }
    }
    PsMatchMethod::Kernel { bandwidth } => MatchMethod::Kernel {
      bandwidth: parse(bandwidth)?,
    },
    PsMatchMethod::Strata {
      initial_blocks,
      alpha,
    } => MatchMethod::Strata {
      initial_blocks,
      alpha: parse(alpha)?,
    },
  })
}

struct ScoreSample {
  candidate_rows: usize,
  complete_indices: Vec<usize>,
  treated: Vec<bool>,
  target: Vec<f64>,
  columns: Vec<Vec<f64>>,
}

impl Session {
  pub(crate) fn execute_psbalance(
    &self,
    command: PsBalanceCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let sample = self.score_sample(
      "psbalance",
      &command.treatment,
      Target::Score(&command.score),
      &command.covariates,
      failed,
    )?;
    let alpha = command
      .alpha
      .parse()
      .map_err(|_| failed("invalid alpha".into()))?;
    let balance = balance(
      &sample.treated,
      &sample.target,
      &sample.columns,
      command.blocks,
      alpha,
      command.common_support,
    )
    .map_err(|e| failed(e.to_string()))?;
    Ok(ExecutionResult::PsBalance(Box::new(PsBalanceResult {
      treatment: command.treatment,
      score: command.score,
      covariates: command.covariates,
      detail: command.detail,
      candidate_rows: sample.candidate_rows,
      complete_indices: sample.complete_indices,
      balance,
    })))
  }

  pub(crate) fn execute_psmatch(
    &self,
    command: PsMatchCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    use tabdat_stats::matching::match_outcomes;
    let failed = |message| RuntimeError::PsMatchFailed { message };
    let sample = self.score_sample(
      "psmatch",
      &command.treatment,
      Target::Score(&command.score),
      std::slice::from_ref(&command.outcome),
      failed,
    )?;
    let method = match_method(command.method, failed)?;
    let matching = match_outcomes(
      &sample.treated,
      &sample.target,
      &sample.columns[0],
      method,
      command.common_support,
    )
    .map_err(|e| failed(e.to_string()))?;
    Ok(ExecutionResult::PsMatch(Box::new(PsMatchResult {
      treatment: command.treatment,
      score: command.score,
      outcome: command.outcome,
      detail: command.detail,
      candidate_rows: sample.candidate_rows,
      complete_indices: sample.complete_indices,
      matching,
    })))
  }

  pub(crate) fn execute_psmatch_bootstrap(
    &self,
    command: PsMatchBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    use tabdat_stats::matching::bootstrap::{BootstrapPlan, bootstrap_matching};
    let failed = RuntimeError::BootstrapFailed;
    let sample = self.score_sample(
      "bootstrap",
      &command.treatment,
      Target::Outcome(&command.outcome),
      &command.predictors,
      failed,
    )?;
    let methods = command
      .methods
      .into_iter()
      .map(|m| match_method(m, failed))
      .collect::<Result<_, _>>()?;
    let plan = BootstrapPlan {
      methods,
      common_support: command.common_support,
      replications: command.replications,
      seed: command.seed,
    };
    let bootstrap = bootstrap_matching(&sample.treated, &sample.target, &sample.columns, &plan)
      .map_err(|e| failed(format!("matching: {e}")))?;
    Ok(ExecutionResult::PsMatchBootstrap(Box::new(
      PsMatchBootstrapResult {
        outcome: command.outcome,
        treatment: command.treatment,
        predictors: command.predictors,
        candidate_rows: sample.candidate_rows,
        complete_indices: sample.complete_indices,
        bootstrap,
      },
    )))
  }

  fn score_sample(
    &self,
    command: &'static str,
    treatment: &str,
    target: Target<'_>,
    columns: &[String],
    error: fn(String) -> RuntimeError,
  ) -> Result<ScoreSample, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    if dataset.row_count > MAX_ROWS as u64 || !(1..=MAX_COVARIATES).contains(&columns.len()) {
      return Err(error(
        "requires at most 100000 candidate rows and 1..32 additional variables".into(),
      ));
    }
    let (name, is_score) = match target {
      Target::Score(name) => (name, true),
      Target::Outcome(name) => (name, false),
    };
    let variables = [treatment, name]
      .into_iter()
      .chain(columns.iter().map(String::as_str))
      .collect::<Vec<_>>();
    let mut seen = std::collections::HashSet::new();
    for &name in &variables {
      if !seen.insert(name) {
        return Err(error(format!("repeated variable: {name}")));
      }
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == name)
        .ok_or_else(|| error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(error(format!("numeric variable required: {name}")));
      }
    }
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      variables
        .iter()
        .map(|name| quote_identifier(name))
        .collect::<Vec<_>>()
        .join(", ")
    );
    let mut sample = ScoreSample {
      candidate_rows: 0,
      complete_indices: Vec::new(),
      treated: Vec::new(),
      target: Vec::new(),
      columns: vec![Vec::new(); columns.len()],
    };
    let mut values = Vec::with_capacity(variables.len());
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?
      .visit_rows(
        &query,
        |row| {
          let index = sample.candidate_rows;
          sample.candidate_rows += 1;
          if sample.candidate_rows > MAX_ROWS {
            return Err(error("requires at most 100000 candidate rows".into()));
          }
          let cell = |i| {
            row
              .cell(i)
              .map_err(|_| error("could not read numeric cell".into()))
          };
          values.clear();
          for i in 0..variables.len() {
            let Some(x) = cell_to_f64(cell(i)?).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            values.push(x);
          }
          let t = match exact_integer_code(cell(0)?) {
            Some(0) => false,
            Some(1) => true,
            _ => {
              return Err(error(
                "treatment must be exactly 0 or 1 on complete rows".into(),
              ));
            }
          };
          // Decimal values just above one can round to one in binary64.
          if is_score
            && let CellValue::Decimal { value, scale, .. } = cell(1)?
            && !10_i128
              .checked_pow(u32::from(*scale))
              .is_some_and(|one| (0..=one).contains(value))
          {
            return Err(error("scores must be in [0,1] on complete rows".into()));
          }
          sample.complete_indices.push(index);
          sample.treated.push(t);
          sample.target.push(values[1]);
          for (column, &x) in sample.columns.iter_mut().zip(&values[2..]) {
            column.push(x);
          }
          Ok(())
        },
        error,
      )?;
    Ok(sample)
  }
}
