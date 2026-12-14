use strikes.csv
isid source_row
stset dur
sts graph, gwood title("Duration of 566 strikes") xtitle("Strike duration in days") saving("strikes_survival.svg") noopen
sts graph, cna title("Cumulative hazard of a strike ending") xtitle("Strike duration in days") saving("strikes_hazard.svg") noopen
