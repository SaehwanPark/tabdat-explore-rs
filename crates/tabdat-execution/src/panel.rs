use crate::*;

impl Session {
  // Unnamed data and each registered table own independent declarations.
  pub(crate) fn active_panel(&self) -> Option<&PanelMetadata> {
    self.panels.get(&self.active_table_name)
  }

  pub(crate) fn set_active_panel(&mut self, panel: Option<PanelMetadata>) {
    if let Some(keys) = panel {
      self.panels.insert(self.active_table_name.clone(), keys);
    } else {
      self.panels.remove(&self.active_table_name);
    }
  }

  pub(crate) fn retain_panel(&mut self, dataset: &DatasetInfo) {
    if let Some(keys) = self.active_panel()
      && [keys.id_variable(), keys.time_variable()]
        .iter()
        .any(|key| !dataset.columns.iter().any(|c| c.name == *key))
    {
      self.set_active_panel(None);
    }
  }

  pub(crate) fn renamed_panel(
    &self,
    old: &str,
    new: &str,
  ) -> Result<Option<PanelMetadata>, RuntimeError> {
    let Some(keys) = self.active_panel() else {
      return Ok(None);
    };
    let rename = |name: &str| {
      if name == old {
        new.to_owned()
      } else {
        name.to_owned()
      }
    };
    PanelMetadata::new(rename(keys.id_variable()), rename(keys.time_variable()))
      .map(Some)
      .map_err(|e| RuntimeError::PanelFailed(e.into()))
  }

  pub(crate) fn execute_panel(
    &mut self,
    command: PanelCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "panel" })?;
    let summary = match &command.action {
      PanelAction::Set {
        id_variable,
        time_variable,
      } => {
        let keys = PanelMetadata::new(id_variable, time_variable)
          .map_err(|e| RuntimeError::PanelFailed(e.into()))?;
        self
          .backend
          .as_ref()
          .ok_or(RuntimeError::BackendInitialization)?
          .panel_summary(dataset, &keys)?;
        self.set_active_panel(Some(keys));
        None
      }
      PanelAction::Clear => {
        self.set_active_panel(None);
        None
      }
      PanelAction::Report => self
        .active_panel()
        .map(|keys| {
          self
            .backend
            .as_ref()
            .ok_or(RuntimeError::BackendInitialization)?
            .panel_summary(dataset, keys)
        })
        .transpose()?,
    };
    Ok(ExecutionResult::Panel(PanelResult {
      action: command.action,
      metadata: self.active_panel().cloned(),
      summary,
    }))
  }

  pub(crate) fn execute_xtdata(
    &mut self,
    command: XtDataCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtdata" })?;
    let keys = self.active_panel().cloned().ok_or_else(|| {
      RuntimeError::XtDataFailed("requires panel metadata, run panel id time first".into())
    })?;
    let next = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::BackendInitialization)?
      .xtdata(dataset, &keys, &command.variables, command.transform)?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::XtData(XtDataResult {
      dataset,
      metadata: keys,
      transform: command.transform,
      variables: command.variables,
    }))
  }

  /// Explicit keys have command-local precedence. A single supplied key is
  /// never combined with the opposite key from the declaration.
  pub(crate) fn resolve_panel(&self, id: &mut Option<String>, time: &mut Option<String>) {
    if id.is_none()
      && time.is_none()
      && let Some(keys) = self.active_panel()
    {
      *id = Some(keys.id_variable().into());
      *time = Some(keys.time_variable().into());
    }
  }
}
