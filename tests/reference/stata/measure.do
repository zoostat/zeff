* Stata's command for the function of the measure package that the catalogue pairs with a
* Stata command (Engine and Project Specification, section 13; release 0.10.0, step 46i):
* reliability, Cronbach's alpha. The scales are those of reliability.R, the shipped survey
* engagement (packages/tier1/datasets/data/engagement.csv) and the small scales it types in,
* so that a line of out/measure.csv stands beside a value the engine is already held to.
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines; a stored matrix under a wrong name stops the script.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/measure.do

do tests/reference/stata/common.do
zopen "measure"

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

* What alpha with the option item has just left in r(): alpha, the number of items, and for
* each item its correlation with the sum of the others and the alpha of the scale without it.
capture program drop zalpha
program define zalpha
    args dataset scale
    tempname R A N
    zput "reliability" "`dataset'" "`scale': alpha" "r(alpha)"
    zput "reliability" "`dataset'" "`scale': items" "r(k)"
    matrix `R' = r(ItemRestCorr)
    matrix `A' = r(Alpha)
    matrix `N' = r(NumObs)
    zmatrix "reliability" "`dataset'" "`scale': item-rest correlation" `R'
    zmatrix "reliability" "`dataset'" "`scale': alpha without the item" `A'
    zmatrix "reliability" "`dataset'" "`scale': rows used" `N'
end

* == reliability == Stata: alpha
* Cronbach's alpha with the option item, which adds for each item its correlation with the
* sum of the other items and the alpha of the scale without it, and with std for the alpha
* of the standardized items, whose average correlation between items is r(rho).
* Three differences of definition, each met by an option. Stata's alpha computes each
* covariance from the rows that have both items unless casewise is written; Zeff leaves out
* every row with a missing answer, so casewise is written throughout. Stata reverses by
* itself an item that runs against the scale unless asis is written; Zeff reverses an item
* only when it is named, so asis is written, and an item to reverse is given as its negative,
* which is how Zeff scores it: alpha depends on the covariances of the items alone. Stata's
* own option for a named item, reverse(), is run once beside it. Stata gives no confidence
* interval, so Feldt's and Duhachek's have no line here. With every item 0 or 1 the alpha is
* KR-20 in both.
* CHECK: the names of the matrices alpha leaves with item, written here as r(ItemRestCorr),
* r(Alpha) and r(NumObs); that r(alpha) with std is the alpha of the standardized items and
* r(rho) their average correlation; that reverse(eng4) leaves the other items as they are;
* and that with asis a negative alpha is given as it is, as Zeff gives it.
zdata "packages/tier1/datasets/data/engagement.csv"
alpha eng1-eng6, item asis casewise
zalpha "engagement" "eng1 to eng6 as written"
alpha eng1-eng6, item asis casewise std
zput "reliability" "engagement" "eng1 to eng6 as written: alpha of the standardized items" "r(alpha)"
zput "reliability" "engagement" "eng1 to eng6 as written: average correlation between items" "r(rho)"

generate double eng4r = -eng4
alpha eng1 eng2 eng3 eng4r eng5 eng6, item asis casewise
zalpha "engagement" "eng1 to eng6, eng4 reversed as its negative"
alpha eng1 eng2 eng3 eng4r eng5 eng6, item asis casewise std
zput "reliability" "engagement" "eng1 to eng6, eng4 reversed as its negative: alpha of the standardized items" "r(alpha)"
zput "reliability" "engagement" "eng1 to eng6, eng4 reversed as its negative: average correlation between items" "r(rho)"
alpha eng1-eng6, item reverse(eng4) casewise
zalpha "engagement" "eng1 to eng6, eng4 reversed by reverse()"

* The five items of reliability.R, fifteen rows; the first two alone; and the same five with
* three answers missing, which leaves twelve rows under casewise.
clear
input double a double b double c double d double e
4 5 4 3 5
2 2 3 2 1
5 4 5 4 4
3 3 2 3 4
4 4 5 3 4
1 2 1 2 1
5 5 4 5 3
2 1 2 3 2
3 3 4 2 3
4 5 4 4 5
2 2 1 3 2
5 4 5 4 5
3 2 3 3 4
1 1 2 1 2
4 3 4 5 3
end
alpha a b c d e, item asis casewise
zalpha "typed" "five items"
alpha a b c d e, item asis casewise std
zput "reliability" "typed" "five items: alpha of the standardized items" "r(alpha)"
zput "reliability" "typed" "five items: average correlation between items" "r(rho)"
alpha a b, asis casewise
zput "reliability" "typed" "two items: alpha" "r(alpha)"
replace b = . in 2
replace b = . in 9
replace e = . in 13
alpha a b c d e, item asis casewise
zalpha "typed" "five items with three answers missing"

* Four yes-or-no items, sixteen rows: alpha is KR-20.
clear
input double q1 double q2 double q3 double q4
1 1 1 0
0 0 1 0
1 1 1 1
1 0 1 1
0 0 0 0
1 1 1 1
0 0 0 1
1 1 0 1
1 1 1 1
0 0 0 0
1 1 1 0
1 1 0 1
0 0 0 0
0 1 0 0
1 1 1 1
1 0 1 1
end
alpha q1 q2 q3 q4, item asis casewise
zalpha "typed" "four yes-or-no items"

* Three items of which the second runs against the others, ten rows: as written, where alpha
* is negative, and with the second reversed.
clear
input double u double v double w
1 5 2
2 4 3
3 3 3
4 2 5
5 1 4
2 4 1
4 3 4
3 3 2
5 1 5
1 4 2
end
alpha u v w, item asis casewise
zalpha "typed" "three items, one against the others, as written"
generate double vr = -v
alpha u vr w, item asis casewise
zalpha "typed" "three items, the second reversed as its negative"

zclose
