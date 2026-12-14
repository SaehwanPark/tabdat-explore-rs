//! Survival metadata never changes the active relation. Read current histories
//! again before using a declaration, including after edits and row filters.
use crate::*;
use tabdat_stats::{EstimationSample, ExitKind, MAX_COX_OBSERVATIONS, SurvivalInterval};

pub(super) struct Histories {
  pub summary: SurvivalSummary,
  pub intervals: Vec<SurvivalInterval>,
  pub subjects: Vec<Vec<usize>>,
}

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::StsetFailed(message.to_string())
}

// The all-failures form supplies a literal only in the event slot. A real
// variable with the same display label remains an ordinary column.
pub(super) fn projection<'a>(columns: impl Iterator<Item = &'a str>, all_failures: bool) -> String {
  columns
    .enumerate()
    .map(|(j, name)| {
      if j == 1 && all_failures {
        "1".into()
      } else {
        quote_identifier(name)
      }
    })
    .collect::<Vec<_>>()
    .join(", ")
}

impl Session {
  pub(crate) fn active_survival(&self) -> Option<&SurvivalDeclaration> {
    self.survival.get(&self.active_table_name)
  }
  pub(crate) fn clear_active_survival(&mut self) {
    self.survival.remove(&self.active_table_name);
  }
  pub(crate) fn retain_survival(&mut self, data: &DatasetInfo) {
    if self.active_survival().is_some_and(|roles| {
      roles
        .columns()
        .any(|s| !data.columns.iter().any(|c| c.name == s))
    }) {
      self.clear_active_survival();
    }
  }
  pub(crate) fn rename_survival_column(&mut self, old: &str, new: &str) {
    if let Some(d) = self.survival.get_mut(&self.active_table_name) {
      for role in std::iter::once(&mut d.time_variable)
        .chain(d.failure_variable.iter_mut())
        .chain(d.entry_variable.iter_mut())
        .chain(d.id_variable.iter_mut())
      {
        if role == old {
          *role = new.to_string();
        }
      }
    }
  }

  pub(crate) fn execute_stset(
    &mut self,
    command: StsetCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset { command: "stset" });
    }
    let declaration = match command {
      StsetCommand::Show => self.active_survival().cloned(),
      StsetCommand::Clear => None,
      StsetCommand::Set { declaration } => Some(declaration),
    };
    let summary = declaration
      .as_ref()
      .map(|d| self.survival_summary(d))
      .transpose()?;
    if let Some(d) = &declaration {
      self
        .survival
        .insert(self.active_table_name.clone(), d.clone());
    } else {
      self.clear_active_survival();
    }
    Ok(ExecutionResult::Stset(Box::new(StsetResult {
      declaration,
      summary,
    })))
  }

  fn survival_summary(&self, d: &SurvivalDeclaration) -> Result<SurvivalSummary, RuntimeError> {
    Ok(self.histories(d)?.summary)
  }

  pub(super) fn histories(&self, d: &SurvivalDeclaration) -> Result<Histories, RuntimeError> {
    if !d.valid() {
      return Err(failed("roles require distinct nonempty variables"));
    }
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "stset" })?;
    for name in d.columns() {
      let column = data
        .columns
        .iter()
        .find(|c| c.name == name)
        .ok_or_else(|| failed(format!("unknown variable {name:?}")))?;
      if Some(name) != d.id_variable.as_deref() && !is_numeric_data_type(&column.data_type) {
        return Err(failed(format!("expected numeric variable {name:?}")));
      }
    }
    let stop = quote_identifier(&d.time_variable);
    let event = d
      .failure_variable
      .as_deref()
      .map_or_else(|| "1".into(), quote_identifier);
    let start = d
      .entry_variable
      .as_deref()
      .map_or_else(|| "0".into(), quote_identifier);
    let id = d
      .id_variable
      .as_deref()
      .map_or_else(String::new, |name| format!(", {}", quote_identifier(name)));
    let mut retained = Vec::new();
    let mut total = 0;
    let mut times = Vec::new();
    let mut histories = BTreeMap::<String, Vec<usize>>::new();
    let mut intervals = Vec::new();
    let (mut first, mut last, mut exposure, mut correction) = (f64::INFINITY, 0.0_f64, 0., 0.);
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data engine unavailable"))?
      .visit_rows(
        &format!("SELECT {start}, {stop}, {event}{id} FROM {ACTIVE_TABLE}"),
        |row| {
          let index = total;
          total += 1;
          let cell = |i| {
            row
              .cell(i)
              .map_err(|_| failed("could not read survival data"))
          };
          let numeric = |i| cell(i).map(|c| cell_to_f64(c).filter(|x| x.is_finite()));
          let (Some(a), Some(b), Some(_)) = (numeric(0)?, numeric(1)?, numeric(2)?) else {
            return Ok(());
          };
          if retained.len() >= MAX_COX_OBSERVATIONS {
            return Err(failed("at most 10000 complete intervals"));
          }
          if a < 0. || a >= b {
            return Err(failed(format!("row {} needs 0 <= entry < exit", index + 1)));
          }
          let kind = match exact_integer_code(cell(2)?) {
            Some(0) => ExitKind::Censor,
            Some(1) => {
              times.push(b);
              ExitKind::Failure
            }
            _ => {
              return Err(failed(format!(
                "row {} needs an exact 0 or 1 event",
                index + 1
              )));
            }
          };
          if d.id_variable.is_some() {
            let id = crate::row_conversion::cluster_key(cell(3)?)
              .map_err(failed)?
              .ok_or_else(|| failed(format!("row {} needs a nonmissing subject key", index + 1)))?;
            histories.entry(id).or_default().push(intervals.len());
          }
          intervals.push(SurvivalInterval {
            entry: a,
            exit: b,
            kind,
          });
          first = first.min(a);
          last = last.max(b);
          let value = (b - a) - correction;
          let next = exposure + value;
          correction = (next - exposure) - value;
          exposure = next;
          retained.push(index);
          Ok(())
        },
        failed,
      )?;
    if retained.is_empty() || !exposure.is_finite() {
      return Err(failed(
        "need complete intervals with finite total time at risk",
      ));
    }
    let mut gap_count = 0;
    let mut multiple_record_subjects = 0;
    for spells in histories.values_mut() {
      if spells.len() > 1 {
        multiple_record_subjects += 1;
      }
      spells.sort_by(|&a, &b| intervals[a].entry.total_cmp(&intervals[b].entry));
      for pair in spells.windows(2) {
        let a = intervals[pair[1]].entry;
        let b = intervals[pair[0]].exit;
        if a < b {
          return Err(failed("overlapping risk intervals within a subject"));
        }
        if a > b {
          gap_count += 1;
        }
      }
    }
    let failure_count = times.len();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let n = retained.len();
    let summary = SurvivalSummary {
      sample: EstimationSample::new(retained, total, total - n, None, None).map_err(failed)?,
      observation_count: n,
      subject_count: if d.id_variable.is_some() {
        histories.len()
      } else {
        n
      },
      multiple_record_subjects,
      failure_count,
      distinct_failure_times: times.len(),
      gap_count,
      earliest_entry: first,
      latest_exit: last,
      time_at_risk: exposure,
    };
    Ok(Histories {
      summary,
      intervals,
      subjects: histories.into_values().collect(),
    })
  }

  fn validated_survival(&self) -> Result<SurvivalDeclaration, RuntimeError> {
    let d = self.active_survival().ok_or_else(|| {
      failed("declare survival data for this table with stset or specify time and failure()")
    })?;
    self.survival_summary(d)?;
    Ok(d.clone())
  }

  pub(crate) fn execute_declared_stcox(
    &mut self,
    c: DeclaredStcoxCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let d = self.validated_survival()?;
    let all = d.failure_variable.is_none();
    let explicit = StcoxCommand {
      efron: c.efron,
      exactp: c.exactp,
      strata_variable: c.strata_variable,
      time_variable: d.time_variable,
      failure_variable: d.failure_variable.unwrap_or_else(|| "(all exits)".into()),
      entry_variable: d.entry_variable,
      predictors: c.predictors,
      cluster_variable: c.cluster_variable,
      robust: c.robust,
      hazard_ratios: c.hazard_ratios,
      kp: c.kp,
    };
    self.execute_stcox(&explicit, all)
  }

  pub(crate) fn execute_declared_streg(
    &mut self,
    c: DeclaredStregCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let d = self.validated_survival()?;
    if d.entry_variable.is_some() {
      return Err(RuntimeError::StregFailed(
        "this parametric fit requires a declaration without enter()".into(),
      ));
    }
    let all = d.failure_variable.is_none();
    let explicit = StregCommand {
      time_variable: d.time_variable,
      failure_variable: d.failure_variable.unwrap_or_else(|| "(all exits)".into()),
      predictors: c.predictors,
      distribution: c.distribution,
      frailty: c.frailty,
      cluster_variable: c.cluster_variable,
      robust: c.robust,
      hazard_ratios: c.hazard_ratios,
      include_intercept: c.include_intercept,
    };
    self.execute_streg(&explicit, all)
  }
}
