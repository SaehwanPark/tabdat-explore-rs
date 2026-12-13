# MMA Table 24.4. Run the two named reports from the same guarded household input.
run household_ols.td
run household_mixed_report.td
# Keep all seven columns together after the original prediction exports.
estimates table household_iid household_hc1 household_cluster pa fe refgls remle
