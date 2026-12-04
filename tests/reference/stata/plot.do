* Stata's commands for the statistical layers of the plot package, as numbers (Engine and
* Project Specification, section 13; release 0.10.0, step 46i): the histogram, the density
* and the box plot of a plot, on the four series of plot_layers.R, so that a line of
* out/plot.csv stands beside a value the engine is already held to; then qq_plot, whose
* quantiles are written, and coef_plot, scatter, line and bar, which are pictures with no
* number of their own. The catalogue pairs the functions of a frame histogram, density,
* boxplot and qq_plot with Stata's histogram, kdensity, graph box and qnorm; the layers of a
* plot of the same names compute what those functions draw, and it is their numbers that
* are written here.
*
* Not run: see README.md. A line beginning * CHECK: names something to verify when the
* script is first run. A stored number that Stata does not have under the name written here
* is written to the file as NA and stops nothing, so every NA of the first run is read
* against these lines.
* User-written commands needed: none are called. coefplot (ssc install coefplot) is the
* command the catalogue names for coef_plot; it draws a picture and is not run.
*
* Run from the root of the repository: stata -b do tests/reference/stata/plot.do

do tests/reference/stata/common.do
zopen "plot"

* The quantile of the variable x at the probability p as R computes it by default (type 7),
* left in the scalar zq. The data must hold x alone, sorted, with no missing value.
capture program drop zq7
program define zq7
    args p
    scalar zh = (_N - 1) * `p' + 1
    scalar zq = x[floor(zh)] + (zh - floor(zh)) * (x[ceil(zh)] - x[floor(zh)])
end

* The three layers of one series. The data must hold the variable x alone, with no missing
* value. What is computed from x before any command of Stata's is called: its count, range
* and standard deviation, its quartiles of R's kind, the bandwidth of R's bw.nrd0 (Silverman's
* rule, 0.9 times the smaller of the standard deviation and the interquartile range over
* 1.34, times n to the power -1/5), and the number of bins of each of R's three rules. These
* are the settings Zeff uses, given to Stata's commands so that the two compute one thing.
capture program drop zlayers
program define zlayers
    args dataset
    sort x
    quietly summarize x
    scalar zn = r(N)
    scalar zsd = r(sd)
    scalar zmin = r(min)
    scalar zmax = r(max)
    zq7 0.25
    scalar zq1 = zq
    zq7 0.75
    scalar zq3 = zq
    scalar zbw = 0.9 * min(zsd, (zq3 - zq1) / 1.34) * zn^(-1 / 5)
    scalar zk_sturges = ceil(ln(zn) / ln(2) + 1)
    scalar zk_scott = ceil((zmax - zmin) / (3.5 * zsd * zn^(-1 / 3)))
    scalar zk_fd = ceil((zmax - zmin) / (2 * (zq3 - zq1) * zn^(-1 / 3)))
    local lowest : display %21.17g zmin

    * The box plot, before the data are lengthened.
    quietly summarize x, detail
    scalar zp25 = r(p25)
    scalar zp50 = r(p50)
    scalar zp75 = r(p75)
    zput "boxplot of a frame" "`dataset'" "summarize, detail: lower quartile" "zp25"
    zput "boxplot of a frame" "`dataset'" "summarize, detail: median" "zp50"
    zput "boxplot of a frame" "`dataset'" "summarize, detail: upper quartile" "zp75"
    quietly summarize x if x >= zp25 - 1.5 * (zp75 - zp25)
    scalar zlow = r(min)
    zput "boxplot of a frame" "`dataset'" "lower adjacent value" "zlow"
    quietly summarize x if x <= zp75 + 1.5 * (zp75 - zp25)
    scalar zhigh = r(max)
    zput "boxplot of a frame" "`dataset'" "upper adjacent value" "zhigh"
    quietly count if x < zlow | x > zhigh
    zput "boxplot of a frame" "`dataset'" "values beyond the adjacent values" "r(N)"

    * The quantiles of qnorm: the value of rank i against the normal quantile at i / (n + 1).
    foreach rank in 1 2 3 {
        zput "qq_plot" "`dataset'" "value of rank `rank'" "x[`rank']"
        zput "qq_plot" "`dataset'" "standard normal quantile of qnorm at rank `rank', i / (n + 1)" "invnormal(`rank' / (zn + 1))"
    }
    zput "qq_plot" "`dataset'" "value of rank n" "x[zn]"
    zput "qq_plot" "`dataset'" "standard normal quantile of qnorm at rank n, i / (n + 1)" "invnormal(zn / (zn + 1))"

    * Room for the 74 places of the density and for the bins.
    if _N < 74 {
        set obs 74
    }

    * The histogram: the number of bins Stata takes when none is asked, then the counts under
    * the number of bins of each of R's rules, from the smallest value.
    twoway__histogram_gen x, frequency generate(zheight zmiddle)
    zput "histogram of a frame" "`dataset'" "bins where none is asked" "r(bin)"
    zput "histogram of a frame" "`dataset'" "width where no bins are asked" "r(width)"
    drop zheight zmiddle
    foreach rule in sturges scott fd {
        local bins = zk_`rule'
        twoway__histogram_gen x, bin(`bins') start(`lowest') frequency generate(zheight zmiddle)
        zput "histogram of a frame" "`dataset'" "`rule': bins" "r(bin)"
        zput "histogram of a frame" "`dataset'" "`rule': width" "r(width)"
        zput "histogram of a frame" "`dataset'" "`rule': start" "r(start)"
        forvalues bin = 1/`bins' {
            zput "histogram of a frame" "`dataset'" "`rule': count of bin `bin'" "zheight[`bin']"
            zput "histogram of a frame" "`dataset'" "`rule': middle of bin `bin'" "zmiddle[`bin']"
        }
        drop zheight zmiddle
    }

    * The density: Stata's own bandwidth, then the heights under R's bandwidth at every
    * seventh of R's 512 places, which run from three bandwidths below the smallest value to
    * three above the largest. The reach of each of Stata's kernels in bandwidths is set so
    * that its standard deviation is the bandwidth, as in R and in Zeff.
    kdensity x, nograph
    zput "density of a frame" "`dataset'" "bandwidth of kdensity where none is asked (Epanechnikov kernel)" "r(bwidth)"
    zput "density of a frame" "`dataset'" "bandwidth of the rule bw.nrd0 of R, written out" "zbw"
    generate double zat = zmin - 3 * zbw + (zmax - zmin + 6 * zbw) * 7 * (_n - 1) / 511 if _n <= 74
    scalar zreach_gaussian = 1
    scalar zreach_epanechnikov = 1
    scalar zreach_rectangle = sqrt(3)
    scalar zreach_triangle = sqrt(6)
    scalar zreach_biweight = sqrt(7)
    scalar zreach_cosine = 2 / sqrt(1 / 3 - 2 / _pi^2)
    foreach kernel in gaussian epanechnikov rectangle triangle biweight cosine {
        local given : display %21.17g zbw * zreach_`kernel'
        kdensity x, kernel(`kernel') bwidth(`given') at(zat) generate(zdensity) nograph
        zput "density of a frame" "`dataset'" "`kernel': bwidth given to kdensity" "r(bwidth)"
        forvalues j = 1/74 {
            local place = 1 + 7 * (`j' - 1)
            zput "density of a frame" "`dataset'" "`kernel': height at place `place'" "zdensity[`j']"
        }
        drop zdensity
    }
    zput "density of a frame" "`dataset'" "first place" "zat[1]"
    zput "density of a frame" "`dataset'" "last place" "zat[74]"
end

* == histogram of a frame == Stata: twoway__histogram_gen, the counts that histogram draws
* == density of a frame == Stata: kdensity with generate() and at()
* == boxplot of a frame == Stata: the quartiles of summarize, detail and the adjacent values of graph box
* == qq_plot == Stata: qnorm
* The four are computed together, series by series, by the program zlayers above; the notes
* on each follow.
*
* The histogram. Stata's helper twoway__histogram_gen leaves in two variables the heights
* and the middles of the bins that histogram draws; with frequency the heights are counts,
* Zeff's scale: count. Where no number of bins is asked Stata takes the smaller of the
* square root of N and 10 ln(N) / ln(10), where Zeff takes the rule of Freedman and
* Diaconis; that number is written, and is expected to differ from Zeff's. To compare the
* counts, the number of bins of each of R's rules (sturges, scott, fd), computed here as R
* computes it, is given with bin() and the smallest value with start(): the bins then run
* from the smallest value to the largest in equal widths, as Zeff's do. R's rule fd rounds
* the values to five significant digits before it takes their interquartile range, which
* changes nothing in these series; where the interquartile range is zero R looks further
* out, which is not written here and does not arise in them.
* CHECK: the name and the options of twoway__histogram_gen and its stored results r(bin),
* r(width) and r(start); how Stata rounds its own number of bins; and that a bin holds its
* left edge and not its right, the last holding both, as Zeff's do: a value that lies on an
* edge may otherwise be counted in the neighbouring bin.
*
* The density. kdensity with at() and generate() leaves the estimate at given places. Its
* default kernel is the Epanechnikov and its default bandwidth a rule of the form of
* Silverman's with the interquartile range over 1.349, where Zeff, like R, takes the
* Gaussian kernel and 1.34: Stata's own bandwidth is written for the record and is expected
* to differ. For the heights the bandwidth of R's rule is given with bwidth(). Stata's
* kernels gaussian and epanechnikov are scaled, as R's are, so that the bandwidth is the
* standard deviation of the kernel: its epanechnikov is zero beyond the square root of 5
* bandwidths, and it is the kernel epan2 that is zero beyond one. For Stata's rectangle,
* triangle and biweight the bandwidth is the reach, and for its cosine half the bandwidth
* is, so the bandwidth given is R's times the square root of 3, of 6 and of 7, and times
* 2 / sqrt(1/3 - 2/pi^2). R's names for the first two are rectangular and triangular.
* The heights are held in plot_layers.json as the mean of the kernel over the values, not
* as the heights R's density() returns from binned values.
* CHECK: that kdensity with at() computes that mean directly and not from binned values, so
* that the two are comparable to the precision of the arithmetic.
* CHECK: the formulas of Stata's rectangle, triangle, biweight and cosine kernels, written
* here from memory of its manual, on which the four factors rest; that generate() takes one
* new variable when at() is given; that bwidth() keeps every digit it is given.
*
* The box plot. Stata's graph box draws the quartiles as summarize, detail computes them,
* and whiskers to the adjacent values: the furthest values within 1.5 times the
* interquartile range of the quartiles. Zeff's box runs between Tukey's hinges, as R's
* boxplot.stats, with the same rule for the whiskers. Stata's quartile is the value at the
* next rank above N p where that is not a whole number and the mean of two values where it
* is; that is the hinge unless N is three more than a multiple of four, where the hinge is
* the mean of two values and Stata's quartile is one of them. Of the four series only the
* hours of wages_large, 1,139 values, has such a count.
* CHECK: that graph box takes its quartiles as summarize, detail does; graph box stores no
* number, so the adjacent values are written out here from the stored quartiles.
*
* The Q-Q plot. qnorm draws and stores nothing, so there is nothing numeric to compare but
* the quantiles it plots, which are written out: the value of rank i against the normal
* quantile at i / (n + 1), where Zeff, like R's qqnorm, takes (i - a) / (n + 1 - 2a) with a
* of 3/8 for ten values or fewer and 1/2 for more. The two differ a little at the two ends,
* which the first three ranks and the last show. qnorm also scales the quantile to the mean
* and the standard deviation of the variable; the standard normal quantile is written.

* The 200 values of the first series of plot_layers.R.
clear
set obs 200
generate double x = mod(_n * 37, 101) + mod(_n, 7) * 0.25
zlayers "series_200"

* The 57 values of its second series.
clear
set obs 57
generate double x = mod(_n * _n, 23) / 4 + _n / 100
zlayers "series_57"

* The wage of tests/datasets/wages_large.csv.
zdata "tests/datasets/wages_large.csv"
keep wage
rename wage x
drop if missing(x)
zlayers "wages_large_wage"

* The hours of the same file, which 61 rows lack.
zdata "tests/datasets/wages_large.csv"
keep hours
rename hours x
drop if missing(x)
zlayers "wages_large_hours"

* == coef_plot == Stata: coefplot (user-written)
* A picture only: coefplot draws the estimates of a fit with their intervals and stores no
* number of its own. The numbers it draws are those of r(table), which results.do writes
* under estimates. Nothing is run and nothing is written here.

* == scatter == Stata: twoway scatter
* A picture only, with nothing numeric to compare; nothing is run.

* == line == Stata: twoway line
* A picture only, with nothing numeric to compare; nothing is run.

* == bar == Stata: graph bar
* A picture only, with nothing numeric to compare; nothing is run.

zclose
