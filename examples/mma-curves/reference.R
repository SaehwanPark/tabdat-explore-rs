# Development-only baselines for the supplied source grids.
options(digits=17)
z <- (-125:125)/50
inside <- as.integer(abs(z)<1)
wide <- as.integer(abs(z)<sqrt(5))
u <- pmax(1-z^2,0)
K <- data.frame(z,abszltone=inside,kuniform=inside/2,
                ktriangular=pmax(1-abs(z),0),kepanechnikov=3*u/4,
                abszltsqrtfive=wide,kepanstata=3*pmax(5-z^2,0)/(20*sqrt(5)),
                kquartic=15*u^2/16,ktriweight=35*u^3/32,
                ktricubic=70*pmax(1-abs(z)^3,0)^3/81,kgaussian=dnorm(z),
                k4thordergauss=(3-z^2)*dnorm(z)/2,
                k4thorderquartic=15*u*(3-7*z^2)/32)
write.csv(K,"kernels_ref.csv",row.names=FALSE)
c <- (49:-50)/25
normal <- data.frame(c,cdf=pnorm(c),density=dnorm(c),
                     mills=exp(dnorm(c,log=TRUE)-pnorm(c,log.p=TRUE)))
write.csv(normal,"mills_ref.csv",row.names=FALSE)
t <- (1:800)/10
# R uses a time scale, while the source specifies the cumulative hazard rate.
scale <- 0.01^(-1/1.5)
f <- dweibull(t,shape=1.5,scale=scale)
S <- pweibull(t,shape=1.5,scale=scale,lower.tail=FALSE)
W <- data.frame(t,survival=S,density=f,hazard=f/S,
                cumulative=-pweibull(t,shape=1.5,scale=scale,lower.tail=FALSE,log.p=TRUE))
write.csv(W,"weibull_ref.csv",row.names=FALSE)
