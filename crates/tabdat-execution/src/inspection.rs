use crate::*;

impl Session {
  pub(crate) fn execute_status(&self) -> ExecutionResult {
    let mut named_tables: Vec<_> = self.named_tables.keys().cloned().collect();
    named_tables.sort();
    // Do not use state(): that snapshot also clones retained design/model arrays.
    let linear_model = self.linear_state().map(|model| LinearModelStatus {
      outcome: model.outcome.clone(),
      predictors: model.predictors.clone(),
      include_intercept: model.include_intercept,
      observation_count: model.result.fit_statistics.observation_count,
      degrees_of_freedom: model.result.fit_statistics.degrees_of_freedom,
      sample_total_observations: model
        .result
        .sample
        .as_ref()
        .map(|sample| sample.total_observations),
      sample_dropped_observations: model
        .result
        .sample
        .as_ref()
        .map(|sample| sample.dropped_observations),
    });
    ExecutionResult::Status(StatusResult {
      panel_metadata: self.active_panel().cloned(),
      survey_metadata: self.active_survey().cloned(),
      survival_metadata: self.active_survival().cloned(),
      data_initialized: self.backend.is_some(),
      dataset: self.active_dataset.clone(),
      active_table_name: self.active_table_name.clone(),
      named_tables,
      estimation_family: self.estimation.as_ref().map(EstimationState::family),
      linear_model,
    })
  }
  pub(crate) fn execute_describe(&self) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "describe",
      })?;
    Ok(ExecutionResult::Describe(DescribeResult {
      dataset: dataset.clone(),
    }))
  }
  pub(crate) fn execute_count(&self) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "count" })?
      .clone();
    Ok(ExecutionResult::Count(CountResult {
      row_count: dataset.row_count,
    }))
  }
  pub(crate) fn execute_count_query(
    &self,
    condition: GenerateExpression,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "count" })?;
    let predicate =
      bounded_expression_to_assert(&condition).ok_or(RuntimeError::CountUnsupportedPredicate)?;
    let unknown = expression_identifiers(&predicate)
      .into_iter()
      .filter(|name| !dataset.columns.iter().any(|column| column.name == *name))
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::CountUnknownVariable { variables: unknown });
    }
    let domain = expression_domain(&predicate, dataset).map_err(|error| match error {
      RuntimeError::AssertTypeMismatch { message } => {
        RuntimeError::CountPredicateTypeMismatch { message }
      }
      other => other,
    })?;
    if !matches!(domain, ExpressionDomain::Boolean | ExpressionDomain::Null) {
      return Err(RuntimeError::CountRequiresBoolean);
    }
    let backend = self.backend.as_ref().ok_or(RuntimeError::CountFailed)?;
    let row_count = backend
      .count_rows_if(&predicate, dataset)
      .map_err(|_| RuntimeError::CountFailed)?;
    Ok(ExecutionResult::Count(CountResult { row_count }))
  }

  pub(crate) fn execute_summarize(
    &self,
    variables: Vec<String>,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.execute_summary_query(variables, None, false)
  }
  pub(crate) fn execute_xtsum(
    &self,
    command: XtSumCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtsum" })?;
    let Some(id_column) = dataset
      .columns
      .iter()
      .find(|column| column.name == command.id_variable)
    else {
      return Err(RuntimeError::XtSumUnknownPanelVariable {
        variable: command.id_variable,
      });
    };
    let id_numeric = is_numeric_data_type(&id_column.data_type);
    let id_string = matches!(id_column.data_type.as_str(), "VARCHAR" | "TEXT" | "STRING");
    if !id_numeric && !id_string {
      return Err(RuntimeError::XtSumPanelIdentifierType {
        variable: id_column.name.clone(),
      });
    }

    let column_types = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let unknown = command
      .variables
      .iter()
      .filter(|variable| !column_types.contains_key(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::XtSumUnknownVariable { variables: unknown });
    }
    let requested = if command.variables.is_empty() {
      dataset
        .columns
        .iter()
        .filter(|column| is_numeric_data_type(&column.data_type))
        .map(|column| column.name.clone())
        .collect::<Vec<_>>()
    } else {
      command.variables
    };
    if requested.is_empty() {
      return Err(RuntimeError::XtSumNoNumericColumns);
    }
    let non_numeric = requested
      .iter()
      .filter(|variable| {
        column_types
          .get(variable.as_str())
          .is_none_or(|data_type| !is_numeric_data_type(data_type))
      })
      .cloned()
      .collect::<Vec<_>>();
    if !non_numeric.is_empty() {
      return Err(RuntimeError::XtSumRequiresNumeric {
        variables: non_numeric,
      });
    }

    let backend = self
      .backend
      .as_ref()
      .ok_or(RuntimeError::BackendInitialization)?;
    if backend
      .xtsum_has_invalid_panel_ids(&command.id_variable, id_numeric)
      .map_err(|_| RuntimeError::XtSumPanelCheckFailed {
        variable: command.id_variable.clone(),
      })?
    {
      return Err(RuntimeError::XtSumInvalidPanelIdentifier {
        variable: command.id_variable,
      });
    }
    let rows = requested
      .iter()
      .map(|variable| {
        backend
          .xtsum_variable(variable, &command.id_variable)
          .map_err(|_| RuntimeError::XtSumFailed {
            variable: variable.clone(),
          })
      })
      .collect::<Result<Vec<_>, _>>()?;
    Ok(ExecutionResult::XtSum(XtSumResult {
      id_variable: command.id_variable,
      rows,
    }))
  }
  pub(crate) fn execute_summary_query(
    &self,
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    detail: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "summarize",
      })?;
    let predicate = condition
      .as_ref()
      .map(|condition| {
        let predicate = bounded_expression_to_assert(condition)
          .ok_or(RuntimeError::SummaryUnsupportedPredicate)?;
        let unknown = expression_identifiers(&predicate)
          .into_iter()
          .filter(|name| !dataset.columns.iter().any(|column| column.name == *name))
          .collect::<Vec<_>>();
        if !unknown.is_empty() {
          return Err(RuntimeError::SummaryUnknownVariable { variables: unknown });
        }
        let domain = expression_domain(&predicate, dataset).map_err(|error| match error {
          RuntimeError::AssertTypeMismatch { message } => {
            RuntimeError::SummaryPredicateTypeMismatch { message }
          }
          other => other,
        })?;
        if !matches!(domain, ExpressionDomain::Boolean | ExpressionDomain::Null) {
          return Err(RuntimeError::SummaryRequiresBoolean);
        }
        Ok(predicate)
      })
      .transpose()?;
    let column_types = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<std::collections::HashMap<_, _>>();
    let unknown = variables
      .iter()
      .filter(|variable| !column_types.contains_key(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::SummaryUnknownVariable { variables: unknown });
    }

    let requested = if variables.is_empty() {
      dataset
        .columns
        .iter()
        .filter(|column| is_numeric_data_type(&column.data_type))
        .map(|column| column.name.clone())
        .collect::<Vec<_>>()
    } else {
      variables
    };
    if requested.is_empty() {
      return Err(RuntimeError::SummaryNoNumericColumns);
    }

    let non_numeric = requested
      .iter()
      .filter(|variable| {
        column_types
          .get(variable.as_str())
          .is_none_or(|data_type| !is_numeric_data_type(data_type))
      })
      .cloned()
      .collect::<Vec<_>>();
    if !non_numeric.is_empty() {
      return Err(RuntimeError::SummaryRequiresNumeric {
        variables: non_numeric,
      });
    }

    let backend = self
      .backend
      .as_ref()
      .ok_or_else(|| RuntimeError::SummaryFailed {
        variable: requested[0].clone(),
      })?;
    if detail {
      let rows = requested
        .iter()
        .map(|variable| {
          backend
            .summarize_detail_variable_if(
              variable,
              predicate.as_ref().map(|predicate| (predicate, dataset)),
            )
            .map_err(|_| RuntimeError::SummaryFailed {
              variable: variable.clone(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
      return Ok(ExecutionResult::SummarizeDetail(SummarizeDetailResult {
        rows,
      }));
    }
    let rows = requested
      .iter()
      .map(|variable| {
        backend
          .summarize_variable_if(
            variable,
            predicate.as_ref().map(|predicate| (predicate, dataset)),
          )
          .map_err(|_| RuntimeError::SummaryFailed {
            variable: variable.clone(),
          })
      })
      .collect::<Result<Vec<_>, _>>()?;
    Ok(ExecutionResult::Summarize(SummarizeResult { rows }))
  }
  pub(crate) fn execute_codebook(
    &self,
    variables: Vec<String>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "codebook",
      })?;
    let column_types = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<std::collections::HashMap<_, _>>();
    let unknown = variables
      .iter()
      .filter(|variable| !column_types.contains_key(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::CodebookUnknownVariable { variables: unknown });
    }

    let requested = if variables.is_empty() {
      dataset
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect::<Vec<_>>()
    } else {
      variables
    };
    let backend = self
      .backend
      .as_ref()
      .ok_or_else(|| RuntimeError::CodebookFailed {
        variable: requested
          .first()
          .cloned()
          .unwrap_or_else(|| "<none>".to_owned()),
      })?;
    let rows = requested
      .iter()
      .map(|variable| {
        let data_type = column_types
          .get(variable.as_str())
          .copied()
          .ok_or_else(|| RuntimeError::CodebookFailed {
            variable: variable.clone(),
          })?;
        backend
          .codebook_variable(variable, data_type)
          .map_err(|_| RuntimeError::CodebookFailed {
            variable: variable.clone(),
          })
      })
      .collect::<Result<Vec<_>, _>>()?;
    Ok(ExecutionResult::Codebook(CodebookResult { rows }))
  }
  pub(crate) fn execute_missing(
    &self,
    variables: Vec<String>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "missing" })?;
    let column_types = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<std::collections::HashMap<_, _>>();
    let unknown = variables
      .iter()
      .filter(|variable| !column_types.contains_key(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::MissingUnknownVariable { variables: unknown });
    }

    let requested = if variables.is_empty() {
      dataset
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect::<Vec<_>>()
    } else {
      variables
    };
    let typed_requested = requested
      .iter()
      .map(|variable| {
        Ok((
          variable.as_str(),
          column_types
            .get(variable.as_str())
            .copied()
            .ok_or(RuntimeError::MissingFailed)?,
        ))
      })
      .collect::<Result<Vec<_>, RuntimeError>>()?;
    let backend = self.backend.as_ref().ok_or(RuntimeError::MissingFailed)?;
    let rows = backend
      .missingness(&typed_requested)
      .map_err(|_| RuntimeError::MissingFailed)?;
    Ok(ExecutionResult::Missing(MissingResult { rows }))
  }
  pub(crate) fn execute_duplicates(
    &self,
    variables: Vec<String>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "duplicates",
      })?;
    let known = dataset
      .columns
      .iter()
      .map(|column| column.name.as_str())
      .collect::<std::collections::HashSet<_>>();
    let unknown = variables
      .iter()
      .filter(|variable| !known.contains(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::DuplicatesUnknownVariable { variables: unknown });
    }

    let requested = if variables.is_empty() {
      dataset
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect::<Vec<_>>()
    } else {
      variables
    };
    let backend = self
      .backend
      .as_ref()
      .ok_or(RuntimeError::DuplicatesFailed)?;
    backend
      .duplicates(&requested)
      .map(ExecutionResult::Duplicates)
      .map_err(|_| RuntimeError::DuplicatesFailed)
  }
  pub(crate) fn execute_isid(
    &self,
    variables: Vec<String>,
    missok: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "isid" })?;
    if variables.is_empty() {
      return Err(RuntimeError::IsidNoVariables);
    }
    let known = dataset
      .columns
      .iter()
      .map(|column| column.name.as_str())
      .collect::<std::collections::HashSet<_>>();
    let unknown = variables
      .iter()
      .filter(|variable| !known.contains(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !unknown.is_empty() {
      return Err(RuntimeError::IsidUnknownVariable { variables: unknown });
    }

    let backend = self.backend.as_ref().ok_or(RuntimeError::IsidFailed)?;
    let (total_rows, unique_groups, duplicate_groups, duplicate_rows, missing_key_rows) = backend
      .isid_counts(&variables)
      .map_err(|_| RuntimeError::IsidFailed)?;
    if (!missok && missing_key_rows > 0) || duplicate_groups > 0 {
      return Err(RuntimeError::IsidSemanticFailure {
        missing_key_rows,
        duplicate_rows,
        duplicate_groups,
        missok,
      });
    }
    Ok(ExecutionResult::Isid(IsidResult {
      variables,
      total_rows,
      unique_groups,
      missing_key_rows,
      missok,
    }))
  }
  pub(crate) fn execute_datasignature(&self) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "datasignature",
      })?;
    let backend = self
      .backend
      .as_ref()
      .ok_or(RuntimeError::DatasignatureFailed)?;
    let (signature, row_count) = backend
      .datasignature(&dataset.columns)
      .map_err(|_| RuntimeError::DatasignatureFailed)?;
    let column_count =
      u64::try_from(dataset.columns.len()).map_err(|_| RuntimeError::DatasignatureFailed)?;
    Ok(ExecutionResult::Datasignature(DatasignatureResult {
      algorithm: "sha256".to_owned(),
      signature,
      row_count,
      column_count,
    }))
  }
  pub(crate) fn execute_assert(
    &self,
    expression: AssertExpression,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "assert" })?;
    if let Some(variable) = expression_identifiers(&expression)
      .into_iter()
      .find(|variable| {
        !dataset
          .columns
          .iter()
          .any(|column| column.name == *variable)
      })
    {
      return Err(RuntimeError::AssertUnknownVariable {
        variables: vec![variable],
      });
    }
    let domain = expression_domain(&expression, dataset)?;
    if !matches!(domain, ExpressionDomain::Boolean | ExpressionDomain::Null) {
      return Err(RuntimeError::AssertRequiresBoolean);
    }
    let backend = self.backend.as_ref().ok_or(RuntimeError::AssertFailed)?;
    let (checked, failed) = backend
      .assert_rows(&expression, dataset)
      .map_err(|_| RuntimeError::AssertFailed)?;
    if failed > 0 {
      return Err(RuntimeError::AssertSemanticFailure { checked, failed });
    }
    Ok(ExecutionResult::Assert(AssertResult { checked, failed }))
  }
  pub(crate) fn execute_head(&self, limit: RowLimit) -> Result<ExecutionResult, RuntimeError> {
    self
      .execute_preview(limit, "head", false)
      .map(ExecutionResult::Head)
  }
  pub(crate) fn execute_tail(&self, limit: RowLimit) -> Result<ExecutionResult, RuntimeError> {
    self
      .execute_preview(limit, "tail", true)
      .map(ExecutionResult::Tail)
  }
  pub(crate) fn execute_preview(
    &self,
    limit: RowLimit,
    command: &'static str,
    from_end: bool,
  ) -> Result<PreviewResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    let limit = limit
      .as_decimal()
      .parse::<i64>()
      .map_err(|_| RuntimeError::PreviewFailed { command })?;
    let columns = dataset
      .columns
      .iter()
      .map(|column| column.name.clone())
      .collect::<Vec<_>>();
    if limit == 0 {
      return Ok(PreviewResult {
        columns,
        rows: Vec::new(),
      });
    }

    let backend = self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PreviewFailed { command })?;
    let rows = backend
      .preview_rows(limit, dataset.columns.len(), from_end)
      .map_err(|_| RuntimeError::PreviewFailed { command })?;
    Ok(PreviewResult { columns, rows })
  }
  pub(crate) fn execute_use(
    &mut self,
    source: DataSource,
    execution_mode: ExecutionMode,
    lazy_engine: Option<LazyEngine>,
    delimiter: Option<String>,
    has_header: Option<bool>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let DataSource::LocalPath(raw_path) = source else {
      return Err(RuntimeError::UnsupportedUseConfiguration);
    };

    let path = PathBuf::from(&raw_path);
    if self.named_tables.contains_key(&raw_path) {
      if execution_mode != ExecutionMode::Eager
        || lazy_engine.is_some()
        || delimiter.is_some()
        || has_header.is_some()
      {
        return Err(RuntimeError::UseOptionsNotSupportedForNamedTable);
      }
      let backend = self
        .backend
        .as_mut()
        .ok_or(RuntimeError::BackendInitialization)?;
      let activated = backend.activate_named_table(&raw_path)?;
      self.label_metadata = LabelMetadata::default();
      self.active_dataset = Some(activated.clone());
      self.active_table_name = Some(raw_path.clone());
      self
        .named_tables
        .insert(raw_path.clone(), activated.clone());
      return Ok(ExecutionResult::Activate(ActivateResult {
        table_name: raw_path,
        dataset: activated,
      }));
    }

    if execution_mode == ExecutionMode::Eager
      && lazy_engine.is_none()
      && delimiter.is_none()
      && has_header.is_none()
      && !path.exists()
      && path.extension().is_none()
      && !raw_path.contains('/')
      && !raw_path.contains('\\')
    {
      return Err(RuntimeError::UnknownTable { name: raw_path });
    }

    if execution_mode != ExecutionMode::Eager || lazy_engine.is_some() {
      return Err(RuntimeError::UnsupportedUseConfiguration);
    }

    let input_format = match local_input_format(&path) {
      Ok(input_format) => input_format,
      Err(RuntimeError::UnsupportedFormat { .. })
        if delimiter.is_some() || has_header.is_some() =>
      {
        return Err(RuntimeError::UnsupportedUseConfiguration);
      }
      Err(error) => return Err(error),
    };
    if input_format != LocalInputFormat::Csv && (delimiter.is_some() || has_header.is_some()) {
      return Err(RuntimeError::UnsupportedUseConfiguration);
    }
    validate_local_input_path(&path)?;

    let (dataset, labels) = if let Some(backend) = self.backend.as_mut() {
      backend.load_eager_input(&path, input_format, delimiter.as_deref(), has_header)?
    } else {
      let mut backend = DuckDbBackend::new()?;
      let loaded =
        backend.load_eager_input(&path, input_format, delimiter.as_deref(), has_header)?;
      self.backend = Some(backend);
      loaded
    };
    self.label_metadata = labels;
    self.active_table_name = None;
    self.set_active_panel(None);
    self.clear_active_survey();
    self.clear_active_survival();
    self.active_dataset = Some(dataset.clone());
    Ok(ExecutionResult::Load(LoadResult { dataset }))
  }
}
