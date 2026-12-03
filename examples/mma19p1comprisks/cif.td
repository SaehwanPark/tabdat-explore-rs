# Aalen–Johansen incidence of the three observed re-employment outcomes.
use duration.csv
isid source_row
sql """
SELECT source_row, spell,
  CASE WHEN COALESCE(isfinite(spell) AND spell > 0
    AND censor1 IN (0,1) AND censor2 IN (0,1)
    AND censor3 IN (0,1) AND censor4 IN (0,1)
    AND censor1 + censor2 + censor3 + censor4 <= 1, FALSE)
  THEN (censor1 + 2 * censor2 + 3 * censor3)::BIGINT
  ELSE error('competing incidence requires positive times and mutually exclusive binary status flags')
  END AS event_code
FROM active ORDER BY source_row
""" into competing_incidence
use competing_incidence
stcif spell event_code
