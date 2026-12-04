* Stata's values for the hypergeometric distribution of the dist package (Engine and Project
* Specification, section 13; release 0.10.0, step 46i): hypergeometricp() for the probability
* of a count and hypergeometric() for the distribution function, on the cases of
* tests/reference/hypergeometric.py, whose values are exact quotients of whole numbers.
*
* Not run: see README.md.
* User-written commands needed: none.
*
* Run from the root of the repository: stata -b do tests/reference/stata/dist.do

do tests/reference/stata/common.do
zopen "dist"

* == dist.hypergeometric == Stata: hypergeometric(), hypergeometricp()
* With m successes, n failures and d draws without replacement, the probability of k
* successes, the lower tail up to and including k, and the upper tail above k, for the
* fourteen urns of hypergeometric.py at the values of k it lists (the lists of the larger
* urns are copied from hypergeometric.json).
* The arguments are in another order. Zeff and R take the successes, the failures and the
* draws; Stata takes the size of the whole population first, m + n, then the successes in
* it, then the draws, and the value last: hypergeometricp(m + n, m, d, k).
* Stata has no upper tail of its own. The help page of dist.hypergeometric gives one minus
* the lower tail, which loses the digits of a small tail, and that is written under a key
* that says so. A second form keeps them: more than k successes among the draws is at most
* d - k - 1 failures, so the upper tail is the lower tail of the failures,
* hypergeometric(m + n, n, d, d - k - 1), and 0 at the largest k there can be. Zeff sums each
* tail from its own side, so its far tails stand beside the second form.
* The quantile has no Stata function, and a draw has no value to compare.
* CHECK: the domain of the two functions. Stata's manual is believed to give the population
* as 2 to 1e5, and the successes and the draws each as 1 to one less than the population.
* The four urns with no successes, no failures, no draws or every item drawn lie outside it
* and are written last; if their lines read NA the difference is one of domain, Zeff giving
* a probability of 1 at their one possible value. The larger populations of
* r/distributions.R, a million to a thousand million, lie outside it as well and are not
* written.
capture program drop zhyper
program define zhyper
    args m n d ks
    local population = `m' + `n'
    local last = min(`d', `m')
    local urn "successes: `m', failures: `n', draws: `d'"
    foreach k of local ks {
        zput "dist.hypergeometric" "grid" "pdf(`k'); `urn'" "hypergeometricp(`population', `m', `d', `k')"
        zput "dist.hypergeometric" "grid" "cdf(`k'); `urn'" "hypergeometric(`population', `m', `d', `k')"
        zput "dist.hypergeometric" "grid" "cdf(`k', upper: true) by one minus the lower tail; `urn'" "1 - hypergeometric(`population', `m', `d', `k')"
        if `k' == `last' {
            zput "dist.hypergeometric" "grid" "cdf(`k', upper: true) by the lower tail of the failures; `urn'" "0"
        }
        else {
            local failures_at_most = `d' - `k' - 1
            zput "dist.hypergeometric" "grid" "cdf(`k', upper: true) by the lower tail of the failures; `urn'" "hypergeometric(`population', `n', `d', `failures_at_most')"
        }
    }
end

* Every value of small urns.
zhyper 10 7 8 "1 2 3 4 5 6 7 8"
zhyper 5 5 3 "0 1 2 3"
zhyper 1 1 1 "0 1"
zhyper 3 2 4 "2 3"
* Rare successes and rare failures.
zhyper 50 950 100 "0 2 4 6 8 10 12 14 16 18 20 22 24 26 28 30 32 34 36 38 40 42 44 46 48 50"
zhyper 950 50 100 "50 52 54 56 58 60 62 64 66 68 70 72 74 76 78 80 82 84 86 88 90 92 94 96 98 100"
* A few thousand, from one end of the range to the other: the far values are of the order of
* 1e-200 and less.
zhyper 300 700 400 "0 8 15 22 30 38 45 52 60 68 75 82 90 98 105 112 120 128 135 142 150 158 165 172 180 188 195 202 210 218 225 232 240 248 255 262 270 278 285 292 300"
zhyper 1000 1000 1000 "0 25 50 75 100 125 150 175 200 225 250 275 300 325 350 375 400 425 450 475 500 525 550 575 600 625 650 675 700 725 750 775 800 825 850 875 900 925 950 975 1000"
zhyper 2500 1500 3000 "1500 1525 1550 1575 1600 1625 1650 1675 1700 1725 1750 1775 1800 1825 1850 1875 1900 1925 1950 1975 2000 2025 2050 2075 2100 2125 2150 2175 2200 2225 2250 2275 2300 2325 2350 2375 2400 2425 2450 2475 2500"
zhyper 40 3960 2000 "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40"
* The degenerate urns, which may lie outside Stata's domain.
zhyper 0 6 4 "0"
zhyper 6 0 4 "4"
zhyper 9 4 0 "0"
zhyper 9 4 13 "9"

zclose
