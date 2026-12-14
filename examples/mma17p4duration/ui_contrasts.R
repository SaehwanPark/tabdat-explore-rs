# Independent R contrasts using the previously fitted coefficient vectors and
# full covariance matrices. Pass four model directories, or tests/fixtures.
args <- commandArgs(TRUE)
stopifnot(length(args) %in% 2:3, !file.exists(args[2]))
fixture <- length(args)==3
if (fixture) stopifnot(args[3]=="--fixture")
one <- function(model) {
  expfit <- model=="exponential"
  root <- file.path(args[1], if (fixture && expfit) "duration_exponential/reference" else model)
  names <- readLines(file.path(root,"parameter_names.txt"))
  values <- read.csv(file.path(root, if (expfit) "reference.csv" else "robust.csv"))
  v <- setNames(values$value,values$path)
  p <- length(names)
  q <- 40+(model!="cox")
  b <- v[sprintf("/coefficients/%d/value",seq_len(q)-1)]
  if (model=="weibull") b <- c(b,v["/shape/log_value"])
  if (model=="gompertz") b <- c(b,v["/shape/value"])
  V <- matrix(v[sprintf("/covariance_matrix/%d/%d",rep(0:(p-1),p),rep(0:(p-1),each=p))],p)
  stopifnot(all(is.finite(V)),length(b)==p,all(is.finite(b)))
  names(b)<-rownames(V)<-colnames(V)<-names
  weights <- setNames(numeric(p),names)
  weights[c("ui","rr_ui","dr_ui")] <- c(1,.5,.1)
  point <- drop(crossprod(weights,b))
  se <- drop(sqrt(crossprod(weights,V%*%weights)))
  z <- point/se
  limits <- point + qnorm(c(.025,.975))*se
  terms <- c("ui","rr_ui","dr_ui")
  joint <- drop(crossprod(b[terms],solve(V[terms,terms],b[terms])))
  pair <- terms[2:3]
  products <- drop(crossprod(b[pair],solve(V[pair,pair],b[pair])))
  out <- c(log=point,se=se,z=z,p=2*pnorm(-abs(z)),lower=limits[1],upper=limits[2],
           hr=exp(point),hr_se=exp(point)*se,hr_lower=exp(limits[1]),hr_upper=exp(limits[2]),
           joint=joint,joint_p=pchisq(joint,3,lower.tail=FALSE),
           interactions=products,interactions_p=pchisq(products,2,lower.tail=FALSE))
  cat(model,sprintf("log %.10f  SE %.10f  ratio %.10f  [%.10f, %.10f] interaction p %.10f\n",
      point,se,exp(point),exp(limits[1]),exp(limits[2]),out[["interactions_p"]]))
  data.frame(model=model,field=names(out),value=sprintf("%.17g",out))
}
results <- do.call(rbind,lapply(c("exponential","weibull","gompertz","cox"),one))
write.table(results,args[2],row.names=FALSE,quote=FALSE,sep=",")
