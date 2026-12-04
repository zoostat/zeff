* Stata's values for the functions of the core package that the catalogue pairs with a Stata
* function or command (Engine and Project Specification, section 13; release 0.10.0, step
* 46i): round, min, max, clamp, mod, inv_logit, factorial, choose, gamma, log_gamma, category,
* base, is_in, seq, is_missing and n_missing. The inputs are those of the R and Python
* references named in each section, typed here as those scripts type them, so that a line of
* out/core.csv stands beside a value the engine is already held to.
*
* Not run: see README.md.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/core.do

do tests/reference/stata/common.do
zopen "core"

* == round == Stata: round()
* The thirty numbers of maths.py chosen for their ties, near-ties and magnitudes, each rounded
* to 0, 1, 2 and 3 decimal places and to tens and hundreds. Stata's second argument is the
* unit, not a count of digits: round(x, 0.01) there is round(x, digits: 2) in Zeff. The values
* stand beside the column of maths.json rounded half away from zero, which is Zeff's
* mode: away; Zeff's default, a tie to the even number, has no Stata function.
* Two differences of definition are expected. A unit such as 0.01 is not held exactly in
* binary, so whether Stata sees a tie at a decimal place is settled after a division that is
* itself rounded, where Zeff settles it on the exact value of x. Rounding to a significant
* digit (sig: in Zeff) has no single Stata function and is not written here.
* CHECK: the tie of a negative number. Zeff's mode: away sends -2.5 to -3. Stata's manual is
* believed to say that a value at a midpoint goes up to the larger one, round(-4.5) being -4.
* If so, the keys of -2.5, -7.5 and -0.125 differ from mode: away by definition, and the help
* page of round, which calls mode: away the rounding of Stata, needs a word on negative ties.
local xs 0.5 1.5 2.5 -2.5 2.675 1.005 0.125 -0.125 9.995 0.995 123.456 1250 1350 -0.4 1e300 123456.789 2.345 2.355 7.5 -7.5 1.0000000000000002 0.30000000000000004 1234567.891 0.045 0.055 1.45 1.55 100 5.000000000000001 3.14159
local digits 0 1 2 3 -1 -2
local units 1 0.1 0.01 0.001 10 100
foreach x of local xs {
    forvalues j = 1/6 {
        local d : word `j' of `digits'
        local u : word `j' of `units'
        zput "round" "grid" "round(`x', digits: `d', mode: away)" "round(`x', `u')"
    }
}

* == min of values == Stata: min()
* The smallest of the values of each one-column file of tests/reference/data, the values taken
* as the arguments of one call, as the engine's test takes them beside the min of
* r/descriptive.json; Stata's min() is folded over the rows two values at a time, in a scalar,
* which holds a double in full. Then the examples of the help page. Stata's min() passes over
* a missing value and returns the other, where Zeff, like R's pmin, returns NA: min(1, NA) is
* written as Stata gives it, 1.
* CHECK: that zdata reads x as a double with every digit of the file (offset.csv and wide.csv
* carry sixteen and more).
foreach file in small offset wide constant two {
    zdata "tests/reference/data/`file'.csv"
    local n = _N
    scalar z_smallest = x[1]
    forvalues i = 2/`n' {
        scalar z_smallest = min(z_smallest, x[`i'])
    }
    zput "min of values" "`file'" "min of the `n' values" "z_smallest"
}
zput "min of values" "grid" "min(3, 7.5)" "min(3, 7.5)"
zput "min of values" "grid" "min(4, 2, 9)" "min(4, 2, 9)"
zput "min of values" "grid" "min(1, NA)" "min(1, .)"
zput "min of values" "grid" "min(NA, NA)" "min(., .)"

* == max of values == Stata: max()
* The largest of the same values, in the same way. Stata's max() passes over a missing value
* too: max(1, NA) is written as Stata gives it, 1, where Zeff returns NA. A missing number is
* larger than every number in a comparison in Stata, and max() does not follow that order.
foreach file in small offset wide constant two {
    zdata "tests/reference/data/`file'.csv"
    local n = _N
    scalar z_largest = x[1]
    forvalues i = 2/`n' {
        scalar z_largest = max(z_largest, x[`i'])
    }
    zput "max of values" "`file'" "max of the `n' values" "z_largest"
}
zput "max of values" "grid" "max(3, 7.5)" "max(3, 7.5)"
zput "max of values" "grid" "max(4, 2, 9)" "max(4, 2, 9)"
zput "max of values" "grid" "max(1, NA)" "max(1, .)"
zput "max of values" "grid" "max(NA, NA)" "max(., .)"

* == clamp == Stata: clip()
* The ten values and six ranges of r/zeff_functions.R, sixty cases. One range has its lower
* limit above its upper one, (5, 1): Zeff and R's pmin(pmax(x, low), high) return the upper
* limit there, and Stata's clip() returns missing, as the help page of clamp says, so those
* ten lines are expected to read NA.
local values -1e12 -3.5 -1 0 0.5 2 3 3.5 1e7 1e12
local lows 0 -1 2 5 -1e12 0.1
local highs 3 1 2 1 1e12 0.2
forvalues j = 1/6 {
    local low : word `j' of `lows'
    local high : word `j' of `highs'
    foreach x of local values {
        zput "clamp" "grid" "clamp(`x', `low', `high')" "clip(`x', `low', `high')"
    }
}

* == mod == Stata: mod()
* The whole numbers of the div_mod_int grid of maths.py and r/maths.R (the two 64-bit extremes
* of maths.py are left out, as R leaves them out: a double does not hold them), then the
* Floats of the div_mod_float grid of maths.py. Zeff's remainder has the sign of the divisor
* and is exact. Stata's manual defines mod(x, y) as x - y * floor(x / y); worked in doubles,
* the quotient is rounded before its floor is taken, so a Float case such as mod(7.5, 0.1),
* which is 0.0999999999999996 in Zeff, may differ by definition. A divisor of zero gives
* missing in Stata; Zeff stops with an error for whole numbers and gives NA with a warning for
* Floats.
* CHECK: a negative divisor. Stata's manual is believed to give the domain of the divisor as 0
* and above; what mod() returns for -2, -3, -7 and -1 is to be read from the first run. The
* help page of mod says Stata gives the remainder the sign of the divisor.
foreach a in 7 -7 6 -6 0 1 -1 100 -100 {
    foreach b in 2 -2 3 -3 7 -7 1 -1 10 {
        zput "mod" "grid" "mod(`a', `b')" "mod(`a', `b')"
    }
}
foreach a in 7.5 -7.5 6.0 -6.0 0.0 1e10 -1e10 0.3 {
    foreach b in 2.0 -2.0 3.0 0.1 -0.1 7.0 {
        zput "mod" "grid" "mod(`a', `b')" "mod(`a', `b')"
    }
}
zput "mod" "grid" "mod(7.0, 0)" "mod(7.0, 0)"

* == inv_logit == Stata: invlogit()
* The twenty-eight log odds of r/zeff_functions.R, from -1e12 to 1e12, with the range where
* exp(-x) overflows and underflows. Zeff computes 1 / (1 + exp(-x)), as R's plogis does;
* Stata's manual writes invlogit(x) as exp(x) / (1 + exp(x)), the same function.
foreach x in -1e12 -1e7 -800 -745 -100 -40 -20 -10 -5 -2.5 -1 -0.5 -1e-5 0 1e-5 0.5 1 2.5 5 10 20 40 100 709 710 800 1e7 1e12 {
    zput "inv_logit" "grid" "inv_logit(`x')" "invlogit(`x')"
}

* == factorial == Stata: exp(lnfactorial())
* The fourteen whole numbers of special.py and r/special.R, 0 to 170. Stata has the logarithm
* only. Zeff's factorial is the double nearest the exact whole number, from a table; the
* exponential of a logarithm carries the logarithm's absolute error as a relative error, about
* 1e-13 at 170!, so the two are not expected to agree to the last digit and 20! here need not
* be a whole number.
foreach n in 0 1 2 5 10 18 19 20 22 25 50 100 150 170 {
    zput "factorial" "grid" "factorial(`n')" "exp(lnfactorial(`n'))"
}

* == choose == Stata: comb()
* The fifteen pairs of special.py and r/special.R. Zeff and R give 0 for k below 0 or above n;
* Stata's comb() takes k from 0 to n only, and no such pair is in the grid. choose(1030, 515)
* is beyond the largest double: R and Zeff give Inf, and Stata, which has no infinity, is
* expected to give missing, written NA.
* CHECK: comb(0, 0). Stata's manual is believed to give the domain of n as 1 and above.
local ns 0 5 10 30 50 60 100 120 200 1000 1000 1029 1030 1e12 1e9
local ks 0 2 3 15 25 30 50 60 100 3 500 514 515 2 7
forvalues j = 1/15 {
    local n : word `j' of `ns'
    local k : word `j' of `ks'
    zput "choose" "grid" "choose(`n', `k')" "comb(`n', `k')"
}

* == gamma == Stata: exp(lngamma())
* The thirty-three points of the gamma grid of special.py and r/special.R. Stata has the
* logarithm only, and lngamma() is the logarithm of the size of the gamma function, so the
* exponential has lost the sign: the gamma function is negative at -0.5, -2.5, -10.5, -100.5
* and -0.001, and the lines of those five are expected to be Zeff's values without their minus
* sign. From 171.6 upwards the value is beyond the largest double: R and Zeff give Inf and
* Stata is expected to give missing, written NA. Elsewhere the exponential of a logarithm
* carries the logarithm's absolute error as a relative error, so it is right to that and not
* to the last digit.
local gamma_grid 1e-10 0.001 0.1 0.25 0.5 0.75 1 1.5 2 2.5 3 4.5 7.25 10 15.5 20 30 50 100 170.5 171.6 500 1000 12345.678 1e5 1e10 -0.5 -1.5 -2.5 -3.7 -10.5 -100.5 -0.001
foreach x of local gamma_grid {
    zput "gamma" "grid" "gamma(`x')" "exp(lngamma(`x'))"
}

* == log_gamma == Stata: lngamma()
* The same thirty-three points, then lnfactorial(n) on the whole numbers of the factorial
* section, which is log_gamma(n + 1). Zeff, R's lgamma and Stata's lngamma each give the
* logarithm of the size of the gamma function, so nothing differs by definition.
foreach x of local gamma_grid {
    zput "log_gamma" "grid" "log_gamma(`x')" "lngamma(`x')"
}
foreach n in 0 1 2 5 10 18 19 20 22 25 50 100 150 170 {
    zput "log_gamma" "grid" "log_gamma(`n' + 1) by lnfactorial(`n')" "lnfactorial(`n')"
}

* == category == Stata: encode
* The levels encode makes of a text variable: how many, their labels in the order of their
* codes, the rows at each level, and the codes of the first twenty rows. On name of
* tests/datasets/wages.csv (three rows), on region of tests/datasets/wages_large.csv (five
* levels, letters outside ASCII among them: the factor(region) of r/frames.R and r/design.R)
* and on industry of the shipped wages (twelve levels). Zeff orders the levels of a text by
* code point, the same on every machine; encode orders the labels alphabetically and numbers
* them from 1, and a missing text stays missing in both.
* CHECK: that encode's alphabetical order is the order of the bytes of UTF-8, which is the
* order of code points, for the region names that begin with a letter outside ASCII.
capture program drop zlevels
program define zlevels
    args variable dataset
    encode `variable', generate(z_code)
    quietly summarize z_code
    local k = r(max)
    zput "category" "`dataset'" "category(`variable'): number of levels" "`k'"
    forvalues i = 1/`k' {
        local lab : label (z_code) `i'
        zputs "category" "`dataset'" "category(`variable'): level `i'" "`lab'"
        quietly count if z_code == `i'
        local rows = r(N)
        zput "category" "`dataset'" "category(`variable'): rows at level `i'" "`rows'"
    }
    local shown = min(_N, 20)
    forvalues i = 1/`shown' {
        local code = z_code[`i']
        zput "category" "`dataset'" "category(`variable'): code of row `i'" "`code'"
    }
    drop z_code
    label drop z_code
end
zdata "tests/datasets/wages.csv"
zlevels name wages
zdata "tests/datasets/wages_large.csv"
zlevels region wages_large
zdata "packages/tier1/datasets/data/wages.csv"
zlevels industry shipped_wages

* == base == Stata: ib#.
* The base level of a category in a model. base(industry, "Retail") in Zeff and
* relevel(industry, "Retail") in R name the level by its label; Stata names it by its code
* inside the model, ib#.industry, so the code of Retail is looked up among the labels first.
* The model is that of the base_retail case of r/design.R, log(wage) on educ and industry with
* Retail the base, on the shipped wages. Written: the label of the base, the rows used, the
* rows at each other level among those used (the sum of that level's indicator column in
* r/design.json), and the coefficients, each industry's being measured against Retail.
zdata "packages/tier1/datasets/data/wages.csv"
encode industry, generate(industry_code)
quietly summarize industry_code
local k = r(max)
local retail = .
forvalues i = 1/`k' {
    local lab : label (industry_code) `i'
    if "`lab'" == "Retail" {
        local retail = `i'
    }
}
generate double log_wage = ln(wage)
quietly regress log_wage educ ib`retail'.industry_code
local lab : label (industry_code) `retail'
zputs "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): base level" "`lab'"
zput "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): rows used" "e(N)"
zput "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): coefficient of (intercept)" "_b[_cons]"
zput "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): coefficient of educ" "_b[educ]"
forvalues i = 1/`k' {
    if `i' != `retail' {
        local lab : label (industry_code) `i'
        quietly count if industry_code == `i' & e(sample)
        local rows = r(N)
        zput "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): rows of industry=`lab'" "`rows'"
        zput "base" "shipped_wages" "log(wage) ~ educ + base(industry, Retail): coefficient of industry=`lab'" "_b[`i'.industry_code]"
    }
}

* == is_in == Stata: inlist()
* The five probes of r/collections_order.R, 3, 5, NA, 0 and 1e12, looked for in each of its
* lists of numbers. NA is Stata's missing value, written as a full stop; inlist() compares
* with ==, under which a missing value equals a missing value in Stata. That is the rule of
* Zeff's identity relation and of R's %in%, by which is_in(NA, [NA]) is true. The empty list
* of the R script is left out, because inlist() must be given at least one value to look
* among. inlist() takes at most ten values when they are text; every list here is of numbers.
local list1 "3, 1, 3, 2, 1"
local list2 "3, ., 1, 3, 2, ."
local list3 "., ."
local list4 "1.5, -2.25, 1e12, 0.5, 1e12"
local list5 "-0, 0, 1, -0"
local list6 "7"
local list7 "1e-8, 1e7, -1e12, 0, 2.5, 1e7"
local key1 "3, 1, 3, 2, 1"
local key2 "3, NA, 1, 3, 2, NA"
local key3 "NA, NA"
local key4 "1.5, -2.25, 1e12, 0.5, 1e12"
local key5 "-0, 0, 1, -0"
local key6 "7"
local key7 "1e-8, 1e7, -1e12, 0, 2.5, 1e7"
foreach p in 3 5 . 0 1e12 {
    local pk "`p'"
    if "`p'" == "." {
        local pk "NA"
    }
    forvalues j = 1/7 {
        zput "is_in" "grid" "is_in(`pk', [`key`j''])" "inlist(`p', `list`j'')"
    }
}

* == seq == Stata: numlist
* The sequences of r/collections_seq.R, each written as a number list, from(step)to, and
* expanded by the numlist command: the count of its values and each value. Zeff fixes the
* count first, truncate((to - from) / step + 1e-10) + 1, and computes each value as
* from + i * step, as R's seq does; how numlist decides whether the last value is reached
* when the step is not a binary fraction (0.1, 0.3, a third) is what the comparison shows.
* The first three lines are the rows of the help page's table.
* CHECK: that numlist reads a negative step, as in 10(-2.5)0, and counts down.
* CHECK: the digits r(numlist) keeps for each value; it returns text, and a value such as
* 1000000000000.5 or a third of 1e7 needs sixteen digits or more.
* CHECK: that a local set with = holds the step 1e7 / 3 to the last digit.
capture program drop zseq
program define zseq
    args key list
    numlist "`list'"
    local values `r(numlist)'
    local n : word count `values'
    zput "seq" "grid" "`key': count" "`n'"
    local i = 0
    foreach v of local values {
        local ++i
        zput "seq" "grid" "`key': value `i'" "`v'"
    }
end
zseq "seq(1, 5)" "1/5"
zseq "seq(0, 1, step: 0.25) of the help page" "0(0.25)1"
zseq "seq(5, 1, step: -1)" "5(-1)1"
foreach by in 0.1 0.2 0.25 0.3 0.3333333333333333 0.7 {
    zseq "seq(0, 1, step: `by')" "0(`by')1"
}
foreach by in 0.1 0.5 2.5 {
    zseq "seq(-3, 4, step: `by')" "-3(`by')4"
}
zseq "seq(10, 0, step: -2.5)" "10(-2.5)0"
zseq "seq(1, 1, step: 1)" "1(1)1"
zseq "seq(0, 1, step: 1)" "0(1)1"
zseq "seq(2, 11, step: 3)" "2(3)11"
zseq "seq(0, 0.3, step: 0.1)" "0(0.1)0.3"
zseq "seq(1, 2, step: 0.1)" "1(0.1)2"
forvalues e = 7/12 {
    local big = 1e`e'
    local top = `big' + 10
    zseq "seq(1e`e', 1e`e' + 10, step: 0.5)" "`big'(0.5)`top'"
    local step = `big' / 4
    zseq "seq(0, 1e`e', step: 1e`e' / 4)" "0(`step')`big'"
    local step = `big' / 3
    zseq "seq(0, 1e`e', step: 1e`e' / 3)" "0(`step')`big'"
    local step = `big' / 2
    zseq "seq(-1e`e', 1e`e', step: 1e`e' / 2)" "-`big'(`step')`big'"
    local step = -`big' / 5
    zseq "seq(1e`e', 0, step: -1e`e' / 5)" "`big'(`step')0"
}

* == is_missing == Stata: missing()
* The values of the vectors of r/missing.R, one at a time: 1 where the value is missing and 0
* where it is not. Stata's missing() is also true of the empty text, which in Zeff is a text
* of no characters and not a missing value, as the help page of is_missing says; and Stata
* has extended missing values, .a to .z, of which missing() is true as well. Stata has no
* infinity, so is_missing(Inf), false in Zeff, has no line here.
foreach v in 1 . 3 1.5 -2.25 1e12 0 1e-8 1e7 {
    local vk "`v'"
    if "`v'" == "." {
        local vk "NA"
    }
    zput "is_missing" "grid" "is_missing(`vk')" "missing(`v')"
}
zput "is_missing" "grid" "is_missing of Stata's extended missing value .a" "missing(.a)"
zput "is_missing" "grid" "is_missing of the text a" `"missing("a")"'
zput "is_missing" "grid" "is_missing of the empty text" `"missing("")"'

* == n_missing == Stata: misstable
* The count of missing values. First on the six vectors of numbers and the three of texts of
* r/missing.R, each typed in as one variable: count if missing(x), the form the help page of
* n_missing gives, and the count of misstable summarize for the numbers. Then every variable
* of tests/datasets/wages.csv, of tests/datasets/wages_large.csv and of the shipped wages.
* A missing text is the empty text in Stata, so the NA of a text vector is typed as "".
* misstable passes over text variables, so they have the count by count alone.
* CHECK: what misstable summarize leaves in r(N_eq_dot) for a variable with nothing missing;
* if it leaves nothing, the line reads NA where the count is 0.
capture program drop zcount_missing
program define zcount_missing
    args variable dataset key
    quietly count if missing(`variable')
    local n = r(N)
    zput "n_missing" "`dataset'" "`key'" "`n'"
    capture confirm numeric variable `variable'
    if _rc == 0 {
        capture misstable summarize `variable'
        local n = .
        if _rc == 0 {
            local n = r(N_eq_dot)
        }
        zput "n_missing" "`dataset'" "`key' by misstable" "`n'"
    }
end

clear
input double x
1
.
3
.
end
zcount_missing x grid "n_missing([1, NA, 3, NA])"

clear
input double x
1
2
3
end
zcount_missing x grid "n_missing([1, 2, 3])"

clear
input double x
.
.
end
zcount_missing x grid "n_missing([NA, NA])"

clear
input double x
1.5
.
-2.25
1e12
end
zcount_missing x grid "n_missing([1.5, NA, -2.25, 1e12])"

clear
input double x
.
0
.
1e-8
1e7
end
zcount_missing x grid "n_missing([NA, 0, NA, 1e-8, 1e7])"

* The empty vector: a variable of no rows.
* CHECK: that generate makes a variable in a dataset of no rows, and that count and
* misstable then run on it; the count should be 0.
clear
generate double x = .
zcount_missing x grid "n_missing([])"

clear
input str4 s
"a"
""
"c"
end
zcount_missing s grid "n_missing of the texts a, NA, c"

clear
input str4 s
""
""
end
zcount_missing s grid "n_missing of the texts NA, NA"

clear
input str4 s
"x"
end
zcount_missing s grid "n_missing of the text x"

zdata "tests/datasets/wages.csv"
foreach v of varlist _all {
    zcount_missing `v' wages "n_missing(`v')"
}
zdata "tests/datasets/wages_large.csv"
foreach v of varlist _all {
    zcount_missing `v' wages_large "n_missing(`v')"
}
zdata "packages/tier1/datasets/data/wages.csv"
foreach v of varlist _all {
    zcount_missing `v' shipped_wages "n_missing(`v')"
}

zclose
