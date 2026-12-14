use duration.csv
isid source_row
stset spell, fail(censor1=1)
sts graph, gwood title("Time to full-time re-employment") xtitle("Unemployment duration in two-week intervals") saving("survival.svg") noopen
sts graph, by(ui) title("Survival by unemployment insurance status") xtitle("Unemployment duration in two-week intervals") saving("survival_ui.svg") noopen
sts graph, cna title("Cumulative hazard of full-time re-employment") xtitle("Unemployment duration in two-week intervals") saving("hazard.svg") noopen
sts graph, na by(ui) title("Cumulative hazard by unemployment insurance status") xtitle("Unemployment duration in two-week intervals") saving("hazard_ui.svg") noopen
