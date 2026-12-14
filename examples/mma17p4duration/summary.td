use duration.csv
isid source_row
stset spell, fail(censor1=1)
stdes
stsum, by(ui)
