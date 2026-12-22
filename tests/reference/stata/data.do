* Stata's answers for the functions of the data package that the catalogue pairs with a Stata
* command (Engine and Project Specification, section 13; release 0.10.0, step 46i):
* fill_missing, import, n_rows, describe, where, select, drop, rename, add, update, sort,
* duplicates, suggest_kinds, sample, merge, append, to_long, to_wide, aggregate, panel, label, recode, save,
* lag, lead, diff, running, bin, standardize, between, row, winsorize, quantile, n, skewness,
* kurtosis, summary, tabulate, n_distinct and row_number; quantile, summary and append are
* written quantile of a frame, summary of a frame and append of a frame in the markers and in
* the lines of results, as the validation record names them. The files are those the R scripts of
* tests/reference/r/ read: tests/datasets/wages.csv (three rows: id, wage, hours with one gap,
* name), tests/datasets/wages_large.csv (1,200 rows: id, wage, hours with gaps, female written
* true and false, region as text with letters beyond ASCII, educ) and, where the R script of a
* function reads it, the shipped wages (packages/tier1/datasets/data/wages.csv, a panel of
* workers by year).
*
* Not run: see README.md.
* User-written commands needed: carryforward (the section of fill_missing) and winsor2 (the
* section of winsorize), installed with
*     ssc install carryforward
*     ssc install winsor2
*
* Run from the root of the repository: stata -b do tests/reference/stata/data.do
*
* The second field of a line of out/data.csv names the data: wages, wages_large,
* shipped_wages, shipped_wages_300 (the workers numbered to 300, the slice of r/panel.R) and
* wages_large_panel (a panel made of wages_large in the program zpanel below).
*
* Three things hold throughout and are said once here. A missing number is larger than every
* number in a Stata comparison, so a condition such as hours > 36 is true in a row with no
* hours; Zeff's comparison is NA there, and the sections write the guard !missing() wherever
* Zeff's rule is the one computed. Text read from a CSV file is a string variable in Stata: a
* command that needs a number is given a number variable made first, and the section says so.
* And a Stata command changes the data in memory, so each case reads its file again.
* CHECK: that the stored results of a command (r(N), r(mean) and the rest) are still in memory
* after a call of zput, zputs or one of the programs below, none of which is declared rclass;
* several lines here read r() after such a call.

version 18
do tests/reference/stata/common.do
zopen "data"

* ----- Programs shared by the sections below -----

* zvar "function" "dataset" "key" variable: what every row of a number variable enters, and
* its two ends: the counts of values present and missing, the sum, the mean, the first value
* and the last.
capture program drop zvar
program define zvar
    args function dataset key variable
    quietly count if !missing(`variable')
    zput "`function'" "`dataset'" "`key': values present" "r(N)"
    quietly count if missing(`variable')
    zput "`function'" "`dataset'" "`key': values missing" "r(N)"
    quietly summarize `variable'
    zput "`function'" "`dataset'" "`key': sum" "r(sum)"
    zput "`function'" "`dataset'" "`key': mean" "r(mean)"
    zput "`function'" "`dataset'" "`key': first value" "`variable'[1]"
    zput "`function'" "`dataset'" "`key': last value" "`variable'[_N]"
end

* zscaled "function" "dataset" "key" variable scale: the sum of the values times the scale,
* each rounded to a whole number, which is the scaled_sum of r/frames.R: one whole number that
* every row enters, free of the last bit of a product or a division.
capture program drop zscaled
program define zscaled
    args function dataset key variable scale
    tempvar whole
    quietly generate double `whole' = round(`variable' * `scale')
    quietly summarize `whole', meanonly
    zput "`function'" "`dataset'" "`key': sum of the values times `scale', each rounded" "r(sum)"
end

* zrows "function" "dataset" "key": which rows the data in memory holds and in what order, by
* the variable id of the two test files: the count of rows, the id of the first and of the
* last, and the sum of each id times its position.
capture program drop zrows
program define zrows
    args function dataset key
    tempvar place
    zput "`function'" "`dataset'" "`key': rows" "_N"
    zput "`function'" "`dataset'" "`key': id of the first row" "id[1]"
    zput "`function'" "`dataset'" "`key': id of the last row" "id[_N]"
    quietly generate double `place' = id * _n
    quietly summarize `place', meanonly
    zput "`function'" "`dataset'" "`key': sum of id times position" "r(sum)"
end

* zshape "function" "dataset" "key": the counts of rows and of variables and the names of the
* variables in their order.
capture program drop zshape
program define zshape
    args function dataset key
    zput "`function'" "`dataset'" "`key': rows" "_N"
    zput "`function'" "`dataset'" "`key': variables" "c(k)"
    quietly ds
    zputs "`function'" "`dataset'" "`key': names" "`r(varlist)'"
end

* zsize "function" "dataset" "key": the counts of rows and of variables alone, for a frame
* whose variables Stata may hold in another order than Zeff (after collapse and reshape).
capture program drop zsize
program define zsize
    args function dataset key
    zput "`function'" "`dataset'" "`key': rows" "_N"
    zput "`function'" "`dataset'" "`key': variables" "c(k)"
end

* zpanel "dataset": one of the two panels of the sections panel, lag, lead, diff and
* fill_missing, declared with xtset, the unit named unit, the time named time, the variable
* the sections work on named x, and the position of each row in the file kept in row, since
* xtset sorts the data.
* shipped_wages_300 is the case of r/panel.R: the shipped wages, the workers numbered to 300,
* by worker and year, x the wage, which has missing values; no worker there has a gap in its
* years.
* wages_large_panel is made of tests/datasets/wages_large.csv so that the panel has gaps: the
* rows of 8 years of schooling are left out, the unit is mod(id - 1, 100) + 1 and the time
* ceil(id / 100), so that the 100 units have up to 12 periods each, and x is hours, which
* has missing values.
capture program drop zpanel
program define zpanel
    args dataset
    if "`dataset'" == "shipped_wages_300" {
        zdata "packages/tier1/datasets/data/wages.csv"
        keep if worker <= 300
        rename worker unit
        rename year time
        rename wage x
    }
    else {
        zdata "tests/datasets/wages_large.csv"
        drop if educ == 8
        generate unit = mod(id - 1, 100) + 1
        generate time = ceil(id / 100)
        rename hours x
    }
    generate long row = _n
    xtset unit time
end

* == fill_missing == Stata: carryforward
* A value in the place of every missing one (replace x = 0 if missing(x)), and the last value
* present carried down the rows (method: forward) or the next one carried up (method:
* backward), on hours of both test files in the order of the file, within each region of
* wages_large, and within each unit of the two panels in the order of time. Carrying forward
* is written twice: with replace x = x[_n-1] if missing(x), which Stata works down the rows
* one at a time so that a carried value is carried again, and with the user-written
* carryforward. Stata has no command of its own for carrying backward; the rows are put in
* the reverse order and the same replace is used. As in Zeff, a missing value with nothing before it (or
* after it) in its group stays missing.
* CHECK: the syntax of carryforward (the option gen() and its use under bysort).
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate zero = hours
    replace zero = 0 if missing(zero)
    zvar "fill_missing" "`d'" "hours with 0 where missing" zero
    generate carried = hours
    replace carried = carried[_n-1] if missing(carried)
    zvar "fill_missing" "`d'" "hours carried forward in file order (replace)" carried
    carryforward hours, gen(carried_cf)
    zvar "fill_missing" "`d'" "hours carried forward in file order (carryforward)" carried_cf
    generate long reversed = -_n
    sort reversed
    generate next = hours
    replace next = next[_n-1] if missing(next)
    sort id
    zvar "fill_missing" "`d'" "hours carried backward in file order" next
}
* Within each region, the rows of a region in the order of the file (by: region in Zeff).
zdata "tests/datasets/wages_large.csv"
bysort region (id): generate carried = hours
by region: replace carried = carried[_n-1] if missing(carried)
generate long reversed = -id
bysort region (reversed): generate next = hours
by region: replace next = next[_n-1] if missing(next)
sort id
zvar "fill_missing" "wages_large" "hours carried forward within region" carried
zvar "fill_missing" "wages_large" "hours carried backward within region" next
* On a panel, within each unit in the order of time, whatever the order of the rows.
foreach d in shipped_wages_300 wages_large_panel {
    zpanel "`d'"
    bysort unit (time): generate carried = x
    by unit: replace carried = carried[_n-1] if missing(carried)
    bysort unit (time): carryforward x, gen(carried_cf)
    generate negative_time = -time
    bysort unit (negative_time): generate next = x
    by unit: replace next = next[_n-1] if missing(next)
    sort row
    zvar "fill_missing" "`d'" "carried forward within unit by time (replace)" carried
    zvar "fill_missing" "`d'" "carried forward within unit by time (carryforward)" carried_cf
    zvar "fill_missing" "`d'" "carried backward within unit by time" next
}

* == import == Stata: import delimited
* The two test files read with import delimited as zdata of common.do calls it (the names of
* the first line kept as they are written, UTF-8): the counts of rows and variables, the
* names, and the number variables id, wage and hours with their missing values. An empty
* field is a missing value in both programs. Stata reads female, written true and false, as
* text where Zeff reads a Bool, and stores a number in one of several widths (byte, int, long,
* float, double) where Zeff tells Int from Float, so the types are compared only as number or
* text. The last case reads id as text, which is types: with id: Str in Zeff.
* CHECK: that wage is stored as a double. common.do gives set type double, which the manual
* of import delimited is believed to follow for numbers with decimals; if wage is a float,
* zdata needs the option asdouble and every sum and mean of wage in this file is otherwise
* that of the rounded values. The line "storage type of wage" below shows which it is.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    zshape "import" "`d'" "the file"
    zvar "import" "`d'" "id" id
    zvar "import" "`d'" "wage" wage
    zvar "import" "`d'" "hours" hours
    foreach v of varlist _all {
        capture confirm numeric variable `v'
        local numeric = (_rc == 0)
        zput "import" "`d'" "`v' is a number variable" "`numeric'"
    }
    local t : type wage
    zputs "import" "`d'" "storage type of wage" "`t'"
}
import delimited using "tests/datasets/wages.csv", clear varnames(1) case(preserve) ///
    encoding("utf-8") stringcols(1)
zshape "import" "wages" "id read as text"
capture confirm string variable id
local text = (_rc == 0)
zput "import" "wages" "id read as text: id is a text variable" "`text'"

* == n_rows == Stata: count
* The number of rows of each test file, by count and by _N, and the number of rows that meet
* a condition. Every row is counted whatever it holds. count if hours > 36 counts the rows
* with no hours too, a missing value being larger than 36 in Stata; where(hours > 36).n_rows()
* in Zeff counts only the rows where the condition is true, which is the count with the guard.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    count
    zput "n_rows" "`d'" "rows, by count" "r(N)"
    zput "n_rows" "`d'" "rows, by _N" "_N"
    count if wage > 20 & !missing(wage)
    zput "n_rows" "`d'" "rows where wage > 20" "r(N)"
    count if hours > 36 & !missing(hours)
    zput "n_rows" "`d'" "rows where hours > 36" "r(N)"
    count if hours > 36
    zput "n_rows" "`d'" "rows where hours > 36, a missing value counted as larger (Stata)" "r(N)"
}

* == describe == Stata: describe
* What describe stores of each test file, the counts of rows and variables, and for each
* variable what Zeff's table shows and Stata's does not: the values present and the values
* missing, counted here with count. Stata's describe shows how a variable is stored (byte,
* int, double, str7) and Zeff's its type (Int, Float, Bool, Str), so the storage type is
* written as text for the reader and is not a value to compare. The example of Zeff's table is
* the first value present, found here for hours by its position.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    describe
    zput "describe" "`d'" "rows" "r(N)"
    zput "describe" "`d'" "variables" "r(k)"
    foreach v of varlist _all {
        quietly count if !missing(`v')
        zput "describe" "`d'" "`v': values present" "r(N)"
        quietly count if missing(`v')
        zput "describe" "`d'" "`v': values missing" "r(N)"
        local t : type `v'
        zputs "describe" "`d'" "`v': storage type" "`t'"
    }
    generate long place = _n if !missing(hours)
    summarize place, meanonly
    local first = r(min)
    zput "describe" "`d'" "hours: the first value present" "hours[`first']"
}

* == where == Stata: keep if
* The rows keep if leaves, for the conditions of r/frames.R on both files, by their count, the
* id of the first and the last, and the sum of id times position. Zeff keeps a row only where
* the condition is true and drops a row where it is NA: with || and && three-valued, NA or
* true is true and NA and true is NA. Stata has no NA in a condition, a missing number being
* the largest, so each condition is written with !missing() where a variable with gaps is
* compared, to give Zeff's rows. One case is also written without the guard, to show the
* difference: keep if hours > 40 keeps the rows with no hours.
zdata "tests/datasets/wages_large.csv"
keep if hours > 40 & !missing(hours)
zrows "where" "wages_large" "hours > 40"
zdata "tests/datasets/wages_large.csv"
count if missing(hours)
zput "where" "wages_large" "hours > 40: rows where the condition is NA" "r(N)"
keep if hours > 40
zrows "where" "wages_large" "hours > 40, a missing value kept as larger (Stata)"
zdata "tests/datasets/wages_large.csv"
keep if female == "true"
zrows "where" "wages_large" "female"
zdata "tests/datasets/wages_large.csv"
keep if educ >= 16 & wage < 20
zrows "where" "wages_large" "educ >= 16 && wage < 20"
zdata "tests/datasets/wages.csv"
keep if hours > 36 & !missing(hours)
zrows "where" "wages" "hours > 36"
zdata "tests/datasets/wages.csv"
keep if wage > 20 & !missing(wage)
zrows "where" "wages" "wage > 20"
zdata "tests/datasets/wages.csv"
keep if name == "Bob"
zrows "where" "wages" "name is Bob"
* NA or true is true: the row with no hours is kept when its wage is over 30.
zdata "tests/datasets/wages.csv"
keep if (hours > 36 & !missing(hours)) | (wage > 30 & !missing(wage))
zrows "where" "wages" "hours > 36 || wage > 30"
* NA and true is NA: the row with no hours is dropped whatever its wage.
zdata "tests/datasets/wages.csv"
keep if hours > 36 & !missing(hours) & wage > 30 & !missing(wage)
zrows "where" "wages" "hours > 36 && wage > 30"
zdata "tests/datasets/wages.csv"
keep if hours >= 35 & !missing(hours) & name != "Ann"
zrows "where" "wages" "hours >= 35 && name is not Ann"

* == select == Stata: keep varlist
* The variables keep leaves, for the lists and the range of r/frames.R on both files: the
* counts of rows and variables and the names in order. Zeff's select gives the variables in
* the order named; Stata's keep leaves them in the order of the data, so order is given after
* it where the list names them in another order. A range is wage-hours in Stata and
* wage..hours in Zeff, both by position.
zdata "tests/datasets/wages_large.csv"
keep educ id wage
order educ id wage
zshape "select" "wages_large" "educ, id, wage"
zdata "tests/datasets/wages_large.csv"
keep region
zshape "select" "wages_large" "region"
zdata "tests/datasets/wages_large.csv"
keep wage-female
zshape "select" "wages_large" "wage to female"
zdata "tests/datasets/wages.csv"
keep hours id
order hours id
zshape "select" "wages" "hours, id"
zdata "tests/datasets/wages.csv"
keep wage
zshape "select" "wages" "wage"
zdata "tests/datasets/wages.csv"
keep wage-hours
zshape "select" "wages" "wage to hours"

* == drop == Stata: drop
* The variables drop leaves, for the lists and the range of r/frames.R on both files. Stata's
* drop if removes rows; in Zeff rows are chosen with where and drop is for variables alone.
zdata "tests/datasets/wages_large.csv"
drop hours
zshape "drop" "wages_large" "hours"
zdata "tests/datasets/wages_large.csv"
drop id region
zshape "drop" "wages_large" "id, region"
zdata "tests/datasets/wages_large.csv"
drop hours-region
zshape "drop" "wages_large" "hours to region"
zdata "tests/datasets/wages.csv"
drop hours
zshape "drop" "wages" "hours"
zdata "tests/datasets/wages.csv"
drop id name
zshape "drop" "wages" "id, name"
zdata "tests/datasets/wages.csv"
drop id-wage
zshape "drop" "wages" "id to wage"

* == rename == Stata: rename
* The names after one variable and after two are renamed, as r/frames.R renames them on both
* files, and the sum of a renamed variable, which holds its values as before. Stata writes the
* old name first, rename wage pay; Zeff the new one, rename(pay = wage).
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    rename wage pay
    zshape "rename" "`d'" "pay for wage"
    zvar "rename" "`d'" "pay for wage: pay" pay
    zdata "tests/datasets/`d'.csv"
    rename (id hours) (worker week)
    zshape "rename" "`d'" "worker for id and week for hours"
    zvar "rename" "`d'" "worker for id and week for hours: week" week
}

* == add == Stata: generate
* The new variables of r/frames.R on both files: a product that is missing where hours is
* missing, a later definition that uses an earlier one, whole numbers with and without gaps,
* a comparison with and without gaps, and a definition that takes the place of the variable
* of its name. Three differences from Zeff. Stata's generate refuses a name the data already
* has, so the last case is replace wage = wage / 10. The names double and long of the R
* script are words of Stata's own (storage types), so the variables are doubled and
* long_week here. And a comparison gives 0 and 1 in Stata, with 1 where hours is missing
* unless the row is left out with if !missing(hours), which gives Zeff's NA; the count
* without the guard is written too. Then a reducer over groups, the deviation of each wage
* from the mean of its region, for which Stata needs egen.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate pay = wage * hours
    generate doubled = pay * 2
    generate twice = hours * 2
    generate following = id + 1
    generate byte high = wage > 20 if !missing(wage)
    generate byte long_week = hours > 36 if !missing(hours)
    generate byte long_week_stata = hours > 36
    zshape "add" "`d'" "the seven new variables"
    zvar "add" "`d'" "pay = wage * hours" pay
    zscaled "add" "`d'" "pay = wage * hours" pay 100
    zvar "add" "`d'" "doubled = pay * 2" doubled
    zscaled "add" "`d'" "doubled = pay * 2" doubled 100
    zvar "add" "`d'" "twice = hours * 2" twice
    zvar "add" "`d'" "following = id + 1" following
    count if high == 1
    zput "add" "`d'" "high = wage > 20: rows true" "r(N)"
    count if high == 0
    zput "add" "`d'" "high = wage > 20: rows false" "r(N)"
    count if long_week == 1
    zput "add" "`d'" "long_week = hours > 36: rows true" "r(N)"
    count if long_week == 0
    zput "add" "`d'" "long_week = hours > 36: rows false" "r(N)"
    count if missing(long_week)
    zput "add" "`d'" "long_week = hours > 36: rows NA" "r(N)"
    count if long_week_stata == 1
    zput "add" "`d'" "hours > 36 with no guard: rows true, the missing among them (Stata)" "r(N)"
    replace wage = wage / 10
    zvar "add" "`d'" "wage = wage / 10" wage
    zscaled "add" "`d'" "wage = wage / 10" wage 1000
}
zdata "tests/datasets/wages_large.csv"
bysort region: egen region_mean = mean(wage)
generate deviation = wage - region_mean
sort id
zvar "add" "wages_large" "deviation = wage - mean(wage), by region" deviation

* == update == Stata: replace ... if
* The five cases of r/frames.R on both files: the values of a variable changed in the rows
* where a condition is true, with the count of the rows whose value is no longer what it was.
* Zeff leaves a row as it was where the condition is NA and counts it. In Stata the command
* replace wage = 0 if hours > 40 changes the rows with no hours too, so the conditions on
* hours carry !missing(hours), and the third case is written a second time without it.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate old = hours
    replace hours = 40 if missing(hours)
    zvar "update" "`d'" "hours = 40 where hours is missing" hours
    count if hours != old
    zput "update" "`d'" "hours = 40 where hours is missing: rows changed" "r(N)"

    zdata "tests/datasets/`d'.csv"
    generate old = wage
    replace wage = wage * 2 if hours > 36 & !missing(hours)
    zvar "update" "`d'" "wage doubled where hours > 36" wage
    zscaled "update" "`d'" "wage doubled where hours > 36" wage 100
    count if wage != old
    zput "update" "`d'" "wage doubled where hours > 36: rows changed" "r(N)"
    count if missing(hours)
    zput "update" "`d'" "wage doubled where hours > 36: rows where the condition is NA" "r(N)"

    zdata "tests/datasets/`d'.csv"
    generate old = wage
    replace wage = 0 if hours > 40 & !missing(hours)
    zvar "update" "`d'" "wage = 0 where hours > 40" wage
    zscaled "update" "`d'" "wage = 0 where hours > 40" wage 100
    count if wage != old
    zput "update" "`d'" "wage = 0 where hours > 40: rows changed" "r(N)"

    zdata "tests/datasets/`d'.csv"
    generate old = wage
    replace wage = 0 if hours > 40
    count if wage != old
    zput "update" "`d'" "wage = 0 where hours > 40, no guard: rows changed (Stata)" "r(N)"

    zdata "tests/datasets/`d'.csv"
    generate old = wage
    replace wage = . if wage > 30 & !missing(wage)
    zvar "update" "`d'" "wage = NA where wage > 30" wage
    zscaled "update" "`d'" "wage = NA where wage > 30" wage 100
    count if wage != old
    zput "update" "`d'" "wage = NA where wage > 30: rows changed" "r(N)"

    zdata "tests/datasets/`d'.csv"
    generate old = hours
    replace hours = hours + 1
    zvar "update" "`d'" "hours = hours + 1 in every row" hours
    count if hours != old
    zput "update" "`d'" "hours = hours + 1 in every row: rows changed" "r(N)"
}

* == sort == Stata: sort
* The order of the rows after sorting by each key of r/frames.R, both ways, by the id of the
* first and the last row and the sum of id times position, which every row enters. Stata's
* sort is not stable unless the option stable is given: rows equal on the keys may come in any
* order, and in another order on another run. Zeff's sort is always stable, so stable is
* given throughout. Ascending, Stata puts a missing value last, as Zeff does. Descending,
* gsort -hours puts it first, a missing value being the largest, and gsort has no option
* stable; Zeff puts NA last both ways and keeps equal rows as they stood. Zeff's descending
* order is therefore written as a stable ascending sort on a flag for a missing value and
* then on the negative of the key (for text, on the negative of the rank of its value, which
* egen group() gives). Text sorts by the bytes of its UTF-8 form in Stata, which is the order
* of code points Zeff uses.
foreach v in wage hours educ {
    zdata "tests/datasets/wages_large.csv"
    sort `v', stable
    zrows "sort" "wages_large" "`v' ascending"
    zdata "tests/datasets/wages_large.csv"
    generate byte absent = missing(`v')
    generate negative = -`v'
    sort absent negative, stable
    zrows "sort" "wages_large" "`v' descending, NA last"
}
zdata "tests/datasets/wages_large.csv"
gsort -hours
zput "sort" "wages_large" "gsort -hours: the first row has no hours (Stata)" "missing(hours[1])"
zdata "tests/datasets/wages_large.csv"
sort region, stable
zrows "sort" "wages_large" "region ascending"
local s = region[1]
zputs "sort" "wages_large" "region ascending: region of the first row" "`s'"
local s = region[_N]
zputs "sort" "wages_large" "region ascending: region of the last row" "`s'"
zdata "tests/datasets/wages_large.csv"
egen long region_rank = group(region)
generate negative = -region_rank
sort negative, stable
zrows "sort" "wages_large" "region descending"
local s = region[1]
zputs "sort" "wages_large" "region descending: region of the first row" "`s'"
* Two keys: region, then wage within the region, both ascending.
zdata "tests/datasets/wages_large.csv"
sort region wage, stable
zrows "sort" "wages_large" "region then wage, ascending"
foreach v in wage hours {
    zdata "tests/datasets/wages.csv"
    sort `v', stable
    zrows "sort" "wages" "`v' ascending"
    zdata "tests/datasets/wages.csv"
    generate byte absent = missing(`v')
    generate negative = -`v'
    sort absent negative, stable
    zrows "sort" "wages" "`v' descending, NA last"
}
zdata "tests/datasets/wages.csv"
sort name, stable
zrows "sort" "wages" "name ascending"

* == duplicates == Stata: duplicates report
* For five sets of keys of wages_large and two of wages: what duplicates report stores, the
* number of rows and the number of distinct values of the keys; and what Zeff's table lists,
* worked out with bysort: the number of values that more than one row holds (the rows of the
* table), the largest number of copies, and the number of rows that hold a repeated value.
* Stata's report counts how many rows have each number of copies; Zeff's table lists the
* repeated values themselves. Both count the rows with a missing key together, as one value:
* the copies of the missing value of hours are written for that.
* CHECK: the name of the stored result r(unique_value) of duplicates report.
foreach keys in "educ" "wage" "hours" "id" "region educ" {
    zdata "tests/datasets/wages_large.csv"
    duplicates report `keys'
    zput "duplicates" "wages_large" "`keys': rows" "r(N)"
    zput "duplicates" "wages_large" "`keys': distinct values" "r(unique_value)"
    bysort `keys': generate long copies = _N
    by `keys': generate byte first = (_n == 1)
    count if first == 1 & copies > 1
    zput "duplicates" "wages_large" "`keys': repeated values" "r(N)"
    count if copies > 1
    zput "duplicates" "wages_large" "`keys': rows that hold a repeated value" "r(N)"
    summarize copies, meanonly
    zput "duplicates" "wages_large" "`keys': most copies of one value" "r(max)"
}
zdata "tests/datasets/wages_large.csv"
count if missing(hours)
zput "duplicates" "wages_large" "hours: copies of the missing value" "r(N)"
foreach keys in "id" "hours" {
    zdata "tests/datasets/wages.csv"
    duplicates report `keys'
    zput "duplicates" "wages" "`keys': rows" "r(N)"
    zput "duplicates" "wages" "`keys': distinct values" "r(unique_value)"
    bysort `keys': generate long copies = _N
    by `keys': generate byte first = (_n == 1)
    count if first == 1 & copies > 1
    zput "duplicates" "wages" "`keys': repeated values" "r(N)"
}

* == suggest_kinds == Stata: codebook
* What suggest_kinds reads of each variable of the shipped wages read from its CSV file, as
* tests/reference/r/suggest_kinds.R reads it: the number of distinct values present, which
* codebook prints as its unique values and which is counted here with egen's tag(), the smallest
* and largest value of a number variable, and whether worker and year pick out every row once,
* by isid. The kind of each variable is Zeff's reading of these counts by the rules of open
* decision #305, which no Stata command makes, so the counts alone are compared.
* CHECK: that tag() with an if condition marks one row of each value that meets it.
zdata "packages/tier1/datasets/data/wages.csv"
foreach v of varlist _all {
    quietly egen byte z_tag = tag(`v') if !missing(`v')
    quietly count if z_tag == 1
    zput "suggest_kinds" "shipped_wages" "`v': distinct values" "r(N)"
    capture confirm numeric variable `v'
    if _rc == 0 {
        quietly summarize `v', meanonly
        zput "suggest_kinds" "shipped_wages" "`v': smallest" "r(min)"
        zput "suggest_kinds" "shipped_wages" "`v': largest" "r(max)"
    }
    drop z_tag
}
capture isid worker year
local once = cond(_rc == 0, "yes", "no")
zputs "suggest_kinds" "shipped_wages" "worker and year pick out every row once" "`once'"

* == sample == Stata: sample
* A random sample of the rows: 500 of them (sample 500, count), a tenth (sample 10, Stata's
* share being a percentage), and as many as there are with replacement (bsample). The rows
* drawn depend on each program's own generator, so nothing can be compared but the number of
* rows, and, without replacement, that no row is drawn twice (the distinct values of id).
* CHECK: that sample 10 keeps exactly a tenth of 1,200 rows (120), with no rounding up or down.
set seed 20261015
zdata "tests/datasets/wages_large.csv"
sample 500, count
zput "sample" "wages_large" "n: 500: rows" "_N"
duplicates report id
zput "sample" "wages_large" "n: 500: distinct rows" "r(unique_value)"
zdata "tests/datasets/wages_large.csv"
sample 10
zput "sample" "wages_large" "frac: 0.1: rows" "_N"
duplicates report id
zput "sample" "wages_large" "frac: 0.1: distinct rows" "r(unique_value)"
zdata "tests/datasets/wages_large.csv"
bsample
zput "sample" "wages_large" "n: 1200, with replacement: rows" "_N"
zdata "tests/datasets/wages.csv"
sample 2, count
zput "sample" "wages" "n: 2: rows" "_N"

* == merge == Stata: merge
* wages_large joined many to one, on educ, with a table of one row for each of 8 to 18 years
* and for 21 and 22, which no row of the file holds, so that rows are left unmatched on both
* sides: the counts of the rows matched and unmatched on each side, which Stata keeps in
* _merge and Zeff prints in a note, and the rows and the new variable level under each join.
* keep(master match) is join: left, keep(match) is join: inner, and no keep() is join: full;
* the joins that only filter, semi and anti, are keep(match) and keep(master) with
* keepusing() holding back the other file's variables. Then the shipped wages with the shipped
* firms on firm, the pair of r/merge.R, and wages with a table of three rows, one to one.
* Zeff keeps the left frame's order and puts the unmatched right rows last, in the right
* frame's order; the result is sorted by id here (and the unmatched rows of the table by educ,
* which is their order in the table) so that the order merge leaves does not matter.
* Before release 11 of Stata both files had to be sorted by the keys; the merge of this
* syntax sorts them itself. Stata asks for the relation (1:1, m:1, 1:m) and refuses data that
* do not have it, as Zeff does when relation: is given.
* A missing key: Zeff matches NA with nothing. Stata is believed to treat a missing key as a
* value like any other, so that it matches a missing key of the other file; the case on
* hours writes the matched rows whose key is missing under each reading.
* CHECK: that merge matches a missing key with a missing key.
* CHECK: that keepusing() may name the key alone, as the help page of merge writes the semi
* and the anti join; the key is kept whatever keepusing() names.
clear
set obs 13
generate educ = _n + 7
replace educ = educ + 2 if educ >= 19
generate level = educ * 10
tempfile years
save "`years'"

zdata "tests/datasets/wages_large.csv"
merge m:1 educ using "`years'"
count if _merge == 3
zput "merge" "wages_large" "on educ: rows matched" "r(N)"
count if _merge == 1
zput "merge" "wages_large" "on educ: left rows unmatched" "r(N)"
count if _merge == 2
zput "merge" "wages_large" "on educ: right rows unmatched" "r(N)"
sort id educ
zput "merge" "wages_large" "on educ, join: full: rows" "_N"
zput "merge" "wages_large" "on educ, join: full: variables but _merge" "c(k) - 1"
zvar "merge" "wages_large" "on educ, join: full: level" level
zvar "merge" "wages_large" "on educ, join: full: id" id

zdata "tests/datasets/wages_large.csv"
merge m:1 educ using "`years'", keep(master match)
sort id
zrows "merge" "wages_large" "on educ, join: left"
zvar "merge" "wages_large" "on educ, join: left: level" level

zdata "tests/datasets/wages_large.csv"
merge m:1 educ using "`years'", keep(match)
sort id
zrows "merge" "wages_large" "on educ, join: inner"
zvar "merge" "wages_large" "on educ, join: inner: level" level

zdata "tests/datasets/wages_large.csv"
merge m:1 educ using "`years'", keep(match) keepusing(educ) nogenerate
sort id
zrows "merge" "wages_large" "on educ, join: semi"
zput "merge" "wages_large" "on educ, join: semi: variables" "c(k)"

zdata "tests/datasets/wages_large.csv"
merge m:1 educ using "`years'", keep(master) keepusing(educ) nogenerate
sort id
zrows "merge" "wages_large" "on educ, join: anti"
zput "merge" "wages_large" "on educ, join: anti: variables" "c(k)"

* The relation: educ repeats in the file, so a one-to-one merge is refused.
zdata "tests/datasets/wages_large.csv"
capture merge 1:1 educ using "`years'"
local refused = (_rc != 0)
zput "merge" "wages_large" "on educ, relation: one_to_one: refused" "`refused'"

* A missing key. The table has one row for each of 20 to 60 hours and one with no hours.
clear
set obs 42
generate hours = _n + 19
replace hours = . in 42
generate band = _n
tempfile bands
save "`bands'"
zdata "tests/datasets/wages_large.csv"
merge m:1 hours using "`bands'"
count if _merge == 3
zput "merge" "wages_large" "on hours, the missing key in both: rows matched (Stata)" "r(N)"
count if _merge == 3 & missing(hours)
zput "merge" "wages_large" "on hours, the missing key in both: matched with no key (Stata)" "r(N)"
* Zeff's rule in Stata: the row with no key is taken out of the table before the merge, so
* that the rows with no hours are unmatched.
use "`bands'", clear
drop if missing(hours)
tempfile bands_present
save "`bands_present'"
zdata "tests/datasets/wages_large.csv"
merge m:1 hours using "`bands_present'"
count if _merge == 3
zput "merge" "wages_large" "on hours, NA matching nothing: rows matched" "r(N)"
count if _merge == 1
zput "merge" "wages_large" "on hours, NA matching nothing: left rows unmatched" "r(N)"
count if _merge == 2
zput "merge" "wages_large" "on hours, NA matching nothing: right rows unmatched" "r(N)"
drop if _merge == 2
sort id
zvar "merge" "wages_large" "on hours, NA matching nothing, join: left: band" band

* The shipped wages with the shipped firms, on firm. Both files have industry, which Zeff
* refuses without suffixes:; here only size is taken from the firms.
zdata "packages/tier1/datasets/data/firms.csv"
tempfile firms
save "`firms'"
zdata "packages/tier1/datasets/data/wages.csv"
merge m:1 firm using "`firms'", keepusing(size)
count if _merge == 3
zput "merge" "shipped_wages" "with firms on firm: rows matched" "r(N)"
count if _merge == 1
zput "merge" "shipped_wages" "with firms on firm: left rows unmatched" "r(N)"
count if _merge == 2
zput "merge" "shipped_wages" "with firms on firm: right rows unmatched" "r(N)"
zput "merge" "shipped_wages" "with firms on firm, join: full: rows" "_N"
drop if _merge == 2
zput "merge" "shipped_wages" "with firms on firm, join: left: rows" "_N"
zvar "merge" "shipped_wages" "with firms on firm, join: left: size" size

* wages with a table of three rows on id, one to one: two match, one is left on each side.
clear
input double id double bonus
2 10
3 20
4 30
end
tempfile bonuses
save "`bonuses'"
zdata "tests/datasets/wages.csv"
merge 1:1 id using "`bonuses'"
count if _merge == 3
zput "merge" "wages" "on id: rows matched" "r(N)"
count if _merge == 1
zput "merge" "wages" "on id: left rows unmatched" "r(N)"
count if _merge == 2
zput "merge" "wages" "on id: right rows unmatched" "r(N)"
sort id
zrows "merge" "wages" "on id, join: full"
zvar "merge" "wages" "on id, join: full: bonus" bonus
drop if _merge == 2
zrows "merge" "wages" "on id, join: left"
zvar "merge" "wages" "on id, join: left: bonus" bonus

* == append of a frame == Stata: append
* The pair of r/reshape.R made of wages_large: the first eight rows of the file with id, wage,
* hours and region above, and the last eight with region, id, educ and wage, in that order,
* below. The variables are matched by name; one that a file lacks is missing on that file's
* rows, as in Zeff. The counts, the names (those of the upper file, then the new ones of the
* lower), and each number variable. Then wages: its first two rows with id, wage and hours
* above its third row with name and id. Stata's append reads the second dataset from a file,
* so the lower frame is saved first.
* CHECK: that the variables of the result are in the order id, wage, hours, region, educ (the
* upper file's, then the lower file's new one).
zdata "tests/datasets/wages_large.csv"
keep in -8/l
keep region id educ wage
order region id educ wage
tempfile lower
save "`lower'"
zdata "tests/datasets/wages_large.csv"
keep in 1/8
keep id wage hours region
append using "`lower'"
zshape "append of a frame" "wages_large" "first eight rows above the last eight"
zvar "append of a frame" "wages_large" "first eight rows above the last eight: id" id
zvar "append of a frame" "wages_large" "first eight rows above the last eight: wage" wage
zvar "append of a frame" "wages_large" "first eight rows above the last eight: hours" hours
zvar "append of a frame" "wages_large" "first eight rows above the last eight: educ" educ
local s = region[1]
zputs "append of a frame" "wages_large" "first eight rows above the last eight: region of the first row" "`s'"
local s = region[_N]
zputs "append of a frame" "wages_large" "first eight rows above the last eight: region of the last row" "`s'"

zdata "tests/datasets/wages.csv"
keep in 3
keep name id
order name id
tempfile third
save "`third'"
zdata "tests/datasets/wages.csv"
keep in 1/2
keep id wage hours
append using "`third'"
zshape "append of a frame" "wages" "first two rows above the third"
zvar "append of a frame" "wages" "first two rows above the third: id" id
zvar "append of a frame" "wages" "first two rows above the third: wage" wage
zvar "append of a frame" "wages" "first two rows above the third: hours" hours
count if missing(name)
zput "append of a frame" "wages" "first two rows above the third: name missing" "r(N)"

* == to_long == Stata: reshape long
* The wide frame of r/reshape.R made of wages_large: one row for each region, in the order the
* regions first appear in the file, with the rows of the region and, across the columns n_12,
* n_8, n_20 and n_16, its rows at 12, 8, 20 and 16 years of schooling. reshape long n_,
* i(region) j(educ) is to_long("n_", id: region, names_to: "educ", values_to: "n",
* names_type: Int). Stata names the new variable after the stub, n_, renamed n here; a rest of
* a name that is not a number needs the option string, as names_type: Str is Zeff's default.
* Zeff lists each row's stub columns in the order of the columns (12, 8, 20, 16) and keeps the
* rows of the wide frame in their order; reshape long is believed to sort by region and then
* by educ. So only what does not depend on the order is written: the shape, each variable,
* and four single cells. Then a second wide frame, the counts of rows by region across the
* thirteen years of schooling (the frame the section of to_wide makes), made long again.
zdata "tests/datasets/wages_large.csv"
generate long place = _n
foreach y in 12 8 20 16 {
    generate n_`y' = (educ == `y')
}
collapse (min) place (count) rows = id (sum) n_12 n_8 n_20 n_16, by(region)
sort place
drop place
tempfile regions_wide
save "`regions_wide'"
zsize "to_long" "wages_large" "the wide frame of counts by region"
reshape long n_, i(region) j(educ)
rename n_ n
zsize "to_long" "wages_large" "counts by region"
zvar "to_long" "wages_large" "counts by region: n" n
zvar "to_long" "wages_large" "counts by region: educ" educ
zvar "to_long" "wages_large" "counts by region: rows of the region" rows
foreach y in 12 8 20 16 {
    summarize n if region == "Québec" & educ == `y', meanonly
    zput "to_long" "wages_large" "counts by region: n of Québec at `y' years" "r(sum)"
}
tempfile regions_long
save "`regions_long'"

zdata "tests/datasets/wages_large.csv"
contract region educ, freq(n)
reshape wide n, i(region) j(educ)
reshape long n, i(region) j(educ)
zsize "to_long" "wages_large" "counts by region and educ"
zvar "to_long" "wages_large" "counts by region and educ: n" n
zvar "to_long" "wages_large" "counts by region and educ: educ" educ

* == to_wide == Stata: reshape wide
* The long frame of the section above made wide again, reshape wide n, i(region) j(educ),
* which is to_wide(values_from: n, id: [region, rows], names_from: educ): one row for each
* region and one new variable for each of the four years, in the order the years sort. Stata
* names the new variables n8, n12, n16 and n20; Zeff names them n_8, n_12, n_16 and n_20.
* Stata keeps a variable that is constant within the id (rows, here) and refuses one that is
* not; Zeff leaves out every variable not named in id:. Then the same with one combination
* taken out first, the row of Québec at 20 years, whose cell is then missing in both
* programs. Then the counts of rows by region and educ (contract), 65 rows, made wide: five
* rows and thirteen new variables. Zeff keeps the ids in the order they first appear; reshape
* wide is believed to sort by the id, so each new variable is written by its sum and its
* count and not by its ends.
use "`regions_long'", clear
reshape wide n, i(region) j(educ)
zsize "to_wide" "wages_large" "counts by region"
foreach y in 8 12 16 20 {
    summarize n`y', meanonly
    zput "to_wide" "wages_large" "counts by region: sum of the variable for `y' years" "r(sum)"
    zput "to_wide" "wages_large" "counts by region: values present for `y' years" "r(N)"
}
summarize rows, meanonly
zput "to_wide" "wages_large" "counts by region: sum of rows" "r(sum)"

use "`regions_long'", clear
drop if region == "Québec" & educ == 20
reshape wide n, i(region) j(educ)
zsize "to_wide" "wages_large" "counts by region, one combination absent"
count if missing(n20)
zput "to_wide" "wages_large" "counts by region, one combination absent: cells missing at 20" "r(N)"
summarize n20, meanonly
zput "to_wide" "wages_large" "counts by region, one combination absent: sum at 20" "r(sum)"

zdata "tests/datasets/wages_large.csv"
contract region educ, freq(n)
zput "to_wide" "wages_large" "counts by region and educ: rows of the long frame" "_N"
reshape wide n, i(region) j(educ)
zsize "to_wide" "wages_large" "counts by region and educ"
forvalues y = 8/20 {
    summarize n`y', meanonly
    zput "to_wide" "wages_large" "counts by region and educ: sum of the variable for `y' years" "r(sum)"
}

* == aggregate == Stata: collapse
* One row for each group with statistics of the group, on wages_large: by region, the mean,
* median, standard deviation (divisor n - 1), sum, smallest and largest of hours, the count
* of its values present, the count of rows and the ninetieth percentile; by educ, the mean
* and the sum of wage and the count of rows; by region and female, the mean of wage; and with
* no group, one row. The groups come in the order of the keys in both programs, text by the
* bytes of its UTF-8 form, which is the order of code points: the region of each row of the
* first table is written so that the order can be seen.
* Three differences. Stata's (count) counts the values present where Zeff's n() counts the
* rows: the rows are counted here on id, which has no gap. Both skip missing values, Zeff
* with a warning that counts them. And Stata's (p90) is the percentile of summarize, detail,
* definition 2 of the nine of R's quantile, where Zeff's quantile(hours, p: 0.9) is definition
* 7 unless type: 2 is given; the median is the same number under both.
* CHECK: that collapse (p90) uses the same rule as summarize, detail and _pctile.
zdata "tests/datasets/wages_large.csv"
collapse (mean) mean_hours = hours (median) median_hours = hours (sd) sd_hours = hours ///
    (sum) sum_hours = hours (min) min_hours = hours (max) max_hours = hours ///
    (count) present_hours = hours (count) rows = id (p90) p90_hours = hours, by(region)
zsize "aggregate" "wages_large" "hours by region"
local groups = _N
forvalues i = 1/`groups' {
    local s = region[`i']
    zputs "aggregate" "wages_large" "hours by region, group `i': region" "`s'"
    foreach statistic in mean median sd sum min max present p90 {
        zput "aggregate" "wages_large" "hours by region, group `i': `statistic'" "`statistic'_hours[`i']"
    }
    zput "aggregate" "wages_large" "hours by region, group `i': rows" "rows[`i']"
}

zdata "tests/datasets/wages_large.csv"
collapse (mean) mean_wage = wage (sum) sum_wage = wage (count) rows = id, by(educ)
zsize "aggregate" "wages_large" "wage by educ"
local groups = _N
forvalues i = 1/`groups' {
    zput "aggregate" "wages_large" "wage by educ, group `i': educ" "educ[`i']"
    zput "aggregate" "wages_large" "wage by educ, group `i': mean" "mean_wage[`i']"
    zput "aggregate" "wages_large" "wage by educ, group `i': sum" "sum_wage[`i']"
    zput "aggregate" "wages_large" "wage by educ, group `i': rows" "rows[`i']"
}

zdata "tests/datasets/wages_large.csv"
collapse (mean) mean_wage = wage (count) rows = id, by(region female)
zsize "aggregate" "wages_large" "wage by region and female"
local groups = _N
forvalues i = 1/`groups' {
    zput "aggregate" "wages_large" "wage by region and female, group `i': mean" "mean_wage[`i']"
    zput "aggregate" "wages_large" "wage by region and female, group `i': rows" "rows[`i']"
}

foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    collapse (mean) mean_wage = wage (mean) mean_hours = hours (sd) sd_hours = hours ///
        (count) present_hours = hours (count) rows = id
    zsize "aggregate" "`d'" "no group"
    zput "aggregate" "`d'" "no group: mean of wage" "mean_wage[1]"
    zput "aggregate" "`d'" "no group: mean of hours" "mean_hours[1]"
    zput "aggregate" "`d'" "no group: sd of hours" "sd_hours[1]"
    zput "aggregate" "`d'" "no group: values of hours present" "present_hours[1]"
    zput "aggregate" "`d'" "no group: rows" "rows[1]"
}

* == panel == Stata: xtset
* The two panels of the program zpanel declared with xtset: what the declaration stores, the
* lowest and highest unit and the first and last time, with the count of rows, the count of
* units and the count of gaps (a row whose unit has an earlier row but none one period
* before). xtset sorts the data by unit and time; Zeff keeps the rows as they stand and keeps
* a sorted index beside them. Then what is refused. A unit observed twice at one time is
* refused by both. A unit that is text is refused by xtset, which asks for a number, and
* taken by Zeff; encode makes the number variable Stata needs. A missing time or unit is
* refused by Zeff (Z0601).
* CHECK: whether xtset refuses a missing time. It is believed to accept one; the help page of
* panel reads as if xtset refused it, and the line below shows which is so.
foreach d in shipped_wages_300 wages_large_panel {
    zpanel "`d'"
    xtset unit time
    zput "panel" "`d'" "lowest unit" "r(imin)"
    zput "panel" "`d'" "highest unit" "r(imax)"
    zput "panel" "`d'" "first time" "r(tmin)"
    zput "panel" "`d'" "last time" "r(tmax)"
    zput "panel" "`d'" "rows" "_N"
    egen byte first_of_unit = tag(unit)
    count if first_of_unit == 1
    zput "panel" "`d'" "units" "r(N)"
    sort unit time
    by unit: generate byte gap = (time - time[_n-1] > 1) if _n > 1
    count if gap == 1
    zput "panel" "`d'" "gaps in time" "r(N)"
}
zpanel "wages_large_panel"
expand 2 in 1
capture xtset unit time
local refused = (_rc != 0)
zput "panel" "wages_large_panel" "a unit observed twice at one time: refused" "`refused'"
zpanel "wages_large_panel"
replace time = . in 1
capture xtset unit time
local refused = (_rc != 0)
zput "panel" "wages_large_panel" "a missing time: refused" "`refused'"
zdata "tests/datasets/wages_large.csv"
capture xtset region id
local refused = (_rc != 0)
zput "panel" "wages_large" "a unit that is text: refused (Stata)" "`refused'"
encode region, generate(region_code)
capture xtset region_code id
local refused = (_rc != 0)
zput "panel" "wages_large" "a unit that is text, made a number with encode: refused" "`refused'"

* == lag == Stata: L.
* The value one period and two periods earlier for the same unit, L.x and L2.x after xtset,
* on the two panels of zpanel: missing where that period is not in the data (the first period
* of a unit, and the period after a gap, of which wages_large_panel has many) and where the
* earlier value is itself missing. This is Zeff's rule. The variables are made while the data
* are in the order xtset leaves, and written in the order of the file.
foreach d in shipped_wages_300 wages_large_panel {
    zpanel "`d'"
    generate lag1 = L.x
    generate lag2 = L2.x
    sort row
    zvar "lag" "`d'" "one period" lag1
    zvar "lag" "`d'" "two periods" lag2
}

* == lead == Stata: F.
* The value one period and two periods later for the same unit, F.x and F2.x, on the same two
* panels: missing where that period is not in the data and where the later value is missing.
foreach d in shipped_wages_300 wages_large_panel {
    zpanel "`d'"
    generate lead1 = F.x
    generate lead2 = F2.x
    sort row
    zvar "lead" "`d'" "one period" lead1
    zvar "lead" "`d'" "two periods" lead2
}

* == diff == Stata: D.
* The change from one period earlier, D.x, and from two periods earlier, on the same two
* panels: x less its lag, missing where the lag is. In Stata D2.x is the difference of the
* difference; the change over two periods, which diff(x, n: 2) gives in Zeff, is S2.x. The
* changes of the wage of the shipped panel are one subtraction of two doubles each, so the
* scaled sum is written beside the plain one.
foreach d in shipped_wages_300 wages_large_panel {
    zpanel "`d'"
    generate diff1 = D.x
    generate diff2 = S2.x
    sort row
    zvar "diff" "`d'" "one period" diff1
    zscaled "diff" "`d'" "one period" diff1 100
    zvar "diff" "`d'" "two periods (S2.)" diff2
    zscaled "diff" "`d'" "two periods (S2.)" diff2 100
}

* == label == Stata: label define / label values
* Value labels on the codes of a whole-number variable, the cases of r/frames.R: hours and id
* of wages, educ and hours of wages_large. The variable keeps its numbers in both programs,
* so its sum is written; what is shown is read back with decode, which gives the label of
* each row and an empty text where the code has no label: the rows shown under each label,
* the rows whose code has no label, and the rows with no value. A label may name a code no
* row holds (99, never). Stata names a set of labels and attaches it in a second step; Zeff
* gives the mapping with the variable. Then a variable label, set and read back.
zdata "tests/datasets/wages.csv"
capture label drop hours_labels
label define hours_labels 40 "full" 35 "part" 60 "long"
label values hours hours_labels
decode hours, generate(hours_text)
summarize hours, meanonly
zput "label" "wages" "hours: sum of the codes" "r(sum)"
foreach l in full part long {
    count if hours_text == "`l'"
    zput "label" "wages" "hours: rows shown as `l'" "r(N)"
}
count if hours_text == "" & !missing(hours)
zput "label" "wages" "hours: rows whose code has no label" "r(N)"
count if missing(hours)
zput "label" "wages" "hours: rows with no value" "r(N)"
capture label drop id_labels
label define id_labels 1 "first" 2 "second" 3 "third"
label values id id_labels
decode id, generate(id_text)
foreach l in first second third {
    count if id_text == "`l'"
    zput "label" "wages" "id: rows shown as `l'" "r(N)"
}
local l : label id_labels 2
zputs "label" "wages" "id: the label of 2" "`l'"
label variable wage "Hourly wage"
local l : variable label wage
zputs "label" "wages" "wage: the variable label" "`l'"

zdata "tests/datasets/wages_large.csv"
capture label drop educ_labels
label define educ_labels 20 "year 20" 19 "year 19" 18 "year 18" 17 "year 17" 16 "year 16" ///
    15 "year 15" 14 "year 14" 13 "year 13" 12 "year 12" 11 "year 11" 10 "year 10" ///
    9 "year 9" 8 "year 8"
label values educ educ_labels
decode educ, generate(educ_text)
summarize educ, meanonly
zput "label" "wages_large" "educ: sum of the codes" "r(sum)"
forvalues c = 8/20 {
    count if educ_text == "year `c'"
    zput "label" "wages_large" "educ: rows shown as year `c'" "r(N)"
}
count if educ_text == "" & !missing(educ)
zput "label" "wages_large" "educ: rows whose code has no label" "r(N)"
capture label drop hours_labels
label define hours_labels 40 "full time" 49 "long week" 20 "half time" 99 "never"
label values hours hours_labels
decode hours, generate(hours_text)
summarize hours, meanonly
zput "label" "wages_large" "hours: sum of the codes" "r(sum)"
foreach l in "full time" "long week" "half time" "never" {
    count if hours_text == "`l'"
    zput "label" "wages_large" "hours: rows shown as `l'" "r(N)"
}
count if hours_text == "" & !missing(hours)
zput "label" "wages_large" "hours: rows whose code has no label" "r(N)"
count if missing(hours)
zput "label" "wages_large" "hours: rows with no value" "r(N)"
local l : label hours_labels 49
zputs "label" "wages_large" "hours: the label of 49" "`l'"
label variable wage "Hourly wage"
local l : variable label wage
zputs "label" "wages_large" "wage: the variable label" "`l'"

* == recode == Stata: recode
* A variable recoded by a mapping of old values to new, the cases of r/frames.R on
* wages_large: educ with 20 made 19 and 12 made 10, and hours with the missing value made 0,
* each with the count of rows changed; and the levels of region merged. Every rule is applied
* to the value a row had before the command, in both programs, so two rules can exchange two
* values: the codes of female, made a number variable first (1 where the text is true), are
* exchanged. Stata's recode works on numbers alone, so the regions are given the codes 1 to 5
* in the order of their code points, which is the order of the levels of the category in
* Zeff, and merged by code: Zürich and Łódź into one level that stands where Zürich stood,
* and Łódź into Québec; the rows of each code are written. Then wages: hours with the missing
* value made 0, and the ids 1 and 3 exchanged.
zdata "tests/datasets/wages_large.csv"
generate old = educ
recode educ (20 = 19) (12 = 10)
zvar "recode" "wages_large" "educ, 20 to 19 and 12 to 10" educ
count if educ != old
zput "recode" "wages_large" "educ, 20 to 19 and 12 to 10: rows changed" "r(N)"
drop old
generate old = hours
recode hours (. = 0)
zvar "recode" "wages_large" "hours, NA to 0" hours
count if hours != old
zput "recode" "wages_large" "hours, NA to 0: rows changed" "r(N)"
generate byte female_code = (female == "true")
recode female_code (0 = 1) (1 = 0)
zvar "recode" "wages_large" "female as 0 and 1, the two codes exchanged" female_code

generate byte region_code = 1 if region == "Québec"
replace region_code = 2 if region == "São Paulo"
replace region_code = 3 if region == "Zürich"
replace region_code = 4 if region == "Łódź"
replace region_code = 5 if region == "東京"
count if missing(region_code)
zput "recode" "wages_large" "region: rows with none of the five codes" "r(N)"
generate byte europe = region_code
recode europe (3 4 = 3)
generate byte into_quebec = region_code
recode into_quebec (4 = 1)
forvalues c = 1/5 {
    count if europe == `c'
    zput "recode" "wages_large" "region, Zürich and Łódź merged at code 3: rows of code `c'" "r(N)"
    count if into_quebec == `c'
    zput "recode" "wages_large" "region, Łódź into Québec at code 1: rows of code `c'" "r(N)"
}

zdata "tests/datasets/wages.csv"
generate old = hours
recode hours (. = 0)
zvar "recode" "wages" "hours, NA to 0" hours
count if hours != old
zput "recode" "wages" "hours, NA to 0: rows changed" "r(N)"
recode id (1 = 3) (3 = 1)
zvar "recode" "wages" "id, 1 and 3 exchanged" id

* == save == Stata: save
* Each test file written and read back. Stata's save writes its own .dta format, which Zeff
* writes from release 0.11.0; what Zeff's save writes at this release, a CSV file, is export
* delimited in Stata. Both are done: the file saved as .dta and used again, and the file
* exported as CSV into out/, read again with zdata and then erased. What comes back is
* compared with what went: the shape, wage and hours with their missing values, which both
* programs write as an empty field.
* CHECK: that export delimited writes a double with every digit needed to read it back (the
* sum and the mean of wage read back show it), and a missing number as an empty field.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    tempfile kept
    save "`kept'"
    clear
    use "`kept'"
    zshape "save" "`d'" "saved as .dta and used again"
    zvar "save" "`d'" "saved as .dta and used again: wage" wage
    zvar "save" "`d'" "saved as .dta and used again: hours" hours
    export delimited using "tests/reference/stata/out/data_saved_`d'.csv", replace
    zdata "tests/reference/stata/out/data_saved_`d'.csv"
    zshape "save" "`d'" "exported as CSV and read again"
    zvar "save" "`d'" "exported as CSV and read again: wage" wage
    zvar "save" "`d'" "exported as CSV and read again: hours" hours
    erase "tests/reference/stata/out/data_saved_`d'.csv"
}

* == running == Stata: sum()
* The sum over the rows so far, in the order of the file, of id (whole numbers, exact), wage
* and hours on both files, and of wage within each region of wages_large; and a running
* product. Stata's sum() takes a missing value as zero and carries on; in Zeff, as in R's
* cumsum, a missing value makes that row and every row after it NA. So the running sum of
* hours is written twice: as sum() gives it, which is running(fill_missing(hours, 0), stat:
* sum) in Zeff, and with the rows from the first missing value on set to missing, which is
* running(hours, stat: sum). Stata has no running product: the help page writes exp(sum(ln(x))),
* which rounds otherwise than a product, so the product is also built row by row, each value
* the one above times the row's own, as Zeff builds it. The values multiplied are one plus a
* thousandth of the wage.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate sum_id = sum(id)
    generate sum_wage = sum(wage)
    generate sum_hours = sum(hours)
    generate long gaps_so_far = sum(missing(hours))
    generate sum_hours_na = sum_hours if gaps_so_far == 0
    zvar "running" "`d'" "sum of id" sum_id
    zvar "running" "`d'" "sum of wage" sum_wage
    zvar "running" "`d'" "sum of hours, a missing value taken as zero (Stata)" sum_hours
    zvar "running" "`d'" "sum of hours, NA from the first missing value on" sum_hours_na
    generate growth = 1 + wage / 1000
    generate product = growth in 1
    replace product = product[_n-1] * growth in 2/l
    generate product_log = exp(sum(ln(growth)))
    zvar "running" "`d'" "product of 1 + wage / 1000, row by row" product
    zvar "running" "`d'" "product of 1 + wage / 1000, as exp(sum(ln(x)))" product_log
}
zdata "tests/datasets/wages_large.csv"
bysort region (id): generate sum_wage = sum(wage)
sort id
zvar "running" "wages_large" "sum of wage within region" sum_wage

* == bin == Stata: xtile
* A number variable cut into groups. With n:, xtile newvar = x, nquantiles(n): the group 1
* to n of each row of wage, hours and educ of wages_large for 4, 5 and 10 groups, with the
* rows of each group. xtile takes its cut points from Stata's percentile rule, definition 2
* of the nine, so the groups are those of bin(x, n: 4, type: 2) in Zeff and not of its
* default, type 7. A value equal to a cut point goes to the group below it in both
* (right-closed), a missing value has no group, and when two cut points coincide (educ has
* thirteen distinct values) the groups between them are empty and the numbering is kept.
* With breaks:, Stata's egen cut(), at() is left-closed: a value equal to a break goes to
* the interval above it, and a value below the first break or at or above the last has no
* group. It is bin(x, breaks:, closed: left) in Zeff, whose default, like R's cut, is
* right-closed; with the option icodes the intervals are numbered from 0. Stata has no
* command for right-closed breaks; the function irecode() is believed to number them, and is
* written for educ.
* CHECK: that irecode(x, 8, 12, 16, 20) is 0 for x <= 8, 1 for 8 < x <= 12, 2 for 12 < x <= 16,
* 3 for 16 < x <= 20 and 4 above 20.
zdata "tests/datasets/wages_large.csv"
foreach v in wage hours educ {
    foreach n in 4 5 10 {
        xtile `v'_`n' = `v', nquantiles(`n')
        zvar "bin" "wages_large" "`v' in `n' groups, definition 2" `v'_`n'
        forvalues k = 1/`n' {
            quietly count if `v'_`n' == `k'
            zput "bin" "wages_large" "`v' in `n' groups, definition 2: rows of group `k'" "r(N)"
        }
    }
}
egen wage_left = cut(wage), at(0 10 20 30 200) icodes
forvalues k = 0/3 {
    count if wage_left == `k'
    zput "bin" "wages_large" "wage at breaks 0, 10, 20, 30, 200, closed: left: rows of interval `k'" "r(N)"
}
egen educ_left = cut(educ), at(8 12 16 20) icodes
forvalues k = 0/2 {
    count if educ_left == `k'
    zput "bin" "wages_large" "educ at breaks 8, 12, 16, 20, closed: left: rows of interval `k'" "r(N)"
}
count if missing(educ_left)
zput "bin" "wages_large" "educ at breaks 8, 12, 16, 20, closed: left: rows outside" "r(N)"
generate educ_right = irecode(educ, 8, 12, 16, 20)
forvalues k = 1/3 {
    count if educ_right == `k'
    zput "bin" "wages_large" "educ at breaks 8, 12, 16, 20, closed: right: rows of interval `k'" "r(N)"
}
count if educ_right == 0 | educ_right == 4
zput "bin" "wages_large" "educ at breaks 8, 12, 16, 20, closed: right: rows outside" "r(N)"
zdata "tests/datasets/wages.csv"
xtile wage_2 = wage, nquantiles(2)
zvar "bin" "wages" "wage in 2 groups, definition 2" wage_2

* == standardize == Stata: egen std()
* Each value less the mean, over the sample standard deviation (divisor n - 1), of wage and
* hours on both files: egen z = std(x). The mean and the deviation are taken over the values
* present in both programs and a missing value stays missing. The standard deviation of the
* result is written beside its sum and mean. Then within each region of wages_large, written
* out with egen mean() and sd() under bysort.
* CHECK: the help page of standardize writes bysort year: egen z = std(wage) for the grouped
* form. The manual of egen is believed to say of std() that it may not be combined with by,
* at least in some releases; if bysort region: egen z = std(wage) runs, it can stand in the
* place of the three lines below, and if it does not, the help page needs those lines.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    egen z_wage = std(wage)
    egen z_hours = std(hours)
    zvar "standardize" "`d'" "wage" z_wage
    summarize z_wage
    zput "standardize" "`d'" "wage: standard deviation of the result" "r(sd)"
    zvar "standardize" "`d'" "hours" z_hours
    summarize z_hours
    zput "standardize" "`d'" "hours: standard deviation of the result" "r(sd)"
}
zdata "tests/datasets/wages_large.csv"
bysort region: egen region_mean = mean(wage)
by region: egen region_sd = sd(wage)
generate z_region = (wage - region_mean) / region_sd
sort id
zvar "standardize" "wages_large" "wage within region" z_region

* == between == Stata: inrange()
* Whether each value lies in a closed range, both ends included: inrange(x, low, high), on
* wage and hours of both files and on educ at its own smallest and largest values. Both
* programs include both ends, and a range whose lower end is above its upper is true nowhere.
* The difference is the missing value: inrange() is 0 for it, so that !inrange() keeps the
* rows with no value, where Zeff gives NA, neither inside nor outside. The rows inside are
* the same in both; the rows outside are written twice, among the values present (Zeff's
* false) and with the missing rows among them (Stata's 0).
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    count if inrange(wage, 10, 20)
    zput "between" "`d'" "wage in 10 to 20: rows inside" "r(N)"
    count if inrange(hours, 30, 40)
    zput "between" "`d'" "hours in 30 to 40: rows inside" "r(N)"
    count if !inrange(hours, 30, 40) & !missing(hours)
    zput "between" "`d'" "hours in 30 to 40: rows outside" "r(N)"
    count if missing(hours)
    zput "between" "`d'" "hours in 30 to 40: rows NA" "r(N)"
    count if !inrange(hours, 30, 40)
    zput "between" "`d'" "hours in 30 to 40: rows outside, the missing among them (Stata)" "r(N)"
    count if inrange(hours, 40, 30)
    zput "between" "`d'" "hours in 40 to 30, the lower end above the upper: rows inside" "r(N)"
    count if inrange(hours, 40, 40)
    zput "between" "`d'" "hours in 40 to 40: rows inside" "r(N)"
    generate byte inside = inrange(hours, 30, 40)
    zvar "between" "`d'" "hours in 30 to 40, as 0 and 1 (Stata: 0 where missing)" inside
}
zdata "tests/datasets/wages_large.csv"
count if inrange(educ, 8, 20)
zput "between" "wages_large" "educ in 8 to 20, its own ends: rows inside" "r(N)"
count if inrange(educ, 9, 19)
zput "between" "wages_large" "educ in 9 to 19: rows inside" "r(N)"

* == row == Stata: egen rowmean(), rowtotal(), rowmiss()
* A mean, a sum and a count of missing values within each row, over three variables of
* wages_large with gaps: hours, a copy of hours left missing where id is a multiple of 3, and
* a copy of wage left missing where id is a multiple of 4, so that some rows have none of the
* three. rowmean() is row(vars, stat: mean): the mean of the values present, missing where
* there is none. rowtotal() gives 0 for a row with no value; with the option missing it gives
* a missing value there, which is row(vars, stat: sum) in Zeff; both are written. rowmiss()
* is row(vars, stat: n_missing). The rule min_valid: has no Stata command: it is written with
* rownonmiss(), the mean kept where at least two values are present. Then wage and hours of
* wages. An empty text is a missing value to Stata and a value to Zeff; only number variables
* are counted here.
zdata "tests/datasets/wages_large.csv"
generate hours_3 = hours if mod(id, 3) != 0
generate wage_4 = wage if mod(id, 4) != 0
egen row_mean = rowmean(hours hours_3 wage_4)
egen row_total = rowtotal(hours hours_3 wage_4)
egen row_sum = rowtotal(hours hours_3 wage_4), missing
egen row_gaps = rowmiss(hours hours_3 wage_4)
egen row_present = rownonmiss(hours hours_3 wage_4)
generate row_mean_2 = row_mean if row_present >= 2
zvar "row" "wages_large" "mean of hours, hours_3, wage_4" row_mean
zvar "row" "wages_large" "sum of hours, hours_3, wage_4, NA with no value" row_sum
zscaled "row" "wages_large" "sum of hours, hours_3, wage_4, NA with no value" row_sum 100
zvar "row" "wages_large" "sum of hours, hours_3, wage_4, 0 with no value (Stata)" row_total
zvar "row" "wages_large" "missing among hours, hours_3, wage_4" row_gaps
forvalues k = 0/3 {
    count if row_gaps == `k'
    zput "row" "wages_large" "missing among hours, hours_3, wage_4: rows with `k'" "r(N)"
}
zvar "row" "wages_large" "mean of hours, hours_3, wage_4, min_valid: 2" row_mean_2
zdata "tests/datasets/wages.csv"
egen row_mean = rowmean(wage hours)
egen row_sum = rowtotal(wage hours), missing
egen row_gaps = rowmiss(wage hours)
zvar "row" "wages" "mean of wage, hours" row_mean
zvar "row" "wages" "sum of wage, hours" row_sum
zvar "row" "wages" "missing among wage, hours" row_gaps

* == winsorize == Stata: winsor2
* Each value brought within two sample quantiles, of wage and hours of wages_large at 1 and
* 99 per cent and at 5 and 95: winsor2 x, cuts(1 99), a command from outside Stata's own,
* which makes the new variable x_w (or another suffix). It is winsorize(x, at: 0.01) in Zeff
* but for the cut points: Zeff takes them from quantile under definition 7, R's default, and
* winsor2 is believed to take them from Stata's percentile rule, definition 2, so a few values
* at the two ends differ by definition while the rest are untouched in both. The rows changed
* and the smallest and largest value of the result (the two cut points, where any row is
* outside them) are written. So that the clamping itself can be compared value for value, the
* cut points of definition 7 are also worked out from the order statistics as R works them
* out: with h = (n - 1) p + 1, j the whole part of h and g the rest of it, the cut point is
* (1 - g) x[j] + g x[j + 1]. The values are then clamped with min() and max(), which pass over
* a missing value, so the rows with no value are left out with if and stay missing. The three
* shares are 0.01, 0.05 and 0.25, at none of which h is a whole number for either variable,
* so x[j + 1] is always a row of the data.
* CHECK: which percentile rule winsor2 uses (its own help file says), and the name of the
* variable it makes with the option suffix().
zdata "tests/datasets/wages_large.csv"
winsor2 wage hours, cuts(1 99)
winsor2 wage hours, cuts(5 95) suffix(_w5)
foreach v in wage hours {
    zvar "winsorize" "wages_large" "`v' at 1 and 99 per cent (winsor2)" `v'_w
    count if `v'_w != `v'
    zput "winsorize" "wages_large" "`v' at 1 and 99 per cent (winsor2): rows changed" "r(N)"
    summarize `v'_w, meanonly
    zput "winsorize" "wages_large" "`v' at 1 and 99 per cent (winsor2): smallest" "r(min)"
    zput "winsorize" "wages_large" "`v' at 1 and 99 per cent (winsor2): largest" "r(max)"
    zvar "winsorize" "wages_large" "`v' at 5 and 95 per cent (winsor2)" `v'_w5
    count if `v'_w5 != `v'
    zput "winsorize" "wages_large" "`v' at 5 and 95 per cent (winsor2): rows changed" "r(N)"
    summarize `v'_w5, meanonly
    zput "winsorize" "wages_large" "`v' at 5 and 95 per cent (winsor2): smallest" "r(min)"
    zput "winsorize" "wages_large" "`v' at 5 and 95 per cent (winsor2): largest" "r(max)"
}
foreach v in wage hours {
    foreach share in 0.01 0.05 0.25 {
        zdata "tests/datasets/wages_large.csv"
        sort `v', stable
        quietly count if !missing(`v')
        scalar z_n = r(N)
        scalar z_h = (z_n - 1) * `share' + 1
        scalar z_j = floor(z_h)
        scalar z_low = (1 - (z_h - z_j)) * `v'[z_j] + (z_h - z_j) * `v'[z_j + 1]
        scalar z_h = (z_n - 1) * (1 - `share') + 1
        scalar z_j = floor(z_h)
        scalar z_high = (1 - (z_h - z_j)) * `v'[z_j] + (z_h - z_j) * `v'[z_j + 1]
        sort id
        generate clamped = min(max(`v', z_low), z_high) if !missing(`v')
        zput "winsorize" "wages_large" "`v' at `share', definition 7: lower cut point" "z_low"
        zput "winsorize" "wages_large" "`v' at `share', definition 7: upper cut point" "z_high"
        zvar "winsorize" "wages_large" "`v' at `share', definition 7" clamped
        count if clamped != `v'
        zput "winsorize" "wages_large" "`v' at `share', definition 7: rows changed" "r(N)"
    }
}

* == quantile of a frame == Stata: centile
* The quantiles of wage, hours and educ of wages_large and of wage of wages at 5, 10, 25, 50,
* 75, 90 and 95 per cent, seven of the nine probabilities of r/descriptive.R, by three Stata
* commands. Stata writes a probability as a percentage. centile interpolates at (n + 1) p,
* definition 6 of the nine that Zeff numbers as R's quantile(type =) does: its figures are
* quantile(x, p:, type: 6) in Zeff and differ a little from the default, type 7. _pctile and
* summarize, detail take the average of two order statistics where n p is whole and the next
* one above otherwise, definition 2: quantile(x, p:, type: 2). _pctile with the option altdef
* uses the rule of centile. All skip missing values. None of the three gives definition 7.
local percents 5 10 25 50 75 90 95
foreach v in wage hours educ {
    zdata "tests/datasets/wages_large.csv"
    centile `v', centile(`percents')
    local i = 0
    foreach p of local percents {
        local i = `i' + 1
        zput "quantile of a frame" "wages_large" "`v' at `p' per cent, centile (definition 6)" "r(c_`i')"
    }
    _pctile `v', percentiles(`percents')
    local i = 0
    foreach p of local percents {
        local i = `i' + 1
        zput "quantile of a frame" "wages_large" "`v' at `p' per cent, _pctile (definition 2)" "r(r`i')"
    }
    _pctile `v', percentiles(`percents') altdef
    local i = 0
    foreach p of local percents {
        local i = `i' + 1
        zput "quantile of a frame" "wages_large" "`v' at `p' per cent, _pctile altdef (definition 6)" "r(r`i')"
    }
    summarize `v', detail
    foreach p of local percents {
        zput "quantile of a frame" "wages_large" "`v' at `p' per cent, summarize detail (definition 2)" "r(p`p')"
    }
}
zdata "tests/datasets/wages.csv"
centile wage, centile(25 50 75)
zput "quantile of a frame" "wages" "wage at 25 per cent, centile (definition 6)" "r(c_1)"
zput "quantile of a frame" "wages" "wage at 50 per cent, centile (definition 6)" "r(c_2)"
zput "quantile of a frame" "wages" "wage at 75 per cent, centile (definition 6)" "r(c_3)"
_pctile wage, percentiles(25 50 75)
zput "quantile of a frame" "wages" "wage at 25 per cent, _pctile (definition 2)" "r(r1)"
zput "quantile of a frame" "wages" "wage at 50 per cent, _pctile (definition 2)" "r(r2)"
zput "quantile of a frame" "wages" "wage at 75 per cent, _pctile (definition 2)" "r(r3)"

* == n == Stata: _N
* The number of rows of the frame, or of the group under by, written into every row: generate
* rows = _N, and bysort region: generate rows = _N, on both files, with a share that divides
* by it. Every row is counted whatever it holds, in both programs.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate rows = _N
    generate share = hours / _N
    zvar "n" "`d'" "rows = n()" rows
    zvar "n" "`d'" "share = hours / n()" share
}
zdata "tests/datasets/wages_large.csv"
bysort region: generate rows_region = _N
bysort educ: generate rows_educ = _N
sort id
zvar "n" "wages_large" "rows = n(), by region" rows_region
zvar "n" "wages_large" "rows = n(), by educ" rows_educ

* == skewness == Stata: summarize, detail
* The skewness summarize, detail stores, of wage, hours and educ of wages_large and of wage of
* wages. It is the plain estimate g1 = m3 / m2^(3/2), the moments about the mean with divisor
* n over the values present: skewness(x, adjusted: false) in Zeff, whose default is the form
* adjusted for the size of the sample (G1, as SPSS and Excel report). Stata has no command of
* its own for the adjusted form.
foreach v in wage hours educ {
    zdata "tests/datasets/wages_large.csv"
    summarize `v', detail
    zput "skewness" "wages_large" "`v', adjusted: false" "r(skewness)"
    zput "skewness" "wages_large" "`v': values present" "r(N)"
}
zdata "tests/datasets/wages.csv"
summarize wage, detail
zput "skewness" "wages" "wage, adjusted: false" "r(skewness)"

* == kurtosis == Stata: summarize, detail
* The kurtosis summarize, detail stores, of the same variables. Stata's is not the excess
* kurtosis: it is m4 / m2^2 with the 3 left in, so that a normal sample is near 3, and it is
* not adjusted for the size of the sample. It is kurtosis(x, excess: false, adjusted: false)
* in Zeff, whose default is the adjusted excess (G2); the value less 3 is written too, which
* is kurtosis(x, adjusted: false).
foreach v in wage hours educ {
    zdata "tests/datasets/wages_large.csv"
    summarize `v', detail
    zput "kurtosis" "wages_large" "`v', excess: false, adjusted: false" "r(kurtosis)"
    zput "kurtosis" "wages_large" "`v', adjusted: false (the value of Stata less 3)" "r(kurtosis) - 3"
}
zdata "tests/datasets/wages.csv"
summarize wage, detail
zput "kurtosis" "wages" "wage, excess: false, adjusted: false" "r(kurtosis)"
zput "kurtosis" "wages" "wage, adjusted: false (the value of Stata less 3)" "r(kurtosis) - 3"

* == summary of a frame == Stata: summarize
* What summarize stores of each number variable of both files: the count of values present,
* the mean, the standard deviation (divisor n - 1), the smallest and the largest, with the
* variance and the sum; the count of missing values, which Zeff's table shows and Stata's
* does not, is the rows less the count. female of wages_large is text in Stata: a number
* variable is made of it first, 1 where the text is true, as Zeff counts true as 1. Then
* with weights, educ as the weight of wage and hours of wages_large: [fweight = educ] is
* weight_type: frequency (the rows replicated, the divisor of the variance the sum of the
* weights less 1) and [aweight = educ] is weight_type: analytic (the weights scaled to sum to
* the number of rows, the divisor that number less 1). summarize takes no sampling weights.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    foreach v in id wage hours {
        summarize `v'
        zput "summary of a frame" "`d'" "`v': N" "r(N)"
        zput "summary of a frame" "`d'" "`v': missing" "_N - r(N)"
        zput "summary of a frame" "`d'" "`v': mean" "r(mean)"
        zput "summary of a frame" "`d'" "`v': sd" "r(sd)"
        zput "summary of a frame" "`d'" "`v': min" "r(min)"
        zput "summary of a frame" "`d'" "`v': max" "r(max)"
        zput "summary of a frame" "`d'" "`v': variance" "r(Var)"
        zput "summary of a frame" "`d'" "`v': sum" "r(sum)"
    }
}
zdata "tests/datasets/wages_large.csv"
generate byte female_code = (female == "true")
foreach v in educ female_code {
    summarize `v'
    zput "summary of a frame" "wages_large" "`v': N" "r(N)"
    zput "summary of a frame" "wages_large" "`v': mean" "r(mean)"
    zput "summary of a frame" "wages_large" "`v': sd" "r(sd)"
    zput "summary of a frame" "wages_large" "`v': min" "r(min)"
    zput "summary of a frame" "wages_large" "`v': max" "r(max)"
}
foreach v in wage hours {
    summarize `v' [fweight = educ]
    zput "summary of a frame" "wages_large" "`v', frequency weights educ: N" "r(N)"
    zput "summary of a frame" "wages_large" "`v', frequency weights educ: mean" "r(mean)"
    zput "summary of a frame" "wages_large" "`v', frequency weights educ: sd" "r(sd)"
    zput "summary of a frame" "wages_large" "`v', frequency weights educ: sum" "r(sum)"
    summarize `v' [aweight = educ]
    zput "summary of a frame" "wages_large" "`v', analytic weights educ: N" "r(N)"
    zput "summary of a frame" "wages_large" "`v', analytic weights educ: sum of the weights" "r(sum_w)"
    zput "summary of a frame" "wages_large" "`v', analytic weights educ: mean" "r(mean)"
    zput "summary of a frame" "wages_large" "`v', analytic weights educ: sd" "r(sd)"
}

* == tabulate == Stata: tabulate
* The counts of a one-way table of region, of hours and of educ of wages_large and of name
* and hours of wages, and of the two-way tables of female by region and of hours by female,
* read from the matrix tabulate leaves with matcell(), with the percentages worked out from
* the counts (tabulate stores no percentage). Zeff shows a missing value as a value of its
* own, in the last row or column, without being asked; Stata shows it only with the option
* missing, which is given throughout. The values come in their own order in both: numbers
* numerically, text by the bytes of its UTF-8 form, which is the order of code points, the
* missing value last. Percentages are of all rows of the frame for a one-way table, and of
* the row, the column and the whole for the two-way table of female by region.
* CHECK: that with the option missing the row of the missing value is the last row of the
* matrix of matcell() and has a missing value in the matrix of matrow().
zdata "tests/datasets/wages_large.csv"
tabulate region, missing matcell(z_counts)
zput "tabulate" "wages_large" "region: rows of the frame" "r(N)"
zput "tabulate" "wages_large" "region: values" "r(r)"
local values = r(r)
local total = r(N)
forvalues i = 1/`values' {
    zput "tabulate" "wages_large" "region: N of value `i'" "z_counts[`i', 1]"
    zput "tabulate" "wages_large" "region: per cent of value `i'" "100 * z_counts[`i', 1] / `total'"
}
foreach v in hours educ {
    tabulate `v', missing matcell(z_counts) matrow(z_values)
    zput "tabulate" "wages_large" "`v': rows of the frame" "r(N)"
    zput "tabulate" "wages_large" "`v': values" "r(r)"
    local values = r(r)
    local total = r(N)
    forvalues i = 1/`values' {
        local value = z_values[`i', 1]
        if missing(`value') {
            local value "NA"
        }
        zput "tabulate" "wages_large" "`v': N of `value'" "z_counts[`i', 1]"
        zput "tabulate" "wages_large" "`v': per cent of `value'" "100 * z_counts[`i', 1] / `total'"
    }
}
tabulate female region, missing matcell(z_counts)
zput "tabulate" "wages_large" "female by region: rows of the frame" "r(N)"
zput "tabulate" "wages_large" "female by region: values of female" "r(r)"
zput "tabulate" "wages_large" "female by region: values of region" "r(c)"
local down = r(r)
local across = r(c)
local total = r(N)
matrix z_row_totals = z_counts * J(`across', 1, 1)
matrix z_column_totals = J(1, `down', 1) * z_counts
forvalues i = 1/`down' {
    forvalues j = 1/`across' {
        zput "tabulate" "wages_large" "female by region, cell `i', `j': N" "z_counts[`i', `j']"
        zput "tabulate" "wages_large" "female by region, cell `i', `j': per cent of row" "100 * z_counts[`i', `j'] / z_row_totals[`i', 1]"
        zput "tabulate" "wages_large" "female by region, cell `i', `j': per cent of column" "100 * z_counts[`i', `j'] / z_column_totals[1, `j']"
        zput "tabulate" "wages_large" "female by region, cell `i', `j': per cent of total" "100 * z_counts[`i', `j'] / `total'"
    }
    zput "tabulate" "wages_large" "female by region, row `i': Total" "z_row_totals[`i', 1]"
}
forvalues j = 1/`across' {
    zput "tabulate" "wages_large" "female by region, column `j': Total" "z_column_totals[1, `j']"
}
tabulate hours female, missing matcell(z_counts)
zput "tabulate" "wages_large" "hours by female: rows of the frame" "r(N)"
zput "tabulate" "wages_large" "hours by female: values of hours, NA among them" "r(r)"
zput "tabulate" "wages_large" "hours by female: values of female" "r(c)"
local down = r(r)
zput "tabulate" "wages_large" "hours by female: NA of hours, female false" "z_counts[`down', 1]"
zput "tabulate" "wages_large" "hours by female: NA of hours, female true" "z_counts[`down', 2]"
zput "tabulate" "wages_large" "hours by female: first value of hours, female false" "z_counts[1, 1]"
zput "tabulate" "wages_large" "hours by female: first value of hours, female true" "z_counts[1, 2]"

zdata "tests/datasets/wages.csv"
tabulate name, missing matcell(z_counts)
zput "tabulate" "wages" "name: rows of the frame" "r(N)"
zput "tabulate" "wages" "name: values" "r(r)"
tabulate hours, missing matcell(z_counts)
zput "tabulate" "wages" "hours: rows of the frame" "r(N)"
zput "tabulate" "wages" "hours: values, NA among them" "r(r)"
local values = r(r)
forvalues i = 1/`values' {
    zput "tabulate" "wages" "hours: N of value `i'" "z_counts[`i', 1]"
}

* == n_distinct == Stata: egen tag()
* The number of distinct values of a variable: egen t = tag(x) marks one row of each value,
* and count if t counts them; on educ, hours, wage and region of wages_large and on hours of
* wages. Zeff counts NA as one value. Stata's egen tag() leaves the rows with a missing value
* out unless the option missing is given, so hours is written both ways: with missing, which
* is n_distinct(hours), and without, which is one less. Then within groups: the distinct
* values of educ in each region, tag(region educ) summed by region, which is
* aggregate(k = n_distinct(educ), by: region).
zdata "tests/datasets/wages_large.csv"
foreach v in educ hours wage region {
    egen byte tag_`v' = tag(`v'), missing
    count if tag_`v' == 1
    zput "n_distinct" "wages_large" "`v'" "r(N)"
}
egen byte tag_present = tag(hours)
count if tag_present == 1
zput "n_distinct" "wages_large" "hours, the missing value left out (Stata without missing)" "r(N)"
egen byte tag_pair = tag(region educ)
collapse (sum) distinct_educ = tag_pair, by(region)
local groups = _N
forvalues i = 1/`groups' {
    zput "n_distinct" "wages_large" "educ by region, group `i'" "distinct_educ[`i']"
}
zdata "tests/datasets/wages.csv"
egen byte tag_hours = tag(hours), missing
count if tag_hours == 1
zput "n_distinct" "wages" "hours" "r(N)"
egen byte tag_name = tag(name), missing
count if tag_name == 1
zput "n_distinct" "wages" "name" "r(N)"

* == row_number == Stata: _n
* A whole number for each row, counting from 1 in the order the rows stand: generate k = _n,
* and within groups bysort g (row): generate k = _n, where row is the position in the file,
* so that the rows of a group keep the order of the file as they do in Zeff (bysort g alone
* sorts by g with an unstable sort, and the order within a group is then not fixed). On
* wages and wages_large, whole and by region and by educ. Then the cases of r/row_number.R on
* the shipped wages, 18,412 rows: the number within each worker in the order of the file, as
* its sum, its largest value and the rows numbered 1; the same after the rows are put in
* order of year from the latest, ties in the order of the file, with the sum of the years of
* the rows numbered 1; the number within each industry; and the number over the whole file.
foreach d in wages wages_large {
    zdata "tests/datasets/`d'.csv"
    generate long k = _n
    zvar "row_number" "`d'" "the whole frame" k
}
zdata "tests/datasets/wages_large.csv"
generate long row = _n
bysort region (row): generate long k_region = _n
bysort educ (row): generate long k_educ = _n
sort row
zvar "row_number" "wages_large" "by region" k_region
count if k_region == 1
zput "row_number" "wages_large" "by region: rows numbered 1" "r(N)"
zvar "row_number" "wages_large" "by educ" k_educ
count if k_educ == 1
zput "row_number" "wages_large" "by educ: rows numbered 1" "r(N)"

zdata "packages/tier1/datasets/data/wages.csv"
generate long row = _n
summarize row, meanonly
zput "row_number" "shipped_wages" "the whole frame: sum" "r(sum)"
zput "row_number" "shipped_wages" "the whole frame: last" "row[_N]"
bysort worker (row): generate long k = _n
bysort industry (row): generate long k_industry = _n
sort row
summarize k, meanonly
zput "row_number" "shipped_wages" "by worker: sum" "r(sum)"
zput "row_number" "shipped_wages" "by worker: largest" "r(max)"
count if k == 1
zput "row_number" "shipped_wages" "by worker: rows numbered 1" "r(N)"
zput "row_number" "shipped_wages" "by worker: first value" "k[1]"
zput "row_number" "shipped_wages" "by worker: value of row 40" "k[40]"
summarize k_industry, meanonly
zput "row_number" "shipped_wages" "by industry: sum" "r(sum)"
zput "row_number" "shipped_wages" "by industry: largest" "r(max)"
count if k_industry == 1
zput "row_number" "shipped_wages" "by industry: rows numbered 1" "r(N)"
generate negative_year = -year
sort negative_year row
generate long row_latest = _n
bysort worker (row_latest): generate long k_latest = _n
sort row_latest
summarize k_latest, meanonly
zput "row_number" "shipped_wages" "by worker, latest year first: sum" "r(sum)"
zput "row_number" "shipped_wages" "by worker, latest year first: largest" "r(max)"
zput "row_number" "shipped_wages" "by worker, latest year first: value of row 40" "k_latest[40]"
summarize year if k_latest == 1, meanonly
zput "row_number" "shipped_wages" "by worker, latest year first: sum of the years of the rows numbered 1" "r(sum)"

zclose
