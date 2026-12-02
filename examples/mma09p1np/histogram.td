# Figure 9.1 on the original PSID log wages selected by the shared preparation.
run prepare.td
label variable lnhwage "Log hourly wage"
histogram lnhwage, bins=20 density saving("psid_histogram.svg") noopen
