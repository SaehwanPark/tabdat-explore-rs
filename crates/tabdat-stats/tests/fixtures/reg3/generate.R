# Run in the fixture directory with R 4.6.2.
source("../../../../../examples/klein-reg3/reference.R")
set.seed(1906)
n <- 60L
a <- rnorm(n)
b <- rnorm(n)
c <- rnorm(n)
z <- rnorm(n)
e <- rnorm(n)
v <- 0.45*e + rnorm(n)
t <- 0.4*a - 0.6*b + 0.9*z + 0.5*e + rnorm(n)
y <- (1 + 0.35*(2+0.7*b+v) + 0.75*a + 0.3*t + e)/(1-0.35*0.24)
w <- 2 + 0.24*y + 0.7*b + v
h <- 1-0.35*c + 0.6*a + 0.4*e + rnorm(n)
d <- data.frame(id=seq_len(n), y,w,a,t,b,h,c,z)
d$a[3] <- d$y[8] <- d$z[17] <- d$h[23] <- NA
write.table(d,"sample.csv",sep=",",na="",quote=FALSE,row.names=FALSE)
d <- read.csv("sample.csv")
for (iterate in c(FALSE,TRUE)) {
  system_iv(d,list(y~w+a+t,w~y+b,h~c+a),c("a","b","c","z"),c("y","w","t"),
    if(iterate)"iterated" else "single",c(0,1,0,0,0,-1,0,0,0,0),c(2,6,9),iterate)
}
