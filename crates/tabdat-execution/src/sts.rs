//! Curves are rebuilt from current intervals. A declared or retained Cox
//! model is never needed, replaced or reused as the estimation sample.
use crate::*;
use tabdat_stats::{ExitKind, SurvivalInterval, survival_table};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::StsFailed(message.to_string())
}

pub(super) struct CurveGroup {
  pub label: Option<String>,
  pub subjects: usize,
  pub rows: Vec<usize>,
  strata: Vec<usize>,
  pub intervals: Vec<SurvivalInterval>,
}

pub(super) struct Cohort {
  pub declaration: SurvivalDeclaration,
  pub summary: SurvivalSummary,
  pub groups: Vec<CurveGroup>,
  stratum_keys: Vec<String>,
}

impl Cohort {
  fn test(
    self,
    by: String,
    strata: Option<String>,
    method: SurvivalTestMethod,
  ) -> Result<ExecutionResult, RuntimeError> {
    let mut rows = Vec::with_capacity(self.summary.observation_count);
    let mut groups = Vec::with_capacity(self.groups.len());
    for (group, g) in self.groups.into_iter().enumerate() {
      groups.push(StsTestGroup {
        label: g.label.ok_or_else(|| failed("missing group"))?,
        subjects: g.subjects,
        intervals: g.intervals.len(),
      });
      for (i, interval) in g.intervals.into_iter().enumerate() {
        rows.push(tabdat_stats::RankInterval {
          group,
          interval,
          stratum: if strata.is_some() { g.strata[i] } else { 0 },
        });
      }
    }
    let statistics = tabdat_stats::survival_test(&rows, groups.len(), method).map_err(failed)?;
    Ok(ExecutionResult::StsTest(Box::new(StsTestResult {
      declaration: self.declaration,
      summary: self.summary,
      by,
      strata,
      stratum_keys: self.stratum_keys,
      groups,
      statistics,
    })))
  }

  pub(super) fn table(
    &self,
    curve: StsCurve,
    level: f64,
    by: Option<String>,
  ) -> Result<StsListResult, RuntimeError> {
    let mut tables = Vec::with_capacity(self.groups.len());
    for group in &self.groups {
      let rows = survival_table(&group.intervals, level)
        .map_err(failed)?
        .into_iter()
        .map(|p| StsRow {
          time: p.time,
          at_risk: p.at_risk,
          failures: p.failures,
          censored: p.censored,
          continued: p.continued,
          hazard_increment: p.hazard_increment,
          estimate: curve.estimate(&p),
        })
        .collect();
      tables.push(StsTable {
        group: group.label.clone(),
        intervals: group.rows.len(),
        rows,
      });
    }

    Ok(StsListResult {
      declaration: self.declaration.clone(),
      summary: self.summary.clone(),
      curve,
      level,
      by,
      tables,
    })
  }
}

impl Session {
  fn group_labels(
    &self,
    by: &str,
    indices: &[usize],
    role: &str,
  ) -> Result<Vec<String>, RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "sts" })?;
    if !data.columns.iter().any(|c| c.name == by) {
      return Err(failed(format!("unknown {role} variable {by:?}")));
    }
    let mut labels = Vec::with_capacity(indices.len());
    let mut total = 0;
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data engine unavailable"))?
      .visit_rows(
        &format!("SELECT {} FROM {ACTIVE_TABLE}", quote_identifier(by)),
        |row| {
          if indices.get(labels.len()) == Some(&total) {
            let cell = row
              .cell(0)
              .map_err(|_| failed(format!("cannot read {role} key")))?;
            let key = crate::row_conversion::cluster_key(cell)
              .map_err(failed)?
              .ok_or_else(|| failed(format!("missing {role} on row {}", total + 1)))?;
            labels.push(key);
          }
          total += 1;
          Ok(())
        },
        failed,
      )?;
    if labels.len() != indices.len() || total as u64 != data.row_count {
      return Err(failed(format!("{role} rows are misaligned")));
    }
    Ok(labels)
  }

  pub(super) fn survival_cohort(
    &self,
    by: Option<&str>,
    strata: Option<&str>,
  ) -> Result<Cohort, RuntimeError> {
    let declaration = self
      .active_survival()
      .ok_or_else(|| failed("declare survival times with stset first"))?
      .clone();
    let stset::Histories {
      summary,
      mut intervals,
      subjects,
    } = self.histories(&declaration)?;
    let indices = &summary.sample.retained_indices;
    let labels = match by {
      Some(name) => self
        .group_labels(name, indices, "group")?
        .into_iter()
        .map(Some)
        .collect(),
      None => vec![None; indices.len()],
    };
    let stratum_names = strata
      .map(|name| self.group_labels(name, indices, "stratum"))
      .transpose()?;
    let keys = stratum_names
      .iter()
      .flatten()
      .map(String::as_str)
      .collect::<std::collections::BTreeSet<_>>();
    let stratum_keys = keys.into_iter().map(String::from).collect::<Vec<_>>();
    let mut first = vec![true; indices.len()];
    for history in subjects {
      for pair in history.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        first[j] = false;
        if labels[i] != labels[j] {
          return Err(failed("group must be constant within each subject"));
        }
        if stratum_names.as_ref().is_some_and(|v| v[i] != v[j]) {
          return Err(failed("strata() must be constant within each subject"));
        }
        if intervals[i].kind == ExitKind::Failure {
          return Err(failed(
            "first-event curves cannot use intervals after a subject's failure",
          ));
        }
        if intervals[i].exit == intervals[j].entry {
          intervals[i].kind = ExitKind::Continue;
        }
      }
    }
    let mut grouped = BTreeMap::<Option<String>, CurveGroup>::new();
    for (index, (((label, interval), &row), is_first)) in labels
      .into_iter()
      .zip(intervals)
      .zip(indices)
      .zip(first)
      .enumerate()
    {
      let group = grouped.entry(label).or_insert_with_key(|name| CurveGroup {
        label: name.clone(),
        subjects: 0,
        rows: Vec::new(),
        strata: Vec::new(),
        intervals: Vec::new(),
      });
      group.subjects += usize::from(is_first);
      if let Some(keys) = &stratum_names {
        let key = &keys[index];
        group.strata.push(
          stratum_keys
            .binary_search(key)
            .map_err(|_| failed("unknown stratum"))?,
        );
      }
      group.rows.push(row);
      group.intervals.push(interval);
    }
    Ok(Cohort {
      declaration,
      summary,
      groups: grouped.into_values().collect(),
      stratum_keys,
    })
  }

  pub(crate) fn execute_sts(&mut self, c: StsCommand) -> Result<ExecutionResult, RuntimeError> {
    let level = c.checked_level().map_err(failed)?;
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "sts" })?;
    if let StsAction::Generate { target, .. } = &c.action
      && data
        .columns
        .iter()
        .any(|col| col.name.eq_ignore_ascii_case(target))
    {
      return Err(failed(format!("target already exists {target:?}")));
    }
    let strata = match &c.action {
      StsAction::Test { strata, .. } => strata.as_deref(),
      _ => None,
    };
    let cohort = self.survival_cohort(c.by.as_deref(), strata)?;
    let by = c.by;
    match c.action {
      StsAction::Test { method, strata } => cohort.test(
        by.ok_or_else(|| failed("need a comparison variable"))?,
        strata,
        method,
      ),
      StsAction::List { curve } => Ok(ExecutionResult::StsList(Box::new(
        cohort.table(curve, level, by)?,
      ))),
      StsAction::Graph { options } => self.survival_graph(cohort, options, by, level),
      StsAction::Generate { target, measure } => {
        let Cohort {
          declaration,
          summary,
          groups,
          ..
        } = cohort;
        let mut output = vec![None; summary.sample.total_observations];
        for group in &groups {
          let points = survival_table(&group.intervals, level).map_err(failed)?;
          for (&i, spell) in group.rows.iter().zip(&group.intervals) {
            let j = points
              .binary_search_by(|p| p.time.total_cmp(&spell.exit))
              .map_err(|_| failed("missing exit time"))?;
            output[i] = measure.value(&points[j]);
          }
        }
        let nonmissing = output.iter().flatten().count();
        let next = self
          .backend
          .as_mut()
          .ok_or_else(|| failed("data engine unavailable"))?
          .add_numeric_columns(data, &[&target], &[&output])
          .map_err(|_| failed("could not append survival column"))?;
        let dataset = self.sync_active_dataset(next)?;
        Ok(ExecutionResult::StsGenerate(Box::new(StsGenerateResult {
          declaration,
          summary,
          target,
          measure,
          level,
          by,
          group_count: groups.len(),
          nonmissing,
          dataset,
        })))
      }
    }
  }
}
