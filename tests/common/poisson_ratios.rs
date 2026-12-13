use serde_json::Value;

/// The enclosing workflows independently compare original points and B-1
/// standard errors against the R references in coefficient order.
pub fn verify(data: &Value, display: &str, order: &[usize]) {
  let header = "Original estimate / bootstrap SE (descriptive ratios only)\n";
  assert_eq!(display.matches(header).count(), 1);
  let mut lines = display.split_once(header).unwrap().1.lines();
  let coefficients = data["coefficients"].as_array().unwrap();
  let ratios = data["estimate_se_ratios"].as_array().unwrap();
  assert_eq!(coefficients.len(), order.len());
  assert_eq!(ratios.len(), order.len());
  for (row, &index) in ratios.iter().zip(order) {
    let c = &coefficients[index];
    assert_eq!(row.as_object().unwrap().len(), 3);
    assert_eq!(row["coefficient_index"], index);
    assert_eq!(row["name"], c["name"]);
    let expected = c["estimate"].as_f64().unwrap() / c["standard_error"].as_f64().unwrap();
    let (label, number) = lines.next().unwrap().split_once('\t').unwrap();
    assert_eq!(label, c["name"].as_str().unwrap());
    for actual in [
      row["ratio"].as_f64().unwrap(),
      number.parse::<f64>().unwrap(),
    ] {
      assert!((expected - actual).abs() <= 8.0 * f64::EPSILON * expected.abs().max(1.0));
    }
  }
}
