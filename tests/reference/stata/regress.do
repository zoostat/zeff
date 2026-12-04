* Stata's commands for the linear models of the regress package that the catalogue pairs
* with a Stata command (Engine and Project Specification, section 13; release 0.10.0, step
* 46i): reg, r_squared, influence, vif, ivreg, first_stage, ar_test, interact and design.
* Each section fits the models of the R script named in it on the same file, so that a line
* of out/regress.csv stands beside a value the engine is already held to: Wooldridge's wage1,
* wage2 and wagepan and Card's extract (tests/reference/data), the shipped wages
* (packages/tier1/datasets/data/wages.csv) and tests/datasets/wages_large.csv.
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines; a stored matrix under a wrong name stops the script.
* User-written commands needed: reghdfe, with ftools (ssc install ftools, ssc install
* reghdfe); ivreg2, with ranktest (ssc install ranktest, ssc install ivreg2); weakiv, with
* avar (ssc install avar, ssc install weakiv).
*
* Run from the root of the repository: stata -b do tests/reference/stata/regress.do

do tests/reference/stata/common.do
zopen "regress"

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

* The table an official estimation command leaves in r(table), which must still be in memory:
* for each term the estimate, the standard error, the t or z, the p-value, the two limits at
* the level of the fit and the degrees of freedom of the t; then the counts of the fit. A term
* Stata omits as collinear, and the base level of a category, is in the table with an
* estimate of 0 and no standard error, and is written so.
capture program drop zreg
program define zreg
    args function dataset model
    tempname T
    matrix `T' = r(table)
    local names : colfullnames `T'
    local k = colsof(`T')
    forvalues j = 1/`k' {
        local name : word `j' of `names'
        zput "`function'" "`dataset'" "`model': _b[`name']" "`T'[1, `j']"
        zput "`function'" "`dataset'" "`model': _se[`name']" "`T'[2, `j']"
        zput "`function'" "`dataset'" "`model': t[`name']" "`T'[3, `j']"
        zput "`function'" "`dataset'" "`model': p[`name']" "`T'[4, `j']"
        zput "`function'" "`dataset'" "`model': ll[`name']" "`T'[5, `j']"
        zput "`function'" "`dataset'" "`model': ul[`name']" "`T'[6, `j']"
    }
    zput "`function'" "`dataset'" "`model': e(N)" "e(N)"
    zput "`function'" "`dataset'" "`model': e(df_r)" "e(df_r)"
    zput "`function'" "`dataset'" "`model': e(rss)" "e(rss)"
    zput "`function'" "`dataset'" "`model': e(rmse)" "e(rmse)"
    zput "`function'" "`dataset'" "`model': e(ll)" "e(ll)"
    zput "`function'" "`dataset'" "`model': e(N_clust)" "e(N_clust)"
end

* The estimates and standard errors of the fit in memory, from e(b) and e(V), for a command
* written by Stata's users, which may leave no r(table); with the degrees of freedom of its t
* table, from which the t, the p-value and the limits of each term follow.
capture program drop zcoef
program define zcoef
    args function dataset model
    local names : colfullnames e(b)
    foreach name of local names {
        zput "`function'" "`dataset'" "`model': _b[`name']" "_b[`name']"
        zput "`function'" "`dataset'" "`model': _se[`name']" "_se[`name']"
    }
    zput "`function'" "`dataset'" "`model': e(N)" "e(N)"
    zput "`function'" "`dataset'" "`model': e(df_r)" "e(df_r)"
    zput "`function'" "`dataset'" "`model': e(rss)" "e(rss)"
    zput "`function'" "`dataset'" "`model': e(N_clust)" "e(N_clust)"
end

* R squared and its adjusted form of the fit in memory.
capture program drop zr2
program define zr2
    args dataset model
    zput "r_squared" "`dataset'" "`model': e(r2)" "e(r2)"
    zput "r_squared" "`dataset'" "`model': e(r2_a)" "e(r2_a)"
end

* The factors estat vif has just left in r(), each under the name of its term.
capture program drop zvif
program define zvif
    args dataset model
    local j = 1
    while "`r(name_`j')'" != "" {
        local name "`r(name_`j')'"
        zput "vif" "`dataset'" "`model': vif of `name'" "r(vif_`j')"
        local ++j
    }
end

* == reg == Stata: regress, reghdfe
* The cases of regression.R and of fixed_effects.R. Each key names the model as a Zeff script
* writes it, then the kind of standard error and the weights.
* What is the same by definition. vce(robust) is HC1, Zeff's se: robust; vce(hc2) and vce(hc3)
* are se: hc2 and se: hc3. vce(cluster g) carries G / (G - 1) times (N - 1) / (N - k), with
* the t table on G - 1 degrees of freedom, which is Zeff's cluster:. [aweight =] is
* weight_type: analytic, scaled to sum to the rows; [pweight =] is weight_type: sampling,
* with robust errors without asking; [fweight =] is weight_type: frequency, N being the sum
* of the weights. A row with a missing value in a variable of the model, the weight or the
* cluster is left out.
* What differs in form. A square is written c.exper#c.exper, Stata's name for the term Zeff
* calls exper^2; an interaction of two numbers c.a#c.b for a:b. A category is written i.g,
* and its terms are named by the number of the level, 2.ind for the second: the name of each
* number is written to the file. A level of confidence is a percentage.
* reghdfe (user-written) absorbs the fixed effects of fe:, drops singletons as Zeff does and
* counts the degrees of freedom as Zeff does, an effect nested within the clusters not being
* counted. Its tolerance is set to 1e-11, as the R reference sets fixest's. areg, Stata's own
* command for one absorbed effect, is run once beside it: it keeps the singletons, which
* changes N and the overall R squared and neither the estimates nor the classical errors.
* CHECK: the names e(r2_within), e(r2_a_within), e(num_singletons) and e(df_a) of reghdfe;
* and that _b[] and _se[] take the name e(b) gives a term reghdfe has omitted.

* Wooldridge's wage1.
zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
zreg "reg" "wage1" "lwage ~ educ + exper + tenure"
zput "reg" "wage1" "lwage ~ educ + exper + tenure: e(F)" "e(F)"
regress lwage c.married##c.female educ exper c.exper#c.exper tenure c.tenure#c.tenure, vce(robust)
zreg "reg" "wage1" "lwage ~ married * female + educ + exper + exper^2 + tenure + tenure^2, se: robust"
regress lwage c.married##c.female educ exper c.exper#c.exper tenure c.tenure#c.tenure, vce(hc2)
zreg "reg" "wage1" "lwage ~ married * female + educ + exper + exper^2 + tenure + tenure^2, se: hc2"
regress lwage c.married##c.female educ exper c.exper#c.exper tenure c.tenure#c.tenure, vce(hc3)
zreg "reg" "wage1" "lwage ~ married * female + educ + exper + exper^2 + tenure + tenure^2, se: hc3"
regress lwage educ exper tenure, vce(cluster numdep)
zreg "reg" "wage1" "lwage ~ educ + exper + tenure, cluster: numdep"
regress lwage educ c.female##c.married, level(99)
zreg "reg" "wage1" "lwage ~ educ + female * married, level: 0.99"

* Wooldridge's wage2. meduc and feduc have missing values, and their rows are left out.
zdata "tests/reference/data/wage2.csv"
regress lwage educ exper tenure married black south urban
zreg "reg" "wage2" "lwage ~ educ + exper + tenure + married + black + south + urban"
regress lwage educ exper tenure [aweight = hours]
zreg "reg" "wage2" "lwage ~ educ + exper + tenure, weights: hours, analytic"
regress lwage educ exper tenure [pweight = hours]
zreg "reg" "wage2" "lwage ~ educ + exper + tenure, weights: hours, sampling"
regress lwage educ exper [fweight = sibs]
zreg "reg" "wage2" "lwage ~ educ + exper, weights: sibs, frequency"
regress lwage educ meduc feduc
zreg "reg" "wage2" "lwage ~ educ + meduc + feduc"
regress lwage educ exper IQ, vce(cluster age)
zreg "reg" "wage2" "lwage ~ educ + exper + IQ, cluster: age"

* The shipped wages. The industry is encoded in the order the shipped dataset carries its
* levels, so that the base level is Agriculture and the level numbers are the dataset's.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
forvalues level = 1/12 {
    local name : label (ind) `level'
    zputs "reg" "wages" "level `level' of ind" "`name'"
}

regress lwage educ exper c.exper#c.exper female
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female"
zput "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female: e(F)" "e(F)"
regress lwage educ i.ind female
zreg "reg" "wages" "log(wage) ~ educ + industry + female"
regress lwage c.educ##c.female exper
zreg "reg" "wages" "log(wage) ~ educ * female + exper"
regress wage educ exper, noconstant
zreg "reg" "wages" "wage ~ educ + exper - 1"
regress wage educ exper, level(90)
zreg "reg" "wages" "wage ~ educ + exper, level: 0.9"

regress lwage educ exper c.exper#c.exper female, vce(robust)
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, se: robust"
regress lwage educ exper c.exper#c.exper female, vce(hc2)
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, se: hc2"
regress lwage educ exper c.exper#c.exper female, vce(hc3)
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, se: hc3"
regress lwage educ exper c.exper#c.exper female, vce(cluster worker)
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, cluster: worker"
regress lwage educ exper female, vce(cluster ind)
zreg "reg" "wages" "log(wage) ~ educ + exper + female, cluster: industry"
regress lwage educ i.ind, vce(cluster worker)
zreg "reg" "wages" "log(wage) ~ educ + industry, cluster: worker"

regress lwage educ exper female [aweight = hours]
zreg "reg" "wages" "log(wage) ~ educ + exper + female, weights: hours, analytic"
regress lwage educ exper female [pweight = hours]
zreg "reg" "wages" "log(wage) ~ educ + exper + female, weights: hours, sampling"
regress lwage educ female [fweight = exper]
zreg "reg" "wages" "log(wage) ~ educ + female, weights: exper, frequency"
regress lwage educ female [fweight = exper], vce(robust)
zreg "reg" "wages" "log(wage) ~ educ + female, weights: exper, frequency, se: robust"
regress lwage educ female [pweight = hours], vce(cluster worker)
zreg "reg" "wages" "log(wage) ~ educ + female, weights: hours, sampling, cluster: worker"

* Fixed effects on the shipped wages. A regressor that an effect absorbs is omitted by
* reghdfe as by Zeff, and is in e(b) with an estimate of 0. reghdfe reports a constant,
* _cons, which Zeff, the intercept absorbed, does not have.
reghdfe lwage educ exper c.exper#c.exper female, absorb(firm) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm"
zput "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: singletons" "e(num_singletons)"
zput "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: parameters absorbed" "e(df_a)"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: e(r2)" "e(r2)"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: e(r2_a)" "e(r2_a)"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: e(r2_within)" "e(r2_within)"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm: e(r2_a_within)" "e(r2_a_within)"
areg lwage educ exper c.exper#c.exper female, absorb(firm)
zreg "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm, by areg with the singletons kept"
reghdfe lwage educ exper c.exper#c.exper female, absorb(firm) vce(robust) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm, se: robust"
reghdfe lwage educ exper c.exper#c.exper female, absorb(firm) vce(cluster worker) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm, cluster: worker"
reghdfe lwage educ exper c.exper#c.exper female, absorb(firm) vce(cluster firm) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: firm, cluster: firm"
reghdfe lwage educ exper c.exper#c.exper female, absorb(ind year) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: industry + year"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: industry + year: e(r2)" "e(r2)"
zput "r_squared" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: industry + year: e(r2_within)" "e(r2_within)"
reghdfe lwage educ exper c.exper#c.exper female, absorb(ind year) vce(cluster worker) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: industry + year, cluster: worker"
reghdfe lwage educ exper c.exper#c.exper female, absorb(worker year) vce(cluster worker) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + exper + exper^2 + female, fe: worker + year, cluster: worker"
reghdfe lwage educ female, absorb(ind#year) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + female, fe: industry:year"
reghdfe lwage educ female [aweight = hours], absorb(firm) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + female, fe: firm, weights: hours, analytic"
reghdfe lwage educ female [pweight = hours], absorb(firm) vce(robust) tolerance(1e-11)
zcoef "reg" "wages" "log(wage) ~ educ + female, fe: firm, weights: hours, sampling"

* Fixed effects on Wooldridge's wagepan: 545 men over eight years.
zdata "tests/reference/data/wagepan.csv"
reghdfe lwage expersq married union, absorb(nr) tolerance(1e-11)
zcoef "reg" "wagepan" "lwage ~ expersq + married + union, fe: nr"
zput "r_squared" "wagepan" "lwage ~ expersq + married + union, fe: nr: e(r2)" "e(r2)"
zput "r_squared" "wagepan" "lwage ~ expersq + married + union, fe: nr: e(r2_a)" "e(r2_a)"
zput "r_squared" "wagepan" "lwage ~ expersq + married + union, fe: nr: e(r2_within)" "e(r2_within)"
zput "r_squared" "wagepan" "lwage ~ expersq + married + union, fe: nr: e(r2_a_within)" "e(r2_a_within)"
reghdfe lwage expersq married union, absorb(nr year) vce(cluster nr) tolerance(1e-11)
zcoef "reg" "wagepan" "lwage ~ expersq + married + union, fe: nr + year, cluster: nr"
reghdfe lwage educ expersq married union, absorb(nr year) vce(cluster nr) tolerance(1e-11)
zcoef "reg" "wagepan" "lwage ~ educ + expersq + married + union, fe: nr + year, cluster: nr"

* tests/datasets/wages_large.csv: 61 rows have no hours and are left out; the region is a
* text whose letters are not all ASCII, encoded in the order of its code points, which is
* the order of the R reference. female is held as the texts true and false, which Stata
* reads as a string, so a variable of 0 and 1 is made first.
zdata "tests/datasets/wages_large.csv"
rename female female_text
generate byte female = (female_text == "true")
encode region, generate(place)
quietly tabulate place
local levels = r(r)
forvalues level = 1/`levels' {
    local name : label (place) `level'
    zputs "reg" "wages_large" "level `level' of place" "`name'"
}
regress wage hours educ
zreg "reg" "wages_large" "wage ~ hours + educ"
regress wage i.place hours
zreg "reg" "wages_large" "wage ~ category(region) + hours"

* == r_squared == Stata: e(r2), e(r2_a)
* The R squared of a regression and its adjusted form: with an intercept, without one (the
* total sum of squares is then about zero in Stata as in Zeff, and the adjusted form divides
* by N and not N - 1), and under analytic weights. The fits with fixed effects are written
* in the section of reg above, where e(r2) and e(r2_a) of reghdfe are the overall forms and
* e(r2_within) and e(r2_a_within) the forms of the demeaned regression.
zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
zr2 "wage1" "lwage ~ educ + exper + tenure"
zdata "tests/reference/data/wage2.csv"
regress lwage educ exper tenure [aweight = hours]
zr2 "wage2" "lwage ~ educ + exper + tenure, weights: hours, analytic"
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper c.exper#c.exper female
zr2 "wages" "log(wage) ~ educ + exper + exper^2 + female"
regress wage educ exper, noconstant
zr2 "wages" "wage ~ educ + exper - 1"

* == influence == Stata: predict with leverage, cooksd and rstudent
* The leverage, Cook's distance and the externally studentized residual of the first twenty
* rows of the shipped wages under log(wage) ~ educ + exper + exper^2 + female, the model
* whose first twenty values regression.R holds. A row the fit left out has no value in
* Stata either, and is written as NA. Stata's rstudent is the residual over the error
* without the row, as Zeff's is. R numbers its twenty among the rows the fit used; the rows
* here are numbered in the file.
* CHECK: that none of the first twenty rows of the file is left out of the fit; if one is,
* the twenty of regression.R run one row further than these.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage educ exper c.exper#c.exper female
predict double h, leverage
predict double d, cooksd
predict double t, rstudent
forvalues i = 1/20 {
    zput "influence" "wages" "log(wage) ~ educ + exper + exper^2 + female: leverage, row `i'" "h[`i']"
    zput "influence" "wages" "log(wage) ~ educ + exper + exper^2 + female: cooksd, row `i'" "d[`i']"
    zput "influence" "wages" "log(wage) ~ educ + exper + exper^2 + female: rstudent, row `i'" "t[`i']"
}

* == vif == Stata: estat vif
* The cases of vif.R: the factor of each regressor on the shipped wages and on wage1, each
* column of a category under its own name, and the uncentred factors of a fit without an
* intercept, which estat vif gives with the option uncentered. estat vif lists the terms in
* the order of their factors; each is written under its name.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
label define ind 1 "Agriculture" 2 "Mining" 3 "Utilities" 4 "Construction" ///
    5 "Manufacturing" 6 "Retail" 7 "Transport" 8 "Finance" 9 "Services" ///
    10 "Education" 11 "Health" 12 "Public administration"
encode industry, generate(ind) label(ind)
regress lwage educ exper c.exper#c.exper female
estat vif
zvif "wages" "log(wage) ~ educ + exper + exper^2 + female"
regress lwage educ i.ind
estat vif
zvif "wages" "log(wage) ~ educ + industry"
regress lwage educ exper, noconstant
estat vif, uncentered
zvif "wages" "log(wage) ~ educ + exper - 1"
zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
estat vif
zvif "wage1" "lwage ~ educ + exper + tenure"
regress lwage educ exper c.exper#c.exper tenure female
estat vif
zvif "wage1" "lwage ~ educ + exper + exper^2 + tenure + female"

* == ivreg == Stata: ivregress 2sls (and ivreg2, user-written)
* The cases of iv.R on Card's extract and on wage2. Each key names the equation, then what is
* instrumented by what. Stata writes the instrumented regressor and its instruments between
* brackets, and the other regressors are instruments for themselves.
* ivregress 2sls divides the residual sum of squares by N and prints z statistics unless
* small is written; with small it divides by N - k and prints t, as Zeff does, and every fit
* here is written with it. One fit is repeated without it: its standard errors are Zeff's
* times the square root of (N - k) / N. ivregress has vce(robust) and vce(cluster g) and no
* hc2 or hc3, so se: hc2 and se: hc3 of ivreg have no line here.
* The fit with fixed effects is written with the indicators of the effect, i.region, which
* gives the estimates and the classical errors of Zeff's fe: region with one command of
* Stata's own; the user-written ivreghdfe absorbs them and is not called.
* ivreg2 fits the same models; its estimates and errors are written for one model, to stand
* beside ivregress, and its statistics are in the two sections that follow.
* CHECK: that with small and vce(cluster g) ivregress carries G / (G - 1) times
* (N - 1) / (N - k) and refers its t to G - 1 degrees of freedom, as regress does.
zdata "tests/reference/data/card.csv"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4), small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4)
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4, without small"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4), vce(robust) small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4, se: robust"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), vce(robust) small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, se: robust"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), vce(cluster age) small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, cluster: age"
ivregress 2sls lwage black south smsa (educ exper = nearc4 nearc2 age), small
zreg "ivreg" "card" "lwage ~ black + south + smsa + educ + exper, educ + exper ~ nearc4 + nearc2 + age"
ivregress 2sls lwage (educ = nearc4), small
zreg "ivreg" "card" "lwage ~ educ, educ ~ nearc4"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2) [aweight = weight], small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, weights: weight, analytic"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2) [pweight = weight], small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, weights: weight, sampling"
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2) [fweight = fatheduc], small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, weights: fatheduc, frequency"
ivregress 2sls lwage exper expersq black smsa i.region (educ = nearc4 nearc2), small
zreg "ivreg" "card" "lwage ~ exper + expersq + black + smsa + educ, educ ~ nearc4 + nearc2, fe: region, as indicators"

ivreg2 lwage exper expersq black south smsa (educ = nearc4 nearc2), small
zcoef "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, by ivreg2"
ivreg2 lwage exper expersq black south smsa (educ = nearc4 nearc2), robust small
zcoef "ivreg" "card" "lwage ~ exper + expersq + black + south + smsa + educ, educ ~ nearc4 + nearc2, se: robust, by ivreg2"

zdata "tests/reference/data/wage2.csv"
ivregress 2sls lwage exper tenure (educ = sibs brthord), small
zreg "ivreg" "wage2" "lwage ~ exper + tenure + educ, educ ~ sibs + brthord"
ivregress 2sls lwage exper tenure (educ = sibs brthord), vce(cluster age) small
zreg "ivreg" "wage2" "lwage ~ exper + tenure + educ, educ ~ sibs + brthord, cluster: age"
ivregress 2sls lwage exper tenure black (educ = meduc feduc), small
zreg "ivreg" "wage2" "lwage ~ exper + tenure + black + educ, educ ~ meduc + feduc"
ivregress 2sls lwage exper tenure (educ = sibs meduc) [aweight = hours], small
zreg "ivreg" "wage2" "lwage ~ exper + tenure + educ, educ ~ sibs + meduc, weights: hours, analytic"

* == first_stage == Stata: estat firststage, estat overid, estat endogenous
* The statistics of the diagnostics of iv.R on Card's extract: the first-stage regression
* itself, which is the regression of the instrumented regressor on every instrument; then,
* after ivregress, the partial R squared and the F of the instruments outside the equation
* (estat firststage, whose minimum eigenvalue statistic is the Cragg-Donald F that Zeff
* prints, and whose option all adds Shea's partial R squared), Sargan's test of the
* over-identifying restrictions (estat overid) and the Durbin and Wu-Hausman tests (estat
* endogenous), the second of which is the F that Zeff prints under classical errors.
* After robust or clustered errors Stata's estat overid and estat endogenous give score
* tests, and a regression-based F, of the same two hypotheses, where Zeff prints Hansen's J
* and the Wald form of the Durbin-Wu-Hausman test: the two are close and are not expected to
* be equal. Hansen's J, the Kleibergen-Paap F and the test of endogeneity that Zeff's page
* names are those of the user-written ivreg2, written after them. The effective F of
* Montiel Olea and Pflueger is that of the user-written weakivtest, which the README does
* not list and which is not called.
* CHECK: the columns of r(singleresults) and r(multiresults); every cell is written under
* Stata's names. The names r(sargan), r(p_sargan), r(basmann), r(score), r(p_score) of estat
* overid and r(durbin), r(p_durbin), r(wu), r(p_wu), r(r_score), r(p_r_score), r(regF),
* r(p_regF) of estat endogenous. For ivreg2: e(cdf), e(rkf), e(widstat), e(sargan),
* e(sarganp), e(j), e(jp), e(jdf), e(estat), e(estatp), and whether its endog() statistic is
* the Wald form Zeff prints or the difference of two Sargan-Hansen statistics.
zdata "tests/reference/data/card.csv"
regress educ nearc4 nearc2 exper expersq black south smsa
zreg "first_stage" "card" "educ ~ nearc4 + nearc2 + exper + expersq + black + south + smsa, the first stage"

ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), small
estat firststage, all
zput "first_stage" "card" "educ ~ nearc4 + nearc2: minimum eigenvalue statistic (Cragg-Donald F)" "r(mineig)"
matrix S = r(singleresults)
matrix M = r(multiresults)
zmatrix "first_stage" "card" "educ ~ nearc4 + nearc2: estat firststage" S
zmatrix "first_stage" "card" "educ ~ nearc4 + nearc2: estat firststage, Shea" M
estat overid
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Sargan chi2" "r(sargan)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Sargan p" "r(p_sargan)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Sargan df" "r(df)"
estat endogenous
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Wu-Hausman F" "r(wu)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Wu-Hausman p" "r(p_wu)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Durbin chi2" "r(durbin)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2: Durbin p" "r(p_durbin)"

ivregress 2sls lwage exper expersq black south smsa (educ = nearc4), small
estat firststage, all
zput "first_stage" "card" "educ ~ nearc4: minimum eigenvalue statistic (Cragg-Donald F)" "r(mineig)"
matrix S = r(singleresults)
zmatrix "first_stage" "card" "educ ~ nearc4: estat firststage" S
estat endogenous
zput "first_stage" "card" "educ ~ nearc4: Wu-Hausman F" "r(wu)"
zput "first_stage" "card" "educ ~ nearc4: Wu-Hausman p" "r(p_wu)"

ivregress 2sls lwage black south smsa (educ KWW = nearc4 nearc2 fatheduc motheduc), small
estat firststage, all
zput "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: minimum eigenvalue statistic (Cragg-Donald F)" "r(mineig)"
matrix S = r(singleresults)
matrix M = r(multiresults)
zmatrix "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: estat firststage" S
zmatrix "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: estat firststage, Shea" M
estat overid
zput "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: Sargan chi2" "r(sargan)"
zput "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: Sargan p" "r(p_sargan)"
estat endogenous
zput "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: Wu-Hausman F" "r(wu)"
zput "first_stage" "card" "educ + KWW ~ nearc4 + nearc2 + fatheduc + motheduc: Wu-Hausman p" "r(p_wu)"

ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), vce(robust) small
estat firststage, all
matrix S = r(singleresults)
zmatrix "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: estat firststage" S
estat overid
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: score chi2 of over-identification" "r(score)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: score p of over-identification" "r(p_score)"
estat endogenous
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: score chi2 of endogeneity" "r(r_score)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: score p of endogeneity" "r(p_r_score)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: regression-based F of endogeneity" "r(regF)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust: regression-based p of endogeneity" "r(p_regF)"

ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), vce(cluster age) small
estat firststage, all
matrix S = r(singleresults)
zmatrix "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age: estat firststage" S

ivreg2 lwage exper expersq black south smsa (educ = nearc4 nearc2), small ffirst endog(educ)
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: Cragg-Donald F" "e(cdf)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: weak-identification statistic" "e(widstat)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: Sargan chi2" "e(sargan)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: Sargan p" "e(sarganp)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: endogeneity statistic" "e(estat)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, by ivreg2: endogeneity p" "e(estatp)"
ivreg2 lwage exper expersq black south smsa (educ = nearc4 nearc2), robust small ffirst endog(educ)
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: Kleibergen-Paap F" "e(rkf)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: weak-identification statistic" "e(widstat)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: Hansen J" "e(j)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: Hansen J p" "e(jp)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: Hansen J df" "e(jdf)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: endogeneity statistic" "e(estat)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, se: robust, by ivreg2: endogeneity p" "e(estatp)"
ivreg2 lwage exper expersq black south smsa (educ = nearc4 nearc2), cluster(age) small ffirst endog(educ)
zput "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age, by ivreg2: Kleibergen-Paap F" "e(rkf)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age, by ivreg2: Hansen J" "e(j)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age, by ivreg2: Hansen J p" "e(jp)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age, by ivreg2: endogeneity statistic" "e(estat)"
zput "first_stage" "card" "educ ~ nearc4 + nearc2, cluster: age, by ivreg2: endogeneity p" "e(estatp)"

* == ar_test == Stata: weakiv (user-written)
* The Anderson-Rubin test and its confidence set for cases of ar.R on Card's extract: two
* instruments, one, and the weak one alone, nearc2, whose set is not an interval. The test
* of the coefficient at zero is also among the stored results of ivreg2 with ffirst, as an F
* and as a chi-squared, and the F is Zeff's statistic under classical errors: the F of the
* instruments outside the equation on their number and N less all the instruments. weakiv
* gives the test and the set; the set is a text and is written as one.
* Under robust or clustered errors weakiv and ivreg2 use their own small-sample factors, and
* their statistics can differ from Zeff's in the third digit, as the help page of ar_test
* says. weakiv also gives the conditional likelihood ratio test, which Zeff does not.
* CHECK: the names of weakiv's stored results, written here as e(ar_chi2), e(ar_df), e(ar_p)
* and the text e(ar_cset); whether weakiv keeps the small-sample form after ivregress with
* small, so that its statistic is the F times its degrees of freedom; and how it finds the
* ends of the set, which is believed to be on a grid of points, so that they would stand
* within a step of the grid of Zeff's roots unless its options are set finer. The names
* e(arf), e(arfp), e(archi2), e(archi2p), e(ardf) and e(ardf_r) of ivreg2 with ffirst.
foreach instruments in "nearc4 nearc2" "nearc4" "nearc2" {
    local named = subinstr("`instruments'", " ", " + ", .)
    ivreg2 lwage exper expersq black south smsa (educ = `instruments'), small ffirst
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin F" "e(arf)"
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin F, p" "e(arfp)"
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin F, df1" "e(ardf)"
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin F, df2" "e(ardf_r)"
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin chi2" "e(archi2)"
    zput "ar_test" "card" "educ ~ `named', by ivreg2: Anderson-Rubin chi2, p" "e(archi2p)"
    ivregress 2sls lwage exper expersq black south smsa (educ = `instruments'), small
    weakiv
    zput "ar_test" "card" "educ ~ `named', by weakiv: Anderson-Rubin statistic" "e(ar_chi2)"
    zput "ar_test" "card" "educ ~ `named', by weakiv: Anderson-Rubin df" "e(ar_df)"
    zput "ar_test" "card" "educ ~ `named', by weakiv: Anderson-Rubin p" "e(ar_p)"
    zputs "ar_test" "card" "educ ~ `named', by weakiv: confidence set at 0.95" "`e(ar_cset)'"
}
ivregress 2sls lwage exper expersq black south smsa (educ = nearc4 nearc2), small
weakiv, level(99)
zputs "ar_test" "card" "educ ~ nearc4 + nearc2, by weakiv: confidence set at 0.99" "`e(ar_cset)'"

* == interact == Stata: ## and c.x#c.z
* The models of design.R that are written with interact, fitted by regress so that there
* are numbers to compare: every pair of educ, hours and female on wages_large, the same with
* the region as a category in the place of educ, and the three-way model of educ, exper and
* female on the shipped wages. interact([a, b, c], order: 2) is the three variables and the
* three pairs written with #, and order: 3 is c.a##c.b##c.c; a number is written c.x and a
* category i.g. The level numbers of place, the region encoded, are named in the section of
* reg above.
zdata "tests/datasets/wages_large.csv"
rename female female_text
generate byte female = (female_text == "true")
encode region, generate(place)
regress wage c.educ c.hours c.female c.educ#c.hours c.educ#c.female c.hours#c.female
zreg "interact" "wages_large" "wage ~ interact([educ, hours, female], order: 2)"
regress wage i.place c.female c.hours i.place#c.female i.place#c.hours c.female#c.hours
zreg "interact" "wages_large" "wage ~ interact([category(region), female, hours], order: 2)"
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)
regress lwage c.educ##c.exper##c.female
zreg "interact" "wages" "log(wage) ~ interact([educ, exper, female], order: 3)"

* == design == Stata: the variables of the fit (the column names of e(b))
* Stata keeps no model matrix: the columns of a fit are made from its factor-variable
* notation when they are needed and are named by the columns of e(b). Two things are written
* for two models of design.R on the shipped wages: the names of the columns of e(b), in
* Stata's order, with the intercept, _cons, last where Zeff has it first; and, for each
* column, its sum and its sum of squares over the rows the fit used, which design.R holds
* too. The columns are made by fvrevar, which gives a variable for each term of a list, and
* the terms are named by fvexpand.
* CHECK: that fvexpand and fvrevar list the terms of c.educ##c.exper##c.female in one order,
* and that fvrevar returns the variable itself for a plain term and a new one for a product.
regress lwage educ exper c.exper#c.exper female
local names : colfullnames e(b)
local j = 0
foreach name of local names {
    local ++j
    zputs "design" "wages" "log(wage) ~ educ + exper + exper^2 + female: column `j' of e(b)" "`name'"
}
fvexpand educ exper c.exper#c.exper female if e(sample)
local terms `r(varlist)'
fvrevar `terms' if e(sample)
local made `r(varlist)'
local k : word count `terms'
forvalues j = 1/`k' {
    local term : word `j' of `terms'
    local column : word `j' of `made'
    quietly generate double zsquare = `column'^2 if e(sample)
    quietly summarize `column' if e(sample)
    zput "design" "wages" "log(wage) ~ educ + exper + exper^2 + female: sum of `term'" "r(sum)"
    zput "design" "wages" "log(wage) ~ educ + exper + exper^2 + female: rows of `term'" "r(N)"
    quietly summarize zsquare if e(sample)
    zput "design" "wages" "log(wage) ~ educ + exper + exper^2 + female: sum of squares of `term'" "r(sum)"
    drop zsquare
}

regress lwage c.educ##c.exper##c.female
local names : colfullnames e(b)
local j = 0
foreach name of local names {
    local ++j
    zputs "design" "wages" "log(wage) ~ educ * exper * female: column `j' of e(b)" "`name'"
}
fvexpand c.educ##c.exper##c.female if e(sample)
local terms `r(varlist)'
fvrevar `terms' if e(sample)
local made `r(varlist)'
local k : word count `terms'
forvalues j = 1/`k' {
    local term : word `j' of `terms'
    local column : word `j' of `made'
    quietly generate double zsquare = `column'^2 if e(sample)
    quietly summarize `column' if e(sample)
    zput "design" "wages" "log(wage) ~ educ * exper * female: sum of `term'" "r(sum)"
    quietly summarize zsquare if e(sample)
    zput "design" "wages" "log(wage) ~ educ * exper * female: sum of squares of `term'" "r(sum)"
    drop zsquare
}

zclose
