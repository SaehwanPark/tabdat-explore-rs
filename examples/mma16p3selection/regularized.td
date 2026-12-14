# Fixed choices for illustrating the effect of predictor units on shrinkage.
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
lasso linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, alpha(0.02)
predict lasso_years, xb
predict lasso_years_e, residuals
ridge linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, alpha(85.62)
predict ridge_years, xb
predict ridge_years_e, residuals
elasticnet linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, alpha(0.02) l1_ratio(0.5)
predict elasticnet_years, xb
predict elasticnet_years_e, residuals
postlasso linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, alpha(0.02) robust
predict postlasso_years, xb
predict postlasso_years_e, residuals
generate age10 = xage/10
lasso linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec age10 female child fchild black, alpha(0.02)
predict lasso_decades, xb
predict lasso_decades_e, residuals
ridge linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec age10 female child fchild black, alpha(85.62)
predict ridge_decades, xb
predict ridge_decades_e, residuals
elasticnet linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec age10 female child fchild black, alpha(0.02) l1_ratio(0.5)
predict elasticnet_decades, xb
predict elasticnet_decades_e, residuals
postlasso linear y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec age10 female child fchild black, alpha(0.02) robust
predict postlasso_decades, xb
predict postlasso_decades_e, residuals
export regularized_predictions.csv
