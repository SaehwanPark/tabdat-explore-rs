# Development-only independent Kalbfleisch--Prentice reference.
# Rscript kp_reference.R original_DTA csv_output
args<-commandArgs(TRUE);stopifnot(length(args)==2,!file.exists(args[2]))
library(survival)
raw<-foreign::read.dta(args[1],convert.factors=FALSE)
d<-data.frame(source_row=seq_len(nrow(raw)),raw,check.names=FALSE)
d$rr_ui<-d$reprate*d$ui;d$dr_ui<-d$disrate*d$ui
x<-strsplit('reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific',' ')[[1]]
stopifnot(nrow(d)>40,all(is.finite(as.matrix(d))),all(d$spell>0),
 all(as.matrix(d[paste0('censor',1:4)])%in%c(0,1)),
 all(rowSums(d[paste0('censor',1:4)])<=1),all(d$ui%in%c(0,1)),
 !anyDuplicated(d$source_row),all(vapply(1:3,function(i)sum(d[[paste0('censor',i)]])>0,logical(1))))
zero<-as.data.frame(as.list(setNames(rep(0,length(x)),x)),check.names=FALSE)
control<-coxph.control(iter.max=100,eps=1e-13,toler.chol=1e-15)

# Solve the tied-event Kalbfleisch--Prentice equation without calling survival's
# C implementation.  The returned U is the baseline cumulative-hazard jump at
# zero covariates, so its direct survivor jump is exp(-U).
kp_root<-function(w,fail,nonfail){
 target<-sum(w[nonfail]);stopifnot(is.finite(target),target>0)
 equation<-function(u)sum(w[fail]/expm1(w[fail]*u))-target
 lo<-0;hi<-1
 while(is.finite(equation(hi))&&equation(hi)>0){hi<-hi*2;stopifnot(is.finite(hi))}
 for(iter in seq_len(300)){
  mid<-(lo+hi)/2;value<-equation(mid)
  if(!is.finite(value)||value>0)lo<-mid else hi<-mid
  if(hi-lo<=.Machine$double.eps*max(1,hi))break
 }
 hi
}

grid<-sort(unique(d$spell));stopifnot(identical(grid,seq_len(max(grid))))
grid_survivors<-list();direct_survivors<-list();max_differences<-numeric(3)
for(cause in paste0('censor',1:3)){
 f<-as.formula(paste('Surv(spell,',cause,')~',paste(x,collapse='+')))
 s<-coxph(f,d,ties='breslow',robust=TRUE,x=TRUE,y=TRUE,model=TRUE,control=control)
 s<-coxph(f,d,ties='breslow',robust=TRUE,x=TRUE,y=TRUE,model=TRUE,control=control,init=coef(s))
 stopifnot(all(is.finite(coef(s))))
 # stype=1 is the direct KP survivor and ctype=1 is the Breslow tie rule.
 sf<-survfit(s,newdata=zero,se.fit=FALSE,stype=1,ctype=1,censor=TRUE)
 stopifnot(length(sf$time)==length(grid),all(sf$time==grid),all(is.finite(sf$surv)))
 w<-exp(drop(s$x%*%coef(s)));survivor<-1;direct<-numeric(length(grid))
 for(j in seq_along(grid)){
  t<-grid[j];risk<-which(d$spell>=t)
  fail<-risk[d$spell[risk]==t & d[[cause]][risk]==1]
  if(length(fail)){
   nonfail<-setdiff(risk,fail)
   survivor<-survivor*exp(-kp_root(w,fail,nonfail))
  }
  direct[j]<-survivor
 }
 max_differences[match(cause,paste0('censor',1:3))]<-max(abs(direct-sf$surv))
 grid_survivors[[cause]]<-sf$surv;direct_survivors[[cause]]<-direct
}
# Keep the independently solved roots as the exported oracle.  survfit's C
# solver is a consistency check and can differ by a few 1e-10 at long products.
stopifnot(max(max_differences)<=2e-10)
out<-data.frame(spell=c(0,grid),full_time=c(1,direct_survivors$censor1),part_time=c(1,direct_survivors$censor2),unknown_job=c(1,direct_survivors$censor3),check.names=FALSE)
options(digits=17);write.csv(out,args[2],row.names=FALSE,quote=FALSE)
cat('Independent KP reference N',nrow(d),'rows',nrow(out),'max root-vs-survfit',paste(format(max_differences,digits=17),collapse=' '),'last survivors',paste(format(unlist(out[nrow(out),-1]),digits=17),collapse=' '),'\n')
