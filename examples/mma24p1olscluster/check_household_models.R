#!/usr/bin/env Rscript
# Independent fits for the companion columns and the book's fixed rho.
args <- commandArgs(TRUE)
if (length(args)!=1) stop("expected models.jsonl")
self <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE))
here <- dirname(normalizePath(self))
src <- c("vietnam_ex1.dta","mma24p1olscluster.txt")
stopifnot(identical(unname(as.character(tools::sha256sum(src))),c(
  "0ea6639f93a5bc3f53bcbd26b6865ad6908a04f41ab04d90e7c9aa4b7e9787bf",
  "5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e")))
raw <- foreign::read.dta(src[1],convert.factors=FALSE)
source <- with(raw,data.frame(source_row=seq_len(nrow(raw)),lnexp12m=lhhex12m,age,
  sex,hhsize,farm,educ=comped98,lnhhexp=lhhexp1,commune))
d <- source[complete.cases(source),]
X <- with(d,cbind(intercept=1,lnhhexp,age,sex,hhsize,farm,educ))
y <- d$lnexp12m
n <- length(y)
k <- ncol(X)
g <- factor(d$commune)
sizes <- as.numeric(table(g))
G <- length(sizes)
stopifnot(nrow(raw)==5999,n==5006,k==7,G==194,sum(y==0)==2)
near <- function(x,y,tol=1e-9) {
  stopifnot(is.numeric(x),is.numeric(y),length(x)>0,length(x)==length(y),
    identical(dim(x),dim(y)),all(is.na(x)==is.na(y)),!any(is.nan(x)))
  ok <- !is.na(y)
  stopifnot(all(is.finite(x[ok])),all(is.finite(y[ok])),
    all(abs(x[ok]-y[ok])<=rep_len(tol,length(x))[ok]))
}
csv <- function(f) read.csv(paste0(f,".csv"),na.strings="",check.names=FALSE)
positions <- function(a,b) {
  stopifnot(identical(names(a)[seq_along(b)],names(b)))
  for (f in names(b)) {
    tol <- if (f %in% c("lnexp12m","lnhhexp")) 4e-16*pmax(1,abs(b[[f]])) else 0
    near(a[[f]],b[[f]],tol)
  }
}
positions(csv("vietnam"),source)
res <- lapply(readLines(args[1]),jsonlite::fromJSON,simplifyDataFrame=FALSE)
stopifnot(length(res)==92,all(vapply(res,function(z)
  identical(z$schema_version,1L) && is.null(z$error),logical(1))))
z <- lapply(res,"[[","data")
models <- z[[92]]$models
fixed <- z[[89]]$models
stopifnot(identical(z[[44]],z[[92]]),identical(vapply(models,"[[","","name"),
  c("household_iid","household_hc1","household_cluster","pa","fe","refgls","remle")),
  identical(vapply(fixed,"[[","","name"),c("rho12_earlier","rho12_all")),
  identical(as.integer(z[[75]]$rows),c(5006L,194L,29L,4977L,22L)))
field <- function(m,f) vapply(m$coefficients,"[[",0,f)
check <- function(m,b,V,N=n,vars=colnames(X),tol=1e-9) {
  se <- sqrt(diag(V))
  stopifnot(identical(m$observation_count,N),identical(m$sample$total_observations,N),
    identical(m$sample$retained_indices,seq_len(N)-1L),
    identical(m$covariance_parameter_names,vars),
    identical(vapply(m$coefficients,"[[","","name"),vars))
  near(field(m,"value"),as.numeric(b),tol)
  near(field(m,"standard_error"),se,tol)
  near(m$covariance_matrix,V,tol)
  near(field(m,"statistic"),as.numeric(b)/se,tol)
}
fit <- lm.fit(X,y)
b <- coef(fit)
u <- resid(fit)
rss <- sum(u^2)
B <- solve(crossprod(X))
scores <- X*u
group_score <- rowsum(scores,g)
check(models[[1]],b,rss/(n-k)*B)
check(models[[2]],b,n/(n-k)*B%*%crossprod(scores)%*%B)
check(models[[3]],b,G/(G-1)*(n-1)/(n-k)*B%*%crossprod(group_score)%*%B)
stopifnot(identical(models[[3]]$sample$cluster_groups,as.character(g)),
  identical(models[[3]]$inference_degrees_of_freedom,193L))

# Whiten each commune by a triangular solve, independently of quasi-demeaning.
whiten <- function(rho) {
  blocks <- split(seq_len(n),g)
  out <- cbind(y,X)
  for (i in blocks) {
    R <- (1-rho)*diag(length(i))+rho
    out[i,] <- forwardsolve(t(chol(R)),out[i,,drop=FALSE])
  }
  out
}
solve_gls <- function(T) {
  A <- T[,-1]
  f <- lm.fit(A,T[,1])
  stopifnot(f$rank==k)
  list(b=coef(f),B=solve(crossprod(A)),rss=sum(resid(f)^2),df=f$df.residual)
}
# Population-average column. Estimate the working correlation from ordered
# residual pairs and the residual scale from all observations.
pa <- b
for (iteration in 1:100) {
  r <- y-drop(X%*%pa)
  phi <- mean(r^2)
  rho <- (sum(rowsum(r,g)^2)-sum(r^2))/(phi*sum(sizes*(sizes-1)))
  work <- solve_gls(whiten(rho))
  change <- max(abs(pa-work$b))
  pa <- work$b
  if (change<1e-13) break
}
stopifnot(change<1e-13)
near(z[[30]]$rho,rho)
check(models[[4]],pa,phi*work$B)

# Re-express the dummy-regression intercept as the weighted average of
# all commune intercepts. Preserve its covariance with all six slopes.
D <- model.matrix(~g)[,-1]
A <- cbind(X,D)
dummy <- lm.fit(A,y)
df <- n-G-k+1L
stopifnot(dummy$df.residual==df)
e <- sum(resid(dummy)^2)/df
T <- cbind(diag(k),matrix(0,k,G-1))
T[1,-seq_len(k)] <- colMeans(D)
fe <- drop(T%*%coef(dummy))
VF <- e*T%*%solve(crossprod(A),t(T))
check(models[[5]],fe,VF)
stopifnot(identical(models[[5]]$inference_degrees_of_freedom,4806L))
Z <- rowsum(X,g)/sizes
Y <- drop(rowsum(y,g))/sizes
between <- lm.fit(Z,Y)
vu <- max(0,sum(resid(between)^2)/(G-k)-e*mean(1/sizes))
ratio <- vu/(vu+e)
re <- solve_gls(whiten(ratio))
VR <- re$B*re$rss/re$df
near(z[[34]]$rho,ratio)
check(models[[6]],re$b,VR)

# Use the existing profile likelihood and nlme comparison for the ML column.
dest <- tempfile()
stopifnot(system2(file.path(R.home("bin"),"Rscript"),
  c(shQuote(file.path(here,"household_re_ml_reference.R")),src[1],shQuote(dest),"--dta"))==0)
report <- read.csv(file.path(dest,"reference.csv"))
v <- setNames(report$value,report$path)
ix <- seq_len(k)-1L
ml <- v[paste0("/coefficients/",ix,"/value")]
VM <- matrix(v[as.vector(outer(ix,ix,function(i,j)
  paste0("/covariance_matrix/",i,"/",j)))],k,k)
check(models[[7]],ml,VM)

for (f in c("ols","bp","hausman","mixed_report")) {
  a <- csv(paste0("household_",f,"_predictions"))
  positions(a,d)
  pred <- drop(X%*%switch(f,ols=b,bp=b,hausman=re$b,mixed_report=ml))
  near(a[[10]],pred,1e-9)
  near(a[[11]],y-pred,1e-9)
}

# Three diagnostics and three RE correlations.
F <- (rss-sum(resid(dummy)^2))/(G-1)/e
LM <- (n*(sum(rowsum(u,g)^2)/rss-1))^2/(2*sum(sizes*(sizes-1)))
diff <- fe[-1]-re$b[-1]
Haus <- drop(crossprod(diff,solve((VF-VR)[-1,-1],diff)))
Ftest <- z[[32]]$unit_effects_f_test
bp <- csv("household_bp_diagnostic")
stopifnot(Ftest$df_num==G-1,Ftest$df_denom==df,z[[64]]$df==6,bp$df==1)
near(Ftest$f_statistic,F)
near(bp$lm_statistic,LM)
near(z[[64]]$statistic,Haus)
near(z[[64]]$p_value,pchisq(Haus,6,lower.tail=FALSE),1e-10)
near(Ftest$p_value,pf(F,G-1,df,lower.tail=FALSE),Ftest$p_value*1e-8)
near(bp$p_value,pchisq(LM,1,lower.tail=FALSE),bp$p_value*1e-8)
xb <- drop(X%*%re$b)
correlations <- c(n,G,cor(y,xb)^2,cor(y-ave(y,g),xb-ave(xb,g))^2,cor(Y,drop(Z%*%re$b))^2)
near(as.numeric(z[[71]]$rows),correlations)
near(unname(unlist(csv("re_correlations"))),correlations)
stopifnot(all(round(100*c(F,LM,Haus))==c(349,43275,1789)),
  all(trunc(1000*c(correlations[3:5],ratio))==c(88,51,288,93)))
rsq <- 1-rss/sum((y-mean(y))^2)
near(z[[11]]$r_squared,rsq)
near(z[[11]]$adjusted_r_squared,1-(1-rsq)*(n-1)/(n-k))
stopifnot(trunc(1000*rsq)!=88,trunc(1000*z[[11]]$adjusted_r_squared)==88)

# Fixed rho. Compare every transformed coordinate with group means and
# every estimate and covariance with the independent Cholesky fits.
T12 <- whiten(.12)
fixed_names <- c("q_constant","q_x","q_age","q_sex","q_size","q_farm","q_educ")
last <- tail(d$commune,1)
stopifnot(last==194)
for (j in 1:2) {
  use <- if (j==1) which(d$commune!=last) else seq_len(n)
  N <- length(use)
  f <- solve_gls(T12[use,])
  check(fixed[[j]],f$b,f$B*f$rss/f$df,N,fixed_names)
  stopifnot(identical(fixed[[j]]$df_residual,N-k),!fixed[[j]]$include_intercept)
  q <- csv(c("earlier_quasi","all_quasi")[j])
  stopifnot(identical(q$source_row,d$source_row[use]),
    all(q$commune==d$commune[use]),all(q$group_n==sizes[as.integer(g[use])]))
  theta <- 1-sqrt(.88/(1+.12*(q$group_n-1)))
  near(q$theta,theta,1e-15)
  M <- cbind(y,X)[use,]
  Q <- M-theta*apply(M,2,ave,g[use])
  near(as.matrix(q[,c("q_y",fixed_names)]),Q,1e-12)
  pred <- drop(Q[,-1]%*%f$b)
  near(q$q_fit,pred)
  near(q$q_residual,Q[,1]-pred)
}
# Every single-commune deletion compatible with the printed N, without
# selecting the one whose coefficients happen to be closest.
eligible <- levels(g)[sizes==n-4977]
omit <- sapply(eligible,function(id) {
  f <- solve_gls(T12[g!=id,])
  c(slope=f$b[[2]],stat=f$b[[2]]/sqrt(f$B[2,2]*f$rss/f$df))
})
stopifnot(length(eligible)==22,all(abs(omit[2,]-14.14)>.005))
print(apply(omit,1,range))

# Table 24.4 p. 851. Intercept first, followed by the six published slopes.
book_b <- list(c(-510,670,10,97,28,134,-90),c(-51,620,11,108,14,88,-61),
  c(-51,603,11,112,10,69,-51),c(-166,626,11,106,15,92,-63))
book_t <- list(c(134,1601,639,188,219,273,736),c(134,1576,636,188,215,272,707),
  c(109,1268,546,164,189,222,603),c(30,1414,696,213,106,158,473),
  c(8,1161,693,217,76,114,376),c(40,1339,685,209,117,169,492))
for (j in 1:2) {
  set <- c(models[1:3],fixed[j],models[5:6])
  coefs <- lapply(set[c(1,4,5,6)],function(m) 1000*field(m,"value"))
  ratios <- lapply(set,function(m) 100*abs(field(m,"statistic")))
  match_count <- function(a,b,fn) unname(mapply(function(v,w) sum(fn(v)==w),a,b))
  nearest <- match_count(coefs,book_b,round)
  chopped <- match_count(coefs,book_b,trunc)
  stats <- match_count(ratios,book_t,round)
  stopifnot(all(nearest==c(3,2,2,2)),all(chopped==c(7,c(3,5)[j],6,7)),
    all(stats==c(7,7,7,c(2,0)[j],7,7)),
    identical(which(trunc(coefs[[3]])!=book_b[[3]]),1L))
  cat("Matches for",fixed[[j]]$name,"nearest",nearest,"truncated",chopped,
    "absolute ratios",stats,"\n")
}
log <- readLines(src[2],warn=FALSE,encoding="latin1")
for (j in 1:7) {
  start <- c(161,186,211,418,277,242,327)[j]
  info <- read.table(text=gsub("[|]","",log[start+c(6,0:5)]))
  vars <- tolower(as.character(info[[1]]))
  vars[vars=="_cons"] <- "intercept"
  stopifnot(identical(vars,colnames(X)))
  near(field(models[[j]],"statistic"),info[[4]],.005)
}
cat("Verified seven program fits, two fixed-correlation checks and all 49 logged ratios.\n")
