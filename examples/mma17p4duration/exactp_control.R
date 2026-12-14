# Run at the repository root on the redistributable 400-spell control.
# This small design also fits directly with R survival's exact recursion.
library(survival)
d <- read.csv("tests/fixtures/duration_exponential/input.csv")
d$rr_ui <- d$ui*d$reprate
d$dr_ui <- d$ui*d$disrate
terms <- readLines("tests/fixtures/cox/parameter_names.txt")
f <- reformulate(terms,"Surv(spell,censor1)")
fit <- coxph(f,data=d,ties="exact",x=TRUE,y=TRUE,
             control=coxph.control(eps=1e-13,toler.chol=1e-15,iter.max=100))
v <- read.csv("tests/fixtures/cox/exactp/model.csv")
s <- read.csv("tests/fixtures/cox/exactp/model_summary.csv")
stopifnot(fit$n==400,fit$nevent==120,identical(names(fit$coefficients),terms),
          identical(v$term,terms),identical(d$source_row,seq_len(nrow(d))),
          all(fit$x==as.matrix(d[terms])),all(fit$y[,1]==d$spell),all(fit$y[,2]==d$censor1))
errors <- c(slopes=max(abs(fit$coefficients-v$b)),
            covariance=max(abs(fit$var-as.matrix(v[,8:47]))),
            loglik=max(abs(fit$loglik-c(s$null,s$ll))))
print(errors)
stopifnot(max(errors)<1e-9)
