# R survival 3.8, exponential AFT coefficients have the opposite sign.
library(survival)
id <- 1:72
d <- data.frame(t=(1+(id*17+id^2)%%31)/4, event=as.integer((id*7)%%13<8),
                x=((id*11)%%19)/8, z=as.integer((id*5)%%7<3),
                site=paste0("s",1+(id-1)%%12))
write.table(d,"input.csv",row.names=FALSE,quote=FALSE,sep=",")
fit <- function(intercept) {
  f <- if (intercept) Surv(t,event)~x+z else Surv(t,event)~0+x+z
  x <- model.matrix(f,d)
  control <- survreg.control(rel.tolerance=1e-13,maxiter=100)
  model <- survreg(f,d,dist="exponential",control=control)
  row <- survreg(f,d,dist="exponential",robust=TRUE,control=control)
  site <- survreg(f,d,dist="exponential",cluster=site,robust=TRUE,control=control)
  b <- -coef(model)
  xb <- drop(x%*%b)
  h <- d$t*exp(xb)
  bread <- solve(crossprod(x,h*x))
  scores <- x*(d$event-h)
  cluster_scores <- rowsum(scores,d$site)
  sandwich <- function(u) bread%*%crossprod(u)%*%bread
  stopifnot(max(abs(bread-model$var))<1e-8,
            max(abs(row$var-sandwich(scores)))<1e-8,
            max(abs(site$var-sandwich(cluster_scores)))<1e-8)
  null <- if (intercept) as.numeric(logLik(survreg(Surv(t,event)~1,d,dist="exponential"))) else -sum(d$t)
  ll <- as.numeric(logLik(model))
  cst <- sum(d$event*log(d$t))
  lr <- 2*(ll-null)
  unlist(list(beta=unname(b),model=as.vector(model$var),row=as.vector(row$var)*72/71,
    site=as.vector(site$var)*12/11,ll=ll,normalized=ll+cst,null=null,nullnorm=null+cst,
    lr=lr,p=pchisq(lr,2,lower.tail=FALSE),xb=xb[1],hazard=exp(xb[1]),H=h[1],s=exp(-h[1])))
}
for (i in 0:1) {
  v <- fit(i==1)
  write.table(data.frame(field=names(v),value=sprintf("%.17g",v)),
    if (i==1) "intercept.csv" else "noconstant.csv",sep=",",quote=FALSE,row.names=FALSE)
}
