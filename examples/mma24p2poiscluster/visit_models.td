# Table 24.6. Use the first segment, then all observed individuals.
run individual_source.td
sql """
SELECT * FROM active WHERE segment='before' ORDER BY source_row
""" into first_segment
run visit_fits.td
export first_fitted.csv
estimates drop iid robust cluster conditional gamma

use individuals
sql """
SELECT * FROM active WHERE segment<>'blank' ORDER BY source_row
""" into all_observed
run visit_fits.td
export all_fitted.csv
