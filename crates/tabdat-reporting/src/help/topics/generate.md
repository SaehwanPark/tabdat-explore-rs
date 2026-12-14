# generate

Append one numeric column to the active dataset.

```text
generate new_name = expression
```

## Examples

```text
generate doubled = age * 2
generate centered = age - 40
generate `age value` = age + 1
generate log_pay = ln(pay)
generate log10_cost = log(cost)
generate visits_root = sqrt(visits)
generate hourly = exp(log_pay)
generate high = ln(pay) > 3
```

## Numeric expressions

Use numeric columns, literals, unary minus, parentheses, arithmetic (`+`,
`-`, `*`, `/`), numeric comparisons and the following one-argument functions.
The function names are case insensitive and can be nested.

| Function | Result | Input |
| --- | --- | --- |
| `ln(x)` | Natural logarithm | x > 0 |
| `log(x)` | Base-ten logarithm | x > 0 |
| `sqrt(x)` | Nonnegative square root | x ≥ 0 |
| `exp(x)` | Exponential with base e | Finite x |

Functions convert their argument to `DOUBLE`. Integer and decimal inputs
can lose precision in this conversion. Missing or nonfinite arguments,
invalid domains and nonfinite results yield NULL on that row. Exponential
underflow can give a finite zero. Arithmetic inside a function uses the
normal expression rules. An invalid intermediate function result stays
missing in later arithmetic. Explicit NULL and string expressions,
boolean function arguments and unlisted functions are unsupported.

A comparison generates a `TINYINT` indicator with 1 for true and 0 for
false. NULL or nonfinite numeric operands produce NULL. Subtraction
involving unsigned values and unary minus of unsigned expressions are
rejected. The result of a supported function is signed floating point.

## State and output

Use a new target name. ASCII case variants of existing column names
collide. A missing column, invalid type or wrong number of arguments
fails before publication. Successful generation keeps source order, row
count, previous column types, labels, panel keys and the fitted model.
Use `head` or `tail` to inspect values. Refit explicitly to include a new
feature. Functions here apply to `generate` only. See `help replace` for
the separate update rules.

CLI-v1 JSON returns `GenerateResult` with `data.dataset` containing the
source path, total row count and ordered native schema. Label and panel
metadata in that envelope remain null placeholders. No cell, changed-row
or overflow count is included. A later output failure keeps the completed
change (MIG-0008).
