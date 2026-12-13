# line

`line y1 [y2 y3 y4] x, saving("file.svg") noopen [title("text")]`

Draw one to four numeric series against the last variable. Use a new local SVG
path and `noopen`. The graph uses current column values and variable labels.
No model is fitted. For a scatter layer with optional fitted curves see
`help scatter`.

```text
line density duration, saving("density.svg") noopen
line survival estimated time, title("Survival curves") saving("curves.svg") noopen
```

- Each y variable must be unique. Up to 10,000 candidate rows are accepted.
  Variable labels and the optional title must be 1 to 80 valid XML characters.
- Each line sorts by ascending finite x, keeping original row order for ties.
  A missing or nonfinite x omits a row. A missing or nonfinite y at finite x
  breaks only that series. Each line needs at least one adjacent pair of
  finite points after sorting. No interpolation crosses a break.
- All series share one vertical scale. Straight segments join adjacent points.
  The graph performs no smoothing, aggregation or jitter.
- SVG metadata includes raw float64 coordinates and zero-based candidate row
  indices. Large integers and exact decimals can lose precision. Review files
  before sharing them. JSON reports counts of finite and omitted rows per line.
- Rendering and validation precede publication. Existing paths are never
  overwritten. The filesystem must support hard links. Publication can create
  missing parent directories. The data, labels, row order and retained model
  remain unchanged on success and failure.
