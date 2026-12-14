# Run in this fixture directory.
source("../../../../../examples/mma13p2bayesgibbs/sureg/reference.R")
i <- 1:48
u <- ((i*11)%%19-9)/7
w <- ((i*i)%%23-11)/5
a <- (i%%9-4)/4
b <- i%%4
c3 <- (i*3)%%7-2
d <- data.frame(id=i,a,b,c3,
  y1=1+2*a+0.1*b+u,
  y2=0.5-b+0.4*u+w,
  y3=1+0.3*c3+0.7*a-0.5*u+0.2*w+(i%%5-2)/4)
d$y1[2] <- NA
d$c3[11] <- NA
d$b[47] <- NA
write.table(d,"sample.csv",sep=",",quote=FALSE,row.names=FALSE,na="")
sur_reference(read.csv("sample.csv"),list(y1~a+b,y2~b,y3~c3+a),
  "system",c(0,1,0,0,0,0,0,-1),c(2,5,8))
sur_reference(read.csv("sample.csv"),list(y1~a+b,y2~b,y3~c3+a),
  "iterated",c(0,1,0,0,0,0,0,-1),c(2,5,8),iterated=TRUE)
