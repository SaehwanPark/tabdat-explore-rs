//! Common Cox slopes, separate nuisance baselines for distinct risk sets.
use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxStrata {
  pub variable: String,
  /// Physical source type when the caller supplies table metadata.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key_type: Option<String>,
  /// Sorted by the exact key. Tied exits can appear in multiple baselines.
  pub levels: Vec<CoxStratum>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxStratum {
  pub key: String,
  pub observation_count: usize,
  pub failure_count: usize,
  pub retained_indices: Vec<usize>,
  pub baseline_reference_values: Vec<f64>,
  pub baseline: Vec<CoxBaselineStep>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub kp_baseline: Option<Vec<CoxKpBaselineStep>>,
}

/// A borrowed prediction view prevents both baseline mixing and per-row
/// copies of a potentially large retained model.
#[derive(Debug, Clone, Copy)]
pub struct CoxBaseline<'a> {
  pub(super) fit: &'a CoxResult,
  pub(super) reference: &'a [f64],
  pub(super) steps: &'a [CoxBaselineStep],
  pub(super) product_limit: Option<&'a [CoxKpBaselineStep]>,
}

impl CoxResult {
  pub fn has_product_limit(&self) -> bool {
    self.strata.as_ref().map_or_else(
      || self.kp_baseline.is_some(),
      |s| s.levels.first().is_some_and(|l| l.kp_baseline.is_some()),
    )
  }

  pub fn baseline_for(&self, key: Option<&str>) -> Result<CoxBaseline<'_>, StatsError> {
    let (reference, steps, product_limit) = match (&self.strata, key) {
      (None, None) => (
        &self.baseline_reference_values,
        &self.baseline,
        &self.kp_baseline,
      ),
      (None, Some(_)) => return Err(invalid("no strata in the retained fit")),
      (Some(_), None) => return Err(invalid("the retained fit requires a current stratum")),
      (Some(s), Some(key)) => {
        let i = s
          .levels
          .binary_search_by(|l| l.key.as_str().cmp(key))
          .map_err(|_| invalid(&format!("unseen stratum {:?} for {:?}", key, s.variable)))?;
        let level = &s.levels[i];
        (
          &level.baseline_reference_values,
          &level.baseline,
          &level.kp_baseline,
        )
      }
    };
    Ok(CoxBaseline {
      fit: self,
      reference,
      steps,
      product_limit: product_limit.as_deref(),
    })
  }
}

pub(super) struct Group {
  pub key: String,
  pub rows: Vec<usize>,
  pub order: Vec<usize>,
  pub center: Vec<f64>,
}

pub(super) fn groups(
  p: &CoxProblem,
  sampling: CoxSampling<'_>,
  strata: Option<(&str, &[String])>,
) -> Result<Vec<Group>, StatsError> {
  let mut levels = BTreeMap::new();
  if let Some((name, keys)) = strata {
    if name.trim().is_empty()
      || name == p.time_variable
      || name == p.failure_variable
      || sampling.entry.is_some_and(|(a, _)| a == name)
      || p.predictor_names.iter().any(|x| x == name)
      || keys.len() != p.time.len()
    {
      return Err(invalid(
        "strata() requires one aligned key distinct from time, failure, entry and predictors",
      ));
    }
    for (i, key) in keys.iter().enumerate() {
      levels.entry(key.as_str()).or_insert_with(Vec::new).push(i);
    }
  } else {
    levels.insert("", (0..p.time.len()).collect());
  }
  Ok(
    levels
      .into_iter()
      .map(|(key, rows)| {
        // Center WITHIN strata. This removes all stratum intercept directions
        // before the rank check, including linear combinations of columns.
        let center = (0..p.predictor_names.len())
          .map(|j| {
            let first = p.design_matrix[rows[0]][j];
            if rows.iter().all(|&i| p.design_matrix[i][j] == first) {
              return first;
            }
            let (mut sum, mut c) = (0., 0.);
            for &i in &rows {
              add_compensated(&mut sum, &mut c, p.design_matrix[i][j] / rows.len() as f64);
            }
            sum
          })
          .collect();
        let mut order = rows.clone();
        order.sort_by(|&i, &j| p.time[i].total_cmp(&p.time[j]));
        Group {
          key: key.to_owned(),
          rows,
          order,
          center,
        }
      })
      .collect(),
  )
}
