use std::collections::{BTreeMap, BTreeSet};

use crate::row_conversion::{cluster_key, exact_integer_code};
use crate::*;
use tabdat_stats::{DifferenceGmmBlock, fit_difference_gmm};

const MAX_INSTRUMENTS: usize = 128;

fn failure(message: impl Into<String>) -> RuntimeError {
  RuntimeError::DifferenceGmmFailed {
    message: message.into(),
  }
}

struct LevelRow {
  source_row: usize,
  values: Vec<Option<f64>>,
}

type PanelLevels = BTreeMap<String, BTreeMap<i64, LevelRow>>;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct LagInstrument {
  level_column: usize,
  equation_period: Option<i64>,
  lag: i64,
}

struct InstrumentDesign {
  lagged_columns: Vec<(usize, i64)>,
  differenced_columns: Vec<usize>,
}

impl InstrumentDesign {
  fn new(command: &XtAbondCommand) -> Result<Self, RuntimeError> {
    let timing_names = command
      .predetermined_predictors
      .iter()
      .chain(&command.endogenous_predictors)
      .collect::<Vec<_>>();
    if timing_names.iter().copied().collect::<BTreeSet<_>>().len() != timing_names.len()
      || timing_names
        .iter()
        .any(|name| !command.predictors.contains(name))
    {
      return Err(failure("each timed covariate must be a distinct predictor"));
    }
    let mut lagged_columns = vec![(0, command.instrument_lag_start)];
    let mut differenced_columns = Vec::new();
    for (index, predictor) in command.predictors.iter().enumerate() {
      let column = index + 1;
      if command.predetermined_predictors.contains(predictor) {
        lagged_columns.push((column, 1));
      } else if command.endogenous_predictors.contains(predictor) {
        lagged_columns.push((column, 2));
      } else {
        differenced_columns.push(column);
      }
    }
    Ok(Self {
      lagged_columns,
      differenced_columns,
    })
  }
}

struct Equation {
  source_row: usize,
  time: i64,
  response: f64,
  design: Vec<f64>,
  lagged_levels: Vec<(LagInstrument, f64)>,
}

struct PreparedDesign {
  retained: Vec<(String, Vec<Equation>)>,
  instrument_names: Vec<String>,
  time_effect_periods: Vec<i64>,
  blocks: Vec<DifferenceGmmBlock>,
}

fn period_term(period: i64) -> String {
  format!("D.time[{period}]")
}

fn difference(levels: &BTreeMap<i64, LevelRow>, time: i64, column: usize) -> Option<f64> {
  let a = levels.get(&time)?.values[column]?;
  let b = levels.get(&time.checked_sub(1)?)?.values[column]?;
  Some(a - b)
}

fn differenced_design(
  levels: &BTreeMap<i64, LevelRow>,
  time: i64,
  lags: i64,
  level_columns: usize,
) -> Option<Vec<f64>> {
  (1..=lags)
    .map(|lag| difference(levels, time - lag, 0))
    .chain((1..level_columns).map(|column| difference(levels, time, column)))
    .collect()
}

fn equations_for_unit(
  levels: &BTreeMap<i64, LevelRow>,
  command: &XtAbondCommand,
  instruments: &InstrumentDesign,
) -> Result<Vec<Equation>, RuntimeError> {
  if command.lag_depth as u64 >= levels.len() as u64 {
    return Ok(Vec::new());
  }
  let mut equations = Vec::new();
  for (&time, row) in levels {
    let Some(response) = difference(levels, time, 0) else {
      continue;
    };
    let Some(design) = differenced_design(levels, time, command.lag_depth, row.values.len()) else {
      continue;
    };
    if !response.is_finite() || design.iter().any(|value| !value.is_finite()) {
      return Err(failure(format!(
        "an exact-period difference exceeds the numerical range at source row {}",
        row.source_row
      )));
    }
    let earliest = command
      .instrument_lag_end
      .and_then(|lag| time.checked_sub(lag))
      .unwrap_or(i64::MIN);
    let equation_period = (!command.collapse).then_some(time);
    let mut lagged_levels = Vec::new();
    for &(level_column, first_lag) in &instruments.lagged_columns {
      let Some(latest) = time.checked_sub(first_lag) else {
        break;
      };
      let available = levels
        .range(earliest..=latest)
        .rev()
        .filter_map(|(&previous, row)| {
          let instrument = LagInstrument {
            level_column,
            equation_period,
            lag: time - previous,
          };
          row.values[level_column].map(|value| (instrument, value))
        });
      let slots = MAX_INSTRUMENTS + 1 - lagged_levels.len();
      lagged_levels.extend(available.take(slots));
      if lagged_levels.len() > MAX_INSTRUMENTS {
        return Err(failure(format!(
          "more than {MAX_INSTRUMENTS} instruments; set maxlag or use collapse"
        )));
      }
      // The first source is the outcome. A retained equation must have an
      // eligible outcome lag even when other predictors supply instruments.
      if lagged_levels.is_empty() {
        break;
      }
    }
    if !lagged_levels.is_empty() {
      equations.push(Equation {
        source_row: row.source_row,
        time,
        response,
        design,
        lagged_levels,
      });
    }
  }
  Ok(equations)
}

fn prepare_blocks(
  panel: &PanelLevels,
  command: &XtAbondCommand,
) -> Result<PreparedDesign, RuntimeError> {
  let instruments = InstrumentDesign::new(command)?;
  let level_names = std::iter::once(&command.outcome)
    .chain(&command.predictors)
    .collect::<Vec<_>>();
  let mut retained = Vec::new();
  let mut lag_columns = BTreeSet::new();
  for (unit, levels) in panel {
    let equations = equations_for_unit(levels, command, &instruments)?;
    if equations.is_empty() {
      continue;
    }
    for equation in &equations {
      lag_columns.extend(
        equation
          .lagged_levels
          .iter()
          .map(|(instrument, _)| *instrument),
      );
    }
    if lag_columns.len() + instruments.differenced_columns.len() > MAX_INSTRUMENTS {
      return Err(failure(format!(
        "more than {MAX_INSTRUMENTS} instruments; set maxlag or use collapse"
      )));
    }
    retained.push((unit.clone(), equations));
  }
  if retained.len() < 2 {
    return Err(failure(
      "requires usable first differences and instruments in at least two units",
    ));
  }
  let time_effect_periods = if command.time_effects {
    retained
      .iter()
      .flat_map(|(_, rows)| rows.iter().map(|row| row.time))
      .collect::<BTreeSet<_>>()
      .into_iter()
      .collect::<Vec<_>>()
  } else {
    Vec::new()
  };
  if lag_columns.len() + instruments.differenced_columns.len() + time_effect_periods.len()
    > MAX_INSTRUMENTS
  {
    return Err(failure(format!(
      "more than {MAX_INSTRUMENTS} instruments including period effects; reduce maxlag or use collapse"
    )));
  }
  for (_, rows) in &mut retained {
    for row in rows {
      row.design.extend(
        time_effect_periods
          .iter()
          .map(|period| f64::from(u8::from(*period == row.time))),
      );
    }
  }
  let instrument_index = lag_columns
    .iter()
    .enumerate()
    .map(|(index, &key)| (key, index))
    .collect::<BTreeMap<_, _>>();
  let instrument_names = lag_columns
    .iter()
    .map(|instrument| {
      let term = format!(
        "L{}.{}",
        instrument.lag, level_names[instrument.level_column]
      );
      match instrument.equation_period {
        Some(time) => format!("{time}:{term}"),
        None => term,
      }
    })
    .chain(
      instruments
        .differenced_columns
        .iter()
        .map(|&column| format!("D.{}", level_names[column])),
    )
    .chain(time_effect_periods.iter().copied().map(period_term))
    .collect::<Vec<_>>();
  if instrument_names.iter().collect::<BTreeSet<_>>().len() != instrument_names.len() {
    return Err(failure(
      "a predictor name conflicts with a generated instrument",
    ));
  }
  let differenced_columns = &instruments.differenced_columns;
  let blocks = retained
    .iter()
    .map(|(_, equations)| DifferenceGmmBlock {
      periods: equations.iter().map(|row| row.time).collect(),
      response: equations.iter().map(|row| row.response).collect(),
      predictors: equations.iter().map(|row| row.design.clone()).collect(),
      instruments: equations
        .iter()
        .map(|row| {
          let mut instruments = vec![0.0; lag_columns.len()];
          for (key, value) in &row.lagged_levels {
            instruments[instrument_index[key]] = *value;
          }
          let lag_depth = command.lag_depth as usize;
          instruments.extend(
            differenced_columns
              .iter()
              .map(|&column| row.design[lag_depth + column - 1]),
          );
          instruments.extend_from_slice(&row.design[lag_depth + command.predictors.len()..]);
          instruments
        })
        .collect(),
    })
    .collect();
  Ok(PreparedDesign {
    retained,
    instrument_names,
    time_effect_periods,
    blocks,
  })
}

impl Session {
  fn read_difference_gmm_panel(
    &self,
    variables: &[&String],
    caller: &'static str,
  ) -> Result<(PanelLevels, usize), RuntimeError> {
    let no_data = || RuntimeError::NoActiveDataset { command: caller };
    let dataset = self.active_dataset.as_ref().ok_or_else(no_data)?;
    for (index, variable) in variables.iter().enumerate() {
      let column = dataset
        .columns
        .iter()
        .find(|column| column.name == variable.as_str())
        .ok_or_else(|| failure(format!("unknown variable: {variable}")))?;
      if index > 0 && !is_numeric_data_type(&column.data_type) {
        return Err(failure(format!("expected a numeric variable: {variable}")));
      }
    }
    let projection = variables
      .iter()
      .map(|variable| quote_identifier(variable))
      .collect::<Vec<_>>()
      .join(", ");
    let mut panel = PanelLevels::new();
    let mut candidate_rows = 0;
    self.backend.as_ref().ok_or_else(no_data)?.visit_rows(
      &format!("SELECT {projection} FROM {ACTIVE_TABLE}"),
      |row| {
        candidate_rows += 1;
        let cell = |index| {
          row.cell(index).map_err(|error| {
            failure(format!(
              "cannot read source row {candidate_rows}: {error:?}"
            ))
          })
        };
        let unit = cluster_key(cell(0)?)
          .map_err(failure)?
          .ok_or_else(|| failure(format!("missing panel id at source row {candidate_rows}")))?;
        let period = exact_integer_code(cell(1)?).ok_or_else(|| {
          failure(format!(
            "expected an exact integer period at source row {candidate_rows}"
          ))
        })?;
        let mut values = Vec::with_capacity(variables.len() - 2);
        for index in 2..variables.len() {
          values.push(cell_to_f64(cell(index)?).filter(|value| value.is_finite()));
        }
        let row = LevelRow {
          source_row: candidate_rows,
          values,
        };
        if panel
          .entry(unit.clone())
          .or_default()
          .insert(period, row)
          .is_some()
        {
          return Err(failure(format!(
            "duplicate panel key at unit {unit}, time {period}"
          )));
        }
        Ok(())
      },
      |error| failure(format!("could not read the panel: {error}")),
    )?;
    Ok((panel, candidate_rows))
  }

  pub(crate) fn execute_difference_gmm(
    &mut self,
    command: &XtAbondCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let (Some(id), Some(time)) = (&command.id_variable, &command.time_variable) else {
      return Err(failure("specify id(unit) and time(period)"));
    };
    if command.lag_depth < 1
      || command.instrument_lag_start <= command.lag_depth
      || command
        .instrument_lag_end
        .is_some_and(|end| end < command.instrument_lag_start)
    {
      return Err(failure(
        "use lags < instlag <= maxlag with a positive lag depth",
      ));
    }
    let variables = [id, time, &command.outcome]
      .into_iter()
      .chain(command.predictors.iter())
      .collect::<Vec<_>>();
    if variables.iter().copied().collect::<BTreeSet<_>>().len() != variables.len() {
      return Err(failure(
        "panel keys, outcome and regressors must be distinct",
      ));
    }
    let (panel, candidate_rows) = self.read_difference_gmm_panel(&variables, "xtabond")?;
    let PreparedDesign {
      retained,
      instrument_names,
      time_effect_periods,
      blocks,
    } = prepare_blocks(&panel, command)?;
    let terms = (1..=command.lag_depth)
      .map(|lag| format!("L{lag}.{}", command.outcome))
      .chain(command.predictors.iter().cloned())
      .chain(time_effect_periods.iter().copied().map(period_term))
      .collect::<Vec<_>>();
    if terms.iter().collect::<BTreeSet<_>>().len() != terms.len() {
      return Err(failure("a predictor name conflicts with an outcome lag"));
    }
    let fit = fit_difference_gmm(&blocks, command.two_step, command.robust)
      .map_err(|error| failure(error.to_string()))?;
    let coefficients = terms
      .into_iter()
      .zip(&fit.coefficients)
      .enumerate()
      .map(|(index, (term, &estimate))| {
        let se = fit.covariance[index][index].sqrt();
        let p = (se > 0.0).then(|| 2.0 * tabdat_stats::normal_cdf(-(estimate / se).abs()));
        tabdat_stats::CoefficientEstimate::new(term, estimate, Some(se), p)
      })
      .collect();
    let retained_units = retained.len();
    let mut equations = Vec::new();
    for ((((unit, rows), block), fitted), residual) in retained
      .into_iter()
      .zip(blocks)
      .zip(fit.fitted_values)
      .zip(fit.residuals)
    {
      for (((row, instruments), fitted_difference), residual) in rows
        .into_iter()
        .zip(block.instruments)
        .zip(fitted)
        .zip(residual)
      {
        equations.push(DifferenceGmmEquation {
          source_row: row.source_row,
          unit: unit.clone(),
          time: row.time,
          response_difference: row.response,
          design: row.design,
          instruments,
          fitted_difference,
          residual,
        });
      }
    }
    equations.sort_by_key(|row| row.source_row);
    let covariance_method = match (command.two_step, command.robust) {
      (false, false) => "one_step_model_based",
      (false, true) => "one_step_unit_robust",
      (true, false) => "two_step_model_based",
      (true, true) => "two_step_windmeijer",
    };
    let report = DifferenceGmmReport {
      outcome: command.outcome.clone(),
      id_variable: id.clone(),
      time_variable: time.clone(),
      candidate_rows,
      retained_units,
      lag_depth: command.lag_depth,
      predictors: command.predictors.clone(),
      predetermined_predictors: command.predetermined_predictors.clone(),
      endogenous_predictors: command.endogenous_predictors.clone(),
      time_effect_periods,
      two_step: command.two_step,
      covariance_method: covariance_method.into(),
      coefficients,
      covariance: fit.covariance,
      one_step_coefficients: fit.one_step_coefficients,
      instrument_names,
      overidentification: fit.overidentification,
      serial_correlation: fit.serial_correlation,
      equations,
    };
    self.estimation = Some(EstimationState::DifferenceGmm(Box::new(report.clone())));
    Ok(ExecutionResult::DifferenceGmm(Box::new(report)))
  }

  pub(crate) fn execute_difference_gmm_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if command.interval
      || command.std
      || command.saving.is_some()
      || !matches!(command.kind, PredictKind::Xb | PredictKind::Residuals)
    {
      return Err(failure("predict after xtabond accepts xb or residuals"));
    }
    let Some(EstimationState::DifferenceGmm(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    if command.target_variable.trim().is_empty() {
      return Err(failure("prediction target must be nonempty"));
    }
    if dataset
      .columns
      .iter()
      .any(|column| column.name.eq_ignore_ascii_case(&command.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: command.target_variable.clone(),
      });
    }
    let variables = [&fit.id_variable, &fit.time_variable, &fit.outcome]
      .into_iter()
      .chain(&fit.predictors)
      .collect::<Vec<_>>();
    let (panel, candidate_rows) = self.read_difference_gmm_panel(&variables, "predict")?;
    let beta = fit
      .coefficients
      .iter()
      .map(|term| term.value)
      .collect::<Vec<_>>();
    let structural_count = usize::try_from(fit.lag_depth)
      .ok()
      .and_then(|lags| lags.checked_add(fit.predictors.len()))
      .ok_or_else(|| failure("retained prediction design is inconsistent"))?;
    if fit.lag_depth < 1
      || structural_count.checked_add(fit.time_effect_periods.len()) != Some(beta.len())
    {
      return Err(failure("retained prediction design is inconsistent"));
    }
    let mut predictions = vec![None; candidate_rows];
    for levels in panel.values() {
      if fit.lag_depth as u64 >= levels.len() as u64 {
        continue;
      }
      for (&time, row) in levels {
        let Some(design) = differenced_design(levels, time, fit.lag_depth, row.values.len()) else {
          continue;
        };
        let period_effect = if fit.time_effect_periods.is_empty() {
          0.0
        } else {
          let Ok(period_index) = fit.time_effect_periods.binary_search(&time) else {
            continue;
          };
          beta[structural_count + period_index]
        };
        let fitted: f64 = beta
          .iter()
          .zip(&design)
          .map(|(coefficient, value)| coefficient * value)
          .sum::<f64>()
          + period_effect;
        let value = match command.kind {
          PredictKind::Residuals => difference(levels, time, 0).map(|observed| observed - fitted),
          _ => Some(fitted),
        };
        if value.is_some_and(|value| !value.is_finite()) {
          return Err(failure(format!(
            "transformed prediction exceeds the numerical range at source row {}",
            row.source_row
          )));
        }
        predictions[row.source_row - 1] = value;
      }
    }
    let next = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(&dataset, &command.target_variable, &predictions)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}
