# MMA Figure 16.1, p. 531. Use the known parameters of the simulation.
run simulation.td
sql """
WITH parameters AS (
  SELECT *, (-2500.0 + 1000.0*lnwage)::FLOAT::DOUBLE AS xb, 1000 AS sigma FROM active
), normal AS (
  SELECT *, tabdat_gauss_phi(xb/sigma)::FLOAT::DOUBLE AS capphixb,
    (exp(-0.5*(xb/sigma)^2)/sqrt(2*pi()))::FLOAT::DOUBLE AS phixb FROM parameters
), mills AS (
  SELECT *, (phixb/capphixb)::FLOAT::DOUBLE AS lamda FROM normal
), truncated AS (
  SELECT *, (xb+sigma*lamda)::FLOAT::DOUBLE AS eytrunc FROM mills
)
SELECT *, (capphixb*eytrunc)::FLOAT::DOUBLE AS eycens FROM truncated ORDER BY source_row
""" into mma16_conditional_means
summarize e lnwage ystar ytrunc ycens dy xb sigma capphixb phixb lamda eytrunc eycens
label variable lnwage "Log wage"
label variable ystar "Latent outcome"
label variable eytrunc "Truncated mean"
label variable eycens "Censored mean"
label variable xb "Uncensored mean"
scatter ystar lnwage, lines(eytrunc eycens xb) title("Censoring and truncation at zero") saving("figure_16_1.svg") noopen
export mma16_conditional_means.csv
