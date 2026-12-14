# MMA §16.6, first part of mma16p3selection.do. Keep the supplied log outcome.
# MMA §16.6. Recover the unrounded year-2 records in original file order.
use randdata.dta
sql """
WITH original AS (
  SELECT row_number() OVER () AS source_position, * FROM active
)
SELECT row_number() OVER (ORDER BY source_position) AS source_row, source_position,
  binexp::DOUBLE AS DMED, meddol::DOUBLE AS MED, lnmeddol::DOUBLE AS LNMED,
  logc::DOUBLE AS LC, idp::DOUBLE AS IDP, lpi::DOUBLE AS LPI,
  fmde::DOUBLE AS FMDE, physlm::DOUBLE AS PHYSLIM, disea::DOUBLE AS NDISEASE,
  hlthg::DOUBLE AS HLTHG, hlthf::DOUBLE AS HLTHF, hlthp::DOUBLE AS HLTHP,
  linc::DOUBLE AS LINC, lfam::DOUBLE AS LFAM, educdec::DOUBLE AS EDUCDEC,
  xage::DOUBLE AS AGE, female::DOUBLE AS FEMALE, child::DOUBLE AS CHILD,
  fchild::DOUBLE AS FEMCHILD, black::DOUBLE AS BLACK
FROM original WHERE year = 2 AND educdec IS NOT NULL ORDER BY source_position
""" into rand_year_two
probit DMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
predict part_probability, pr
predict xbprobit, xb
regress LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK if DMED == 1
predict part_log_mean, xb
predict part_residual, residuals

# Use the residual mean square with 18 estimated coefficients. The author
# program stores each generated predictor and product at binary32 precision.
sql """
WITH fitted AS (
  SELECT *, part_probability::FLOAT::DOUBLE AS probsel2part,
    part_log_mean::FLOAT::DOUBLE AS pLNMED,
    fsum(part_residual*part_residual) OVER () / (count(part_residual) OVER () - 18) AS ols_variance
  FROM active
), positive AS (
  SELECT *, exp(pLNMED + ols_variance/2)::FLOAT::DOUBLE AS pMEDpos2part FROM fitted
)
SELECT *, (probsel2part*pMEDpos2part)::FLOAT::DOUBLE AS pMEDall2part
FROM positive ORDER BY source_row
""" into rand_two_part

summarize LNMED pLNMED MED pMEDpos2part if MED > 0
corr LNMED pLNMED MED pMEDpos2part if MED > 0
summarize MED pMEDall2part DMED probsel2part
corr MED pMEDall2part DMED probsel2part
correlate MED pMEDall2part DMED probsel2part, covariance
export rand_two_part.csv
