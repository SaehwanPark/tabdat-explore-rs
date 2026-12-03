use Nldata.csv
isid source_row
sql """SELECT coalesce(mode,0)::INTEGER AS mode_code,
  CASE mode WHEN 1 THEN 'beach' WHEN 2 THEN 'pier'
    WHEN 3 THEN 'private' WHEN 4 THEN 'charter' ELSE 'all' END AS mode_label,
  variable,count(value) AS count,avg(value ORDER BY source_row) AS mean,
  stddev_samp(value ORDER BY source_row) AS std_dev,
  min(value)::DOUBLE AS minimum,max(value)::DOUBLE AS maximum
FROM active
CROSS JOIN LATERAL (VALUES
  (0,'ydiv1000',CAST(CAST(CAST(income AS FLOAT) AS DOUBLE)/1000.0 AS FLOAT)),
  (1,'pbeach',CAST(pbeach AS FLOAT)),(2,'ppier',CAST(ppier AS FLOAT)),
  (3,'pprivate',CAST(pprivate AS FLOAT)),(4,'pcharter',CAST(pcharter AS FLOAT)),
  (5,'qbeach',CAST(qbeach AS FLOAT)),(6,'qpier',CAST(qpier AS FLOAT)),
  (7,'qprivate',CAST(qprivate AS FLOAT)),(8,'qcharter',CAST(qcharter AS FLOAT)),
  (9,'dbeach',CAST(dbeach AS FLOAT)),(10,'dpier',CAST(dpier AS FLOAT)),
  (11,'dprivate',CAST(dprivate AS FLOAT)),(12,'dcharter',CAST(dcharter AS FLOAT))
) AS summaries(position,variable,value)
GROUP BY GROUPING SETS ((position,variable),(mode,position,variable))
ORDER BY mode_code,position""" into fishing_data_summary
head 65
export fishing_data_summary.csv
