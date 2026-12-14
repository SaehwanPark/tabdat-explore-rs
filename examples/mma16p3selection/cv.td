# Year two. Hold out the last site before any tuning.
use randdata.dta
sql """
WITH original AS (
  SELECT row_number() OVER () AS source_position, * FROM active
)
SELECT source_position, zper, site, lnmeddol::DOUBLE AS actual,
  CASE WHEN site <> 6 THEN lnmeddol::DOUBLE END AS train_y,
  logc::DOUBLE AS logc, idp::DOUBLE AS idp, lpi::DOUBLE AS lpi,
  fmde::DOUBLE AS fmde, physlm::DOUBLE AS physlm, disea::DOUBLE AS disea,
  hlthg::DOUBLE AS hlthg, hlthf::DOUBLE AS hlthf, hlthp::DOUBLE AS hlthp,
  linc::DOUBLE AS linc, lfam::DOUBLE AS lfam, educdec::DOUBLE AS educdec,
  xage::DOUBLE AS xage, female::DOUBLE AS female, child::DOUBLE AS child,
  fchild::DOUBLE AS fchild, black::DOUBLE AS black
FROM original WHERE year = 2 AND educdec IS NOT NULL ORDER BY source_position
""" into spending
isid source_position
isid zper
summarize train_y
cvlasso linear train_y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, cv(5)
predict lasso_xb, xb
predict lasso_e, residuals
cvridge linear train_y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, cv(5)
predict ridge_xb, xb
predict ridge_e, residuals
cvelasticnet linear train_y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, cv(5)
predict elasticnet_xb, xb
predict elasticnet_e, residuals
export cv_predictions.csv

# Compute the intercept-only baseline from training rows. Score the
# three final fits only on held-out positive outcomes, in log dollars.
sql """
WITH test AS (
  SELECT *,avg(train_y) OVER () AS baseline FROM active
)
SELECT model, count(*) AS n_test,
       sqrt(avg((actual-xb)^2)) AS rmse, avg(abs(actual-xb)) AS mae
FROM test
CROSS JOIN LATERAL (VALUES
  ('mean',baseline),('lasso',lasso_xb),('ridge',ridge_xb),('elasticnet',elasticnet_xb)
) AS predictions(model,xb)
WHERE site=6 AND actual IS NOT NULL
GROUP BY model ORDER BY model
""" into evaluation
head 4
export cv_evaluation.csv
