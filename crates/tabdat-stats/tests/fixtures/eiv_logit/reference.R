# Development reference for one uniformly distributed latent covariate.
# Composite Simpson quadrature on the full support, BFGS and numerical
# score derivatives deliberately differ from the native estimator.
reference_me <- function(y,w,ratio,robust=FALSE,panels=512L){
  n <- length(y)
  s <- sqrt(ratio/12)
  if (ratio==0){
    node <- w
    mix <- function(x) x
  }else{
    stopifnot(panels%%2==0)
    node <- seq(0,1,length.out=panels+1L)
    weight <- rep(c(2,4),length.out=length(node))
    weight[c(1L,length(node))] <- 1
    mat <- sweep(dnorm(outer(w,node,"-"),sd=s),2,weight,"*")
    mat <- mat/rowSums(mat)
    mix <- function(x) mat%*%x
  }
  probability <- function(b) drop(mix(plogis(b[1]+b[2]*node)))
  loss <- function(b) -sum(dbinom(y,1,probability(b),log=TRUE))
  derivative <- function(b){
    p <- plogis(b[1]+b[2]*node)
    h <- p*(1-p)
    mix(cbind(h,h*node))
  }
  scores <- function(b){
    q <- probability(b)
    derivative(b)*((y-q)/(q*(1-q)))
  }
  grad <- function(b) -colSums(scores(b))
  hessian <- function(b){
    sapply(1:2,function(j){
      diff <- function(delta){
        shift <- diag(2)[j,]*delta
        (grad(b+shift)-grad(b-shift))/(2*delta)
      }
      (4*diff(0.0001)-diff(0.0002))/3
    })
  }
  fit <- optim(c(qlogis(mean(y)),0),loss,grad,method="BFGS",
               control=list(reltol=1e-13,maxit=500))
  stopifnot(fit$convergence==0)
  b <- fit$par
  for(i in 1:2) b <- b-drop(solve(hessian(b),grad(b)))
  info <- hessian(b)
  stopifnot(max(abs(grad(b)))<1e-8,min(eigen(info,symmetric=TRUE)$values)>0)
  V <- solve((info+t(info))/2)
  if (robust) V <- V%*%crossprod(scores(b))%*%V*(n/(n-1))
  V <- unname(V)
  se <- sqrt(diag(V))
  z <- b/se
  q <- probability(b)
  d <- derivative(b)
  sd <- sqrt(rowSums((d%*%V)*d))
  half <- qnorm(.975)*sd/(q*(1-q))
  ll0 <- sum(dbinom(y,1,mean(y),log=TRUE))
  if(ratio>0){
    for(i in unique(c(which.min(w),which.max(w),1,which.min(abs(w-.5))))){
      num <- integrate(function(x) plogis(b[1]+b[2]*x)*dnorm(x,w[i],s),
                       0,1,rel.tol=1e-12,abs.tol=1e-14)$value
      den <- integrate(function(x) dnorm(x,w[i],s),0,1,rel.tol=1e-12,abs.tol=1e-14)$value
      stopifnot(abs(q[i]-num/den)<2e-9)
    }
  }
  r <- c(n=n,events=sum(y),ll=-loss(b),ll0=ll0,brier=mean((q-y)^2),
         a=b[1],b=b[2],se0=se[1],se1=se[2],z0=z[1],z1=z[2],
         p0=2*pnorm(-abs(z[1])),p1=2*pnorm(-abs(z[2])),
         lo0=b[1]-qnorm(.975)*se[1],hi0=b[1]+qnorm(.975)*se[1],
         lo1=b[2]-qnorm(.975)*se[2],hi1=b[2]+qnorm(.975)*se[2],
         v00=V[1,1],v01=V[1,2],v10=V[2,1],v11=V[2,2])
  list(fit=r,pred=cbind(pr=q,se=sd,lo=plogis(qlogis(q)-half),hi=plogis(qlogis(q)+half)))
}

save_reference <- function(fit,path){
  write.csv(data.frame(key=names(fit$fit),value=sprintf("%.17g",fit$fit)),paste0(path,".csv"),row.names=FALSE,quote=FALSE)
  write.csv(as.data.frame(lapply(as.data.frame(fit$pred),function(v)sprintf("%.17g",v))),paste0(path,"_pred.csv"),row.names=FALSE,quote=FALSE)
}

if (sys.nframe()==0){
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L)
  root <- args[1]
  id <- 1:32
  w <- id/33
  y <- as.integer(id %in% c(2,7,10,12,14,15,18,19,21,22,24,25,26,28,29,30,31))
  mixed <- w*1.7-0.35
  write.csv(data.frame(y=y,w=sprintf("%.17g",w),mixed=sprintf("%.17g",mixed),wide=sprintf("%.17g",2*mixed-0.5)),
    file.path(root,"inputs.csv"),quote=FALSE,row.names=FALSE)
  for (name in c("clean","low","moderate","robust","high")){
    ratio <- switch(name,clean=0,low=0.04,moderate=1,robust=1,high=4)
    x <- if (name%in%c("clean","low")) w else if (name=="high") 2*mixed-0.5 else mixed
    fit <- reference_me(y,x,ratio,robust=name=="robust",panels=1024L)
    save_reference(fit,file.path(root,name))
    print(fit$fit[c("a","b","ll","se1")])
  }
}
