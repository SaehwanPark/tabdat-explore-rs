# save

How to invoke:
`save <path> [, replace]`

What it does:
Write the active data, including prediction columns, in row and column order.
The path selects Parquet (`.parquet`) or Stata (`.dta`). Use `export` for CSV.
Saving preserves the active source, data, labels, panel settings and model.

What problem it answers:
How do I keep DuckDB types or share a labelled dataset with Stata?

Examples:
- `save output.parquet`
- `save "out dir/results,2026.parquet"`
- `save "out dir/survey.dta", replace`
- `use "out dir/survey.dta"`
- `label list`

Notes:
- Supply a local path. Matching single or double quotes allow spaces and commas. Missing parent directories are created. Existing files require `replace`. A directory target or invalid parent fails.
- Choose Parquet for native storage types. Choose Stata release 118 for UTF-8 variable labels and integer value labels. Neither file stores model or panel declarations. CSV and Parquet omit the label dictionary.
- Stata supports 1 to 32,767 variables with valid names up to 32 characters. Booleans become bytes (0/1). Integer columns, including scale-zero decimals, use byte, int, long or double as needed to avoid reserved missing codes. Integers outside ±2^53 fail. Float widens to double when needed. Nonfinite and out-of-range numbers fail. Cast fractional decimals, dates and other unsupported types explicitly with `sql`.
- Stata stores NULL as numeric system missing or an empty string. Present text must contain 1 to 2,045 UTF-8 bytes without NUL. Convert empty strings deliberately, for example with `sql select nullif(note, '') as note from active into notes`.
- Variable labels have 1 to 80 characters. Value-label sets require Stata names and unique nonmissing long integer keys. Attach them to numeric variables only. All sets are saved in numeric key order, including unattached sets. Inspect them with `label list`.
- CLI-v1 JSON returns `SaveResult` with the requested `data.path` and output-oriented `data.dataset`. For Stata the schema describes the reloaded storage. Dataset label/panel fields stay null. `describe` still reports the active source.
- Stata uses a complete sibling file and installs it with a hard link for a new target or a rename for `replace`. A Parquet backend failure may leave a partial or changed file. Created directories can remain. A failed result stream exits 1, stops later commands and leaves completed files in place (MIG-0008).

Links:
- `help use`
- `help label`
- `help export`
