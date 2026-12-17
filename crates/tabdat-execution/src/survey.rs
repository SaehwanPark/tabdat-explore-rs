use crate::*;
use tabdat_stats::{EstimationSample, MAX_SURVEY_CELLS, MAX_SURVEY_ROWS, SurveyDesign};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::SurveyFailed(reason.to_string())
}

struct Analysis {
  design: SurveyDesign,
  sample: EstimationSample,
  columns: Vec<Vec<f64>>,
  members: Vec<bool>,
}

impl Analysis {
  fn domain_indices(&self, subpop: Option<&str>) -> Option<Vec<usize>> {
    subpop.map(|_| {
      self
        .sample
        .retained_indices
        .iter()
        .zip(&self.members)
        .filter_map(|(&i, &member)| member.then_some(i))
        .collect()
    })
  }
}

fn field(row: &DataRow, i: usize) -> Result<&CellValue, RuntimeError> {
  row
    .cell(i)
    .map_err(|_| failed("could not read a survey field"))
}

fn identifier(row: &DataRow, i: usize) -> Result<String, RuntimeError> {
  cluster_key(field(row, i)?)
    .map_err(failed)?
    .filter(|s| !s.is_empty())
    .ok_or_else(|| failed("PSU and stratum identifiers must be present and finite"))
}

impl Session {
  pub(crate) fn active_survey(&self) -> Option<&SurveySpecification> {
    self.surveys.get(&self.active_table_name)
  }
  pub(crate) fn clear_active_survey(&mut self) {
    self.surveys.remove(&self.active_table_name);
  }
  pub(crate) fn retain_survey(&mut self, data: &DatasetInfo) {
    if self.active_survey().is_some_and(|d| {
      d.columns()
        .any(|name| !data.columns.iter().any(|c| c.name == name))
    }) {
      self.clear_active_survey();
    }
  }
  pub(crate) fn rename_survey_column(&mut self, old: &str, new: &str) {
    if let Some(d) = self.surveys.get_mut(&self.active_table_name) {
      for name in [&mut d.psu, &mut d.weight]
        .into_iter()
        .chain(d.strata.iter_mut())
        .chain(d.fpc.iter_mut())
      {
        if name == old {
          *name = new.to_string();
        }
      }
    }
  }

  pub(crate) fn execute_svyset(
    &mut self,
    command: SvysetCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset { command: "svyset" });
    }
    let design = match command {
      SvysetCommand::Show => self.active_survey().cloned(),
      SvysetCommand::Clear => None,
      SvysetCommand::Set { design } => Some(design),
    };
    // Validate against current data before installing a replacement.
    let summary = if let Some(spec) = &design {
      let data = self.survey_data(spec, &[], None, None)?;
      self
        .surveys
        .insert(self.active_table_name.clone(), spec.clone());
      Some(data.design.summary().clone())
    } else {
      self.clear_active_survey();
      None
    };
    Ok(ExecutionResult::Svyset(Box::new(SvysetResult {
      design,
      summary,
    })))
  }

  fn survey_data(
    &self,
    spec: &SurveySpecification,
    variables: &[String],
    subpop: Option<&str>,
    model: Option<SurveyGlm>,
  ) -> Result<Analysis, RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "svy" })?;
    if !spec.valid() {
      return Err(failed("survey roles require distinct nonempty identifiers"));
    }
    if data.row_count > MAX_SURVEY_ROWS as u64
      || variables.len() > MAX_SURVEY_COLUMNS
      || (data.row_count as usize) * variables.len() > MAX_SURVEY_CELLS
    {
      return Err(failed(format!(
        "at most {MAX_SURVEY_ROWS} rows, {MAX_SURVEY_COLUMNS} analysis columns and {MAX_SURVEY_CELLS} analysis cells"
      )));
    }
    let fpc_col = spec
      .fpc
      .as_ref()
      .map(|_| 2 + usize::from(spec.strata.is_some()));
    let mut names = spec.columns().collect::<Vec<_>>();
    let indicator = subpop.map(|key| {
      names.push(key);
      names.len() - 1
    });
    let start = names.len();
    names.extend(variables.iter().map(String::as_str));
    for (i, name) in names.iter().enumerate() {
      let col = data
        .columns
        .iter()
        .find(|col| col.name == *name)
        .ok_or_else(|| failed(format!("unknown survey column: {name}")))?;
      if (i == 1 || Some(i) == fpc_col || Some(i) == indicator || i >= start)
        && !is_numeric_data_type(&col.data_type)
      {
        return Err(failed(format!("numeric survey column required: {name}")));
      }
    }
    let projection = names
      .iter()
      .map(|name| quote_identifier(name))
      .collect::<Vec<_>>()
      .join(", ");
    let mut psus = Vec::new();
    let mut strata = spec.strata.as_ref().map(|_| Vec::new());
    let mut fpc_values = spec.fpc.as_ref().map(|_| Vec::new());
    let (mut weights, mut members, mut retained) = (Vec::new(), Vec::new(), Vec::new());
    let mut columns = vec![Vec::new(); variables.len()];
    let mut values = vec![0.; variables.len()];
    let mut total = 0;
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data backend unavailable"))?
      .visit_rows(
        &format!("SELECT {projection} FROM {ACTIVE_TABLE}"),
        |row| {
          let index = total;
          total += 1;
          if total > MAX_SURVEY_ROWS || total * variables.len() > MAX_SURVEY_CELLS {
            return Err(failed("survey sample exceeds the work limit"));
          }
          let psu = identifier(row, 0)?;
          let weight = cell_to_f64(field(row, 1)?)
            .filter(|w| w.is_finite() && *w > 0.)
            .ok_or_else(|| {
              failed("a finite positive probability weight is required on every row")
            })?;
          let stratum = spec
            .strata
            .as_ref()
            .map(|_| identifier(row, 2))
            .transpose()?;
          let fpc = fpc_col
            .map(|col_idx| {
              cell_to_f64(field(row, col_idx)?)
                .filter(|v| v.is_finite() && *v > 0.)
                .ok_or_else(|| failed("a finite positive fpc value is required on every row"))
            })
            .transpose()?;
          let member = if let Some(i) = indicator {
            let cell = field(row, i)?;
            if !crate::binary::exact_binary_outcome(cell) {
              return Err(failed(
                "subpop requires an observed 0/1 indicator on every row",
              ));
            }
            cell_to_f64(cell) == Some(1.)
          } else {
            true
          };
          // In-domain incomplete cases leave the analysis design. Nonmembers
          // remain with zero influence even if their measurements are missing.
          if member {
            for (j, v) in values.iter_mut().enumerate() {
              let Some(x) = cell_to_f64(field(row, start + j)?).filter(|x| x.is_finite()) else {
                return Ok(());
              };
              *v = x;
            }
            if model==Some(SurveyGlm::Poisson){
              values[0]=crate::count::exact_count(field(row,start)?,tabdat_stats::MAX_COUNT_POINT_CUTOFF as i128)
                .ok_or_else(||failed("survey Poisson requires exact integer counts in 0..100000 on complete domain rows"))?;
            } else if model.is_some() && !crate::binary::exact_binary_outcome(field(row, start)?) {
              return Err(failed(
                "survey binary outcome must be exactly 0 or 1 on complete domain rows",
              ));
            }
          }
          for (column, value) in columns.iter_mut().zip(&values) {
            column.push(if member { *value } else { 0. });
          }
          psus.push(psu);
          if let (Some(keys), Some(id)) = (&mut strata, stratum) {
            keys.push(id);
          }
          if let (Some(vals), Some(v)) = (&mut fpc_values, fpc) {
            vals.push(v);
          }
          weights.push(weight);
          members.push(member);
          retained.push(index);
          Ok(())
        },
        failed,
      )?;
    let design =
      SurveyDesign::new_with_fpc(weights, &psus, strata.as_deref(), fpc_values.as_deref())
        .map_err(failed)?;
    let omitted = total - retained.len();
    let sample = EstimationSample::new(
      retained,
      total,
      omitted,
      Some(design.weights().to_vec()),
      None,
    )
    .map_err(failed)?;
    Ok(Analysis {
      design,
      sample,
      columns,
      members,
    })
  }

  fn survey_analysis(
    &self,
    variables: &[String],
    subpop: Option<&str>,
    model: Option<SurveyGlm>,
  ) -> Result<(&SurveySpecification, Analysis), RuntimeError> {
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset { command: "svy" });
    }
    let spec = self
      .active_survey()
      .ok_or_else(|| failed("declare the survey design for this table with svyset"))?;
    if variables.is_empty()
      || variables.len() > MAX_SURVEY_COLUMNS
      || variables
        .iter()
        .enumerate()
        .any(|(i, v)| v.is_empty() || variables[..i].iter().any(|u| v.eq_ignore_ascii_case(u)))
    {
      return Err(failed("specify distinct survey analysis columns"));
    }
    Ok((spec, self.survey_data(spec, variables, subpop, model)?))
  }

  pub(crate) fn execute_svyregress(
    &mut self,
    command: SvyRegressCommand,
    model: Option<SurveyGlm>,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if command.predictors.is_empty() || command.predictors.len() >= MAX_SURVEY_COLUMNS {
      return Err(failed(
        "survey regression requires an outcome and 1 to 31 numeric predictors",
      ));
    }
    let variables = std::iter::once(&command.outcome)
      .chain(&command.predictors)
      .cloned()
      .collect::<Vec<_>>();
    let (spec, analysis) =
      self.survey_analysis(&variables, command.subpopulation.as_deref(), model)?;
    let fit = match model {
      None => analysis
        .design
        .regress(&command.predictors, &analysis.columns, &analysis.members),
      Some(link) => analysis.design.fit_glm(
        link,
        &command.predictors,
        &analysis.columns,
        &analysis.members,
      ),
    }
    .map_err(failed)?;
    let result = Box::new(SurveyRegressionResult {
      design: spec.clone(),
      outcome: command.outcome,
      predictors: command.predictors,
      domain_indices: analysis.domain_indices(command.subpopulation.as_deref()),
      subpopulation: command.subpopulation,
      sample: analysis.sample,
      fit,
    });
    self.estimation = Some(EstimationState::SurveyRegression(result.clone()));
    Ok(ExecutionResult::SurveyRegression(result))
  }

  pub(crate) fn execute_svy(&self, command: SvyCommand) -> Result<ExecutionResult, RuntimeError> {
    let (spec, analysis) =
      self.survey_analysis(&command.variables, command.subpopulation.as_deref(), None)?;
    let estimates = analysis
      .design
      .estimate(command.statistic, &analysis.columns, &analysis.members)
      .map_err(failed)?;
    let domain_indices = analysis.domain_indices(command.subpopulation.as_deref());
    Ok(ExecutionResult::Svy(Box::new(SvyResult {
      design: spec.clone(),
      variables: command.variables,
      subpopulation: command.subpopulation,
      sample: analysis.sample,
      domain_indices,
      estimates,
    })))
  }
}
