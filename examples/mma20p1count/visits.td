# MMA Tables 20.3 and 20.4. Preserve the original person and year keys.
use randdata.dta
isid zper year
sql """
WITH numbered AS (SELECT row_number() OVER () AS source_row,* FROM active)
SELECT source_row,zper AS person,year AS study_year,
       mdvis AS MDU,logc::DOUBLE AS LC,idp AS IDP,lpi::DOUBLE AS LPI,fmde::DOUBLE AS FMDE,
       linc::DOUBLE AS LINC,lfam::DOUBLE AS LFAM,xage::DOUBLE AS AGE,
       female AS FEMALE,child AS CHILD,fchild AS FEMCHILD,black::DOUBLE AS BLACK,
       educdec::DOUBLE AS EDUCDEC,physlm::DOUBLE AS PHYSLIM,disea::DOUBLE AS NDISEASE,
       hlthg AS HLTHG,hlthf AS HLTHF,hlthp AS HLTHP
FROM numbered WHERE educdec IS NOT NULL ORDER BY source_row
""" into visits
sql """
SELECT CASE WHEN COUNT(*)<2 OR COUNT(*) FILTER (WHERE NOT coalesce(
  isfinite(person) AND isfinite(study_year) AND study_year IN (1,2,3,4,5)
  AND isfinite(MDU) AND MDU>=0 AND MDU=floor(MDU)
  AND isfinite(LC) AND IDP IN (0,1) AND isfinite(LPI) AND isfinite(FMDE)
  AND isfinite(LINC) AND isfinite(LFAM) AND isfinite(AGE) AND AGE>=0
  AND FEMALE IN (0,1) AND CHILD=CASE WHEN AGE<18 THEN 1 ELSE 0 END
  AND FEMCHILD=FEMALE*CHILD AND BLACK BETWEEN 0 AND 1 AND isfinite(EDUCDEC)
  AND PHYSLIM BETWEEN 0 AND 1 AND isfinite(NDISEASE)
  AND HLTHG IN (0,1) AND HLTHF IN (0,1) AND HLTHP IN (0,1) AND HLTHG+HLTHF+HLTHP<=1,
  FALSE))>0 THEN error('check visit counts, person-years, indicators and complete design')
  ELSE COUNT(*) END AS person_years,COUNT(DISTINCT person) AS people,COUNT(DISTINCT study_year) AS years
FROM active
"""
export visit_sample.csv

# Show both interpretations of the printed tail, along with the boundary mass.
sql """
SELECT sum(MDU) AS contacts,max(MDU) AS maximum,
       count(*) FILTER (WHERE MDU=21) AS at_21,
       count(*) FILTER (WHERE MDU>21) AS above_21,
       100.0*avg((MDU>21)::INTEGER) AS pct_above_21,
       count(*) FILTER (WHERE MDU>=21) AS from_21,
       100.0*avg((MDU>=21)::INTEGER) AS pct_from_21
FROM active
""" into visit_tail
head 1
export visit_tail.csv
use visits
sql """
WITH frequencies AS (SELECT MDU,count(*) AS n FROM active GROUP BY MDU)
SELECT MDU,n,100.0*n/sum(n) OVER () AS pct,
       100.0*sum(n) OVER (ORDER BY MDU)/sum(n) OVER () AS cumulative_pct
FROM frequencies ORDER BY MDU
""" into visit_frequencies
head 59
export visit_frequencies.csv

use visits
sql """
SELECT variable,count(*) AS n,avg(x ORDER BY source_row) AS mean,
       stddev_samp(x ORDER BY source_row) AS sd,min(x) AS minimum,max(x) AS maximum,
       count(*) FILTER (WHERE x<>floor(x)) AS fractional
FROM active CROSS JOIN LATERAL (VALUES
  (1,'MDU',MDU),(2,'LC',LC),(3,'IDP',IDP),(4,'LPI',LPI),(5,'FMDE',FMDE),
  (6,'LINC',LINC),(7,'LFAM',LFAM),(8,'AGE',AGE),(9,'FEMALE',FEMALE),
  (10,'CHILD',CHILD),(11,'FEMCHILD',FEMCHILD),(12,'BLACK',BLACK),
  (13,'EDUCDEC',EDUCDEC),(14,'PHYSLIM',PHYSLIM),(15,'NDISEASE',NDISEASE),
  (16,'HLTHG',HLTHG),(17,'HLTHF',HLTHF),(18,'HLTHP',HLTHP)
) AS columns_in_print_order(position,variable,x)
GROUP BY position,variable ORDER BY position
""" into visit_statistics
head 18
export visit_statistics.csv
