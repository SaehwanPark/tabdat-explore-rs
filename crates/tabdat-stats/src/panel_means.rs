//! Unit centers in source order, shared by within and between regressions.
use crate::{EstimationProblem, StatsError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelUnitMean {
  pub key: String,
  pub observation_count: usize,
  pub response_mean: f64,
  pub predictor_means: Vec<f64>,
}

pub(crate) struct PanelGroups {
  pub members: Vec<Vec<usize>>,
  pub group_index: Vec<usize>,
  keys: Vec<String>,
}

impl PanelGroups {
  pub fn new(keys: &[String]) -> Self {
    let mut lookup = BTreeMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    let mut units = Vec::new();
    let mut group_index = Vec::with_capacity(keys.len());
    for (row, key) in keys.iter().enumerate() {
      let index = *lookup.entry(key).or_insert_with(|| {
        let index = members.len();
        members.push(Vec::new());
        units.push(key.clone());
        index
      });
      members[index].push(row);
      group_index.push(index);
    }
    Self {
      members,
      group_index,
      keys: units,
    }
  }

  pub fn means(&self, problem: &EstimationProblem) -> Result<Vec<PanelUnitMean>, StatsError> {
    self
      .keys
      .iter()
      .zip(&self.members)
      .map(|(key, indices)| {
        let response_mean = average(indices.iter().map(|&i| problem.response[i]))?;
        let predictor_means = (0..problem.predictor_names.len())
          .map(|j| average(indices.iter().map(|&i| problem.design_matrix[i][j])))
          .collect::<Result<Vec<_>, _>>()?;
        Ok(PanelUnitMean {
          key: key.clone(),
          observation_count: indices.len(),
          response_mean,
          predictor_means,
        })
      })
      .collect()
  }
}

pub(crate) fn average(values: impl Iterator<Item = f64> + Clone) -> Result<f64, StatsError> {
  let anchor = values.clone().next().ok_or(StatsError::EmptySample)?;
  let count = values.clone().count();
  let mean = anchor + values.map(|value| value - anchor).sum::<f64>() / count as f64;
  if !mean.is_finite() {
    return Err(StatsError::NonFiniteValue(
      "unit centering overflowed".into(),
    ));
  }
  Ok(mean)
}
