# Independent numeric controls. verify.py supplies the common resample indices.
options(digits=17)
args <- commandArgs(TRUE)
stopifnot(length(args)==2)
out <- args[2]
result <- list()
emit <- function(path, value) {
  stopifnot(length(value)==1, is.finite(value), is.null(result[[path]]))
  result[[path]] <<- unname(value)
}
save_frame <- function(data, file) {
  write.csv(data, file.path(out, file), quote=FALSE, row.names=FALSE, na="")
}
tail2 <- function(x, df=Inf) 2*pt(-abs(x), df)
report <- function(model, beta, V, n, df=Inf) {
  emit(paste0(model,"/observation_count"), n)
  for (i in seq_along(beta)) {
    se <- sqrt(V[i,i])
    t <- beta[i]/se
    base <- paste0(model,"/coefficients/",i-1,"/")
    emit(paste0(base,"value"), beta[i])
    emit(paste0(base,"standard_error"), se)
    emit(paste0(base,"statistic"), t)
    emit(paste0(base,"p_value"), tail2(t, df))
    for (j in seq_along(beta)) {
      emit(paste(model,"covariance_matrix",i-1,j-1,sep="/"), V[i,j])
    }
  }
}
d <- read.csv(args[1])
stopifnot(nrow(d)==640, !anyDuplicated(d[c("worker","year")]))
d$logpay <- log(d$pay)
entry <- subset(d,year==1)
w <- na.omit(entry[c("worker","logpay","training","skill","offer")])
n <- nrow(w)
df <- n-3
stopifnot(n==158, identical(w$worker,setdiff(1:160,c(7L,43L))))
ols <- lm(logpay~training+skill, w)
hc1 <- function(fit) sandwich::vcovHC(fit,type="HC1")
report("ols",coef(ols),hc1(ols),n,df)
# Just identified IV with HC1 computed from structural residuals.
X <- model.matrix(~skill+training,w)
Z <- model.matrix(~skill+offer,w)
A <- solve(crossprod(Z,X))
iv <- drop(A %*% crossprod(Z,w$logpay))
u <- drop(w$logpay-X%*%iv)
V <- A %*% crossprod(Z*u) %*% t(A)*n/df
report("iv",iv,V,n,df)
first <- lm(training~skill+offer,w)
f <- coef(first)[3]^2/hc1(first)[3,3]
emit("first/rows/0/f_statistic",f)
emit("first/rows/0/p_value",pf(f,1,df,lower.tail=FALSE))
ar <- function(b) {
  fit <- lm(I(logpay-b*training)~skill+offer,w)
  unname(coef(fit)[3]^2/hc1(fit)[3,3])
}
emit("ar/statistic",ar(0))
emit("ar/p_value",pchisq(ar(0),1,lower.tail=FALSE))
diff_ar <- function(b) ar(b)-qchisq(.95,1)
emit("set/intervals/0/lower",uniroot(diff_ar,c(-1,iv[3]),tol=1e-12)$root)
emit("set/intervals/0/upper",uniroot(diff_ar,c(iv[3],1),tol=1e-12)$root)
iv_fit <- function(z) iv[1]+iv[2]*z$skill+iv[3]*z$training
grid <- data.frame(training=(30:70)/10,skill=0)
save_frame(data.frame(grid,ordinary=predict(ols,grid),instrumented=iv_fit(grid)), "profiles.csv")

# Hall-Sheather IID spacing and common-draw pairs bootstrap.
med <- quantreg::rq(logpay~training+skill,w,tau=.5,method="br")
iid <- summary(med,se="iid",hs=TRUE,covariance=TRUE)
report("median",coef(med),iid$cov,n)
emit("median/check_loss",.5*sum(abs(residuals(med))))
qs <- c(.25,.75)
slopes <- function(s) as.vector(coef(quantreg::rq(logpay~training+skill,s,tau=qs,method="br")))
draws <- as.matrix(read.csv(file.path(out,"rows.csv"),header=FALSE))
stopifnot(identical(dim(draws),c(199L,158L)),min(draws)>=1,max(draws)<=n)
boot <- t(apply(draws,1,function(rows) slopes(w[rows,])))
beta <- slopes(w)
cov_boot <- cov(boot)
for (i in 1:6) {
  base <- paste0("boot/coefficients/",i-1,"/")
  emit(paste0(base,"estimate"), beta[i])
  emit(paste0(base,"standard_error"), sd(boot[,i]))
  emit(paste0(base,"bootstrap_mean"), mean(boot[,i]))
  for (j in 1:6) {
    emit(paste("boot/covariance_matrix",i-1,j-1,sep="/"),cov_boot[i,j])
  }
}
delta <- beta[5]-beta[2]
se <- sd(boot[,5]-boot[,2])
emit("boot/contrast/estimate",delta)
emit("boot/contrast/standard_error",se)
emit("boot/contrast/p_value",tail2(delta/se))
emit("boot/contrast/ci_lower",delta-qnorm(.975)*se)
emit("boot/contrast/ci_upper",delta+qnorm(.975)*se)
save_frame(data.frame(replicate=rep(1:199,each=6),observation_count=n,
  coefficient_index=rep(0:5,199),term=paste0("q",rep(qs,each=3),":",
  c("intercept","training","skill")),estimate=as.vector(t(boot))),"draws.csv")

# Independent score and marginal-effect checks. The offset is held fixed.
binary <- glm(promoted~offer+skill,entry,family=binomial(),control=glm.control(epsilon=1e-13))
count <- glm(visits~offer+skill+offset(log(days)),entry,
             family=poisson(),control=glm.control(epsilon=1e-13))
stopifnot(identical(as.integer(rownames(model.frame(binary))),1L+4L*(setdiff(1:160,c(43L,57L))-1L)),
          identical(as.integer(rownames(model.frame(count))),1L+4L*(setdiff(1:160,c(43L,72L))-1L)))
for (kind in c("logit","poisson")) {
  fit <- if (kind=="logit") binary else count
  mu <- fitted(fit)
  design <- model.matrix(fit)
  b <- coef(fit)
  # Evaluate the information at the final coefficients.
  response <- if (kind=="logit") plogis else exp
  gradient <- if (kind=="logit") mu*(1-mu) else mu
  V <- solve(crossprod(design,design*gradient))
  report(kind,b,V,nobs(fit))
  emit(paste0(kind,"/log_likelihood"),as.numeric(logLik(fit)))
  for (j in 2:3) {
    effect <- function(par) {
      p <- response(drop(design%*%par)+if(is.null(fit$offset)) 0 else fit$offset)
      par[j]*mean(if(kind=="logit") p*(1-p) else p)
    }
    # Central differences check both the fitted response and slope contributions.
    direction <- diag(length(b))*1e-5
    g <- apply(direction,1,function(h)(effect(b+h)-effect(b-h))/2e-5)
    name <- paste0(kind,"_ame/effects/",j-2,"/")
    emit(paste0(name,"value"),effect(b))
    emit(paste0(name,"standard_error"),sqrt(drop(t(g)%*%V%*%g)))
  }
}
risk <- fitted(binary)
cuts <- sort(risk)[ceiling(seq_len(7)*length(risk)/8)]
groups <- cut(risk,c(-Inf,cuts,Inf))
pred <- tapply(risk,groups,sum)
events <- tapply(binary$y,groups,sum)
sizes <- as.numeric(table(groups))
hl <- sum((events-pred)^2/(pred*(1-pred/sizes)))
emit("gof/statistic",hl)
emit("gof/p_value",pchisq(hl,6,lower.tail=FALSE))
mu <- fitted(count)
score <- sum((count$y-mu)^2-count$y)/2
variance <- sum(mu^2)/2
emit("dispersion/score",score)
emit("dispersion/score_variance",variance)
emit("dispersion/statistic",score/sqrt(variance))
emit("dispersion/p_value",pnorm(-score/sqrt(variance)))
newX <- cbind(1,entry$offer,entry$skill)
idx <- drop(newX%*%coef(count))+log(entry$days)
width <- qnorm(.975)*sqrt(rowSums((newX%*%V)*newX))
save_frame(data.frame(worker=entry$worker,ols_fit=predict(ols,entry),iv_fit=iv_fit(entry),
  median_fit=drop(cbind(1,entry$training,entry$skill)%*%coef(med)),
  promotion=predict(binary,entry,type="response"),expected_visits=exp(idx),
  expected_visits_lower=exp(idx-width),expected_visits_upper=exp(idx+width)),"entry_predictions.csv")

# Demean each regressor and outcome on the complete panel sample.
s <- subset(d,!is.na(logpay))
demean <- function(x) x-ave(x,s$worker)
U <- cbind(demean(s$training),demean(s$year))
within <- lm.fit(U,demean(s$logpay))
G <- length(unique(s$worker))
N <- nrow(s)
stopifnot(N==638,G==160)
bread <- solve(crossprod(U))
scores <- rowsum(U*within$residuals,s$worker)
sandwich <- bread%*%crossprod(scores)%*%bread * (G/(G-1))*((N-1)/(N-2))
report("fe",coef(within),sandwich,N,G-1)
xb <- drop(cbind(d$training,d$year)%*%coef(within))
alpha <- tapply(s$logpay-xb[!is.na(d$logpay)],s$worker,mean)
fitted_pay <- xb+alpha[d$worker]
emit("fe/common_intercept",mean(alpha[s$worker]))
emit("fe/root_mse",sqrt(sum(within$residuals^2)/(N-G-2)))
save_frame(data.frame(worker=d$worker,year=d$year,conditional=fitted_pay,
  residual=d$logpay-fitted_pay),"panel_predictions.csv")
save_frame(data.frame(path=names(result),value=unlist(result)),"reference.csv")
