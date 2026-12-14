# Empirical Bayes sensitivity for the positive-spending part of MMA 16.6.
use randdata.dta
sql """
WITH original AS (
  SELECT row_number() OVER () AS source_position, * FROM active
)
SELECT source_position, lnmeddol::DOUBLE AS y,
  logc::DOUBLE AS logc, idp::DOUBLE AS idp, lpi::DOUBLE AS lpi,
  fmde::DOUBLE AS fmde, physlm::DOUBLE AS physlm, disea::DOUBLE AS disea,
  hlthg::DOUBLE AS hlthg, hlthf::DOUBLE AS hlthf, hlthp::DOUBLE AS hlthp,
  linc::DOUBLE AS linc, lfam::DOUBLE AS lfam, educdec::DOUBLE AS educdec,
  xage::DOUBLE AS xage, female::DOUBLE AS female, child::DOUBLE AS child,
  fchild::DOUBLE AS fchild, black::DOUBLE AS black
FROM original WHERE year = 2 AND educdec IS NOT NULL ORDER BY source_position
""" into spending
isid source_position
summarize y
bayes linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black
predict default_xb
predict default_resid, residuals
bayes linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, tol(1e-10)
predict strict_xb, xb
predict strict_resid, residuals
generate decades = xage / 10
bayes linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec decades female child fchild black, tol(1e-10)
predict decades_xb, xb
predict decades_resid, residuals
export bayes_predictions.csv
