* Stata's values for the functions of the text package that the catalogue pairs with a Stata
* function (Engine and Project Specification, section 13; release 0.10.0, step 46i): replace,
* extract, slice and n_chars, on the cases of r/text.R and r/text_regex.R, typed here as those
* scripts type them. Texts are written with zputs, between quotation marks; counts with zput.
*
* This file is UTF-8 and holds letters outside ASCII as themselves. The texts whose bytes an
* editor might change (a letter followed by a combining accent, an emoji, a flag of two
* regional indicators) are built with ustrunescape() from their code points instead.
*
* Not run: see README.md.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/text.do

do tests/reference/stata/common.do
zopen "text"

* CHECK: that a dollar sign at the end of a pattern, before a quotation mark or a bracket,
* passes through the macro processor as itself (the patterns [a-z]+$ and \d{2}$ below, and
* their keys). A dollar sign opens a global macro only before a name or a brace.
* CHECK: that a backslash in a pattern, as in \d, \w, \s and \., reaches the function as
* itself; Stata reads a backslash specially only before a dollar sign or a left quote.
* CHECK: that ustrunescape() reads \u followed by four hexadecimal digits and \U followed by
* eight, the second being needed for the emoji and the flag, which lie beyond U+FFFF.

* == replace == Stata: subinstr()
* The thirteen cases of r/text_regex.R. A literal replacement is subinstr() with a full stop
* as its last argument, which replaces every occurrence, as Zeff's replace and R's gsub do;
* without it Stata replaces the first only. The cases under regex: true are written with
* ustrregexra(), the function the help page of replace names, which reads the pattern in
* ICU's syntax; Zeff reads it in the syntax of Rust's regex crate, and the patterns here keep
* to what the two syntaxes share. In Zeff the replacement is plain text in both modes; in ICU's
* syntax a dollar sign or a backslash in the replacement refers to a group, and no
* replacement here has either.
capture program drop zreplace
program define zreplace
    args text from to regex
    if "`regex'" == "regex" {
        local out = ustrregexra("`text'", "`from'", "`to'")
        zputs "replace" "grid" "replace(`text', `from', `to', regex: true)" "`out'"
    }
    else {
        local out = subinstr("`text'", "`from'", "`to'", .)
        zputs "replace" "grid" "replace(`text', `from', `to')" "`out'"
    }
end
zreplace "Hello, World" "o" "0"
zreplace "a.b.c" "." "-"
zreplace "a.b.c" "." "-" regex
zreplace "abc123def45" "[0-9]+" "#" regex
zreplace "  two  words " "\s+" " " regex
zreplace "aaa" "a" "bb"
zreplace "aaa" "aa" "b"
zreplace "café" "é" "e"
zreplace "Hello, World" "xyz" "!"
zreplace "2026-10-16" "-" "/"
zreplace "Hello, World" "(l+)" "[L]" regex
* The two cases with an empty text among their arguments are written out, so that no empty
* argument is passed to a program.
local out = ustrregexra("x1y22z333", "\d", "")
zputs "replace" "grid" "replace(x1y22z333, \d, the empty text, regex: true)" "`out'"
local out = subinstr("", "a", "b", .)
zputs "replace" "grid" "replace(the empty text, a, b)" "`out'"

* == extract == Stata: regexs()
* The ten cases of r/text_regex.R: the first match of a pattern, and whether there is one. A
* line "found" holds 1 or 0; where it holds 0 the text beside it is written empty, and Zeff's
* answer is NA. Every case is written with ustrregexm() and ustrregexs(0), which read the
* pattern in ICU's syntax, with \d, \w and a count in braces, and take the text as Unicode.
* The six patterns that use none of those are written a second time with regexm() and
* regexs(0), the pair the catalogue names, under a key that ends "by regexm".
* CHECK: whether regexm() reads \d, \w and {2} in this version of Stata; if it does, the
* other four cases can be written with it as well.
capture program drop zextract
program define zextract
    args text pattern plain
    local found = ustrregexm("`text'", "`pattern'")
    local out ""
    if `found' {
        local out = ustrregexs(0)
    }
    zput "extract" "grid" "extract(`text', `pattern'): found" "`found'"
    zputs "extract" "grid" "extract(`text', `pattern')" "`out'"
    if "`plain'" == "plain" {
        local found = regexm("`text'", "`pattern'")
        local out ""
        if `found' {
            local out = regexs(0)
        }
        zput "extract" "grid" "extract(`text', `pattern') by regexm: found" "`found'"
        zputs "extract" "grid" "extract(`text', `pattern') by regexm" "`out'"
    }
end
zextract "abc123def45" "[0-9]+" plain
zextract "abc123def45" "[a-z]+$" plain
zextract "Hello, World" "W\w+"
zextract "a.b.c" "\." plain
zextract "2026-10-16" "\d{2}$"
zextract "Hello, World" "xyz" plain
zextract "café au lait" "au \w+"
zextract "aaa" "a*" plain
zextract "x" "." plain
* The case of the empty text, written out.
local found = ustrregexm("", "a")
zput "extract" "grid" "extract(the empty text, a): found" "`found'"
zputs "extract" "grid" "extract(the empty text, a)" ""

* == slice == Stata: substr()
* The twelve cases of r/text.R: len characters from position start, counted from 1. Zeff
* counts Unicode scalar values (code points), and so does usubstr(), with which every case is
* written. Stata's substr() counts bytes, so an accented letter counts twice there and may be
* cut in half, as the help page of slice says; it is written for the six cases whose text is
* ASCII, where a byte is a character, under a key that ends "by substr". A slice that runs
* past the end gives what is there, and one that starts past the end the empty text, in both.
* CHECK: that usubstr() counts code points and not whole user-perceived characters: the second
* character of e followed by a combining acute accent should be the accent alone, and the
* second of the flag its second regional indicator.
capture program drop zslice
program define zslice
    args text start len bytes
    local out = usubstr("`text'", `start', `len')
    zputs "slice" "grid" "slice(`text', start: `start', len: `len')" "`out'"
    if "`bytes'" == "bytes" {
        local out = substr("`text'", `start', `len')
        zputs "slice" "grid" "slice(`text', start: `start', len: `len') by substr" "`out'"
    }
end
zslice "Hello, World" 1 5 bytes
zslice "Hello, World" 8 5 bytes
zslice "Hello, World" 8 50 bytes
zslice "Hello, World" 13 2 bytes
zslice "Hello, World" 1 0 bytes
zslice "café" 4 1
zslice "café" 2 2
zslice "日本語" 2 2
zslice "abc" 3 1 bytes
local out = usubstr(ustrunescape("é"), 2, 1)
zputs "slice" "grid" "slice(e + U+0301, start: 2, len: 1)" "`out'"
local out = usubstr(ustrunescape("\U0001F1EC\U0001F1E7"), 2, 1)
zputs "slice" "grid" "slice(U+1F1EC U+1F1E7, start: 2, len: 1)" "`out'"
local out = usubstr("", 1, 3)
zputs "slice" "grid" "slice(the empty text, start: 1, len: 3)" "`out'"

* == n_chars == Stata: ustrlen()
* The number of characters of a text. First the fifteen texts of the case table of r/text.R,
* whose len is nchar(type = "chars"); then the eight values of its short variable; then the
* industry of the shipped wages: the length of each of its twelve labels, the sum over every
* row, the greatest length and the rows that have it. Zeff counts code points, as ustrlen()
* does, so a letter typed with a combining accent counts as two; Stata's strlen() counts
* bytes and is not written. A missing text has no length in Zeff and in R (NA); Stata's
* missing text is the empty text, whose length is 0, so the NA of the short variable is
* written as Stata has it, 0.
zput "n_chars" "grid" "n_chars(Hello, World)" `"ustrlen("Hello, World")"'
zput "n_chars" "grid" "n_chars(café)" `"ustrlen("café")"'
zput "n_chars" "grid" "n_chars(ÉCOLE)" `"ustrlen("ÉCOLE")"'
zput "n_chars" "grid" "n_chars(e + U+0301)" `"ustrlen(ustrunescape("é"))"'
zput "n_chars" "grid" "n_chars(Straße)" `"ustrlen("Straße")"'
zput "n_chars" "grid" "n_chars(ﬁsh)" `"ustrlen("ﬁsh")"'
zput "n_chars" "grid" "n_chars(Σίσυφος)" `"ustrlen("Σίσυφος")"'
zput "n_chars" "grid" "n_chars(Привет)" `"ustrlen("Привет")"'
zput "n_chars" "grid" "n_chars(日本語)" `"ustrlen("日本語")"'
zput "n_chars" "grid" "n_chars(U+1F600)" `"ustrlen(ustrunescape("\U0001F600"))"'
zput "n_chars" "grid" "n_chars(U+1F1EC U+1F1E7)" `"ustrlen(ustrunescape("\U0001F1EC\U0001F1E7"))"'
zput "n_chars" "grid" "n_chars(padded, two spaces before and two after)" `"ustrlen("  padded  ")"'
zput "n_chars" "grid" "n_chars(spaces and lines, with two line feeds)" `"ustrlen(" spaces and" + char(10) + "lines " + char(10))"'
zput "n_chars" "grid" "n_chars(the empty text)" `"ustrlen("")"'
zput "n_chars" "grid" "n_chars(MiXeD 123)" `"ustrlen("MiXeD 123")"'
zput "n_chars" "short" "n_chars(clerk)" `"ustrlen("clerk")"'
zput "n_chars" "short" "n_chars(manager)" `"ustrlen("manager")"'
zput "n_chars" "short" "n_chars(NA), the empty text in Stata" `"ustrlen("")"'
zput "n_chars" "short" "n_chars(the empty text)" `"ustrlen("")"'
zput "n_chars" "short" "n_chars(Ann Lee, two spaces before)" `"ustrlen("  Ann Lee")"'
zput "n_chars" "short" "n_chars(Zoë)" `"ustrlen("Zoë")"'
zput "n_chars" "short" "n_chars(日本語)" `"ustrlen("日本語")"'
zput "n_chars" "short" "n_chars(e + U+0301)" `"ustrlen(ustrunescape("é"))"'

zdata "packages/tier1/datasets/data/wages.csv"
levelsof industry, local(labels)
foreach label of local labels {
    zput "n_chars" "shipped_wages" "n_chars(`label')" `"ustrlen("`label'")"'
}
generate long z_chars = ustrlen(industry)
quietly summarize z_chars
local total = r(sum)
local longest = r(max)
zput "n_chars" "shipped_wages" "n_chars(industry): sum over every row" "`total'"
zput "n_chars" "shipped_wages" "n_chars(industry): greatest length" "`longest'"
quietly count if z_chars == `longest'
local rows = r(N)
zput "n_chars" "shipped_wages" "n_chars(industry): rows of the greatest length" "`rows'"
local rows = _N
zput "n_chars" "shipped_wages" "n_chars(industry): rows" "`rows'"

zclose
