use observations.csv
isid id start
stset stop, failure(event) enter(start) id(id)
stdescribe
stsum
