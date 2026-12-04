* Shared by the Stata reference scripts of this folder (Engine and Project Specification,
* section 13; release 0.10.0, step 46i). See README.md: these scripts have not been run.
*
* A script opens its file of results with zopen, writes one line for each number with
* zput or each text with zputs, and closes it with zclose. A line is
*     function,dataset,"key",value
* the function being Zeff's name for what the Stata command computes, the value written with
* fifteen significant digits, as the R references are, and a missing value as NA.
*
* Run from the root of the repository, so that the paths below are found.
*
* No comment of these scripts holds a left quote: Stata expands macros in a comment line too.

version 18
set more off
set type double
set varabbrev off

capture mkdir "tests/reference/stata/out"

capture program drop zopen
program define zopen
    args name
    capture file close zout
    file open zout using "tests/reference/stata/out/`name'.csv", write replace text
    file write zout "function,dataset,key,value" _n
end

* zput "function" "dataset" "key" "expression": the expression is evaluated here, at once.
capture program drop zput
program define zput
    args function dataset key expression
    tempname v
    scalar `v' = `expression'
    if missing(`v') {
        file write zout `"`function',`dataset',"`key'",NA"' _n
    }
    else {
        file write zout `"`function',`dataset',"`key'","' %21.15g (`v') _n
    }
end

* zputs "function" "dataset" "key" "text": a text, written between quotation marks.
capture program drop zputs
program define zputs
    args function dataset key text
    file write zout `"`function',`dataset',"`key'","`text'""' _n
end

capture program drop zclose
program define zclose
    file close zout
end

* The datasets of the tests, read as the R scripts read them: every name as it is written,
* an empty field missing, and every number with a fraction as a double (asdouble), so
* that no value is rounded to a float on the way in.
capture program drop zdata
program define zdata
    args file
    import delimited using "`file'", clear varnames(1) case(preserve) encoding("utf-8") bindquotes(strict) asdouble
end
