# Rscript profiles_reference.R vietnam_ex1.dta NEW_DIRECTORY
options(digits = 17)
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, !file.exists(args[2]))
dir.create(args[2])
base <- dirname(sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1]))
original <- endsWith(args[1], ".dta")
flag <- if (original) "--dta" else "--csv"
run <- function(file, name, extra = character()) {
  dir <- file.path(args[2], name)
  cmd <- c(file.path(base, file), args[1], dir, flag, extra)
  stopifnot(system2(file.path(R.home("bin"), "Rscript"), shQuote(cmd)) == 0)
  x <- read.csv(file.path(dir, "reference.csv"))
  setNames(x$value, x$path)
}
ml <- run("household_re_ml_reference.R", "ml")
equal <- run("household_re_gls_reference.R", "equal", "--equal-group-between")
# Read the original once. Re-reading a decimal rendering of the binary
# DTA through read.csv can move a value by one unit in its last place.
source <- if (original) {
  raw <- foreign::read.dta(args[1], convert.factors = FALSE)
  data.frame(source_row = seq_len(nrow(raw)), lnexp12m = raw$lhhex12m,
             age = raw$age, sex = raw$sex, hhsize = raw$hhsize, farm = raw$farm,
             educ = raw$comped98, lnhhexp = raw$lhhexp1, commune = raw$commune)
} else read.csv(args[1])
d <- na.omit(source)
f <- lnexp12m ~ lnhhexp + age + sex + hhsize + farm + educ
X <- model.matrix(f, d)
y <- d$lnexp12m
current <- model.matrix(delete.response(terms(f)), source)
group <- factor(d$commune)
n <- nrow(X)
k <- ncol(X)
g <- nlevels(group)
sizes <- as.vector(table(group))
stopifnot(k == 7, g > k, !anyDuplicated(source$source_row), min(sizes) == 1,
          nrow(current) == nrow(source), all(complete.cases(source[-2])))
if (original) stopifnot(n == 5006, g == 194, nrow(source) == 5999, max(sizes) == 39)

# Regression on equally weighted group means. HC1 uses the number of groups.
Z <- rowsum(X, group) / sizes
Y <- drop(rowsum(y, group)) / sizes
between <- lm.fit(Z, Y)
B <- chol2inv(qr.R(between$qr))
VB <- sum(between$residuals^2) * B / (g - k)
VR <- g / (g - k) * B %*% crossprod(Z * between$residuals) %*% B

# Classical FE with an observation-weighted zero-sum restriction on effects.
D <- model.matrix(~ group - 1)
D <- D[, -g] - outer(D[, g], sizes[-g] / sizes[g])
fe <- lm.fit(cbind(X, D), y)
stopifnot(fe$rank == k + g - 1)
idx <- seq_len(k)
VF <- sum(fe$residuals^2) / fe$df.residual * chol2inv(qr.R(fe$qr))[idx, idx]

# Model-based and unit-clustered covariance on quasi-demeaned rows.
swar <- plm::plm(f, data = d, index = c("commune", "source_row"),
                 model = "random", random.method = "swar")
VU <- plm::vcovHC(swar, method = "arellano", type = "sss", cluster = "group")
values <- function(v) unname(v[sprintf("/coefficients/%d/value", idx - 1)])
read_matrix <- function(v, path, p) {
  j <- seq_len(p) - 1
  paths <- outer(j, j, function(i, l) paste(path, i, l, sep = "/"))
  matrix(unname(v[paths]), p, p)
}
VE <- read_matrix(equal, "/covariance_matrix", k)

# Differentiate the full marginal likelihood with respect to beta,
# log sigma_e^2 and log sigma_u^2 for each independent commune.
J <- read_matrix(ml, "/ml/joint_covariance", k + 2)
b <- values(ml)
e <- ml[["/sigma_e_squared"]]
u <- ml[["/sigma_u_squared"]]
stopifnot(e > 0, u > 0, all(is.finite(J)))
score <- vapply(split(seq_len(n), group), function(i) {
  m <- length(i)
  W <- solve(diag(e, m) + matrix(u, m, m))
  r <- y[i] - drop(X[i, ] %*% b)
  a <- drop(W %*% r)
  c(crossprod(X[i, , drop = FALSE], a),
    e / 2 * (sum(a^2) - sum(diag(W))),
    u / 2 * (sum(a)^2 - sum(W)))
}, numeric(k + 2))
stopifnot(max(abs(rowSums(score))) < 1e-6)
VM <- g / (g - 1) * J %*% tcrossprod(score) %*% J

model <- function(b, v, df = Inf) list(b = unname(b), v = v, df = df)
fits <- list(between = model(between$coefficients, VB, g - k),
             hc1 = model(between$coefficients, VR, g - k),
             withinfit = model(fe$coefficients[idx], VF, fe$df.residual),
             swar = model(coef(swar), vcov(swar)),
             swarunit = model(coef(swar), VU),
             equal = model(values(equal), VE),
             ml = model(b, J[idx, idx]),
             mlunit = model(b, VM[idx, idx]))

emit <- function(field, value) {
  stopifnot(is.finite(value))
  cat(sprintf("%s,%s,%.17g\n", case, field, value))
}
contrast <- function(label, w) {
  value <- sum(w * b)
  se <- sqrt(drop(w %*% V %*% w))
  stat <- value / se
  emit(paste0(label, "/estimate"), value)
  emit(paste0(label, "/standard_error"), se)
  emit(paste0(label, "/statistic"), stat)
  emit(paste0(label, "/p_value"), 2 * pt(-abs(stat), df))
  emit(paste0(label, "/ci_lower"), value - qt(.975, df) * se)
  emit(paste0(label, "/ci_upper"), value + qt(.975, df) * se)
}
test <- function(label, R, rhs) {
  q <- nrow(R)
  delta <- R %*% b - rhs
  W <- drop(crossprod(delta, solve(R %*% V %*% t(R), delta)))
  emit(paste0(label, "/statistic"), if (is.finite(df)) W / q else W)
  emit(paste0(label, "/p_value"), pf(W / q, q, df, lower.tail = FALSE))
}
sink(file.path(args[2], "reference.csv"))
cat("case,path,expected\n")
for (case in names(fits)) {
  fit <- fits[[case]]
  b <- fit$b
  V <- fit$v
  df <- fit$df
  for (i in idx) {
    emit(paste("fit/beta", i - 1, sep = "/"), b[i])
    for (j in idx) emit(paste("fit/covariance", i - 1, j - 1, sep = "/"), V[i,j])
  }
  contrast("profile", c(1, 9.3, 45, 1, 5, 1, 4))
  contrast("difference", c(0, 0, 0, 0, 1, 1, 0))
  test("joint", diag(k)[c(6, 5), ], c(0, 0))
  test("unit", diag(k)[2, , drop = FALSE], 1)
  value <- drop(current %*% b)
  se <- sqrt(rowSums((current %*% V) * current))
  source[[case]] <- value
  source[[paste0(case, "_lower")]] <- value - qt(.95, df) * se
  source[[paste0(case, "_upper")]] <- value + qt(.95, df) * se
  source[[paste0(case, "_se")]] <- se
}
sink()
exact <- lapply(source, function(v) ifelse(is.na(v), "", sprintf("%.17g", v)))
write.csv(as.data.frame(exact), file.path(args[2], "profiles.csv"),
          row.names = FALSE, quote = FALSE)
cat("plm", as.character(packageVersion("plm")), "foreign", as.character(packageVersion("foreign")), "\n")
