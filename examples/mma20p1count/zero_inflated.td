# Chapter 20 extension. Keep original Stata precision and all source positions.
use randdata.dta
sql """
SELECT row_number() OVER () AS source_row, zper AS person, year AS study_year, mdvis AS y,
       logc::DOUBLE AS logc, idp::DOUBLE AS idp, lpi::DOUBLE AS lpi, fmde::DOUBLE AS fmde, physlm::DOUBLE AS physlm, disea::DOUBLE AS disea, hlthg::DOUBLE AS hlthg, hlthf::DOUBLE AS hlthf, hlthp::DOUBLE AS hlthp, linc::DOUBLE AS linc, lfam::DOUBLE AS lfam, educdec::DOUBLE AS educdec, xage::DOUBLE AS xage, female::DOUBLE AS female, child::DOUBLE AS child, fchild::DOUBLE AS fchild, black::DOUBLE AS black
FROM active
""" into rand_visits
isid person study_year
summarize y

zip y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child)
zip y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child) robust
zip y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child) cluster(person)
estat gof
predict zip_xb, xb
predict zip_n, n
predict zip_pr, pr
predict zip_pmf0, pmf(0)
predict zip_pmf2, pmf(2)
predict zip_cdf2, cdf(2)
predict zip_residuals, residuals
predict zip_pearson, pearson

zinb y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child)
zinb y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child) robust
zinb y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, inflate(logc idp physlm female child) cluster(person)
estat gof
predict zinb_xb, xb
predict zinb_n, n
predict zinb_pr, pr
predict zinb_pmf0, pmf(0)
predict zinb_pmf2, pmf(2)
predict zinb_cdf2, cdf(2)
predict zinb_residuals, residuals
predict zinb_pearson, pearson

export zero_inflated_predictions.csv
