use crate::*;

fn cox_error(message: String) -> RuntimeError {
  RuntimeError::StcoxFailed(message)
}

impl Session {
  pub(crate) fn execute_stcox(
    &mut self,
    command: &StcoxCommand,
    all_failures: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    // Executed fit attempts clear stale inference, not data or labels. Parse errors
    // never reach this boundary and therefore cannot invalidate an existing fit.
    self.estimation = None;
    if command.efron && command.exactp {
      return Err(cox_error("choose one Cox tie method".into()));
    }
    if command.hazard_ratios && command.predictors.is_empty() {
      return Err(cox_error("hr requires at least one predictor".into()));
    }
    if command.predictors.len() > tabdat_stats::MAX_COX_PARAMETERS {
      return Err(cox_error("at most 64 Cox predictors are supported".into()));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "stcox" })?;
    let names: Vec<&str> = [
      command.time_variable.as_str(),
      command.failure_variable.as_str(),
    ]
    .into_iter()
    .chain(command.predictors.iter().map(String::as_str))
    .chain(command.entry_variable.as_deref())
    .collect();
    for (index, name) in names.iter().enumerate() {
      if all_failures && index == 1 {
        continue;
      }
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == **name)
        .ok_or_else(|| cox_error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(cox_error(format!("numeric variable required: {name}")));
      }
    }
    if let Some(cluster) = &command.cluster_variable {
      if command.robust {
        return Err(cox_error("choose robust or cluster(), not both".into()));
      }
      if !dataset.columns.iter().any(|c| c.name == *cluster) {
        return Err(cox_error(format!("unknown cluster variable {cluster:?}")));
      }
    }
    let key_type = command
      .strata_variable
      .as_ref()
      .map(|name| {
        let column = dataset
          .columns
          .iter()
          .find(|c| c.name == *name)
          .ok_or_else(|| cox_error(format!("unknown strata variable {name:?}")))?;
        if !is_numeric_data_type(&column.data_type)
          && !matches!(column.data_type.as_str(), "VARCHAR" | "BOOLEAN")
        {
          return Err(cox_error(
            "strata() requires numeric, text or Boolean keys".into(),
          ));
        }
        Ok(column.data_type.clone())
      })
      .transpose()?;
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      crate::stset::projection(
        names
          .iter()
          .copied()
          .chain(command.cluster_variable.as_deref())
          .chain(command.strata_variable.as_deref()),
        all_failures
      )
    );
    let mut total = 0;
    let mut retained = Vec::new();
    let mut start = Vec::new();
    let mut groups = command.cluster_variable.as_ref().map(|_| Vec::new());
    let mut strata = Vec::new();
    let mut time = Vec::new();
    let mut events = Vec::new();
    let mut design_matrix = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "stcox" })?
      .visit_rows(
        &query,
        |row| {
          let index = total;
          total += 1;
          let mut values = Vec::with_capacity(names.len());
          for j in 0..names.len() {
            let cell = row
              .cell(j)
              .map_err(|_| cox_error("could not read estimation cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            values.push(value);
          }
          let key = if command.strata_variable.is_some() {
            let cell = row
              .cell(names.len() + usize::from(groups.is_some()))
              .map_err(|_| cox_error("could not read stratum".into()))?;
            let Some(key) =
              crate::row_conversion::cluster_key(cell).map_err(|e| cox_error(e.into()))?
            else {
              return Ok(());
            };
            Some(key)
          } else {
            None
          };
          if let Some(groups) = &mut groups {
            let cell = row
              .cell(names.len())
              .map_err(|_| cox_error("could not read cluster key".into()))?;
            let Some(label) =
              crate::row_conversion::cluster_key(cell).map_err(|e| cox_error(e.into()))?
            else {
              return Ok(());
            };
            groups.push(label);
          }
          if command.entry_variable.is_some() {
            start.push(
              values
                .pop()
                .ok_or_else(|| cox_error("missing entry time".into()))?,
            );
          }
          if retained.len() >= tabdat_stats::MAX_COX_OBSERVATIONS {
            return Err(cox_error(
              "at most10000 complete finite estimation rows are supported".into(),
            ));
          }
          // Validate original event identity only AFTER joint finite eligibility:
          // near-one DECIMAL codes can otherwise round to an accepted f64 one.
          let event_cell = row
            .cell(1)
            .map_err(|_| cox_error("could not read failure code".into()))?;
          let event = match exact_integer_code(event_cell) {
            Some(0) => 0.0,
            Some(1) => 1.0,
            _ => {
              return Err(cox_error(
                "retained failure codes must be exactly0 or1".into(),
              ));
            }
          };
          if let Some(key) = key {
            strata.push(key);
          }
          retained.push(index);
          time.push(values[0]);
          events.push(event);
          design_matrix.push(values[2..].to_vec());
          Ok(())
        },
        cox_error,
      )?;
    let sample =
      tabdat_stats::EstimationSample::new(retained, total, total - time.len(), None, groups)
        .map_err(|e| cox_error(e.to_string()))?;
    let problem = tabdat_stats::CoxProblem {
      time_variable: command.time_variable.clone(),
      failure_variable: command.failure_variable.clone(),
      predictor_names: command.predictors.clone(),
      time,
      events,
      design_matrix,
      sample: Some(sample),
    };
    let options = tabdat_stats::CoxOptions {
      robust: command.robust,
      ..Default::default()
    };
    let sampling = tabdat_stats::CoxSampling {
      entry: command
        .entry_variable
        .as_deref()
        .map(|name| (name, start.as_slice())),
      cluster_variable: command.cluster_variable.as_deref(),
    };
    let mut result = tabdat_stats::fit_cox_with_ties(
      &problem,
      &options,
      command.kp,
      sampling,
      command
        .strata_variable
        .as_deref()
        .map(|name| (name, strata.as_slice())),
      if command.exactp {
        tabdat_stats::CoxTies::Exactp
      } else if command.efron {
        tabdat_stats::CoxTies::Efron
      } else {
        tabdat_stats::CoxTies::Breslow
      },
    )
    .map_err(|e| cox_error(e.to_string()))?;
    if let Some(groups) = &mut result.strata {
      groups.key_type = key_type;
    }
    result.all_failures = all_failures;
    self.estimation = Some(EstimationState::CoxFit(Box::new(result.clone())));
    result.ph_diagnostics = None;
    if command.hazard_ratios {
      result.hazard_ratios = Some(tabdat_stats::hazard_ratios(&result.coefficients));
    }
    Ok(ExecutionResult::Cox(Box::new(result)))
  }

  pub(crate) fn execute_cox_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    use PredictKind::*;
    use tabdat_stats::CoxPredictionKind as Kind;
    let (kind, se) = match command.kind {
      Xb => (Kind::Xb,false),
      CoxHazardJump => (Kind::HazardJump,false),
      CoxMartingale => (Kind::CumulativeHazard,false),
      CumulativeHazard => (Kind::CumulativeHazard,false),
      CoxCumulativeHazardStandardError => (Kind::CumulativeHazard,true),
      Survival => (Kind::Survival,false),
      CoxSurvivalStandardError => (Kind::Survival,true),
      KpSurvival => (Kind::KpSurvival,false),
      CoxKpSurvivalStandardError => (Kind::KpSurvival,true),
      _ => return Err(cox_error("Cox prediction supports xb, hazjump, martingale, cumhaz, survival or kpsurvival. Baseline jumps do not identify an instantaneous hazard".into())),
    };
    let level = command
      .level
      .parse::<f64>()
      .map_err(|_| cox_error("invalid confidence level".into()))?;
    let residual = command.kind == CoxMartingale;
    if (residual && command.interval)
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
      || (command.interval && (se || matches!(kind, Kind::Xb | Kind::HazardJump)))
      || (!command.interval && level != 95.0)
    {
      return Err(cox_error("unsupported Cox prediction options".into()));
    }
    let Some(EstimationState::CoxFit(state)) = &self.estimation else {
      return Err(cox_error(
        "prediction requires a successful stcox fit".into(),
      ));
    };
    if kind == Kind::KpSurvival && !state.has_product_limit() {
      return Err(cox_error(
        "predict kpsurvival requires stcox ..., kp".into(),
      ));
    }
    let strata = state.strata.as_ref().filter(|_| kind != Kind::Xb);
    // Build uncertainty curves once per fitted stratum. Even an empty
    // current table must reject unavailable uncertainty or a bad level.
    let curves = if se || command.interval {
      let mut curves = std::collections::BTreeMap::new();
      let mut add = |key| -> Result<(), RuntimeError> {
        let curve = state
          .baseline_for(key)
          .and_then(|b| tabdat_stats::CoxBaselineCurve::from_baseline(b, kind, level))
          .map_err(|e| cox_error(e.to_string()))?;
        curves.insert(key, curve);
        Ok(())
      };
      if let Some(s) = strata {
        for l in &s.levels {
          add(Some(l.key.as_str()))?;
        }
      } else {
        add(None)?;
      }
      Some(curves)
    } else {
      None
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    statistics::prediction_targets(&dataset, command)?;
    if dataset.row_count > tabdat_stats::MAX_COX_OBSERVATIONS as u64 {
      return Err(cox_error(
        "prediction supports at most 10000 current rows".into(),
      ));
    }
    let mut names = state.predictor_names.clone();
    if command.kind != PredictKind::Xb {
      names.push(state.time_variable.clone());
    }
    let conditional = state
      .entry_variable
      .as_ref()
      .filter(|_| !matches!(kind, Kind::Xb | Kind::HazardJump));
    if let Some(name) = conditional {
      names.push(name.clone());
    }
    if residual && !state.all_failures {
      names.push(state.failure_variable.clone());
    }
    let numeric_count = names.len();
    if let Some(s) = strata {
      names.push(s.variable.clone());
    }
    let missing: Vec<String> = names
      .iter()
      .filter(|n| !dataset.columns.iter().any(|c| c.name == **n))
      .cloned()
      .collect();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    if let Some(s) = strata
      && let Some(ty) = &s.key_type
      && dataset
        .columns
        .iter()
        .any(|c| c.name == s.variable && &c.data_type != ty)
    {
      return Err(cox_error(format!(
        "prediction requires {:?} with its fitted stratum type {ty}",
        s.variable
      )));
    }
    for name in &names[..numeric_count] {
      if dataset
        .columns
        .iter()
        .any(|c| c.name == *name && !is_numeric_data_type(&c.data_type))
      {
        return Err(cox_error(format!(
          "prediction requires numeric variable: {name}"
        )));
      }
    }
    let select = if names.is_empty() {
      "1".into()
    } else {
      names
        .iter()
        .map(|s| quote_identifier(s))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let query = format!("SELECT {select} FROM {ACTIVE_TABLE}");
    let mut output = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          let mut values = Vec::with_capacity(numeric_count);
          for j in 0..numeric_count {
            let cell = row
              .cell(j)
              .map_err(|_| cox_error("could not read prediction cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              output.push((None, None, None));
              return Ok(());
            };
            values.push(value);
          }
          let key = if strata.is_some() {
            let cell = row
              .cell(numeric_count)
              .map_err(|_| RuntimeError::PredictFailed)?;
            let Some(key) =
              crate::row_conversion::cluster_key(cell).map_err(|e| cox_error(e.into()))?
            else {
              output.push((None, None, None));
              return Ok(());
            };
            Some(key)
          } else {
            None
          };
          let event = if residual && state.all_failures {
            Some(1.)
          } else if residual {
            values.pop();
            let cell = row
              .cell(numeric_count - 1)
              .map_err(|_| RuntimeError::PredictFailed)?;
            match exact_integer_code(cell) {
              Some(0) => Some(0.),
              Some(1) => Some(1.),
              _ => {
                return Err(cox_error(
                  "current failure codes must be exactly 0 or 1".into(),
                ));
              }
            }
          } else {
            None
          };
          let start = if conditional.is_some() {
            values.pop()
          } else {
            None
          };
          let time = if command.kind == PredictKind::Xb {
            None
          } else {
            values.pop()
          };
          let prediction = if let Some(curves) = &curves {
            let curve = curves.get(&key.as_deref()).ok_or_else(|| {
              cox_error(format!(
                "unseen stratum {:?}",
                key.as_deref().unwrap_or_default()
              ))
            })?;
            let t = time.ok_or(RuntimeError::PredictFailed)?;
            let point = match start {
              Some(a) => curve.between(a, t),
              None => curve.at(t),
            }
            .map_err(|e| cox_error(e.to_string()))?;
            if se {
              (point.standard_error, None, None)
            } else {
              (Some(point.value), point.lower, point.upper)
            }
          } else {
            let point = if kind == Kind::Xb {
              tabdat_stats::cox_predict_row(state, &values, None, kind)
            } else {
              let baseline = state
                .baseline_for(key.as_deref())
                .map_err(|e| cox_error(e.to_string()))?;
              if let Some(d) = event {
                baseline.martingale(&values, start, time.ok_or(RuntimeError::PredictFailed)?, d)
              } else {
                match start {
                  Some(a) => baseline.predict_interval(
                    &values,
                    a,
                    time.ok_or(RuntimeError::PredictFailed)?,
                    kind,
                  ),
                  None => baseline.predict_row(&values, time, kind),
                }
              }
            }
            .map_err(|e| cox_error(e.to_string()))?;
            (Some(point), None, None)
          };
          output.push(prediction);
          Ok(())
        },
        cox_error,
      )?;
    self.publish_prediction_columns(command, dataset, output)
  }
}
