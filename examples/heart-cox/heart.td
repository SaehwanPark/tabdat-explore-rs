use observations.csv
isid id start
sql """SELECT *, coalesce(lag(stop) OVER (PARTITION BY id ORDER BY start), 0) AS previous_stop,
  coalesce(lag(event) OVER (PARTITION BY id ORDER BY start), 0) AS previous_event
  FROM active ORDER BY id, start""" into intervals
assert start >= 0
assert start < stop
assert start == previous_stop
assert previous_event == 0
stcox stop age year surgery transplant, failure(event) enter(start) kp
stcox stop age year surgery transplant, failure(event) enter(start) cluster(id) kp
predict xb, xb
predict H, cumhaz
predict S, survival
predict kp, kpsurvival
predict jump, hazjump
predict martingale, martingale
export heart_native.csv
