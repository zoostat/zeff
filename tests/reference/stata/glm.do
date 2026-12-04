* Stata's commands for the models of a 0 or 1 outcome that the catalogue pairs with a Stata
* command (Engine and Project Specification, section 13; release 0.10.0, step 46i): glm,
* curve, confusion and calibration. Each section fits the models of the R script named in it
* on the same file, so that a line of out/glm.csv stands beside a value the engine is already
* held to: a generated design of 400 rows, the shipped wages and staff
* (packages/tier1/datasets/data) and Mroz's data (tests/reference/data/mroz.csv).
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines; a stored matrix under a wrong name stops the script.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/glm.do

do tests/reference/stata/common.do
zopen "glm"

* The table an estimation command leaves in r(table), which must still be in memory: for
* each term the estimate, the standard error, the z, the p-value and the two limits at 95%;
* then the counts and the likelihood of the fit. The base level of a category is in the
* table with an estimate of 0 and no standard error, and is written so.
capture program drop zfit
program define zfit
    args function dataset model
    tempname T
    matrix `T' = r(table)
    local names : colfullnames `T'
    local k = colsof(`T')
    forvalues j = 1/`k' {
        local name : word `j' of `names'
        zput "`function'" "`dataset'" "`model': _b[`name']" "`T'[1, `j']"
        zput "`function'" "`dataset'" "`model': _se[`name']" "`T'[2, `j']"
        zput "`function'" "`dataset'" "`model': z[`name']" "`T'[3, `j']"
        zput "`function'" "`dataset'" "`model': p[`name']" "`T'[4, `j']"
        zput "`function'" "`dataset'" "`model': ll[`name']" "`T'[5, `j']"
        zput "`function'" "`dataset'" "`model': ul[`name']" "`T'[6, `j']"
    }
    zput "`function'" "`dataset'" "`model': e(N)" "e(N)"
    zput "`function'" "`dataset'" "`model': e(ll)" "e(ll)"
    zput "`function'" "`dataset'" "`model': e(N_clust)" "e(N_clust)"
end

* The stored results of estat classification, as proportions: Stata stores percentages.
capture program drop zclass
program define zclass
    args dataset model
    zput "confusion" "`dataset'" "`model': accuracy" "r(P_corr) / 100"
    zput "confusion" "`dataset'" "`model': sensitivity" "r(P_p1) / 100"
    zput "confusion" "`dataset'" "`model': specificity" "r(P_n0) / 100"
    zput "confusion" "`dataset'" "`model': positive predictive value" "r(P_1p) / 100"
    zput "confusion" "`dataset'" "`model': negative predictive value" "r(P_0n) / 100"
end

* The stored results of estat gof with groups.
capture program drop zgof
program define zgof
    args dataset model
    zput "calibration" "`dataset'" "`model': Hosmer-Lemeshow chi2" "r(chi2)"
    zput "calibration" "`dataset'" "`model': df" "r(df)"
    zput "calibration" "`dataset'" "`model': p" "r(p)"
    zput "calibration" "`dataset'" "`model': groups" "r(m)"
    zput "calibration" "`dataset'" "`model': n" "r(N)"
end

* Newton's iterations are carried further than Stata's own rule asks, since the R references
* are iterated to the maximum itself.
local tight tolerance(1e-10) ltolerance(1e-13) nrtolerance(1e-12)

* == glm == Stata: logit, probit, glm with family(binomial)
* The fits of binary.R: the logit and the probit of a generated design of 400 rows, whose
* every value is made by whole-number arithmetic, of union on the shipped wages, and of
* Mroz's labour-force data; then robust and clustered errors and the weights.
* logit and probit give the estimates of Zeff's glm with family: binomial; glm with
* family(binomial) gives the same, with the deviance.
* Standard errors. Under the logit link the observed and the expected information are one
* matrix, and Stata's errors are Zeff's. Stata's probit takes its errors from the observed
* information, where Zeff, like R, takes the expected: they differ slightly, and glm with
* link(probit) and vce(eim) is written beside probit as the fit that takes the expected.
* vce(robust) carries N / (N - 1), where Zeff's se: robust is HC1 with N / (N - k): Stata's
* robust errors are Zeff's times the square root of (N - k) / (N - 1). vce(cluster g) carries
* G / (G - 1) alone, where Zeff adds (N - 1) / (N - k), the same square root; binary.R holds
* Stata's matrix as cluster_default. Stata's logit has no hc2 or hc3.
* Weights. [fweight =] is weight_type: frequency. [pweight =] is weight_type: sampling, with
* robust errors without asking, and its log pseudo-likelihood is that of the weights as
* given, where Zeff scales them to sum to the rows: the estimates and errors are compared and
* the likelihood is not. Stata's logit takes no analytic weights, and Zeff refuses them.
* glm stores e(aic) as the AIC over N and e(bic) from the deviance, neither of which is
* Zeff's; the criteria of Zeff are those of estat ic, in results.do.
* CHECK: that vce(eim) is accepted by glm with the probit link and gives the expected
* information; that the three tolerances are accepted by logit, probit and glm together.
clear
set obs 400
generate long i = _n - 1
generate double x1 = mod(i, 17) / 4 - 2
generate double x2 = mod(i * 37, 23) / 5 - 2.2
generate long threshold = 4 + floor(mod(i, 17) / 3) - floor(mod(i * 37, 23) / 6)
generate byte y = mod(i * 7919, 11) < threshold
logit y x1 x2, `tight'
zfit "glm" "generated_400" "y ~ x1 + x2, logit"
probit y x1 x2, `tight'
zfit "glm" "generated_400" "y ~ x1 + x2, probit, observed information"
glm y x1 x2, family(binomial) link(logit) `tight'
zfit "glm" "generated_400" "y ~ x1 + x2, logit, by glm"
zput "glm" "generated_400" "y ~ x1 + x2, logit, by glm: deviance" "e(deviance)"
glm y x1 x2, family(binomial) link(probit) vce(eim) `tight'
zfit "glm" "generated_400" "y ~ x1 + x2, probit, expected information"
zput "glm" "generated_400" "y ~ x1 + x2, probit, expected information: deviance" "e(deviance)"

zdata "packages/tier1/datasets/data/wages.csv"
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
forvalues level = 1/12 {
    local name : label (ind) `level'
    zputs "glm" "wages" "level `level' of ind" "`name'"
}
logit union educ exper female, `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit"
probit union educ exper female, `tight'
zfit "glm" "wages" "union ~ educ + exper + female, probit, observed information"
glm union educ exper female, family(binomial) link(logit) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, by glm"
zput "glm" "wages" "union ~ educ + exper + female, logit, by glm: deviance" "e(deviance)"
glm union educ exper female, family(binomial) link(probit) vce(eim) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, probit, expected information"
zput "glm" "wages" "union ~ educ + exper + female, probit, expected information: deviance" "e(deviance)"

logit union educ exper female, vce(robust) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, vce(robust)"
logit union educ exper female, vce(cluster worker) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, vce(cluster worker)"
probit union educ exper female, vce(robust) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, probit, vce(robust)"
probit union educ exper female, vce(cluster worker) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, probit, vce(cluster worker)"
logit union educ exper female i.ind, vce(cluster worker) `tight'
zfit "glm" "wages" "union ~ educ + exper + female + industry, logit, vce(cluster worker)"

* The frequency weight of binary.R: 1, 2, 3 in turn down the rows of the file.
generate byte copies = mod(_n - 1, 3) + 1
logit union educ exper female [fweight = copies], `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, weights: copies, frequency"
probit union educ exper female [fweight = copies], `tight'
zfit "glm" "wages" "union ~ educ + exper + female, probit, weights: copies, frequency, observed information"
logit union educ exper female [pweight = hours], `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, weights: hours, sampling"
logit union educ exper female [pweight = hours], vce(cluster worker) `tight'
zfit "glm" "wages" "union ~ educ + exper + female, logit, weights: hours, sampling, vce(cluster worker)"

zdata "tests/reference/data/mroz.csv"
logit inlf nwifeinc educ exper expersq age kidslt6 kidsge6, `tight'
zfit "glm" "mroz" "inlf ~ nwifeinc + educ + exper + expersq + age + kidslt6 + kidsge6, logit"
probit inlf nwifeinc educ exper expersq age kidslt6 kidsge6, `tight'
zfit "glm" "mroz" "inlf ~ nwifeinc + educ + exper + expersq + age + kidslt6 + kidsge6, probit, observed information"
glm inlf nwifeinc educ exper expersq age kidslt6 kidsge6, family(binomial) link(probit) vce(eim) `tight'
zfit "glm" "mroz" "inlf ~ nwifeinc + educ + exper + expersq + age + kidslt6 + kidsge6, probit, expected information"

* == curve == Stata: lroc
* The area under the ROC curve for fits of curve.R on the shipped wages and on Mroz's data.
* lroc after a fit gives the area, r(area), on the rows of the fit, a tie between a one and a
* nought counted half, as Zeff counts it; nograph keeps it from drawing. It takes frequency
* weights as Zeff does and gives no curve after sampling weights. Zeff's interval of the area
* is DeLong's; in Stata that is roctab on the fitted probabilities, which is written beside
* lroc. The points of the curve, the precision-recall curve and the average precision have no
* stored result in Stata and no line here.
* CHECK: that roctab's default standard error is DeLong's and that it leaves r(se), r(lb)
* and r(ub); and whether its limits are kept within 0 and 1 as Zeff's are.
zdata "packages/tier1/datasets/data/wages.csv"
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)

logit union educ exper female, `tight'
lroc, nograph
zput "curve" "wages" "union ~ educ + exper + female, logit: area" "r(area)"
zput "curve" "wages" "union ~ educ + exper + female, logit: n" "r(N)"
predict double p1 if e(sample)
roctab union p1
zput "curve" "wages" "union ~ educ + exper + female, logit: area by roctab" "r(area)"
zput "curve" "wages" "union ~ educ + exper + female, logit: standard error of the area" "r(se)"
zput "curve" "wages" "union ~ educ + exper + female, logit: lower limit of the area at 0.95" "r(lb)"
zput "curve" "wages" "union ~ educ + exper + female, logit: upper limit of the area at 0.95" "r(ub)"

probit union educ exper c.exper#c.exper female i.ind, `tight'
lroc, nograph
zput "curve" "wages" "union ~ educ + exper + exper^2 + female + industry, probit: area" "r(area)"
zput "curve" "wages" "union ~ educ + exper + exper^2 + female + industry, probit: n" "r(N)"
predict double p2 if e(sample)
roctab union p2
zput "curve" "wages" "union ~ educ + exper + exper^2 + female + industry, probit: standard error of the area" "r(se)"
zput "curve" "wages" "union ~ educ + exper + exper^2 + female + industry, probit: lower limit of the area at 0.95" "r(lb)"
zput "curve" "wages" "union ~ educ + exper + exper^2 + female + industry, probit: upper limit of the area at 0.95" "r(ub)"

logit union female, `tight'
lroc, nograph
zput "curve" "wages" "union ~ female, logit: area" "r(area)"

logit union exper female [fweight = educ], `tight'
lroc, nograph
zput "curve" "wages" "union ~ exper + female, logit, weights: educ, frequency: area" "r(area)"
zput "curve" "wages" "union ~ exper + female, logit, weights: educ, frequency: n" "r(N)"

zdata "tests/reference/data/mroz.csv"
logit inlf nwifeinc educ exper c.exper#c.exper age kidslt6 kidsge6, `tight'
lroc, nograph
zput "curve" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: area" "r(area)"
predict double p1 if e(sample)
roctab inlf p1
zput "curve" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: standard error of the area" "r(se)"
zput "curve" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: lower limit of the area at 0.95" "r(lb)"
zput "curve" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: upper limit of the area at 0.95" "r(ub)"
probit inlf nwifeinc educ exper c.exper#c.exper age kidslt6 kidsge6, `tight'
lroc, nograph
zput "curve" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, probit: area" "r(area)"
logit inlf kidslt6 kidsge6, `tight'
lroc, nograph
zput "curve" "mroz" "inlf ~ kidslt6 + kidsge6, logit: area" "r(area)"

* == confusion == Stata: estat classification
* The tables of confusion.R: on the shipped wages at the cutoffs 0.5 and 0.3 under the logit
* and 0.4 under the probit, at a cutoff no fitted probability reaches, and under frequency
* weights; on Mroz's data at 0.5 and 0.7 and under the probit. estat classification predicts
* 1 at a fitted probability of the cutoff or more, as Zeff does. It stores its shares as
* percentages, which are divided by 100 here; a share whose denominator is nought is missing
* in Stata and NA in Zeff. It prints the four cells with the observed outcome in the columns.
* CHECK: the names of the stored shares, written here as r(P_corr), r(P_p1), r(P_n0),
* r(P_1p) and r(P_0n); and whether this release stores the four cells, which are believed
* to be in the matrix r(ctable) and are not read here, so that a wrong name stops nothing.
zdata "packages/tier1/datasets/data/wages.csv"
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
logit union educ exper c.exper#c.exper female i.ind, `tight'
estat classification
zclass "wages" "union ~ educ + exper + exper^2 + female + industry, logit, cutoff 0.5"
estat classification, cutoff(0.3)
zclass "wages" "union ~ educ + exper + exper^2 + female + industry, logit, cutoff 0.3"
probit union educ exper c.exper#c.exper female i.ind, `tight'
estat classification, cutoff(0.4)
zclass "wages" "union ~ educ + exper + exper^2 + female + industry, probit, cutoff 0.4"
logit union educ exper female, `tight'
estat classification, cutoff(0.9)
zclass "wages" "union ~ educ + exper + female, logit, cutoff 0.9"
logit union exper female i.ind [fweight = educ], `tight'
estat classification, cutoff(0.35)
zclass "wages" "union ~ exper + female + industry, logit, weights: educ, frequency, cutoff 0.35"

zdata "tests/reference/data/mroz.csv"
logit inlf nwifeinc educ exper c.exper#c.exper age kidslt6 kidsge6, `tight'
estat classification
zclass "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit, cutoff 0.5"
estat classification, cutoff(0.7)
zclass "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit, cutoff 0.7"
probit inlf nwifeinc educ exper c.exper#c.exper age kidslt6 kidsge6, `tight'
estat classification
zclass "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, probit, cutoff 0.5"

* == calibration == Stata: estat gof, group(10)
* The Hosmer-Lemeshow statistic for fits of calibration.R on the shipped wages and staff:
* the logit of the help page in tenths, a probit in eight groups, a model of one regressor of
* few values, and who of the staff was trained. The statistic and its degrees of freedom,
* the groups less two, are defined as Zeff's.
* The groups are not formed alike. Stata puts the rows in the order of their fitted
* probabilities and parts them by count into groups of about one size. Zeff, like R's
* hoslem.test, parts them at the quantiles of the fitted probabilities, a row at a quantile
* going to the group below, and never parts rows that share a fitted probability; the help
* page of calibration says so. The two rules can put a row that stands at a boundary in
* different groups, so the statistics are expected to be close and need not be equal; where
* many rows tie, as in the model of one regressor, the groups and the statistic are expected
* to differ more, and the number of groups may differ too.
* CHECK: how Stata treats rows with one fitted probability that fall on a boundary of its
* groups; whether the option table changes the stored results; and whether estat gof takes
* a fit with frequency weights.
zdata "packages/tier1/datasets/data/wages.csv"
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
logit union educ exper c.exper#c.exper female i.ind, `tight'
estat gof, group(10) table
zgof "wages" "union ~ educ + exper + exper^2 + female + industry, logit, 10 groups"
probit union educ exper age female, `tight'
estat gof, group(8) table
zgof "wages" "union ~ educ + exper + age + female, probit, 8 groups"
logit union educ, `tight'
estat gof, group(10) table
zgof "wages" "union ~ educ, logit, 10 groups"
logit union exper female [fweight = educ], `tight'
estat gof, group(10) table
zgof "wages" "union ~ exper + female, logit, weights: educ, frequency, 10 groups"

zdata "packages/tier1/datasets/data/staff.csv"
logit training age distance offer, `tight'
estat gof, group(10) table
zgof "staff" "training ~ age + distance + offer, logit, 10 groups"

zclose
