# Deterministic teaching panel. Run from an empty directory with R 4.6.2.
stopifnot(!file.exists("workers.csv"))
RNGkind("Mersenne-Twister", "Inversion", "Rejection")
set.seed(193706)
workers <- 160
years <- 4
worker <- rep(seq_len(workers), each=years)
year <- rep(seq_len(years), workers)
n <- length(worker)
skill <- rnorm(workers)[worker]
ability <- rnorm(workers)[worker]
offer <- runif(n, 0, 2)
training <- 4 + 1.1*offer + .3*skill + .7*ability + rnorm(n,sd=.65)
pay <- exp(2.4 + .08*training + .15*skill + .22*ability + .03*year + rnorm(n,sd=.15))
promoted <- rbinom(n, 1, plogis(-1 + .6*offer + .7*skill))
days <- sample(12:24, n, replace=TRUE)
visits <- rpois(n, days*exp(-2 + .25*offer + .3*skill))

# Keep every key. Let each model form its own complete cases.
pay[(worker==7 & year==1) | (worker==98 & year==3)] <- NA
skill[worker==43 & year==1] <- NA
promoted[worker==57 & year==1] <- NA
days[worker==72 & year==1] <- NA
data <- data.frame(worker,year,skill,offer,training,pay,promoted,visits,days)
stopifnot(min(training) > 0)
for (name in c("skill","offer","training","pay")) {
  data[[name]] <- ifelse(is.na(data[[name]]), NA, sprintf("%.8f", data[[name]]))
}
write.csv(data, "workers.csv", row.names=FALSE, na="", quote=FALSE)
