# Conditional mean uncertainty for the Table 20.5 design with
# audited person clusters. The mean and log mean use the same covariance.
use mma20p1count_person.csv
isid prepared_row
isid original_row
isid person_id study_year

poisson MDU LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, cluster(person_id)
test LC IDP
predict poisson_xb, xb interval
predict poisson_xb_se, stdp
predict poisson_mu, mu interval
predict poisson_mu_se, mu se

nbreg MDU LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, cluster(person_id)
test LC IDP
predict nb2_xb, xb interval
predict nb2_xb_se, xb se
predict nb2_mu, mu interval
predict nb2_mu_se, mu se
export count_means.csv
