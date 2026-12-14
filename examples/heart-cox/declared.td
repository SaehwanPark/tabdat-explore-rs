use observations.csv
isid id start
sql """SELECT *, coalesce(lag(stop) OVER (PARTITION BY id ORDER BY start), 0) AS previous_stop,
  coalesce(lag(event) OVER (PARTITION BY id ORDER BY start), 0) AS previous_event
  FROM active ORDER BY id, start""" into intervals
assert start >= 0
assert start < stop
assert start == previous_stop
assert previous_event == 0
stset stop, failure(event) enter(start) id(id)
stcox age year surgery transplant, kp
stcox age year surgery transplant, cluster(id) kp
predict xb, xb
predict H, cumhaz
predict S, survival
predict kp, kpsurvival
predict jump, hazjump
predict martingale, martingale
export heart_native.csv
