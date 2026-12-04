* Stata's commands for the tests of the stats package that the catalogue pairs with a Stata
* command (Engine and Project Specification, section 13; release 0.10.0, step 46i):
* correlation, t_test, wilcoxon_test, kruskal_test, anova, posthoc, chi2_test, fisher_test,
* proportion_test, shapiro_test, ks_test, p_adjust, variance_test and mcnemar_test. Each
* section takes the dataset and the test of the R script named in it, so that a line of
* out/stats.csv stands beside a value the engine is already held to. Where an R script
* builds a series by a formula, the same formula is written here.
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines; a stored matrix under a wrong name stops the script.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/stats.do

do tests/reference/stata/common.do
zopen "stats"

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

* The first seven rows of a table shaped as r(table): estimate, standard error, statistic,
* p-value, the two limits and the degrees of freedom, a column for each term or comparison.
capture program drop ztable
program define ztable
    args function dataset prefix matrix
    local names : colfullnames `matrix'
    local k = colsof(`matrix')
    forvalues j = 1/`k' {
        local name : word `j' of `names'
        zput "`function'" "`dataset'" "`prefix': estimate, `name'" "`matrix'[1, `j']"
        zput "`function'" "`dataset'" "`prefix': standard error, `name'" "`matrix'[2, `j']"
        zput "`function'" "`dataset'" "`prefix': statistic, `name'" "`matrix'[3, `j']"
        zput "`function'" "`dataset'" "`prefix': p-value, `name'" "`matrix'[4, `j']"
        zput "`function'" "`dataset'" "`prefix': lower limit, `name'" "`matrix'[5, `j']"
        zput "`function'" "`dataset'" "`prefix': upper limit, `name'" "`matrix'[6, `j']"
        zput "`function'" "`dataset'" "`prefix': degrees of freedom, `name'" "`matrix'[7, `j']"
    }
end

* The series of the R scripts, round(3 sin(1.3 i) + 0.4 + i / 17, digits) for i = 1 to n, as
* the variable x of a new dataset, with i beside it. The rounding is written as a division by
* a power of ten, which gives the double nearest the decimal, as R's round() does.
capture program drop zseries
program define zseries
    args n digits
    clear
    set obs `n'
    generate long i = _n
    generate double x = round((3 * sin(i * 1.3) + 0.4 + i / 17) * 10^`digits') / 10^`digits'
end

* The table of an anova: the model, then each term with its sum of squares, degrees of
* freedom, F and p-value.
capture program drop zanova
program define zanova
    args dataset model
    zput "anova" "`dataset'" "`model': N" "e(N)"
    zput "anova" "`dataset'" "`model': model SS" "e(mss)"
    zput "anova" "`dataset'" "`model': model df" "e(df_m)"
    zput "anova" "`dataset'" "`model': model F" "e(F)"
    zput "anova" "`dataset'" "`model': model p" "Ftail(e(df_m), e(df_r), e(F))"
    zput "anova" "`dataset'" "`model': residual SS" "e(rss)"
    zput "anova" "`dataset'" "`model': residual df" "e(df_r)"
    zput "anova" "`dataset'" "`model': R squared" "e(r2)"
    zput "anova" "`dataset'" "`model': adjusted R squared" "e(r2_a)"
    local j = 1
    while "`e(term_`j')'" != "" {
        local term "`e(term_`j')'"
        zput "anova" "`dataset'" "`model': SS of `term'" "e(ss_`j')"
        zput "anova" "`dataset'" "`model': df of `term'" "e(df_`j')"
        zput "anova" "`dataset'" "`model': F of `term'" "e(F_`j')"
        zput "anova" "`dataset'" "`model': p of `term'" "Ftail(e(df_`j'), e(df_r), e(F_`j'))"
        local ++j
    }
end

* == correlation == Stata: pwcorr (pairwise), correlate (listwise)
* The correlations of id, wage, hours, female and educ of tests/datasets/wages_large.csv, the
* file of association.R: Pearson's under pairwise deletion with the p-value and the count of
* each pair (pwcorr), Pearson's and the covariances under listwise deletion (correlate),
* Spearman's with its p-values (spearman) and Kendall's tau-b of two pairs (ktau). The file
* holds female as the texts true and false, which Stata reads as a string, so a variable of 0
* and 1 is made first.
* Three differences of definition. Stata's spearman takes its p-value from Student's t on n - 2
* degrees of freedom at every size, where Zeff, like R, counts the exact distribution when
* there are no ties and n is at most 1,290; this file has ties, so both use t. Stata's ktau
* prints its p-value with a continuity correction, where Zeff, like R's cor.test, applies none
* in the normal approximation and counts the exact distribution below 50 values without ties;
* the coefficient is compared and the p-value is expected to differ. spearman without pw
* deletes listwise, as correlate does.
* CHECK: that pwcorr leaves r(C), r(sig) and r(Nobs); that spearman leaves r(Rho), r(P) and
* r(Nobs) when more than two variables are given; that ktau's p-value is the corrected one.
zdata "tests/datasets/wages_large.csv"
rename female female_text
generate byte female = (female_text == "true")
local vars id wage hours female educ

pwcorr `vars', sig obs
matrix C = r(C)
matrix P = r(sig)
matrix N = r(Nobs)
zmatrix "correlation" "wages_large" "pearson, pairwise: r" C
zmatrix "correlation" "wages_large" "pearson, pairwise: p" P
zmatrix "correlation" "wages_large" "pearson, pairwise: n" N

correlate `vars'
matrix C = r(C)
zmatrix "correlation" "wages_large" "pearson, listwise: r" C
zput "correlation" "wages_large" "pearson, listwise: n" "r(N)"

correlate `vars', covariance
matrix C = r(C)
zmatrix "correlation" "wages_large" "covariance, listwise" C

spearman `vars', pw stats(rho p obs)
matrix C = r(Rho)
matrix P = r(P)
zmatrix "correlation" "wages_large" "spearman, pairwise: rho" C
zmatrix "correlation" "wages_large" "spearman, pairwise: p" P

spearman `vars', stats(rho p obs)
matrix C = r(Rho)
zmatrix "correlation" "wages_large" "spearman, listwise: rho" C

ktau wage educ
zput "correlation" "wages_large" "kendall: tau-b of wage and educ" "r(tau_b)"
zput "correlation" "wages_large" "kendall: p of wage and educ, corrected for continuity" "r(p)"
zput "correlation" "wages_large" "kendall: n of wage and educ" "r(N)"
ktau wage hours
zput "correlation" "wages_large" "kendall: tau-b of wage and hours" "r(tau_b)"
zput "correlation" "wages_large" "kendall: p of wage and hours, corrected for continuity" "r(p)"
zput "correlation" "wages_large" "kendall: n of wage and hours" "r(N)"

* == t_test == Stata: ttest
* The cases of t_test.R on the shipped wages (packages/tier1/datasets/data/wages.csv), with
* lwage = log(wage): the two groups of female by Welch's test, the two groups of union on the
* pooled variance at 99% and by Welch's test at 90%, and the mean of lwage against 3 and 0;
* then the paired test on the shipped sleep data, which is in long form and is made wide first.
* Stata's ttest pools the two variances unless unequal is written, where Zeff keeps them
* apart unless equal_var: true is. With unequal the degrees of freedom are Satterthwaite's,
* which are Zeff's; the option welch gives Welch's other formula and is not used. The groups
* are taken in the order of their values, 0 before 1, as Zeff takes them, so the difference is
* that of group 0 less group 1. Stata prints the p-values of the three alternatives in every
* table and has no one-sided interval: r(p_l) is the p-value of alternative: less, r(p_u) of
* greater. ttest stores no limits, so the limits written here are the difference plus and minus
* the t quantile times r(se), from the stored results. ttest takes no weights, and the
* weighted case of t_test.R has no line here; ttest prints no effect size, which is esize
* twosample in Stata, and none is written.
zdata "packages/tier1/datasets/data/wages.csv"
generate double lwage = ln(wage)

ttest lwage, by(female) unequal
zput "t_test" "wages" "lwage by female, Welch: t" "r(t)"
zput "t_test" "wages" "lwage by female, Welch: df" "r(df_t)"
zput "t_test" "wages" "lwage by female, Welch: p, two-sided" "r(p)"
zput "t_test" "wages" "lwage by female, Welch: p, less" "r(p_l)"
zput "t_test" "wages" "lwage by female, Welch: p, greater" "r(p_u)"
zput "t_test" "wages" "lwage by female, Welch: difference" "r(mu_1) - r(mu_2)"
zput "t_test" "wages" "lwage by female, Welch: standard error" "r(se)"
zput "t_test" "wages" "lwage by female, Welch: lower limit at 0.95" "r(mu_1) - r(mu_2) - invttail(r(df_t), 0.025) * r(se)"
zput "t_test" "wages" "lwage by female, Welch: upper limit at 0.95" "r(mu_1) - r(mu_2) + invttail(r(df_t), 0.025) * r(se)"
zput "t_test" "wages" "lwage by female, Welch: n of group 0" "r(N_1)"
zput "t_test" "wages" "lwage by female, Welch: n of group 1" "r(N_2)"
zput "t_test" "wages" "lwage by female, Welch: mean of group 0" "r(mu_1)"
zput "t_test" "wages" "lwage by female, Welch: mean of group 1" "r(mu_2)"
zput "t_test" "wages" "lwage by female, Welch: sd of group 0" "r(sd_1)"
zput "t_test" "wages" "lwage by female, Welch: sd of group 1" "r(sd_2)"

ttest lwage, by(union) level(99)
zput "t_test" "wages" "lwage by union, pooled: t" "r(t)"
zput "t_test" "wages" "lwage by union, pooled: df" "r(df_t)"
zput "t_test" "wages" "lwage by union, pooled: p, two-sided" "r(p)"
zput "t_test" "wages" "lwage by union, pooled: difference" "r(mu_1) - r(mu_2)"
zput "t_test" "wages" "lwage by union, pooled: standard error" "r(se)"
zput "t_test" "wages" "lwage by union, pooled: lower limit at 0.99" "r(mu_1) - r(mu_2) - invttail(r(df_t), 0.005) * r(se)"
zput "t_test" "wages" "lwage by union, pooled: upper limit at 0.99" "r(mu_1) - r(mu_2) + invttail(r(df_t), 0.005) * r(se)"

ttest lwage, by(union) unequal level(90)
zput "t_test" "wages" "lwage by union, Welch: t" "r(t)"
zput "t_test" "wages" "lwage by union, Welch: df" "r(df_t)"
zput "t_test" "wages" "lwage by union, Welch: p, greater" "r(p_u)"
zput "t_test" "wages" "lwage by union, Welch: difference" "r(mu_1) - r(mu_2)"
zput "t_test" "wages" "lwage by union, Welch: standard error" "r(se)"

ttest lwage == 3
zput "t_test" "wages" "lwage against 3: t" "r(t)"
zput "t_test" "wages" "lwage against 3: df" "r(df_t)"
zput "t_test" "wages" "lwage against 3: p, two-sided" "r(p)"
zput "t_test" "wages" "lwage against 3: p, greater" "r(p_u)"
zput "t_test" "wages" "lwage against 3: n" "r(N_1)"
zput "t_test" "wages" "lwage against 3: mean" "r(mu_1)"
zput "t_test" "wages" "lwage against 3: sd" "r(sd_1)"
zput "t_test" "wages" "lwage against 3: standard error" "r(se)"
zput "t_test" "wages" "lwage against 3: lower limit of the mean at 0.90" "r(mu_1) - invttail(r(df_t), 0.05) * r(se)"
zput "t_test" "wages" "lwage against 3: upper limit of the mean at 0.90" "r(mu_1) + invttail(r(df_t), 0.05) * r(se)"

ttest lwage == 0
zput "t_test" "wages" "lwage against 0: t" "r(t)"
zput "t_test" "wages" "lwage against 0: df" "r(df_t)"
zput "t_test" "wages" "lwage against 0: p, two-sided" "r(p)"

* CHECK: that after the paired form r(mu_1) and r(mu_2) are the means of the two variables,
* r(se) the standard error of their difference and r(df_t) the pairs less one.
zdata "packages/tier1/datasets/data/sleep.csv"
reshape wide extra, i(id) j(group)
ttest extra1 == extra2
zput "t_test" "sleep" "extra, group 1 and group 2, paired: t" "r(t)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: df" "r(df_t)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: p, two-sided" "r(p)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: p, less" "r(p_l)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: p, greater" "r(p_u)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: mean difference" "r(mu_1) - r(mu_2)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: standard error" "r(se)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: lower limit at 0.95" "r(mu_1) - r(mu_2) - invttail(r(df_t), 0.025) * r(se)"
zput "t_test" "sleep" "extra, group 1 and group 2, paired: upper limit at 0.95" "r(mu_1) - r(mu_2) + invttail(r(df_t), 0.025) * r(se)"

* == wilcoxon_test == Stata: ranksum, signrank (paired)
* Cases of wilcoxon.R. The rank-sum test on its two typed groups with ties and on two of its
* grids of group sizes, 8 and 13, and 30 and 25, built from the series; the signed-rank test
* of its typed values against 5, of the series of twenty against 0.5, and of its nine pairs.
* Stata's ranksum reports the sum of the ranks of the first group and a z, not W. W as Zeff
* and R give it is that sum less n1 (n1 + 1) / 2, and is written so from the stored results.
* The z has no continuity correction, so its p-value is that of exact: false, correct: false
* in Zeff. signrank reports the sums of the positive and of the negative ranks, the first of
* which is V, and a z without a correction likewise.
* Differences of zero: signrank ranks them with the other differences and takes them out of
* the variance, so the positive ranks it sums are ranks among all the differences. Zeff's
* exact test ranks them so too; Zeff's approximation, like R's, drops them before ranking, so
* its V is smaller than Stata's sum where there are zeros. The typed values against 5 hold
* three zeros and show this; the other cases have none.
* Stata gives no Hodges-Lehmann estimate and no interval with either command.
* CHECK: the names r(p_exact) after ranksum, exact and after signrank, exact, and whether
* Stata's exact p-value is counted over the tied ranks, as Zeff's and R's are, or refused or
* computed otherwise when there are ties; and that r(sum_pos) of signrank is a sum of ranks
* that count the differences of zero, as its manual is remembered to say.
clear
input double y byte g
1 1
2 1
2 1
3 1
3 1
3 1
8 1
9 1
2 2
3 2
3 2
4 2
5 2
5 2
6 2
end
ranksum y, by(g)
zput "wilcoxon_test" "typed" "two groups with ties: W" "r(sum_obs) - r(N_1) * (r(N_1) + 1) / 2"
zput "wilcoxon_test" "typed" "two groups with ties: rank sum of the first group" "r(sum_obs)"
zput "wilcoxon_test" "typed" "two groups with ties: z, no correction" "r(z)"
zput "wilcoxon_test" "typed" "two groups with ties: p from z, no correction" "2 * normal(-abs(r(z)))"
ranksum y, by(g) exact
zput "wilcoxon_test" "typed" "two groups with ties: exact p" "r(p_exact)"

* The first group is series(m); the second is the first n values of series(n + 3) read from
* its end, less 0.3: the values at i = n + 3 down to 4.
foreach sizes in "8 13" "30 25" {
    local m : word 1 of `sizes'
    local n : word 2 of `sizes'
    clear
    set obs `=`m' + `n''
    generate byte g = cond(_n <= `m', 1, 2)
    generate long i = cond(g == 1, _n, _n - `m' + 3)
    generate double y = round((3 * sin(i * 1.3) + 0.4 + i / 17) * 1e6) / 1e6
    replace y = y - 0.3 if g == 2
    ranksum y, by(g)
    zput "wilcoxon_test" "series_`m'_and_`n'" "rank sum: W" "r(sum_obs) - r(N_1) * (r(N_1) + 1) / 2"
    zput "wilcoxon_test" "series_`m'_and_`n'" "rank sum: z, no correction" "r(z)"
    zput "wilcoxon_test" "series_`m'_and_`n'" "rank sum: p from z, no correction" "2 * normal(-abs(r(z)))"
    ranksum y, by(g) exact
    zput "wilcoxon_test" "series_`m'_and_`n'" "rank sum: exact p" "r(p_exact)"
}

clear
input double y
3
1
4
1
5
9
2
6
5
3
5
8
9
7
9
end
signrank y = 5
zput "wilcoxon_test" "typed" "values against 5: sum of the positive ranks, zeros ranked" "r(sum_pos)"
zput "wilcoxon_test" "typed" "values against 5: sum of the negative ranks, zeros ranked" "r(sum_neg)"
zput "wilcoxon_test" "typed" "values against 5: differences of zero" "r(N_tie)"
zput "wilcoxon_test" "typed" "values against 5: z, no correction" "r(z)"
zput "wilcoxon_test" "typed" "values against 5: p from z, no correction" "2 * normal(-abs(r(z)))"

zseries 20 6
signrank x = 0.5
zput "wilcoxon_test" "series_20" "series against 0.5: V" "r(sum_pos)"
zput "wilcoxon_test" "series_20" "series against 0.5: z, no correction" "r(z)"
zput "wilcoxon_test" "series_20" "series against 0.5: p from z, no correction" "2 * normal(-abs(r(z)))"
signrank x = 0.5, exact
zput "wilcoxon_test" "series_20" "series against 0.5: exact p" "r(p_exact)"

clear
input double a double b
1.83 0.878
0.50 0.647
1.62 0.598
2.48 2.05
1.68 1.06
1.88 1.29
1.55 1.06
3.06 3.14
1.30 1.29
end
signrank a = b
zput "wilcoxon_test" "typed" "nine pairs: V" "r(sum_pos)"
zput "wilcoxon_test" "typed" "nine pairs: z, no correction" "r(z)"
zput "wilcoxon_test" "typed" "nine pairs: p from z, no correction" "2 * normal(-abs(r(z)))"
signrank a = b, exact
zput "wilcoxon_test" "typed" "nine pairs: exact p" "r(p_exact)"

* == kruskal_test == Stata: kwallis
* Three cases of kruskal.R: the series of 24 in three groups taken in turn, the series of 24
* rounded to one decimal in three groups of eight, which ties heavily, and the series of 300
* rounded to two decimals in five groups. kwallis prints two statistics, without and with the
* correction for ties; the second, r(chi2_adj), is the H of Zeff and of R. It stores no
* p-value, which is written here as the upper tail of chi-squared from the stored results.
zseries 24 6
generate byte g = 1 + mod(i - 1, 3)
kwallis x, by(g)
zput "kruskal_test" "series_24" "three groups in turn: H, corrected for ties" "r(chi2_adj)"
zput "kruskal_test" "series_24" "three groups in turn: H, not corrected" "r(chi2)"
zput "kruskal_test" "series_24" "three groups in turn: df" "r(df)"
zput "kruskal_test" "series_24" "three groups in turn: p" "chi2tail(r(df), r(chi2_adj))"

zseries 24 1
generate byte g = ceil(i / 8)
kwallis x, by(g)
zput "kruskal_test" "series_24_one_decimal" "three groups of eight: H, corrected for ties" "r(chi2_adj)"
zput "kruskal_test" "series_24_one_decimal" "three groups of eight: H, not corrected" "r(chi2)"
zput "kruskal_test" "series_24_one_decimal" "three groups of eight: df" "r(df)"
zput "kruskal_test" "series_24_one_decimal" "three groups of eight: p" "chi2tail(r(df), r(chi2_adj))"

zseries 300 2
generate byte g = 1 + mod(i - 1, 5)
kwallis x, by(g)
zput "kruskal_test" "series_300_two_decimals" "five groups in turn: H, corrected for ties" "r(chi2_adj)"
zput "kruskal_test" "series_300_two_decimals" "five groups in turn: df" "r(df)"
zput "kruskal_test" "series_300_two_decimals" "five groups in turn: p" "chi2tail(r(df), r(chi2_adj))"

* == anova == Stata: oneway, anova, estat esize
* The one-way form: a case of anova.R, the series of 24 in three groups taken in turn, each
* group scaled and shifted so that the variances differ. Stata's oneway gives the classical F
* on the pooled variance, which is Zeff's equal_var: true. Stata has no command of its own for
* Welch's F, Zeff's default, and none is written.
* The factorial form: the layout of anova.R on 60 rows, two text factors a and b laid out
* with periods of 7 and 11, the outcome y and the covariate x by their formulas. Stata's anova
* gives type 3 sums of squares, Zeff's type: 3, and with sequential the sequential ones,
* type: 1; it has no type 2, Zeff's default. A variable of anova is a category unless written
* c.x. The text factors are encoded to numbers first; the order of their levels does not
* change a table.
* estat esize after anova gives eta squared (the partial measure of each term) and, with
* epsilon and omega, the other two. Its omega squared is computed from the F of the term
* alone, which is Zeff's effect: omega_f and not its effect: omega; on the row of the model
* the two are one figure.
* CHECK: the columns of r(esize) after estat esize; every cell is written under Stata's own
* row and column names, so the first run shows them. The names e(term_#), e(ss_#), e(df_#)
* and e(F_#) that anova stores for its terms.
zseries 24 6
generate byte g = 1 + mod(i - 1, 3)
replace x = x * (0.5 + 0.4 * g) + 0.3 * g
oneway x g
zput "anova" "series_24" "one-way, three groups, classical: F" "r(F)"
zput "anova" "series_24" "one-way, three groups, classical: df between" "r(df_m)"
zput "anova" "series_24" "one-way, three groups, classical: df within" "r(df_r)"
zput "anova" "series_24" "one-way, three groups, classical: p" "Ftail(r(df_m), r(df_r), r(F))"
zput "anova" "series_24" "one-way, three groups, classical: SS between" "r(mss)"
zput "anova" "series_24" "one-way, three groups, classical: SS within" "r(rss)"
zput "anova" "series_24" "one-way, three groups, classical: eta squared" "r(mss) / (r(mss) + r(rss))"
zput "anova" "series_24" "one-way, three groups, classical: n" "r(N)"

clear
set obs 60
generate long i = _n
generate double y = round((3 * sin(i * 1.3) + 0.4 + i / 17) * 1e4) / 1e4
generate str1 a = word("p p q p r q p", 1 + mod(i - 1, 7))
generate str1 b = word("u v w z u v u w z u v", 1 + mod(i - 1, 11))
generate double x = round((2 * cos(i * 0.7) + i / 20) * 1e4) / 1e4
encode a, generate(fa)
encode b, generate(fb)

anova y fa##fb
zanova "layout_60" "y ~ a * b, type 3"
estat esize
matrix E = r(esize)
zmatrix "anova" "layout_60" "y ~ a * b, type 3, estat esize" E
estat esize, epsilon
matrix E = r(esize)
zmatrix "anova" "layout_60" "y ~ a * b, type 3, estat esize, epsilon" E
estat esize, omega
matrix E = r(esize)
zmatrix "anova" "layout_60" "y ~ a * b, type 3, estat esize, omega" E

anova y fa##fb, sequential
zanova "layout_60" "y ~ a * b, type 1"

anova y fb##fa, sequential
zanova "layout_60" "y ~ b * a, type 1"

anova y fa fb
zanova "layout_60" "y ~ a + b, type 3"

anova y fa##fb c.x
zanova "layout_60" "y ~ a * b + x, type 3"

* == posthoc == Stata: pwcompare, pwmean, oneway with bonferroni, scheffe and sidak
* The comparisons of posthoc.R on the shipped wages: hours by industry, twelve groups and 66
* pairs, after the classical one-way analysis, under tukey, scheffe, bonferroni, sidak and no
* adjustment, each with its difference, standard error, t, p-value and limits at 95%. Then the
* marginal means of a after y ~ a * b + x on the layout of 60 rows, and its cells.
* Stata compares on the pooled variance throughout, which is Zeff's posthoc after equal_var:
* true, and has no command for games_howell nor for the adjustments holm, hochberg, hommel, bh
* and by. Stata writes each comparison as the later level less the earlier, 2vs1, where Zeff
* writes the first less the second: the difference, the t and the limits have the opposite
* sign, and the limits change places. The industry is encoded in the order of its names, and
* the name of each level number is written to the file.
* After anova, pwcompare takes the marginal mean of a level with the other factors balanced,
* as Zeff does; the covariate of the model here enters every mean alike and leaves each
* difference as it is.
* oneway hours industry, bonferroni scheffe sidak prints the same p-values as a table and
* stores none of them, so it is run and nothing is written from it. pwmean prints the table of
* pwcompare; the differences it stores are written beside those of pwcompare.
* CHECK: that pwcompare leaves r(table_vs) with a column for each pair and the rows b, se, t,
* pvalue, ll, ul, df; that pwmean leaves e(b_vs); and that balanced factors are pwcompare's
* default (its option asobserved being the other choice), on which the comparisons of a term
* of the factorial model rest.
zdata "packages/tier1/datasets/data/wages.csv"
encode industry, generate(ind)
forvalues level = 1/12 {
    local name : label (ind) `level'
    zputs "posthoc" "wages" "hours by industry: level `level' of ind" "`name'"
}

oneway hours ind, bonferroni scheffe sidak
zput "anova" "wages" "hours by industry, classical: F" "r(F)"
zput "anova" "wages" "hours by industry, classical: df between" "r(df_m)"
zput "anova" "wages" "hours by industry, classical: df within" "r(df_r)"
zput "anova" "wages" "hours by industry, classical: p" "Ftail(r(df_m), r(df_r), r(F))"

anova hours ind
foreach method in tukey scheffe bonferroni sidak noadjust {
    pwcompare ind, mcompare(`method') effects
    matrix T = r(table_vs)
    ztable "posthoc" "wages" "hours by industry, `method'" T
}
pwcompare ind, mcompare(tukey) effects level(99)
matrix T = r(table_vs)
ztable "posthoc" "wages" "hours by industry, tukey, level 0.99" T

pwmean hours, over(ind) mcompare(tukey) effects
matrix B = e(b_vs)
zmatrix "posthoc" "wages" "hours by industry, pwmean: difference" B

clear
set obs 60
generate long i = _n
generate double y = round((3 * sin(i * 1.3) + 0.4 + i / 17) * 1e4) / 1e4
generate str1 a = word("p p q p r q p", 1 + mod(i - 1, 7))
generate str1 b = word("u v w z u v u w z u v", 1 + mod(i - 1, 11))
generate double x = round((2 * cos(i * 0.7) + i / 20) * 1e4) / 1e4
encode a, generate(fa)
encode b, generate(fb)
anova y fa##fb c.x
pwcompare fa, mcompare(tukey) effects
matrix T = r(table_vs)
ztable "posthoc" "layout_60" "y ~ a * b + x, term a, tukey" T
pwcompare fa, mcompare(bonferroni) effects
matrix T = r(table_vs)
ztable "posthoc" "layout_60" "y ~ a * b + x, term a, bonferroni" T
pwcompare fa#fb, mcompare(tukey) effects
matrix T = r(table_vs)
ztable "posthoc" "layout_60" "y ~ a * b + x, term a:b, tukey" T

* == chi2_test == Stata: tabulate, chi2
* The tests of independence of counts.R on the shipped wages: industry by female, and union
* by female. tabulate, chi2 is Pearson's chi-squared without a continuity correction, which
* is Zeff's default; Stata has no option for the correction, and no command of its own for the
* fit of one variable to given proportions, so chi2_test with correct: true or with p: has no
* line here. The degrees of freedom are written as (rows - 1)(columns - 1) from the stored
* counts of rows and columns.
zdata "packages/tier1/datasets/data/wages.csv"
tabulate industry female, chi2
zput "chi2_test" "wages" "industry by female: chi2" "r(chi2)"
zput "chi2_test" "wages" "industry by female: df" "(r(r) - 1) * (r(c) - 1)"
zput "chi2_test" "wages" "industry by female: p" "r(p)"
zput "chi2_test" "wages" "industry by female: n" "r(N)"
tabulate union female, chi2
zput "chi2_test" "wages" "union by female: chi2" "r(chi2)"
zput "chi2_test" "wages" "union by female: df" "(r(r) - 1) * (r(c) - 1)"
zput "chi2_test" "wages" "union by female: p" "r(p)"
zput "chi2_test" "wages" "union by female: n" "r(N)"

* == fisher_test == Stata: tabulate, exact
* The catalogue names no Stata command for fisher_test; tabulate, exact is its command, and
* the help page of fisher_test writes it. Tables of fisher.R: union by female on the shipped
* wages, and typed tables through tabi, 2 x 2 and larger. Stata gives the two-sided exact
* p-value, with a one-sided one on a 2 x 2 table, and no odds ratio and no interval, so the
* p-values alone are written.
* CHECK: which side the one-sided r(p1_exact) is: it is believed to be the side on which the
* table observed lies, so that it is the smaller of Zeff's alternative: less and greater.
tabulate union female, exact
zput "fisher_test" "wages" "union by female: p, two-sided" "r(p_exact)"
zput "fisher_test" "wages" "union by female: p, one-sided" "r(p1_exact)"
tabi 3 1 \ 1 3, exact
zput "fisher_test" "typed" "3 1 / 1 3: p, two-sided" "r(p_exact)"
zput "fisher_test" "typed" "3 1 / 1 3: p, one-sided" "r(p1_exact)"
tabi 5 0 \ 3 4, exact
zput "fisher_test" "typed" "5 0 / 3 4: p, two-sided" "r(p_exact)"
zput "fisher_test" "typed" "5 0 / 3 4: p, one-sided" "r(p1_exact)"
tabi 12 5 \ 7 20, exact
zput "fisher_test" "typed" "12 5 / 7 20: p, two-sided" "r(p_exact)"
zput "fisher_test" "typed" "12 5 / 7 20: p, one-sided" "r(p1_exact)"
tabi 300 120 \ 80 500, exact
zput "fisher_test" "typed" "300 120 / 80 500: p, two-sided" "r(p_exact)"
tabi 4 4 \ 4 4, exact
zput "fisher_test" "typed" "4 4 / 4 4: p, two-sided" "r(p_exact)"
tabi 2 4 \ 3 1 \ 1 5, exact
zput "fisher_test" "typed" "2 4 / 3 1 / 1 5: p, two-sided" "r(p_exact)"
tabi 2 4 0 \ 3 1 2 \ 1 5 3, exact
zput "fisher_test" "typed" "2 4 0 / 3 1 2 / 1 5 3: p, two-sided" "r(p_exact)"
tabi 1 2 3 \ 2 3 1 \ 3 1 2, exact
zput "fisher_test" "typed" "1 2 3 / 2 3 1 / 3 1 2: p, two-sided" "r(p_exact)"
tabi 4 1 2 0 \ 1 3 1 2 \ 0 2 5 1 \ 2 0 1 4, exact
zput "fisher_test" "typed" "4 1 2 0 / 1 3 1 2 / 0 2 5 1 / 2 0 1 4: p, two-sided" "r(p_exact)"

* == proportion_test == Stata: prtest
* Cases of counts.R: the share of union members of the shipped wages against 0.3 and 0.35,
* the share by female, and a coin of ten tosses with seven heads. prtest gives the z without
* a continuity correction, which is Zeff's statistic, with Wald's intervals, Zeff's ci: wald;
* Zeff's default interval, Wilson's, and the exact one are those of ci proportions with
* wilson and exact, written beside. Stata has no option for Yates's correction. For two
* groups the z uses the pooled proportion, as Zeff's does, and the groups are taken as 0 then
* 1. The two-sided p-value is written from the stored z.
* CHECK: the names of the stored proportions, counts and limits of prtest, which have changed
* between releases: r(P_1), r(N_1), r(P_2), r(N_2) are written here, and the Wald limits are
* written from them by the formula; r(p_l) and r(p_u) for the one-sided p-values.
zdata "packages/tier1/datasets/data/wages.csv"
prtest union == 0.3
zput "proportion_test" "wages" "union against 0.3: z" "r(z)"
zput "proportion_test" "wages" "union against 0.3: p, two-sided" "2 * normal(-abs(r(z)))"
zput "proportion_test" "wages" "union against 0.3: p, greater" "r(p_u)"
zput "proportion_test" "wages" "union against 0.3: proportion" "r(P_1)"
zput "proportion_test" "wages" "union against 0.3: n" "r(N_1)"
zput "proportion_test" "wages" "union against 0.3: Wald lower limit at 0.95" "r(P_1) - invnormal(0.975) * sqrt(r(P_1) * (1 - r(P_1)) / r(N_1))"
zput "proportion_test" "wages" "union against 0.3: Wald upper limit at 0.95" "r(P_1) + invnormal(0.975) * sqrt(r(P_1) * (1 - r(P_1)) / r(N_1))"
prtest union == 0.35
zput "proportion_test" "wages" "union against 0.35: z" "r(z)"
zput "proportion_test" "wages" "union against 0.35: p, less" "r(p_l)"
ci proportions union, wilson
zput "proportion_test" "wages" "union: Wilson lower limit at 0.95" "r(lb)"
zput "proportion_test" "wages" "union: Wilson upper limit at 0.95" "r(ub)"
ci proportions union, exact
zput "proportion_test" "wages" "union: exact lower limit at 0.95" "r(lb)"
zput "proportion_test" "wages" "union: exact upper limit at 0.95" "r(ub)"

prtest union, by(female)
zput "proportion_test" "wages" "union by female: z" "r(z)"
zput "proportion_test" "wages" "union by female: p, two-sided" "2 * normal(-abs(r(z)))"
zput "proportion_test" "wages" "union by female: p, less" "r(p_l)"
zput "proportion_test" "wages" "union by female: difference" "r(P_1) - r(P_2)"
zput "proportion_test" "wages" "union by female: Wald lower limit at 0.95" "r(P_1) - r(P_2) - invnormal(0.975) * sqrt(r(P_1) * (1 - r(P_1)) / r(N_1) + r(P_2) * (1 - r(P_2)) / r(N_2))"
zput "proportion_test" "wages" "union by female: Wald upper limit at 0.95" "r(P_1) - r(P_2) + invnormal(0.975) * sqrt(r(P_1) * (1 - r(P_1)) / r(N_1) + r(P_2) * (1 - r(P_2)) / r(N_2))"

prtesti 10 7 0.5, count
zput "proportion_test" "typed" "7 of 10 against 0.5: z" "r(z)"
zput "proportion_test" "typed" "7 of 10 against 0.5: p, two-sided" "2 * normal(-abs(r(z)))"
zput "proportion_test" "typed" "7 of 10 against 0.5: p, less" "r(p_l)"
cii proportions 10 7, wilson
zput "proportion_test" "typed" "7 of 10: Wilson lower limit at 0.95" "r(lb)"
zput "proportion_test" "typed" "7 of 10: Wilson upper limit at 0.95" "r(ub)"
cii proportions 10 7, exact
zput "proportion_test" "typed" "7 of 10: exact lower limit at 0.95" "r(lb)"
zput "proportion_test" "typed" "7 of 10: exact upper limit at 0.95" "r(ub)"
prtesti 10 7 12 3, count
zput "proportion_test" "typed" "7 of 10 and 3 of 12: z" "r(z)"
zput "proportion_test" "typed" "7 of 10 and 3 of 12: p, two-sided" "2 * normal(-abs(r(z)))"

* == shapiro_test == Stata: swilk
* The shapes of shapiro.R at the sizes 4, 5, 11, 12, 50 and 2,000: the normal quantiles in a
* fixed scrambled order (quantiles), the same rounded to one decimal (ties), a skewed
* transform of them (skewed) and, up to 50, the series. Stata's swilk takes 4 to 2,000
* values, where Zeff, like R, takes 3 to 5,000, so the sizes 3 and 5,000 of shapiro.R have
* no line here. swilk prints V and z beside W and the p-value; W and the p-value are written.
* CHECK: the range of sizes swilk accepts, written here from memory of its manual.
* CHECK: that swilk's W and p-value are those of Royston's algorithm AS R94, which R's
* shapiro.test and Zeff follow; Stata's manual names Royston (1992), the method that
* algorithm implements, and a difference in the later digits of the p-value would show a
* different set of constants.
foreach n of numlist 4 5 11 12 50 2000 {
    clear
    set obs `n'
    generate long i = _n
    generate double quantiles = invnormal((mod(i * 7919, `n') + 1 - 0.5) / `n')
    generate double ties = round(quantiles * 10) / 10
    generate double skewed = exp(quantiles / 2)
    generate double series = 3 * sin(i * 1.3) + 0.4 + i / 17
    local shapes quantiles ties skewed series
    if `n' > 50 {
        local shapes quantiles ties skewed
    }
    foreach shape of local shapes {
        swilk `shape'
        zput "shapiro_test" "normal_like_`n'" "`shape': W" "r(W)"
        zput "shapiro_test" "normal_like_`n'" "`shape': p" "r(p)"
        zput "shapiro_test" "normal_like_`n'" "`shape': n" "r(N)"
    }
}

* == ks_test == Stata: ksmirnov
* Cases of ks.R: the normal quantiles of a sample in a fixed scrambled order, and the same
* shifted and scaled, against the standard normal at seven sizes; exponential quantiles of
* rate 2.5 against the exponential of rate 2, and values on (2, 5) against the uniform there,
* at 45 and 150. In Stata the distribution is written as its distribution function of the
* variable. ksmirnov prints the two one-sided distances and the combined one, r(D), which is
* Zeff's D. Its p-value is from the limiting distribution at every size, where Zeff counts the
* exact distribution below 100 values without ties: D is compared at every size and the
* p-value at 100 values and more. The form with estimated: true (Lilliefors) and the test of
* two samples have no line here: Stata has no command for the first, and Zeff does not give
* the second.
* CHECK: whether this release of Stata still stores a corrected p-value for the one-sample
* test, r(p_cor), which older releases printed beside r(p); it is written and is NA if not.
foreach n of numlist 7 25 60 99 100 250 1000 {
    clear
    set obs `n'
    generate long i = _n
    generate double z = invnormal((mod(i * 7919, `n') + 1 - 0.5) / `n')
    generate double shifted = 0.3 + 1.2 * z
    ksmirnov z = normal(z)
    zput "ks_test" "normal_like_`n'" "quantiles against normal(0, 1): D" "r(D)"
    zput "ks_test" "normal_like_`n'" "quantiles against normal(0, 1): p, limiting distribution" "r(p)"
    zput "ks_test" "normal_like_`n'" "quantiles against normal(0, 1): p, corrected" "r(p_cor)"
    ksmirnov shifted = normal(shifted)
    zput "ks_test" "normal_like_`n'" "0.3 + 1.2 z against normal(0, 1): D" "r(D)"
    zput "ks_test" "normal_like_`n'" "0.3 + 1.2 z against normal(0, 1): p, limiting distribution" "r(p)"
    zput "ks_test" "normal_like_`n'" "0.3 + 1.2 z against normal(0, 1): p, corrected" "r(p_cor)"
}
foreach n of numlist 45 150 {
    clear
    set obs `n'
    generate long i = _n
    generate double u = (mod(i * 7919, `n') + 1 - 0.5) / `n'
    generate double waiting = -ln(1 - u) / 2.5
    generate double spread = 2 + 3 * u^1.3
    ksmirnov waiting = 1 - exp(-2 * waiting)
    zput "ks_test" "probabilities_`n'" "exponential quantiles of rate 2.5 against exponential(rate: 2): D" "r(D)"
    zput "ks_test" "probabilities_`n'" "exponential quantiles of rate 2.5 against exponential(rate: 2): p, limiting distribution" "r(p)"
    ksmirnov spread = (spread - 2) / 3
    zput "ks_test" "probabilities_`n'" "2 + 3 u^1.3 against uniform(2, 5): D" "r(D)"
    zput "ks_test" "probabilities_`n'" "2 + 3 u^1.3 against uniform(2, 5): p, limiting distribution" "r(p)"
}

* == p_adjust == Stata: test, mtest()
* Stata has no command that adjusts a variable of p-values: it adjusts within one command,
* in the mtest() option of test and the mcompare() option of pwcompare, and offers there
* bonferroni, holm and sidak, its sidak being the single-step form of Zeff. Two things are
* written. First, the three restrictions of a regression on Wooldridge's wage1 tested one by
* one, with no adjustment and under each of the three methods: Zeff's p_adjust of the
* unadjusted p-values is to give the adjusted ones. Second, the first vector of kruskal.R,
* 0.01, 0.04, 0.03, 0.005 and 0.2, adjusted by the three formulas written out in Stata's
* arithmetic, which is no command of Stata's and is marked so in its keys. hochberg, hommel,
* bh and by have no Stata command and no line here.
* CHECK: the columns of r(mtest), believed to be the statistic, its degrees of freedom and
* the p-value, adjusted where a method is named; every cell is written under Stata's names.
zdata "tests/reference/data/wage1.csv"
regress lwage educ exper tenure
foreach method in noadjust bonferroni holm sidak {
    test (educ = 0.1) (exper = 0.005) (tenure = 0.02), mtest(`method')
    matrix M = r(mtest)
    zmatrix "p_adjust" "wage1" "lwage ~ educ + exper + tenure, test of educ = 0.1, exper = 0.005, tenure = 0.02, mtest(`method')" M
}

clear
input double p
0.01
0.04
0.03
0.005
0.2
end
generate long place = _n
generate double bonferroni = min(1, _N * p)
generate double sidak = min(1, 1 - (1 - p)^_N)
sort p
generate double holm = (_N - _n + 1) * p
replace holm = max(holm, holm[_n - 1]) if _n > 1
replace holm = min(1, holm)
sort place
forvalues i = 1/5 {
    zput "p_adjust" "typed" "written out, bonferroni: p-value `i' of 0.01, 0.04, 0.03, 0.005, 0.2" "bonferroni[`i']"
    zput "p_adjust" "typed" "written out, sidak: p-value `i' of 0.01, 0.04, 0.03, 0.005, 0.2" "sidak[`i']"
    zput "p_adjust" "typed" "written out, holm: p-value `i' of 0.01, 0.04, 0.03, 0.005, 0.2" "holm[`i']"
}

* == variance_test == Stata: robvar, sdtest
* The datasets of variance.R: the wage of the shipped wages in 2019 by union, by female and
* by industry, and the size of the shipped firms by industry. robvar prints three statistics:
* W50, centred on the median, is Zeff's default (Brown and Forsythe); W0, centred on the mean,
* is center: mean; W10, on the trimmed mean, is not offered by Zeff and is not written.
* sdtest is the ratio of two variances, method: f, the group of the smaller value over the
* other, as Zeff orders them; it stores no limits, which are written as the ratio over the
* two quantiles of F, from the stored results. Bartlett's test, method: bartlett, is the line
* that oneway prints under its table. The industry is encoded to numbers for by().
zdata "packages/tier1/datasets/data/wages.csv"
keep if year == 2019
encode industry, generate(ind)
foreach group in union female ind {
    robvar wage, by(`group')
    zput "variance_test" "wages_2019" "wage by `group', levene on the median: W50" "r(w50)"
    zput "variance_test" "wages_2019" "wage by `group', levene on the median: p" "r(p_w50)"
    zput "variance_test" "wages_2019" "wage by `group', levene on the mean: W0" "r(w0)"
    zput "variance_test" "wages_2019" "wage by `group', levene on the mean: p" "r(p_w0)"
    zput "variance_test" "wages_2019" "wage by `group', levene: df1" "r(df_1)"
    zput "variance_test" "wages_2019" "wage by `group', levene: df2" "r(df_2)"
    zput "variance_test" "wages_2019" "wage by `group', levene: n" "r(N)"
    oneway wage `group'
    zput "variance_test" "wages_2019" "wage by `group', bartlett: chi2" "r(chi2bart)"
    zput "variance_test" "wages_2019" "wage by `group', bartlett: df" "r(df_bart)"
    zput "variance_test" "wages_2019" "wage by `group', bartlett: p" "chi2tail(r(df_bart), r(chi2bart))"
}
foreach group in union female {
    sdtest wage, by(`group')
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: F" "r(F)"
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: df1" "r(df_1)"
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: df2" "r(df_2)"
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: p, two-sided" "r(p)"
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: lower limit at 0.95" "r(F) / invFtail(r(df_1), r(df_2), 0.025)"
    zput "variance_test" "wages_2019" "wage by `group', ratio of variances: upper limit at 0.95" "r(F) / invFtail(r(df_1), r(df_2), 0.975)"
}

zdata "packages/tier1/datasets/data/firms.csv"
encode industry, generate(ind)
robvar size, by(ind)
zput "variance_test" "firms" "size by industry, levene on the median: W50" "r(w50)"
zput "variance_test" "firms" "size by industry, levene on the median: p" "r(p_w50)"
zput "variance_test" "firms" "size by industry, levene on the mean: W0" "r(w0)"
zput "variance_test" "firms" "size by industry, levene on the mean: p" "r(p_w0)"
oneway size ind
zput "variance_test" "firms" "size by industry, bartlett: chi2" "r(chi2bart)"
zput "variance_test" "firms" "size by industry, bartlett: df" "r(df_bart)"
zput "variance_test" "firms" "size by industry, bartlett: p" "chi2tail(r(df_bart), r(chi2bart))"

* == mcnemar_test == Stata: mcc
* Tables of mcnemar.R: the two answers of the shipped survey engagement, recommend_before
* and recommend_after, and typed tables through mcci. mcc prints the chi-squared without a
* continuity correction, which is Zeff's correct: false, and the exact two-sided probability,
* which is method: exact; it has no corrected statistic, Zeff's default. The p-value of the
* chi-squared is written from the stored statistic on one degree of freedom. A row with a
* missing answer is left out by mcc as by Zeff. For mcci the four counts are those of
* mcnemar.R in its order; the statistic and the exact p-value do not depend on which of the
* two counts of pairs that differ comes first.
* CHECK: the sign of r(D_f), the difference of the two proportions, against Zeff's, which is
* the proportion in the first variable less that in the second; and its limits, r(lb_D_f) and
* r(ub_D_f), which Stata is believed to widen by a continuity correction of 1 / n that Zeff's
* Wald interval does not have, so that they are expected to differ.
zdata "packages/tier1/datasets/data/engagement.csv"
mcc recommend_after recommend_before
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: chi2, no correction" "r(chi2)"
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: p of chi2" "chi2tail(1, r(chi2))"
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: exact p" "r(p_exact)"
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: difference of proportions" "r(D_f)"
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: lower limit of the difference" "r(lb_D_f)"
zput "mcnemar_test" "engagement" "recommend_before and recommend_after: upper limit of the difference" "r(ub_D_f)"
foreach cells in "12 9 1 8" "794 86 150 570" "20 7 7 20" "5 6 0 9" "10 1 0 10" "40 11 10 39" "2 40 3 1" "41000 2250 1980 39500" {
    mcci `cells'
    zput "mcnemar_test" "typed" "`cells': chi2, no correction" "r(chi2)"
    zput "mcnemar_test" "typed" "`cells': p of chi2" "chi2tail(1, r(chi2))"
    zput "mcnemar_test" "typed" "`cells': exact p" "r(p_exact)"
}

zclose
