use serde_json::json;
use tabdat_domain::{HistogramArtifactResult, HistogramCommand};

#[test]
fn legacy_histogram_requests_and_results_round_trip_without_new_keys() {
  let old = json!({"variable":"x", "bins":3, "saving":"x.svg", "open_artifact":false});
  let command: HistogramCommand = serde_json::from_value(old.clone()).unwrap();
  assert!(!command.density && !command.discrete && !command.kdensity);
  assert_eq!(serde_json::to_value(command).unwrap(), old);

  let old = json!({
    "path":"x.svg","format":"svg","variable":"x","width":900,"height":560,
    "candidate_rows":2,"finite_rows":2,"omitted_rows":0,"density":true,
    "bins":[{"lower":1.0,"upper":2.0,"count":2,"density":1.0}]
  });
  let result: HistogramArtifactResult = serde_json::from_value(old.clone()).unwrap();
  assert!(!result.discrete && result.kernel_density.is_none());
  assert_eq!(serde_json::to_value(result).unwrap(), old);
}
