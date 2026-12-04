* Stata's commands for the functions that read a fitted model or a test, which the catalogue
* pairs with a Stata command or stored result (Engine and Project Specification, section 13;
* release 0.10.0, step 46i): estimates, n_obs, vcov, fit_measures, predict, compare, test,
* margins, derive, statistic, df, export and report. The fits are those of regression.R,
* binary.R, margins.R and margins_binary.R on the shipped wages
* (packages/tier1/datasets/data/wages.csv), Wooldridge's wage1 and Mroz's data
* (tests/reference/data), so that a line of out/results.csv stands beside a value the engine
* is already held to.
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines; a stored matrix under a wrong name stops the script.
* User-written commands needed: esttab, of the package estout (ssc install estout).
*
* Run from the root of the repository: stata -b do tests/reference/stata/results.do

do tests/reference/stata/common.do
zopen "results"

* Every cell of a matrix, under its row and column names.
capture program drop zmatrix
program define zmatrix
    args function dataset prefix matrix
    local rows : rowfullnames `matrix'
    local cols : colfullnames `matrix'
    local nr = rowsof(`matrix')
    local nc = colsof(`matrix')
    forvalues i = 1/`nr' {
        local row : word `i' of `rows'
        forvalues j = 1/`nc' {
            local col : word `j' of `cols'
            zput "`function'" "`dataset'" "`prefix': `row', `col'" "`matrix'[`i', `j']"
        }
    }
end

* The first seven rows of a table shaped as r(table), a column for each term: the estimate,
* the standard error, the t or z, the p-value, the two limits and the degrees of freedom
* (missing where the table is a z table).
capture program drop ztable
program define ztable
    args function dataset prefix matrix
    local names : colfullnames `matrix'
    local k = colsof(`matrix')
    forvalues j = 1/`k' {
        local name : word `j' of `names'
        zput "`function'" "`dataset'" "`prefix': estimate, `name'" "`matrix'[1, `j']"
        zput "`function'" "`dataset'" "`prefix': std_error, `name'" "`matrix'[2, `j']"
        zput "`function'" "`dataset'" "`prefix': statistic, `name'" "`matrix'[3, `j']"
        zput "`function'" "`dataset'" "`prefix': p_value, `name'" "`matrix'[4, `j']"
        zput "`function'" "`dataset'" "`prefix': ci_lower, `name'" "`matrix'[5, `j']"
        zput "`function'" "`dataset'" "`prefix': ci_upper, `name'" "`matrix'[6, `j']"
        zput "`function'" "`dataset'" "`prefix': df, `name'" "`matrix'[7, `j']"
    }
end

* The stored results of test after a regression: an F on r(df) and r(df_r) degrees of freedom.
capture program drop zwaldf
program define zwaldf
    args function dataset key
    zput "`function'" "`dataset'" "`key': F" "r(F)"
    zput "`function'" "`dataset'" "`key': df1" "r(df)"
    zput "`function'" "`dataset'" "`key': df2" "r(df_r)"
    zput "`function'" "`dataset'" "`key': p" "r(p)"
end

* The stored results of test after a fit by maximum likelihood: a chi-squared on r(df).
capture program drop zwaldchi
program define zwaldchi
    args function dataset key
    zput "`function'" "`dataset'" "`key': chi2" "r(chi2)"
    zput "`function'" "`dataset'" "`key': df" "r(df)"
    zput "`function'" "`dataset'" "`key': p" "r(p)"
end

* The estimates of nlcom, which must be the last command run: each with its standard error
* from r(b) and r(V), and the p-value of its ratio on the t distribution with the degrees of
* freedom of the fit, or on the normal where the fit has none, written out from those two.
* Then nlcom's own table, where it leaves one.
capture program drop zderive
program define zderive
    args dataset prefix
    tempname B V T
    matrix `B' = r(b)
    matrix `V' = r(V)
    capture matrix `T' = r(table)
    local table = _rc
    local names : colfullnames `B'
    local k = colsof(`B')
    forvalues j = 1/`k' {
        local name : word `j' of `names'
        zput "derive" "`dataset'" "`prefix': estimate, `name'" "`B'[1, `j']"
        zput "derive" "`dataset'" "`prefix': std_error, `name'" "sqrt(`V'[`j', `j'])"
        if missing(e(df_r)) {
            zput "derive" "`dataset'" "`prefix': p_value written out on the normal, `name'" "2 * normal(-abs(`B'[1, `j'] / sqrt(`V'[`j', `j'])))"
        }
        else {
            zput "derive" "`dataset'" "`prefix': p_value written out on e(df_r), `name'" "2 * ttail(e(df_r), abs(`B'[1, `j'] / sqrt(`V'[`j', `j'])))"
        }
    }
    if `table' == 0 {
        ztable "derive" "`dataset'" "`prefix', the table of nlcom" `T'
    }
end

* == estimates == Stata: r(table)
* The table an estimation command leaves in r(table), every row of it under Stata's names:
* b, se, t or z, pvalue, ll, ul, df, crit and eform, a column for each term. Zeff's
* estimates() gives the first seven as estimate, std_error, statistic, p_value, ci_lower,
* ci_upper and df. After the model log(wage) ~ educ + exper + female on the shipped wages
* under classical, robust and clustered errors (the fits A, B and C of regression.R), and
* after a logit, whose table is a z table with no degrees of freedom.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper female
matrix T = r(table)
zmatrix "estimates" "wages" "log(wage) ~ educ + exper + female" T
regress lwage educ exper female, vce(robust)
matrix T = r(table)
zmatrix "estimates" "wages" "log(wage) ~ educ + exper + female, se: robust" T
regress lwage educ exper female, vce(cluster worker)
matrix T = r(table)
zmatrix "estimates" "wages" "log(wage) ~ educ + exper + female, cluster: worker" T
logit union educ exper female
matrix T = r(table)
zmatrix "estimates" "wages" "union ~ educ + exper + female, logit" T

* == n_obs == Stata: e(N)
* The number of observations of a fit: the rows without a missing value in a variable of the
* model, and under frequency weights the sum of the weights. For a test Stata leaves the
* count in r(), under a name of its own for each command.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper female
zput "n_obs" "wages" "log(wage) ~ educ + exper + female: e(N)" "e(N)"
regress lwage educ female [fweight = exper]
zput "n_obs" "wages" "log(wage) ~ educ + female, weights: exper, frequency: e(N)" "e(N)"
logit union educ exper female
zput "n_obs" "wages" "union ~ educ + exper + female, logit: e(N)" "e(N)"
ttest lwage, by(female) unequal
zput "n_obs" "wages" "t_test of lwage by female: r(N_1) + r(N_2)" "r(N_1) + r(N_2)"
tabulate union female, chi2
zput "n_obs" "wages" "chi2_test of union by female: r(N)" "r(N)"

* == vcov == Stata: e(V)
* The variance matrix of the estimates, every cell of e(V), under classical, robust and
* clustered errors for a regression and under classical errors for a logit. Stata puts the
* intercept, _cons, last, where Zeff has it first; the cells are named by their terms.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper female
matrix V = e(V)
zmatrix "vcov" "wages" "log(wage) ~ educ + exper + female" V
regress lwage educ exper female, vce(robust)
matrix V = e(V)
zmatrix "vcov" "wages" "log(wage) ~ educ + exper + female, se: robust" V
regress lwage educ exper female, vce(cluster worker)
matrix V = e(V)
zmatrix "vcov" "wages" "log(wage) ~ educ + exper + female, cluster: worker" V
logit union educ exper female
matrix V = e(V)
zmatrix "vcov" "wages" "union ~ educ + exper + female, logit" V

* == fit_measures == Stata: estat ic (r(S))
* The log-likelihood, AIC and BIC of a fit, from the matrix estat ic leaves in r(S), whose
* columns are N, the log-likelihood of the model with the intercept alone, that of the fit,
* the number of parameters, AIC and BIC; with e(r2) and e(r2_a) for a regression, and for a
* logit McFadden's R squared, e(r2_p), and the deviance and the null deviance, which for a 0
* or 1 outcome are minus twice the two log-likelihoods.
* A difference of definition for a regression: Stata counts the coefficients alone among the
* parameters, where Zeff, like R, counts the error variance too. Zeff's AIC is Stata's plus
* 2, and Zeff's BIC is Stata's plus the logarithm of N; the log-likelihood is the same. For a
* logit the two count alike.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper female
estat ic
matrix S = r(S)
zmatrix "fit_measures" "wages" "log(wage) ~ educ + exper + female: estat ic" S
zput "fit_measures" "wages" "log(wage) ~ educ + exper + female: e(r2)" "e(r2)"
zput "fit_measures" "wages" "log(wage) ~ educ + exper + female: e(r2_a)" "e(r2_a)"
logit union educ exper female
estat ic
matrix S = r(S)
zmatrix "fit_measures" "wages" "union ~ educ + exper + female, logit: estat ic" S
zput "fit_measures" "wages" "union ~ educ + exper + female, logit: e(r2_p), McFadden" "e(r2_p)"
zput "fit_measures" "wages" "union ~ educ + exper + female, logit: deviance, -2 e(ll)" "-2 * e(ll)"
zput "fit_measures" "wages" "union ~ educ + exper + female, logit: null deviance, -2 e(ll_0)" "-2 * e(ll_0)"
zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
estat ic
matrix S = r(S)
zmatrix "fit_measures" "wage1" "lwage ~ educ + exper + tenure: estat ic" S

* == predict == Stata: predict
* The predictions of a fit for the first ten rows of the shipped wages, the rows
* regression.R predicts: the fitted value of a regression, and for a logit the probability,
* which is Stata's default as it is Zeff's, and the linear predictor, Stata's option xb and
* Zeff's type: link. Stata predicts for every row in memory that has the regressors, whether
* or not the fit used it; a row that lacks one has no prediction and is written as NA.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper c.exper#c.exper female
predict double fitted
logit union educ exper female
predict double probability
predict double link, xb
forvalues i = 1/10 {
    zput "predict" "wages" "log(wage) ~ educ + exper + exper^2 + female: row `i'" "fitted[`i']"
    zput "predict" "wages" "union ~ educ + exper + female, logit: probability, row `i'" "probability[`i']"
    zput "predict" "wages" "union ~ educ + exper + female, logit: link, row `i'" "link[`i']"
}

* == compare == Stata: lrtest and the F test of nested regressions
* The comparisons of regression.R: the terms the larger of two nested regressions adds to
* the smaller, on the same rows. Under classical errors the F of the two residual sums of
* squares is the F that test gives for the added terms after the larger fit, and both are
* written, the first from the stored e(rss) of the two fits. Under robust or clustered
* errors Zeff's compare is the Wald F of the added terms on the larger fit's variance, which
* is test after that fit. For two fits by maximum likelihood compare is the
* likelihood-ratio test, Stata's lrtest on two stored fits: the models of binary.R, union on
* educ and exper against the same with female and the industry.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper
scalar zrss_small = e(rss)
regress lwage educ exper female
zput "compare" "wages" "educ + exper against educ + exper + female: F from the two e(rss)" "((zrss_small - e(rss)) / 1) / (e(rss) / e(df_r))"
test female
zwaldf "compare" "wages" "educ + exper against educ + exper + female, by test"
regress lwage educ exper female, vce(robust)
test female
zwaldf "compare" "wages" "educ + exper against educ + exper + female, se: robust, by test"
regress lwage educ exper female, vce(cluster worker)
test female
zwaldf "compare" "wages" "educ + exper against educ + exper + female, cluster: worker, by test"

label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
logit union educ exper
estimates store small
logit union educ exper female i.ind
estimates store big
lrtest small big
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, logit: chi2" "r(chi2)"
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, logit: df" "r(df)"
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, logit: p" "r(p)"
probit union educ exper
estimates store small_probit
probit union educ exper female i.ind
estimates store big_probit
lrtest small_probit big_probit
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, probit: chi2" "r(chi2)"
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, probit: df" "r(df)"
zput "compare" "wages" "union ~ educ + exper against the same with female and industry, probit: p" "r(p)"

zdata "tests/reference/data/wage1.csv"
regress lwage educ
scalar zrss_small = e(rss)
regress lwage educ exper tenure
zput "compare" "wage1" "educ against educ + exper + tenure: F from the two e(rss)" "((zrss_small - e(rss)) / 2) / (e(rss) / e(df_r))"
test exper tenure
zwaldf "compare" "wage1" "educ against educ + exper + tenure, by test"
regress lwage educ exper c.exper#c.exper, vce(hc3)
test exper c.exper#c.exper
zwaldf "compare" "wage1" "educ against educ + exper + exper^2, se: hc3, by test"

* == test == Stata: test
* The restrictions of regression.R on the coefficients of log(wage) ~ educ + exper + female
* on the shipped wages, under classical, robust and clustered errors, and of two fits on
* wage1; then those of binary.R on a logit. After regress, test gives the Wald F on the
* fit's variance and degrees of freedom, G - 1 when clustered, as Zeff's test does. After
* logit it gives the Wald chi-squared, as Zeff's does on a glm fit.
* Stata writes a restriction with one equals sign and names the intercept _cons.
* A difference under clustered errors after logit: Stata's variance carries G / (G - 1)
* alone, where Zeff's adds (N - 1) / (N - k), so Stata's chi-squared is Zeff's times
* (N - 1) / (N - k).
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
foreach errors in "classical" "robust" "cluster worker" {
    if "`errors'" == "classical" {
        regress lwage educ exper female
    }
    else {
        regress lwage educ exper female, vce(`errors')
    }
    test educ = exper
    zwaldf "test" "wages" "log(wage) ~ educ + exper + female, `errors': educ == exper"
    test (educ + exper = 0.1) (female = -0.1)
    zwaldf "test" "wages" "log(wage) ~ educ + exper + female, `errors': educ + exper == 0.1, female == -0.1"
    test (2 * educ - exper = 0) (female = 0) (_cons = 1)
    zwaldf "test" "wages" "log(wage) ~ educ + exper + female, `errors': 2 * educ - exper == 0, female == 0, (intercept) == 1"
}

logit union educ exper female i.ind
test female = 0
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit: female == 0"
test educ = exper
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit: educ == exper"
test (educ = exper) (female = 0)
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit: educ == exper, female == 0"
test educ + exper = 0.03
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit: educ + exper == 0.03"
logit union educ exper female i.ind, vce(cluster worker)
test female = 0
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit, vce(cluster worker): female == 0"
test (educ = exper) (female = 0)
zwaldchi "test" "wages" "union ~ educ + exper + female + industry, logit, vce(cluster worker): educ == exper, female == 0"

zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
test exper = tenure
zwaldf "test" "wage1" "lwage ~ educ + exper + tenure: exper == tenure"
test educ = 0.09
zwaldf "test" "wage1" "lwage ~ educ + exper + tenure: educ == 0.09"
test (exper = 0) (tenure = 0)
zwaldf "test" "wage1" "lwage ~ educ + exper + tenure: exper == 0, tenure == 0"
regress lwage educ exper c.exper#c.exper, vce(hc3)
test _b[c.exper#c.exper] = 0
zwaldf "test" "wage1" "lwage ~ educ + exper + exper^2, se: hc3: exper^2 == 0"
test _b[exper] + 50 * _b[c.exper#c.exper] = 0
zwaldf "test" "wage1" "lwage ~ educ + exper + exper^2, se: hc3: exper + 50 * exper^2 == 0"

* == margins == Stata: margins, dydx(*) and margins at means
* Cases of margins.R and margins_binary.R on the shipped wages and on Mroz's data: average
* effects, effects with variables held at values, effects at the means, and the adjusted
* prediction, after regress and after logit and probit.
* How the models are written. Stata takes the slope through a square or an interaction only
* when the model is written in its factor notation, c.exper##c.exper, and gives the
* difference between the two values of a 0 or 1 variable only when it is written i.female;
* written so, margins, dydx() is Zeff's margins of the variable. A level of a category is
* named by its number, 2.ind for Mining, in the order of the shipped dataset. A term that is
* a function of a variable computed beforehand, such as the logarithm of hours, is a
* regressor of its own to Stata, so the cases of margins.R with log(hours) or sqrt(exper + 1)
* have no line here.
* What is compared. The estimates; the standard errors, which margins takes by the delta
* method from the fit's own variance with the regressors held as they are, as Zeff does, and
* never with vce(unconditional); after regress the t, p-value and limits on the fit's
* degrees of freedom, G - 1 when clustered; after logit and probit those of the normal.
* atmeans puts a number at its mean and a category, the 0 or 1 variable written i.female
* among them, at the shares of its levels, as Zeff's type: mem does. Under weights the
* average is weighted.
* Where a case of the R scripts has robust errors after logit or probit it is fitted here
* with classical ones, since Stata's robust variance there carries N / (N - 1) and Zeff's
* N / (N - k); the estimates are the same and the classical standard errors are compared.
* CHECK: that after regress margins refers its statistics to Student's t on e(df_r), which
* the row df of r(table) shows; that the table of margins is r(table), with a column for
* each effect, the base level of a category among them with no standard error.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)

regress lwage educ c.exper##c.exper i.female
margins, dydx(educ exper female)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ + exper + exper^2 + female: margins(educ, exper, female)" T

regress lwage c.educ##i.female c.exper##c.exper [pweight = hours]
margins, dydx(educ female exper)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2, weights: hours, sampling: margins(educ, female, exper)" T
margins, dydx(educ female exper) atmeans
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2, weights: hours, sampling: margins(educ, female, exper, type: mem)" T

regress lwage c.exper##c.exper i.female i.female#c.exper [fweight = educ]
margins, dydx(exper female)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ exper + exper^2 + female + female:exper, weights: educ, frequency: margins(exper, female)" T
margins, at(female = 0)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ exper + exper^2 + female + female:exper, weights: educ, frequency: margins(at: {female: 0})" T

regress lwage i.ind##i.female i.ind#c.educ educ exper, vce(cluster worker)
margins, dydx(ind female educ)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ industry * female + industry:educ + educ + exper, cluster: worker: margins(industry, female, educ)" T
margins, dydx(female educ) at(ind = 2)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ industry * female + industry:educ + educ + exper, cluster: worker: margins(female, educ, at: {industry: Mining})" T

regress lwage c.educ##i.female c.exper##c.exper i.ind i.ind#c.exper
margins, dydx(educ exper female ind) atmeans
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper: margins(educ, exper, female, industry, type: mem)" T
margins
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper: margins()" T
margins, atmeans at(educ = 16)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper: margins(type: mem, at: {educ: 16})" T
margins, at(exper = (5 10.5 20))
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper: margins(at: {exper: [5, 10.5, 20]})" T

regress lwage c.educ##i.female c.exper##c.exper i.ind i.ind#c.exper, vce(robust)
margins, dydx(exper female educ) at(exper = 10 educ = 12)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper, se: robust: margins(exper, female, educ, at: {exper: 10, educ: 12})" T
margins, at(exper = 10 ind = 2 female = 1)
matrix T = r(table)
ztable "margins" "wages" "log(wage) ~ educ * female + exper + exper^2 + industry + industry:exper, se: robust: margins(at: {exper: 10, industry: Mining, female: 1})" T

logit union educ c.exper##c.exper i.female
margins, dydx(educ exper female)
matrix T = r(table)
ztable "margins" "wages" "union ~ educ + exper + exper^2 + female, logit: margins(educ, exper, female)" T

logit union c.educ##i.female c.exper##c.exper i.ind
margins, dydx(exper female educ) at(exper = 10 ind = 2)
matrix T = r(table)
ztable "margins" "wages" "union ~ educ * female + exper + exper^2 + industry, logit: margins(exper, female, educ, at: {exper: 10, industry: Mining})" T
margins, dydx(educ exper female ind) atmeans
matrix T = r(table)
ztable "margins" "wages" "union ~ educ * female + exper + exper^2 + industry, logit: margins(educ, exper, female, industry, type: mem)" T
margins
matrix T = r(table)
ztable "margins" "wages" "union ~ educ * female + exper + exper^2 + industry, logit: margins()" T
margins, atmeans at(educ = 16)
matrix T = r(table)
ztable "margins" "wages" "union ~ educ * female + exper + exper^2 + industry, logit: margins(type: mem, at: {educ: 16})" T

probit union c.educ##i.female c.exper##c.exper i.ind
margins, at(exper = 10 ind = 2 female = 1)
matrix T = r(table)
ztable "margins" "wages" "union ~ educ * female + exper + exper^2 + industry, probit: margins(at: {exper: 10, industry: Mining, female: 1})" T

* Mroz's data: every regressor is a number, so every effect is a slope.
zdata "tests/reference/data/mroz.csv"
logit inlf nwifeinc educ c.exper##c.exper age kidslt6 kidsge6
margins, dydx(nwifeinc educ exper age kidslt6 kidsge6)
matrix T = r(table)
ztable "margins" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: margins of every regressor" T
margins, dydx(nwifeinc educ exper age kidslt6 kidsge6) atmeans
matrix T = r(table)
ztable "margins" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: margins of every regressor, type: mem" T
margins
matrix T = r(table)
ztable "margins" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, logit: margins()" T
probit inlf nwifeinc educ c.exper##c.exper age kidslt6 kidsge6
margins, dydx(nwifeinc educ exper age kidslt6 kidsge6)
matrix T = r(table)
ztable "margins" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, probit: margins of every regressor" T
margins, at(kidslt6 = (0 1 2))
matrix T = r(table)
ztable "margins" "mroz" "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6, probit: margins(at: {kidslt6: [0, 1, 2]})" T

* == derive == Stata: nlcom
* The quantities of regression.R defined from the coefficients of log(wage) ~ educ + exper +
* female on the shipped wages, under classical, robust and clustered errors, and those of
* binary.R on a logit; each with its standard error by the delta method on the fit's
* variance, as Zeff's derive computes it. A coefficient is written _b[name], and a name is
* given to each quantity before a colon. Stata's natural logarithm is ln().
* CHECK: whether nlcom after regress refers its ratio to Student's t on e(df_r), as the help
* page of derive says, or to the normal; and whether it leaves r(table). The estimate and
* the standard error are taken from r(b) and r(V), and a p-value is written out from them on
* e(df_r), so that the first run shows which of the two nlcom's own p-value is.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
foreach errors in "classical" "robust" "cluster worker" {
    if "`errors'" == "classical" {
        regress lwage educ exper female
    }
    else {
        regress lwage educ exper female, vce(`errors')
    }
    nlcom (ratio: _b[educ] / _b[exper]) ///
        (gain: exp(_b[educ] * 4) - 1) ///
        (root: sqrt(_b[educ])) ///
        (logged: ln(_b[educ] / _b[exper])) ///
        (square: _b[educ]^2) ///
        (product: _b[educ] * _b[female] + _b[exper]) ///
        (scaled: 100 * _b[educ] - 2) ///
        (neg: -_b[educ] / (_b[exper] - _b[female])) ///
        (power: (_b[educ] + _b[exper])^1.5)
    zderive "wages" "log(wage) ~ educ + exper + female, `errors'"
}
logit union educ exper female i.ind
nlcom (ratio: _b[educ] / _b[exper]) ///
    (odds: exp(_b[female])) ///
    (turn: ln(_b[exper]^2 + 1) - _b[educ] * _b[female])
zderive "wages" "union ~ educ + exper + female + industry, logit"

zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
nlcom (years: _b[tenure] / _b[exper])
zderive "wage1" "lwage ~ educ + exper + tenure"
regress lwage educ exper c.exper#c.exper, vce(hc3)
nlcom (turning: -_b[exper] / (2 * _b[c.exper#c.exper]))
zderive "wage1" "lwage ~ educ + exper + exper^2, se: hc3"

* == statistic == Stata: r(t), r(chi2)
* The statistic of a test as each Stata command stores it: the t of ttest, the chi-squared of
* tabulate, the F of oneway and of test after regress, the chi-squared of test after logit.
* Zeff reads them all with one function. The industry is encoded to numbers for oneway.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
encode industry, generate(ind)
ttest lwage, by(female) unequal
zput "statistic" "wages" "t_test of lwage by female, Welch: r(t)" "r(t)"
tabulate union female, chi2
zput "statistic" "wages" "chi2_test of union by female: r(chi2)" "r(chi2)"
oneway hours ind
zput "statistic" "wages" "anova of hours by industry, classical: r(F)" "r(F)"
regress lwage educ exper female
test educ = exper
zput "statistic" "wages" "test of educ == exper after log(wage) ~ educ + exper + female: r(F)" "r(F)"
logit union educ exper female
test female
zput "statistic" "wages" "test of female == 0 after union ~ educ + exper + female, logit: r(chi2)" "r(chi2)"

* == df == Stata: r(df), r(df_r)
* The degrees of freedom of the same statistics: one number for a t or a chi-squared, two
* for an F. tabulate stores the counts of rows and columns and not the degrees of freedom,
* which are written as their product. The data of the section above are still in memory.
ttest lwage, by(female) unequal
zput "df" "wages" "t_test of lwage by female, Welch: r(df_t)" "r(df_t)"
tabulate union female, chi2
zput "df" "wages" "chi2_test of union by female: (r(r) - 1)(r(c) - 1)" "(r(r) - 1) * (r(c) - 1)"
oneway hours ind
zput "df" "wages" "anova of hours by industry, classical: r(df_m)" "r(df_m)"
zput "df" "wages" "anova of hours by industry, classical: r(df_r)" "r(df_r)"
regress lwage educ exper female
test educ = exper
zput "df" "wages" "test of educ == exper after log(wage) ~ educ + exper + female: r(df)" "r(df)"
zput "df" "wages" "test of educ == exper after log(wage) ~ educ + exper + female: r(df_r)" "r(df_r)"
logit union educ exper female
test female
zput "df" "wages" "test of female == 0 after union ~ educ + exper + female, logit: r(df)" "r(df)"

* == export == Stata: esttab using
* Three regressions side by side as esttab (user-written, of the package estout) lays them
* out, written as LaTeX and as rich text into tests/reference/stata/out. There is nothing
* numeric to compare beyond the estimates and standard errors of the sections above: the
* files are for reading beside the files that Zeff's export writes. The names of the two
* files are written to the file of results as texts.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper
estimates store m1
regress lwage educ exper female
estimates store m2
regress lwage educ exper female, vce(cluster worker)
estimates store m3
esttab m1 m2 m3 using "tests/reference/stata/out/report.tex", replace se b(3) r2 ar2 ///
    star(* 0.05 ** 0.01 *** 0.001) booktabs
esttab m1 m2 m3 using "tests/reference/stata/out/report.rtf", replace se b(3) r2 ar2 ///
    star(* 0.05 ** 0.01 *** 0.001)
zputs "export" "wages" "the table of three regressions, as LaTeX" "tests/reference/stata/out/report.tex"
zputs "export" "wages" "the table of three regressions, as rich text" "tests/reference/stata/out/report.rtf"

* == report == Stata: esttab
* The same three regressions as esttab prints them, in the log of this script: a column for
* each fit, the standard errors in parentheses under the estimates, the stars at Zeff's
* levels of 0.05, 0.01 and 0.001, then N, R squared and its adjusted form. There is nothing
* numeric to compare: the table is for reading beside the one Zeff's report prints, and the
* text written to the file of results says where the same table was written.
esttab m1 m2 m3, se b(3) r2 ar2 star(* 0.05 ** 0.01 *** 0.001)
zputs "report" "wages" "the table of three regressions, printed in the log and written to" "tests/reference/stata/out/report.tex"

zclose
