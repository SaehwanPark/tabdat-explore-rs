#!/usr/bin/env Rscript
# Reconstruct the original two blocks without using native output as input.
# R integers are signed, so XOR the two 16-bit halves separately.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==1,!file.exists(args[1]))
dir.create(args[1])
xor32 <- function(a,b) {
  bitwXor(a%%65536,b%%65536) + 65536*bitwXor(floor(a/65536),floor(b/65536))
}
x <- 10101
y <- 521288629
z <- 362436069
w <- 2262615
u <- numeric(500)
for (i in seq_along(u)) {
  x <- (69069*x+1234567)%%2^32
  y <- xor32(y,(y*8192)%%2^32)
  y <- xor32(y,floor(y/131072))
  y <- xor32(y,(y*32)%%2^32)
  z <- 65184*(z%%65536)+floor(z/65536)
  w <- 63663*(w%%65536)+floor(w/65536)
  u[i] <- ((x+y+z+65536*w)%%2^32)/2^32
}
u <- tail(u,400)
stopifnot(all(u>0 & u<1))
float <- function(v) readBin(writeBin(as.double(v),raw(),size=4),"numeric",n=length(v),size=4)
i <- 1:200
e <- float(1000*qnorm(u[i]))
lnwage <- float(2.75+0.6*qnorm(u[i+200]))
ystar <- float(-2500+1000*lnwage+e)
ytrunc <- ifelse(ystar<0,NA,ystar)
ycens <- pmax(0,ystar)
dy <- as.integer(ycens>0)
xb <- float(-2500+1000*lnwage)
sigma <- 1000
capphixb <- float(pnorm(xb/sigma))
phixb <- float(dnorm(xb/sigma))
lamda <- float(phixb/capphixb)
eytrunc <- float(xb+sigma*lamda)
eycens <- float(capphixb*eytrunc)
stopifnot(sum(dy)==130,all(eytrunc>eycens),all(eycens>pmax(0,xb)))
out <- data.frame(source_row=i,e,lnwage,ystar,ytrunc,ycens,dy,xb,sigma,capphixb,phixb,lamda,eytrunc,eycens)
stats <- t(vapply(out[-1],function(v) {
  v <- v[!is.na(v)]
  c(n=length(v),mean=mean(v),sd=sd(v),minimum=min(v),maximum=max(v))
},numeric(5)))
# Emit 17 significant digits for exact binary64 round trips.
emit <- function(d,name) {
  for (j in seq_along(d)) if(is.numeric(d[[j]])) {
    d[[j]] <- ifelse(is.na(d[[j]]),"",sprintf("%.17g",d[[j]]))
  }
  write.csv(d,file.path(args[1],name),row.names=FALSE,quote=FALSE)
}
emit(data.frame(draw_index=seq_along(u),u,z=qnorm(u)),"uniforms.csv")
emit(out,"means.csv")
emit(data.frame(variable=rownames(stats),stats),"summaries.csv")
cat(R.version.string,"checked",nrow(out),"generated rows and",length(u),"normal transforms\n")
