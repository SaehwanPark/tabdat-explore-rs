# Restore maximum-score rule JSON deserialization

Reproduce the maximum-score retained-result round-trip failure from the full
workspace release test. Correct deserialization under the `serde_json`
feature set used by the CLI while preserving the existing numeric, `kind`,
and classification contracts. Validate the retained rules and the packaged
maximum-score reporting path.
