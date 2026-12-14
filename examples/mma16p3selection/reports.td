# MMA Table 16.1, p. 554. Save both equations while their fits are current.
use mma16p3selection.csv
probit DMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
estimates store twoparta
predict twopart_probability, pr
regress LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK if DMED == 1
estimates store twopartb
predict twopart_lnmed_xb, xb
heckman LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, selectdep(DMED) select(LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK)
estimates store heckmle
predict ml_lnmed_xb, xb
predict ml_selection_probability, pr
predict ml_inverse_mills, mills
predict ml_lnmed_ycond, ycond
heckman LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, selectdep(DMED) select(LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK) twostep
estimates store heck2step
predict twostep_lnmed_xb, xb
predict twostep_selection_probability, pr
predict twostep_inverse_mills, mills
predict twostep_lnmed_ycond, ycond

estimates table twoparta twopartb, criteria
estimates table heck2step heckmle, criteria
export mma16p3selection_predictions.csv
