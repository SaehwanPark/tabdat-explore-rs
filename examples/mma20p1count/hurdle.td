# Chapter 20 extension. Keep original Stata precision and all source positions.
use randdata.dta
sql """
SELECT row_number() OVER () AS source_row, zper AS person, year AS study_year, mdvis AS y,
       logc::DOUBLE AS logc, idp::DOUBLE AS idp, lpi::DOUBLE AS lpi, fmde::DOUBLE AS fmde, physlm::DOUBLE AS physlm, disea::DOUBLE AS disea, hlthg::DOUBLE AS hlthg, hlthf::DOUBLE AS hlthf, hlthp::DOUBLE AS hlthp, linc::DOUBLE AS linc, lfam::DOUBLE AS lfam, educdec::DOUBLE AS educdec, xage::DOUBLE AS xage, female::DOUBLE AS female, child::DOUBLE AS child, fchild::DOUBLE AS fchild, black::DOUBLE AS black
FROM active
""" into rand_visits
isid person study_year
summarize y

hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child)
hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) robust
hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) cluster(person)
estat gof
predict poisson_xb, xb
predict poisson_n, n
predict poisson_pr, pr
predict poisson_positive, positive
predict poisson_pmf0, pmf(0)
predict poisson_pmf2, pmf(2)
predict poisson_cdf2, cdf(2)
predict poisson_residuals, residuals
predict poisson_pearson, pearson

hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) nb2
hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) nb2 robust
hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) nb2 cluster(person)
estat gof
predict negbin_xb, xb
predict negbin_n, n
predict negbin_pr, pr
predict negbin_positive, positive
predict negbin_pmf0, pmf(0)
predict negbin_pmf2, pmf(2)
predict negbin_cdf2, cdf(2)
predict negbin_residuals, residuals
predict negbin_pearson, pearson

export hurdle_predictions.csv
