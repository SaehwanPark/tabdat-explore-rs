# Same 1,000 outcomes and standardized noise draws at every ratio.
use first_replicate.csv
isid id
logit event w0
eivlogit event w0, uniform01 ratio(0)
predict w0_pr, pr interval
predict w0_se, pr se
logit event w004
eivlogit event w004, uniform01 ratio(0.04)
predict w004_pr, pr interval
predict w004_se, pr se
logit event w025
eivlogit event w025, uniform01 ratio(0.25)
predict w025_pr, pr interval
predict w025_se, pr se
logit event w1
predict naive_pr, pr
eivlogit event w1, uniform01 ratio(1)
predict w1_pr, pr interval
predict w1_se, pr se
logit event w4
eivlogit event w4, uniform01 ratio(4)
predict w4_pr, pr interval
predict w4_se, pr se
logit event w9
eivlogit event w9, uniform01 ratio(9)
predict w9_pr, pr interval
predict w9_se, pr se

# At equal noise and signal variance, compare sandwich inference.
eivlogit event w1, uniform01 ratio(1) robust
predict robust_pr, pr interval
predict robust_se, pr se
export correction.csv

# Compare conditional probabilities on the observed proxy scale.
label variable w1 "Measured predictor"
label variable naive_pr "Ordinary logit"
label variable w1_pr "Integrated logit"
label variable w1_pr_lower "Lower 95%"
label variable w1_pr_upper "Upper 95%"
line naive_pr w1_pr w1_pr_lower w1_pr_upper w1, title("Predicted probability at equal noise and signal variance") saving("probabilities.svg") noopen
