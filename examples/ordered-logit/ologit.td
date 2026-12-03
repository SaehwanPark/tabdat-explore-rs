use housing.csv
isid source_row
ologit satisfaction InflMedium InflHigh TypeApartment TypeAtrium TypeTerrace ContHigh
estat margins
estat margins, discrete(ContHigh)
predict index, xb
predict low, pr outcome(1)
predict medium, pr outcome(2)
predict high, pr outcome(3)
export housing_predictions.csv
