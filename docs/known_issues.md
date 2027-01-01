# Known issues

The limits and rough edges of the engine as released, kept current from the pre-release routine of
each release (testing handbook, section 2.4) and copied into the release notes. An entry names the
release that introduced it and, where one is planned, the release that removes it. A wrong result
is never listed here as accepted: it is fixed or the function is withdrawn.

## As of 0.11.0

- **A plot has at most 200 panels.** `facet`, and a shorthand's `by:`, refuse a plot that would be
  parted into more than 200 panels, by one variable, the combinations of several or a grid, with
  `NA` counted as a panel (Z0423, open decision #314). A figure of more is drawn as several plots,
  each of a part of the rows. Before, such a plot was drawn, taking minutes for thousands of
  panels. (Since 0.11.0.)
- **The incomplete beta function loses its small tail beside the mean at a minute parameter.** With
  a parameter below about 0.004, and x within a quarter of a count of the mean, the small tail is
  one minus the large one: 1.7e-12 at a parameter of 0.001, 2.7e-10 at 0.00001 and 2.8e-5 at 1e-10,
  against the 1e-12 of the class. `cdf(dist.beta(a: 1.1, b: 1e-10), 0.8)` gives 1.4769874e-10 where
  1.4769626e-10 is right. A beta distribution, a negative binomial (its `size`) or an F distribution
  with such a parameter meets it; at every parameter of 0.01 or more the function is within its
  class. A direct method is proposed for 0.12.0 (open decision #444). (Since 0.3.0; found at
  0.11.0.)
- **An exact fit by `ivreg` has no note and prints figures that are rounding.** `reg` notes a fit
  whose residual variance is rounding as essentially perfect and gives `NA` for the figures made
  of its residuals (open decision #375). `ivreg` does neither: a structural equation that fits
  exactly prints standard errors of 0.0000, t values near 1e15 and a log-likelihood made of the
  rounding, as `feols` of fixest 0.14.2 does. The same rule and note for `ivreg` and its first
  stages are proposed for 0.12.0 (open decision #445). (Since 0.8.0; found at 0.11.0.)
- **`quantile` under a type other than 7 can differ from R 4.6.0 where its place is a whole number
  but for rounding.** R allows for rounding in the place of a quantile under the eight types other
  than its default, and from its version 4.5.0 that allowance grows with the place. Zeff has the
  fixed allowance R had before, four rounding units of one, which does nothing from a place of
  about eight upward. Where a place such as 50 × 0.58 computes as 28.999999999999996, type 2 gives
  the 29th value here and the mean of the 29th and the 30th in R, and type 3 can differ by one
  value likewise. The types that interpolate (4, 5, 6, 8 and 9) differ in the last digit. In 69,600
  comparisons with R for each type (samples of 1 to 600 values, half of them with equal values, at
  58 probabilities), type 2 differed 59 times, type 3 16 times, type 4 31, type 5 9, type 6 35 and
  type 8 285, and types 1, 7 and 9 never. Type 9 does differ at probabilities that make its own
  place whole: at 47 of 4,005 such places in a second trial. R's own answer is not always the
  definition's, since it allows for rounding from below only: 85 × 3/17 computes as
  15.000000000000002, and R's type 1 then gives the 16th value where the 15th is meant. `bin` with
  `type:` cuts at these quantiles. The quantile under `weights:` compares exactly, with no
  allowance. Type 7, the default, is R's to the bit. One rule for the eight types is proposed for
  0.12.0 (open decision #446). (Since 0.2.0; found at 0.11.0.)
- **An estimator written as a project function is told its outcome twice.** Handed
  `union ~ educ + exper`, a function can fit the same terms on a working outcome with
  `with_outcome`, and cannot read which variable the outcome is, so its caller names it beside
  the formula: `wages.logit_fit(union ~ educ + exper, y: union)`. `f.outcome()` is proposed for
  0.12.0 (open decision #441). (Since 0.11.0.)
- **`anova` under `type: 3` does not warn of a Bool in an interaction, nor of a labelled code of
  three or more values.** A variable with value labels and two values that enters a type 3
  interaction as a number is warned of from this release (W0513). A Bool, which enters as 1 and
  0, is not: in `productivity ~ region * trained` the F of `region` is then the test among the
  untrained alone. A labelled code of three or more values enters as one slope under every type,
  which the column of degrees of freedom shows. Each table is that of the model as written.
  `category(to(trained, Str))` and `category(band)` give the tables of the groups. The warning
  for both is proposed for 0.12.0 (open decision #447). (Since 0.7.0; found at 0.11.0.)
- **`describe([wage, hours])` groups by the two variables and does not describe them.**
  `describe` has one argument beside the frame, `by:`, and a list written without a name is
  given to it, where `summary([wage, hours])` summarises the two. On the shipped wages it prints
  some 200,000 lines. `select([wage, hours]).describe()` describes the two. From 0.12.0
  `describe` takes the variables first, as `summary` does (open decision #436, decided by the
  owner). (Since 0.1.0; found at 0.11.0.)
- **`suggest_kinds` reads a code of two values other than 0 and 1, and a short scale, as
  measurements.** It suggests yes / no for the values 0 and 1 alone. Two groups coded 1 and 2,
  as `group` of `sleep` read from its CSV file, an item answered 1 to 5, and a number of a site
  come out as measurements. It suggests and never applies, so nothing changes unseen. Two whole
  values as a code of two groups come at 0.12.0 (open decision #438, decided by the owner).
  (Since 0.11.0.)
- **The two groups of the dataset `sleep` carry Student's headings, which are mistaken.** The
  groups are labelled `dextro-hyoscyamine` and `laevo-hyoscyamine`, as Student printed them in
  1908. Senn and Richardson (1994) show that the two columns are laevo-hyoscyamine and
  laevo-hyoscine. The figures are right, and the page of the dataset says so from this release.
  What the labels should be is open (open decision #434, deadline 0.15.0). (Since 0.2.0; found
  at 0.11.0.)
- **What the new readers and writers do not take.** Each refuses by name what it cannot read
  whole, and none reads a part of a file as the whole. `import` refuses a Parquet file that is
  encrypted or packed with LZO, a workbook protected by a password, a Stata file of version 120 or
  121, a column of an Arrow type Zeff has no type for (Z0613), a file packed twice, and a zip
  archive packed by another method than deflate. Of a Stata file its notes, its sort order and its
  time stamp are not read, and a note says so. A file is unpacked up to a fifth of the memory
  budget, or 4.3 GB without one. `save` writes CSV, TSV, Parquet, Arrow, Stata and Excel files;
  OpenDocument, JSON and fixed-width files are read and not written. A Parquet file is written
  packed with gzip, since no packer of zstd in Rust did better (open decision #406). SPSS and SAS
  files come at 0.12.0. (Since 0.11.0; by design and by the build order.)
- **A date of a workbook that is no day of the calendar is read as `NA`, where R reads a date.**
  A cell shown as a date whose number is below zero, or past 31 December 9999, the last day of
  the calendar of the language, is read as `NA`, with a note that counts such cells, as Excel
  shows such a cell as no date. R's `readxl` reads a moment past the year 9999. One cell of the
  reference workbooks differs from R for this reason, and the test lists it (open decision #453).
  (Since 0.11.0; by decision.)
- **In a browser the large readers come apart from the engine.** The readers of Parquet files, of
  Arrow files packed with zstd and of workbooks are a second file of the same build, fetched the
  first time such a file is put into a project, and a script that imports one before they have
  arrived is told so (Z0723). The writers of Parquet and Excel files are in that file too. The
  full help pages and the sample datasets are files of the same build as well, fetched after the
  start, and a script that asks for a dataset before it has arrived is told so (Z0721). On a
  computer nothing is fetched. (Since 0.11.0; by design, for the size of what a browser loads,
  risk R4.)
- **The readers are held to R and Python, not to the programs that own the formats.** Excel and
  OpenDocument workbooks are held to `readxl`, `writexl`, `openxlsx` and `readODS`, Parquet and
  Arrow files to R's `arrow` and to `pyarrow`, Stata files to `haven` and `foreign`, JSON to
  `jsonlite`. No file written by Excel itself or by Stata itself stands in the reference library:
  neither program is where the references are made. The value labels of Stata files of versions
  102 to 105 are read by the format's own description, since no program at hand writes them.
  (Since 0.11.0.)

## As of 0.10.0

- **Causal graphs are held to their definitions, not to another program.** dagitty, the R package
  the catalogue names beside them, is not installed where the references are made, and no file of
  its making stands behind a test. `implied_independencies`, `adjustment_sets` and `instruments` are
  held to the definitions of d-separation and of the adjustment criterion by a second algorithm, on
  every graph of up to five nodes (29,854 graphs; 637,812 questions of adjustment), and `check` and
  `exclusion_check` to textbook graphs worked by hand; of all of it only the partial correlations of
  `implied_independencies(data:)` are compared with R. No page claims agreement with dagitty, and
  three answers are known to differ from its own by decision: `implied_independencies` gives one
  statement for each pair that can be separated, with one smallest set, where dagitty's basis set is
  another list (open decision #246); `instruments` takes an instrument for the total effect, which
  is what `ivreg` estimates, so that its list can differ where the exposure acts through a mediator
  (#250); and `exclusion_check` fails a regressor that is an effect of the exposure, a condition
  added to the exclusion restriction (#249). An undirected edge, `a -- b`, is for drawing only, and
  the functions that cannot answer in its presence refuse (Z0401). A latent variable is in no
  statement and in no set. A search is cut off, with a note, after two million questions or sets
  (200,000 for one variable of `instruments`; 256 paths or 500,000 steps in `check`), which no graph
  of the tests reaches. `check` warns and never refuses a fit; for an `ivreg` fit whose exposure is
  instrumented it does not hold the back-door paths against the regressors. (Since 0.10.0.)
- **`implied_independencies(data:)` tests numbers, and a category of two levels as its 0 and 1.** A
  category of more than two levels, a text and a date are not tested, and their lines say so; a
  variable stored as whole numbers that is in truth a label (a site numbered 1 to 12) is tested as a
  number. Each statement is tested by a partial correlation, with a t test and Fisher's interval,
  and the p-values are adjusted by Holm's method unless another is asked for (open decision #251).
  No arrow is proposed for a statement the data contradict. (Since 0.10.0.)
- **The drawing of a graph is a layered one, and plain.** There are no cycles, no routing at right
  angles, no groups and no ports (1.2). The label of an edge is written on the middle of its line
  and the layout makes no room for it. Every order of the layers is tried for a small graph alone;
  on the largest of dagitty's examples the order found has 12 crossings where a long
  search finds 10, and no
  case crosses more often than Graphviz's `dot`, a comparison that runs in the continuous
  integration alone (Graphviz is not on the owner's machine). A chain may step sideways where a node
  has three effects or more on the next layer. A common cause of two nodes that stand close, as in
  `x -> y` with `x <-> y`, is a short bracket between them whose two heads take most of it;
  `spacing:` widens the gap. `layout:` and `at:` must place every node, and `same_rank:` is refused
  beside them. A diagram is never set below 8 points nor enlarged: one too large for its page is
  refused with the size it needs. Ties in the layout are broken by the names of the nodes. (Since
  0.10.0.)
- **`reliability` gives Cronbach's alpha, and no other coefficient yet.** Omega is of 1.12. A row
  with a missing item is left out and counted, where `psych::alpha` uses each pair of items over the
  rows that have both. An item that runs against the scale is named in a warning (W0213) and is not
  reversed for the caller, as Stata's `alpha` would reverse it; an item the caller names in
  `reverse:` is taken as its negative, as Stata takes it, and not by the smallest and largest
  answer seen, as `psych::reverse.code` does, which changes no figure of the table. With two items the alpha without one of them is `NA`. (Since 0.10.0.)
- **`mcnemar_test` has no one-sided form**, as neither R's nor Stata's has. Where no pair differs,
  the chi-squared form is refused (R gives `NaN`) and the exact form gives p = 1. A variable of more
  than two values is refused; the test of symmetry of a larger table is not given. (Since 0.10.0.)
- **`dist.hypergeometric` differs from R's `qhyper` for large populations, where `qhyper` is
  wrong**, and differently wrong on two machines: its reference quantiles are made from R's
  `phyper`. A draw from a very large population costs thousands of terms and is slow, and draws do
  not follow R's stream. Beyond 2^53 a count is not an exact number; the tests go to a population of
  1e9. `dist.weibull` at a very large shape and `dist.logistic` in the far lower tail give the value
  where R gives `NaN` or loses it; each page says where. (Since 0.10.0.)
- **The plots of a fit draw what the engine has, and refuse the rest.** `residual_plot` draws one
  kind of residual in every panel of a `glm` fit, where R's `plot` mixes Pearson and deviance
  residuals, and draws no smooth curve through the points (there is no `loess` yet). A fit by
  `ivreg` is refused. A fit with several effects in `fe:` holds no leverage, so the Q–Q plot, the
  scale–location plot and the three panels together are refused (Z0304; lifted at 1.1). Binned
  residuals may have fewer bins than asked. `coef_plot` of several fits refuses fits of different
  outcomes or on different scales, and `exponentiate: true` where a coefficient is no logarithm of a
  ratio; with a very wide interval it is refused in words about columns the reader never made
  (#374). `curve` gives no interval for the area under the ROC curve under sampling weights, and its
  average precision is by steps. `calibration` refuses sampling weights, gives no test where ties leave fewer than
  three groups, and its groups are those of R's `ResourceSelection`, not Stata's. (Since 0.10.0.)
- **The footer of `report` compares a column with the one before it, and no other.** Ordinary least
  squares beside instrumental variables gets no line; a column of marginal effects is left out of
  the comparison both ways; and the line on rows counts rows, so that a fit with frequency weights
  is counted by its rows while its `N` shows the weighted count. Exported to LaTeX the notes are
  sentences; in Word and Typst they keep their codes and backticks (open decisions #188, #297 and
  #335). (Since 0.10.0.)
- **`cite` gives what the help pages held, and no more.** No reference carries a DOI yet.
  `cite(m)` reads `m` as the name of a function and is refused:
  a fit is cited by `m.cite()`. Only `reg` ties a cited work to the option that uses it. Zeff's own
  reference has no DOI until its archive is linked.
  `export` writes `.bib` and `.ris` from a table of `cite` alone, and named values to a `.typ` file
  alone, a number at seven significant digits (six until 0.11.0). (Since 0.10.0. At 0.11.0 the 92
  works that named authors by family name alone were given their initials, and the command
  `zeff cite` came: see "Resolved at 0.11.0".)
- **The theme `screen` is new, and three things of its design are not drawn.** Lines have no round
  ends or joins, the whiskers of a box no caps, and the point of a coefficient is not larger than
  another (open decision #364). Its dark form is `screen`'s alone: `mode: dark` with `journal`,
  `minimal` or `slide` is refused. A figure is put on the pixels of a screen except in polar
  coordinates, and its text and points are not moved. Exported as PNG it is written at 300 dots to
  the inch, as the themes of print are. A causal graph under `screen` takes the ground and the inks
  and keeps its own colours of nodes (#365). An upright bar too short for a pixel shows as a fringe
  at the baseline (#374). (Since 0.10.0.)
- **Frequency weights that stand for very many rows are refused in three places.** A total above
  2^53 (9,007,199,254,740,992), the largest count that is exact, is refused by every function that
  takes weights. `wilcoxon_test` and `kruskal_test` write every row out and refuse weights that
  stand for more than ten million rows, naming `t_test` and `anova`; Fisher's test of a 2 × 2 table
  refuses beyond a million tables. The bound of the rank tests is lifted at 0.13.0, with ranks taken
  from the counts (open decision #318; planned for 0.11.0 and moved by the owner on 13 December
  2026). (Since 0.10.0; before it, see "Resolved at 0.10.0".)
- **`glm` on a nearly singular design is held to a thousandth.** Where the estimates cancel in a
  design with a condition number near 7e10, they agree with the exact answer to 7.2e-5 at worst,
  wider than the 1e-4 of their class allows for; R meets the design no better. The validation record
  shows it as a stated limit. (Since 0.9.0; measured at 0.10.0.)
- **No Stata output stands behind any page, and some R packages were not run.** Eleven Stata
  scripts, one for each package that has a Stata command, are in `tests/reference/stata/`, written
  from Stata's documentation and never run: there is no Stata where the references are made. The
  validation report says so: the catalogue names a Stata command for 132 functions, and for 119 a
  script is written; 73 lines of the scripts are marked as to be checked at their first run. Four
  sentences of Zeff's own pages about Stata are doubted and not verified: how `round` treats a
  negative tie, `mod` with a negative divisor, `egen std()` under `by`, and whether `xtset` refuses
  a missing time. Of R, the report lists 22 packages that the catalogue names and that were not the
  program run: `select` and its kin are held to base R and not to dplyr, dates not to lubridate, the
  graphs not to dagitty, and so on; `pROC` and `rstatix` are checked where they are installed, which
  is the continuous integration. The functions are measured against their references on macOS ARM64
  and Linux x86-64; Linux ARM64 and the browser build are held identical to those by the conformance
  cases. (Since 0.10.0, when the record was first made; open decision #154.)
- **Wordings and layouts noted at this release and left.** Thirteen that the readers of the eleven
  samples questioned (open decision #369: the row `AIC` of `report`, a weighted column that nothing
  marks, a negative number of a LaTeX table set in text mode, a median written to CSV as
  `19.549999999999997`, and nine more), and twenty-six small ones met while the validation record
  was built and the untested places were read (#374: `gamma(-Inf)` gives `NA` without a word,
  `to(Inf, Int)` says that Inf has a fraction, a frame without a name is called "the frame" in
  messages, `n_distinct` counts `NA` as a value, and the like). A standard error printed as
  `(0.000)` and an interval that seems to touch nought (#319), the width of East Asian text in a
  table (#334), six messages of `import` (#326) and the ties of `round` (#338) stay as they are.
  None is a wrong figure. Each was planned for 0.11.0. Done there: the standard error and the limit
  never printed as zeros (#319), the messages of `import` (#326) and the page of `round`, which
  keeps its rule and names C and Python as its model (#338, #418). Moved to 0.12.0 by the owner on
  13 December 2026: the thirteen wordings of the samples' readers (#369), the twenty-six small ones
  (#374) and the width of East Asian text (#334, items 4 to 7). (Since 0.10.0 and before.)
- **Four things of the language and its help.** A block whose value begins with a minus sign, `{
  -1.0 }`, is refused (Z0305; open decision #273, for 0.11.0). `y ~ .` builds no formula of every
  other variable (#292). `facet(by: wage)` on a variable of many values draws a panel for each and
  can run for minutes; a refusal above 200 panels is proposed for 0.11.0 (#314). And hover and F1 in
  an editor do not use the chooser that `zeff help` prints for a name of two functions (#215).
  (Since 0.10.0 and before. At 0.11.0 the first and the third were done: a value that begins with
  a minus sign is read directly after its `{`, and a plot of more than 200 panels is refused
  (Z0423). `y ~ .` moved to 0.13.0.)

## As of 0.9.0

- **`glm` fits a binary outcome, and nothing else yet.** `family: binomial` with the logit or the
  probit link is the whole of it at this release: the other families of the catalogue (Poisson,
  negative binomial, gamma) and fixed effects absorbed by `fe:` are of a later release, and
  `fe:` on `glm` is refused until then (Z0304); a category among the regressors does the same
  for a few groups. Analytic weights are refused, since the variance of a 0 or 1 is fixed by its
  mean. The intervals of the coefficients are Wald's, estimate plus and minus a normal quantile
  of its standard error, as R's `confint.default` and Stata give; R's `confint` of a `glm` fit
  gives profile-likelihood intervals, which differ a little in small samples. Odds ratios,
  `summary(exponentiate: true)`, are for the logit link, where a coefficient is the logarithm
  of one. (Since 0.9.0.)
- **`margins` gives effects and predictions, each with its own interval, and does not compare
  them.** The rows of one table, the effect at several held values or the predictions of
  several groups, are separate statements; a test of one against another, a contrast or a
  second difference, is not given. A prediction from a fit with absorbed fixed effects needs
  the level of each effect and is refused (Z0401); the effects of its variables are given.
  Standard errors are by the delta method from the fit's own variance. (Since 0.9.0.)
- **`curve` draws the ROC curve alone.** `type: roc` is its one type; the precision and recall
  curve and the calibration of a binary fit are proposed for 0.10.0 (open decision #218).
  Mended at 0.10.0, with `curve(type: pr)` and `calibration`; see "Resolved at 0.10.0". (Since
  0.9.0.)
- **61 help pages are not yet of the quality of the rest.** The pages of `core`, `text`, `time`,
  `data`, `datasets`, `dist` and `stats`, and of the functions new at 0.8.0 and 0.9.0, carry
  what release 0.8.0 asks of a page: the commonest forms first, missing values under their own
  heading, a caption on every example, a common mistake with its real message, and the
  equivalents in R and Stata. The pages of `results` (23), `regress` (7) and `plot` (31) follow
  at 0.10.0. The Stata column of the revised pages was written from Stata's documented
  behaviour and has not been run in Stata; where a Stata command could not be named with
  certainty the page says "none of its own" and no more. Revised at 0.10.0, all 61; see
  "Resolved at 0.10.0", and for the Stata column "As of 0.10.0". (Since 0.8.0, when 145 pages
  were listed; open decision #103.)
- **NIST's Filip problem is not solved: the tenth power is dropped as collinear.** The problem
  fits a polynomial of degree ten in one variable, the hardest of NIST's linear-regression
  problems. The collinearity rule of the Language Reference (section 7.2: a pivot below 1e-7
  of its column's norm) drops `x^10`, with a note and the warning of near-singular regressors,
  so the certified values are not reproduced (a log relative error of 0). R's `lm` drops the
  same term at its default tolerance, which is the same number, and reaches 7 digits when the
  tolerance is lowered to 1e-10; Zeff has no such option (open decision #214). Every other
  linear-regression problem of NIST is solved to within 0.3 of a digit of what R reaches,
  but Longley (11.7 digits against R's 13.0). (Since 0.4.0; found at
  0.9.0.)
- **On NIST's three hardest problems of analysis of variance, F agrees to 4.2 to 4.4 digits,
  which is all their stored values allow.** The values of SmLs07, SmLs08 and SmLs09 have
  thirteen constant leading digits (1000000000000.4 and its neighbours), so a number as a
  computer stores it keeps three or four digits of the part that varies: exact arithmetic on
  the stored numbers gives F to 4.2 to 4.4 digits and no more, below the 1e-6 the class of
  `anova` asks. Until 0.10.0 `anova` formed its sum of squares between the groups from the
  group means as stored and lost one digit more (3.2 to 3.3; R's `oneway.test` gives 3.3);
  from step 33 of 0.10.0 the means are taken about a constant and the limit of the data is
  reached. Data that vary in their leading digits are not affected. (Since 0.7.0; found at
  0.9.0; one digit recovered at 0.10.0.)
- **On NIST's Wampler5 problem three coefficients agree to 5.8 to 6.2 digits, at the edge of
  the class.** The class of `reg` asks for 1e-6 relative. The certified coefficients are 1 and
  their certified standard deviations are up to 2.4e7, so the difference is 7e-14 of a standard
  error; the standard errors themselves agree to 13 digits, and R's `lm` reaches the same 5.8.
  The digits are what sixteen-digit arithmetic leaves on that design. (Since 0.4.0; found at
  0.9.0.)
- **The exact rank-sum test is slow on samples with a few ties near fifty values a group.** With
  ties, `wilcoxon_test(y, group: g)` searches its exact interval shift by shift and counts the
  distribution of the tied ranks at each. Where most values are tied, as with scores on a short
  scale, the same shifts repeat and are counted once (since 0.9.0: two groups of 38 and 36
  scores take a quarter of a second in the released build). Where few are
  tied, as with measurements rounded to a decimal, nearly every shift is its own: two groups of
  40 take about five seconds in the released build on a recent laptop (twelve in R 4.6.0, which
  searches in the same way), and more as the groups near 50. The figures are right.
  `exact: false` gives the normal approximation at once, and from 50 values in either group
  the approximation is the default. (Since 0.7.0.)
- **Three small things met at this release are not yet mended.** `mean(x, na.rm: true)`, a habit
  from R, is answered with a message about an interaction in a formula (Z0306), which does not
  say what the reader needs: that missing values are skipped without asking, with a warning
  that counts them. `mad(x, constant: -1)` takes a negative constant and gives a negative
  spread, as R does, where a constant that is not above zero should be refused. And a message
  raised inside a built-in written in Zeff may still name an inner function (see the entry of
  0.5.0; mended at 0.10.0, step 33). None gives a wrong number for a call that makes sense. (Since 0.5.0 and 0.7.0; noted
  at 0.9.0.)
- **`compare` knows the same rows by the outcome.** Two fits are taken to be on the same rows
  when they used the same places of frames of one size, hold the same outcome in every one of
  those rows, and have the same weights. Two frames that agree in the outcome and differ in
  the values of a regressor are not told apart: a fit keeps no copy of its regressors. A pair
  fitted to one frame, or to a frame and a copy of it with variables added, is what the rule
  is for. (Since 0.9.0; before it the rule was weaker still, see "Resolved at 0.9.0".)
- **`margins` takes a slope through a term that jumps as if it were smooth.** A term that the
  engine cannot differentiate by rule (`floor`, `round`, `min`, `max`, a logarithm to a base) is
  differenced: the term a small step above each row less the term a small step below, over the
  two steps. The lines under the table say so, and that the slope is right where the term is
  smooth. Where the data sit on the jumps it is not: after `reg(wage ~ educ + floor(exper / 10))`
  on the shipped wages of 2019, whose `exper` is in whole years, `margins(exper)` prints a slope
  of 908.67 with an interval, the jump of the rows at 10, 20, 30 and 40 years divided by a step
  of 0.0002. At a corner (`min(exper, 20)` at 20) the difference gives half the slope, which is
  the usual convention and agrees with R. Mended at 0.10.0, step 29: a warning (W1009)
  now tells the two cases apart (open decision #227); see "Resolved at 0.10.0". (Since 0.9.0.)
- **The separation check gives no answer on one kind of large, exactly balanced design.** Before
  a fit, `glm` decides by a linear program whether the outcomes are separated. Where every
  column of the design has the same sum over the rows of outcome 1 as over the rows of outcome
  0, each step of that program is a step in place, and with forty columns and more of unrelated
  numbers it can end without a verdict (found by a test written at this release: a design of
  drawn numbers in which each row is met once with each outcome). The fit then goes ahead as if
  unchecked, and nothing wrong is printed: such outcomes overlap. A separated design on which
  the check gave no answer would be met by the fit's own warnings, of fitted probabilities
  numerically 0 or 1 or of a fit that did not converge, in place of Z0803. With matched pairs
  and a dummy for each pair, the design in which such balance is met in practice, the check
  answers at 200 pairs. Mended at 0.10.0, step 28 (open decision #226); see "Resolved at
  0.10.0". (Since 0.9.0.)
- **No reader outside the project has read Zeff's scripts yet.** The testing handbook asks, from
  0.8.0, that short scripts be given to students and referees who have not written Zeff and that
  what they misread be corrected (section 2.4, item 4). The test was not run at 0.8.0, by the
  owner's decision of 20 November 2026, nor at 0.9.0 or 0.10.0: on 26 November 2026 he moved it to
  0.11.0
  (open decision #230), where its sheet is brought to that release, with the functions of
  0.9.0 to 0.11.0, and run with readers he chooses on an alpha of Zemp Lite that carries a
  newer engine, so that every script's output can be seen. The sheet of ten scripts and its
  key are ready. Until it is run, that a script reads as it computes is the project's own
  judgement. It was not run at 0.11.0 either: on 13 December 2026, at the opening of that release,
  the owner moved it to 0.14.0 (open decision #230). (Since 0.8.0; to be run at 0.14.0.)

## As of 0.8.0

- **`ivreg` is two-stage least squares, with the standard errors of `reg`.** Limited-information
  maximum likelihood and the generalised method of moments are after 1.0. The standard errors
  divide by N − k and use the t table, as R's `ivreg`, fixest and Stata's `ivregress 2sls,
  small` do; Stata's default, which divides by N and uses the normal table, gives slightly
  smaller ones (open decision #150). `influence` and `vif` take a fit of `reg` only. (Since
  0.8.0.)
- **The Anderson–Rubin confidence set is for one instrumented regressor.** With several,
  `ar_test` gives the joint test that all their coefficients are zero and no set. Under
  clustered errors the test needs more clusters than instruments outside the equation, and so
  do the F of the first stage and the Kleibergen–Paap F, which print as "not available" below
  that: a clustered variance has no higher rank than the clusters less one. (Since 0.8.0.)
- **A first stage that fits exactly prints an F of twenty-one digits.** An instrumented
  regressor that is an exact combination of the instruments has no residual in its first
  stage; its F is infinite, and what prints is the rounding of a division by nearly nothing.
  The estimates are those of least squares and are right. R warns of an "essentially perfect
  fit" in the same place; Zeff does so for `reg` and not yet for a first stage. (Since 0.8.0.)
- **`export` writes Typst, and the engine sets no PDF from it.** A `.typ` file is set by a Typst
  the user has installed; the library is not inside the engine, for its size and for the
  licences of some of its hyphenation patterns (open decisions #73 and #172). In the LaTeX
  form the notes of a test's result are rows across the table and widen its last column when
  they are long, which the Typst form no longer does; and a table exported without a title
  writes an empty comment line as its second line. (Since 0.8.0; the LaTeX form since 0.4.0.)
- **A probability below the smallest double has few digits, and a truncation far in a tail
  shows it.** A double holds a number below 2.2e-308 with fewer digits and nothing below
  4.9e-324, so `dist.normal().cdf(-38.4)` is 6.4e-323 to two digits, in Zeff as in R. Inside a
  truncation that lies wholly that far out the same loss appears in probabilities of ordinary
  size: for `dist.truncated(dist.normal(), upper: -37)` the distribution function is right to
  nine digits down to −37.8, 5 per cent off at −38.4 and 0 from −38.5 (R on the log scale:
  1.15e-23 at −38.4), and `quantile(1e-300)` is −38.49 where −52.44 is right; an exponential
  cut at 700 mean lifetimes behaves the same beyond 740. Nearer than 37 standard deviations
  nothing is lost. A quantile asked at such a probability has the same loss: at 5e-320, which is
  1,012 of the smallest steps a double can take, `quantile` of the normal, gamma, chi-squared,
  beta and F distributions differs from R's by one to nine parts in 1e8 (for the gamma, worked
  exactly, R is right to its last digit), and at 1e-310, which still holds thirteen digits, the
  two agree to all of them. A log scale for the tails, as R's `log.p`, is open decision #173.
  (Since 0.3.0 for the distributions; seen in a truncation at 0.8.0 and in a quantile at 0.10.0.)
- **`dist.truncated` refuses equal bounds.** A count distribution cannot be cut to one number by
  writing it twice, `lower: 2, upper: 2`; `lower: 2, upper: 2.5` does it, since a truncated
  count distribution keeps the whole numbers of its interval. (Since 0.3.0.)
- **A warning is said once for a statement, not once for a script.** The same observation
  driving three fits made in one statement is one warning with a count (W1006, since 0.8.0);
  three fits on three lines are three warnings. The passes of a loop are counted as one since
  0.9.0 (see "Resolved at 0.9.0"). (Since 0.8.0 for the count; before it, every repetition.)

## As of 0.7.0

- **In a script, a loop variable does not stand for a term of a fit.** `for v in vars(educ) {
  m.coef(v) }` asks for a term called `v` and stops with Z0414 listing the terms;
  `coef(name_of(v))` reads the term the variable names. Inside a function the parameters and
  bindings of the function are the terms they hold, since 0.8.0 (open decision #147). An
  error, never another number. (Since 0.4.0; found at 0.7.0.)
- **A function written on the spot is taken only where a function is expected**, as in
  `map(xs, fn(x) x * 2)`: its body is one expression, and `let f = fn(x) ...` is refused
  (Z0205); a function with a name is written with `fn name(...)`. `filter` refuses an `NA` from
  its function, and `map`, `filter` and `reduce` a list that holds a failed item. (Since 0.7.0;
  functions bound to a name after 1.0.)
- **The tests take one variable at a time and no sampling weights.** `each(...)`, for the same
  test over several variables, is not built: a loop over `vars(...)` does it, as the `tests`
  sample shows. Sampling weights are refused by every test (Z0411), since a design weight gives
  no distribution for a p-value; frequency weights are taken, analytic weights by some. Under
  analytic weights the one-way and the factorial forms of `anova` scale the weights differently
  and can differ on the same data. (Since 0.7.0.)
- **Some tests stop at a size.** `shapiro_test` is refused above 5,000 values (Z0421), as in R.
  `fisher_test` on a table larger than 2 × 2 gives the p-value alone, no odds ratio and no
  one-sided form (Z0420), and is refused when its enumeration would pass a million tables,
  where R's network algorithm reaches further; `chi2_test` is the way then. `ks_test` is exact
  below 100 values without ties and asymptotic otherwise, and estimates the parameters for the
  normal family alone (Z0422). `wilcoxon_test` is exact below 50 in each group. Hommel's
  adjustment in `p_adjust` takes time quadratic in the number of p-values (20,000 in 0.3 s,
  100,000 in 6.5 s). (Since 0.7.0.)
- **An effect size has no exact interval.** Eta, omega and epsilon squared of `anova` have none,
  and the interval of Hedges' g in `t_test` is the large-sample one: the exact intervals need
  the noncentral t and F distributions, which `dist` does not have. (Since 0.7.0; open decisions
  #93 and #288.)
- **`posthoc` compares the means of an `anova` by ten methods and no other.** Games and
  Howell's, Dunnett's, Student, Newman and Keuls's and Duncan's are not built (open decision
  #85 for the first). The step-wise methods (`holm`, `hochberg`, `hommel`, `bh`, `by`) have no
  intervals, and `level:` written with one of them changes nothing (note W0401). `ci(level:)`
  on the result at another level than the result's is refused: ask `posthoc(level:)`. A
  comparison is the first group less the second, where R's `TukeyHSD` and Stata's `pwcompare`
  print the second less the first, and it is read by name in that order alone. No table of the
  marginal means is printed; that belongs with `margins`. (Since 0.7.0.)
- **`anova(effect: omega_f)` rests on Stata's documented formula, not on a run of Stata.** The
  figure is held to the formula written out in R; no Stata output is in the reference library.
  (Since 0.7.0; open decision #101.)
- **`dist.tukey` is slow.** A value of the studentized range's distribution takes about 5 ms (35
  ms on one or two degrees of freedom) and a quantile about a tenth of a second, since each is
  computed to the accuracy class of the distributions (1e-12), which R's `ptukey` does not
  reach; `draw` from it is slow for many values. (Since 0.7.0.)
- **`tabulate` takes one or two variables and no weights.** (Since 0.7.0; weights with open
  decision #53, at 1.1.)
- **Text functions use the simple forms of Unicode.** `upper` and `lower` map one character to
  one (`ß` stays as it is), `ignore_case:` folds case in the same way, and a pattern has no
  back-reference and no look-around (Z0419). `replace` writes its replacement as plain text, with
  no reference to a group. `split` takes one text and not a column, and keeps a last empty
  piece, which R drops. (Since 0.7.0.)
- **A figure's text is set in two faces and no other**, upright only: Atkinson Hyperlegible
  Next for labels and titles, and JetBrains Mono for the characters it lacks (IBM Plex until
  0.9.0, so a figure exported again from 0.10.0 has other letters and its text sits up to a few
  points elsewhere). There is no italic, no ligature and no shaping of scripts that need it.
  The label face has four letters of the Greek alphabet (Δ, Ω, μ, π), no arrow and no
  Cyrillic: such a character is taken from JetBrains Mono, so a Greek letter in a label is a
  little wider and squarer than the words around it. A mark written after a letter (the bar
  of x̄, the hat of β̂) is drawn on the letter, and a second mark on the first; a letter
  whose mark the label face cannot place (μ̂, π̂) is taken with its mark from JetBrains Mono,
  and the dot of an i or a j stays under a mark for which Unicode has no joined letter. A
  character neither face has (Chinese, an emoji, a subscript letter such as ₙ or ᵢ, though
  the subscript digits are there) is drawn as an empty box; the note that names it is made with
  the drawing and is not yet shown to the reader (open decision #374). (Since 0.7.0; the two faces
  since 0.10.0, open
  decisions #222 and #234; italic by open decision #119, after 1.0. Wider coverage, by the fonts
  of other scripts fetched on first use that section 7.6 of the Language Reference names, was
  expected here at 0.11.0 and is not built: it comes with `fetch`, at 1.1, open decision #455.)
- **A figure file is plain.** SVG: the text is drawn as outlines, so a dense figure is large
  (0.85 to 3 MB for 18,201 points) and has no title or description for a screen reader. PDF:
  version 1.4, one page, each face embedded whole (a small figure is about 35 kB; 91 kB until 0.9.0), no tagging.
  PNG: a white page at 300 dots to the inch, with no option for another. A page too small for
  its labels is refused and never set smaller; no text is below 8 points. (Since 0.7.0;
  accessible files at 1.2.)
- **Only the two axes take an expression.** `x:` and `y:` may be `log(wage)` or a `case`; the
  other mappings (`color:`, `fill:`, `size:`, `shape:`, `group:`, `label:`) take a variable or
  a constant, and a variable computed with `add` first. The same holds wherever a frame method
  names a variable: `mean(wage * 2)` is refused (Z0401). A reducer, a project function and
  `if` are not taken in a mapping. (Since 0.7.0.)
- **A plot has eight colours and eight shapes for categories**, which repeat from the ninth
  with a note; a colour scale of dates is refused; every level of a category that has no row
  is left out of the legend (an argument of `scale` to keep them is not built before 1.0, open
  decision #109). (Since 0.7.0.)
- **Some marks and scales refuse one another.** Bars and areas are refused on a logarithmic
  axis, and a value at or below zero there is an error that names the rows; `area` and `ribbon`
  are refused on an axis of categories; a histogram has no axis of dates; free scales are
  refused in fixed and in polar coordinates; fixed and flipped coordinates are not offered
  together; polar coordinates start at the top and turn clockwise, with no argument to change
  it (open decision #132). A panel smaller than 12.7 mm is refused when the figure is written.
  (Since 0.7.0.)
- **Zeff's figures are not ggplot2's.** By choice: limits are never rounded outward; the breaks
  of a logarithmic axis are 5, 10, 20, 50, 100; areas of several groups overlay unless stacked;
  a gap in the data breaks a line or an area; legends above or below a panel start at its left
  edge; titles start at the page's margin; a box plot uses Tukey's hinges; a histogram's bins
  start as Stata's do; the density is computed exactly at 512 places, so it agrees with R's
  binned `density()` to about three places. (Since 0.7.0.)
- **The shorthands and the plots of a result take few options.** `scatter(fit: linear)` draws a
  95% band and no other; `coef_plot` takes no option and leaves the intercept out; the plot of
  an event study does not join its points; `heatmap` draws Pearson's correlations without their
  numbers; a refusal names the grammar's function and not the shorthand. A fitted line as a
  layer of its own is `smooth`, at 1.2. (Since 0.7.0.)
- **The figures are read by eye, in part.** Every target must write the same bytes for each of
  the 31 figure files of the `plots` sample, which the identity check holds on every push; that
  the bytes draw what the script says was read by eye for the fifteen figures, in the PNG form
  for all and in the PDF and SVG forms for some, on one machine. (Since 0.7.0.)
- **The language server has been driven by tests, not yet by an editor.** `zeff lsp` serves
  diagnostics as one types, completion, signature help, hover, formatting, folding, the
  templates of common analyses and the statement ranges an interface runs (since 0.8.0), and
  answers any other request as not served: quick fixes, navigation, rename and inlay hints are
  1.1. A template is offered by an engine that has every function it calls: the one for
  instrumental variables arrives with `ivreg`, the one for a logistic regression with `glm`
  at 0.9.0. A changed document is sent whole. Completion offers a frame's variables with their types; their counts of missing
  values are known for a shipped dataset or from the last run, and before a project's first run
  a file's variables show their types alone. The tree-sitter grammar has likewise been held to
  the engine's parser on 131 scripts and seen in no editor. (Since 0.7.0.)
- **`zeff fmt` has one style and no options**, formats the whole project and leaves a script
  that does not parse as it is. `zeff test` runs a script only when its text calls `assert`,
  and does not run the examples of a function private to its file. (Since 0.7.0.)
- **A run is cancelled between two steps, not inside one.** A single call that takes long, a
  regression on ten million rows, ends before the cancel takes effect; a loop is left before
  its next pass. Ctrl-C cancels `zeff run`; the interrupt is tested on Linux and macOS.
  (Since 0.7.0.)
- **The memory budget is an estimate that leans high**, looked at before each top-level
  statement: a file read as text counts five times its size, a list built by a loop three
  times its values, a statement that builds from frames one more copy of them. It may refuse
  what would have fitted, and says its figure; it does not see an `import` inside a function or
  a loop, a many-to-many `merge`, `to_long`, `append` or a fit's model matrix. The command line
  has no budget unless `memory` in `zeff.toml` or `--memory` sets one. (Since 0.7.0; open
  decision #143.)
- **In a browser the engine needs a page that is cross-origin isolated**, since a run is
  cancelled through shared memory; the worker is tested in headless Chrome and in no other
  browser. Only the frames held by a run's top-level bindings cross to the interface; packages
  loaded on first use are not yet built, so the whole engine loads at once. (Since 0.7.0.)
- **A completion file holds the words of the engine that wrote it** and is written again after
  an upgrade; the PowerShell file is run in CI alone. (Since 0.7.0.)
- **The reference file of `posthoc` after a formula was written with emmeans 2.0.3**, while CI
  holds it to the pinned 2.0.4 within tolerance; `emmeans` is not on the development machine,
  so that script is regenerated in CI alone. (Since 0.7.0; the installation is the owner's.)
- **The weekly mutation job runs each shard in two passes**, since 0.8.0: every mutant against
  its own package's tests, then the mutants that pass against the tests of the packages that
  use the mutated one, never against the whole workspace. A mutant that only a package outside
  that set would catch is counted as a survivor, which errs on the side of reading one more.
  The second pass as first built (step 3) counted every mutant as caught, by a failure of
  memory and not of a test; it was repaired and proven at step 24a1, and the run of 19
  November 2026 is the first whose second pass can be trusted. The accepted survivors are a
  list, `tools/mutants/recorded.txt`, and each shard's note prints what is not on it. A whole run
  takes about fourteen hours at fourteen shards at a time. A mutant that an early test catches and
  under which a slower test then runs on is reported as a timeout; seventeen such are recorded under
  the key `late`. The corrections made after the run of 20 November 2026 were each tried by hand,
  and the scheduled run of 23 November is the first whole run to read them. (Since 0.7.0; the job
  repaired twice at 0.8.0.)
- **A one-sided interval of `wilcoxon_test` at a level of exactly 50 per cent is not unique under
  the normal approximation.** The standardised statistic can equal the quantile, which is 0
  there, along a whole step of the shift, and any point of the step is a bound. Zeff gives the
  left end of the step; R gives the point at which its solver stops (1.3 where Zeff prints
  1.000, for the upper bound on the five values 0, 1, −2, 3, 4). At every other level the two
  agree within R's solver tolerance. (Since 0.7.0.)

## As of 0.6.0

- **`save` writes CSV and TSV only.** Parquet, Arrow, Stata, Excel and JSON are refused with
  Z0716, which names 0.11.0, the release of the reader and writer interface (SPSS 1.1); an
  opaque column is refused with the advice to drop it. What is written reads back bit for bit.
  (Since 0.6.0; by the build order. From 0.11.0 `save` writes Parquet, Arrow, Stata and Excel
  files too: see "Resolved at 0.11.0".)
- **Under several effects in `fe:` a fit has no leverage.** `se: hc2` and `se: hc3` are refused
  (Z0410), `influence` is refused (Z0304) and W1006 is not judged, because an observation's
  leverage in the full design cannot be had from the columns with two or more effects projected
  out; the messages name release 1.1. With one effect, an interaction `a:b` included, the
  leverage is that in the demeaned columns plus the row's share of its level's weight, and all
  three work as without `fe:`, in `reg` and in `ivreg` (from 0.8.0; before it every fit with
  `fe:` was refused). `influence` and `vif` take a `reg` fit only. `fe:` takes variables and
  interactions `a:b` joined by `+`; `*`, a range or an expression is refused (Z0401), as is a
  fixed effect that is also a variable of the formula. Two-way clustering arrives at 1.1.
  (Since 0.6.0; `ivreg` takes `fe:` from 0.8.0.)
- **`wilcoxon_test` with `exact: true` on large samples stores every pair.** The exact
  interval reads its bounds off the sorted Walsh averages or pairwise differences, so its
  memory grows with the square of the sample; the exact distribution is itself for small
  samples, and the rule without `exact:` uses the approximation from 50 observations, whose
  memory grows with the sample alone (from 0.8.0: 190,757 rows in 1.4 s within 220 MB, where
  0.7.0 could not finish within 7 GB). (Since 0.7.0.)
- **`zeff report-bug` shrinks the data files it brings, within limits.** With `--include-data`
  or `--synthetic` a text file (CSV, TSV) the kept statements read is shrunk by lines; a
  shipped dataset, a frame written out in the script and a file that is not text are not
  shrunk. A result believed wrong (`--line` with `--reference`) keeps every row, since its
  reference was computed on them, and its values are never made up. The first line of a file
  is always kept as it is, as the line of the variables' names: a file without such a line
  keeps its first row, with `--synthetic` too, and the report says the first line is as it
  was. Made-up values are chosen by column, so a column the failure needs keeps all the values
  of the lines kept. The shrinking stops after 500 trial runs and says so. (Since 0.8.0.)
- **The fixed effects are projected out by an iteration**, to a tolerance of 1e-8 on each
  column, so the estimates agree with fixest on the reference fits within 1e-7 rather than to
  the last digits of a closed form. A projection that has not converged in 10,000 passes stops
  the fit with an internal error rather than giving a result; no data met in testing reaches it.
  `predict` gives `NA` with W0207 for a level of an effect the fit did not see. (Since 0.6.0.)
- **A fixed-effects fit runs on one thread.** On the benchmark panel the two-way fit takes
  0.44 s at a million rows and 4.2 s at ten million on the development machine, against 0.23 s
  and 2.2 s for fixest on the same files, within the factor of two the release set itself;
  `--threads` arrives at 1.1. (Since 0.6.0.)
- **`event` needs units that are treated at different times, or never.** When every unit is
  treated at the same period and the fit has time effects, the leads and lags are the time
  effects themselves: they are dropped as collinear with a note, and a fit left with no
  regressor is refused (Z0802). A frame with no treated row is refused (Z0401) and a `ref:`
  that is not a relative period of the data is Z0507, listing the periods present. `did` and
  `pre_trends` arrive at 1.2. (Since 0.6.0; by design.)
- **A panel's time is an Int or a `Date`, and a `Date` counts days.** A gap is one missing
  integer or one missing calendar day, so monthly, quarterly or yearly observations dated as
  `Date`s are a day apart to no one and `lag`, `lead` and `diff` give `NA`; declare the panel on
  a whole-number period (`year(d) * 12 + month(d)`, say) until the `Period` type of a 1.x
  release. A unit is one variable; a composite unit comes with it. `lag`, `lead` and `diff` need the
  declaration (Z0602) and work inside `add` and `update` only. (Since 0.6.0; by design, section
  6.)
- **Dates and times carry no time zone and no duration.** A `DateTime` is a wall-clock instant;
  text with `Z` or an offset is converted to UTC and counted (W0702). `Date - Date` is days;
  every other arithmetic on a date is refused (Z0221) with the function to use (`add_time`,
  `time_between`). Years run from 1 to 9999, a result outside
  them is `NA` (W0203); `add_time` by months clamps to the month's last day, so it does not undo itself
  there; `format` prints weekday and month names in English. (Since 0.6.0; by design.)
- **`today()` and `now()` are refused inside a function (Z0110).** Each use in a script prints
  W0703 with the value it gave, the run's record keeps it, and `zeff run --replay` gives it
  again (from 0.11.0). (Since 0.6.0; by design.)
- **A frame's columns are not known to the checker after `to_wide`, after an import of a file
  that does not exist yet, or after a project function whose returns differ** in their columns;
  such a frame is marked "checked at run time", its variables are checked when the statement
  runs, and after a run the columns the step produced serve the next check as warnings marked
  "from last run". A frame given to `merge` without `suffixes:` while it shares a column is
  checked at run time too, where the merge is refused. (Since 0.6.0, step 21.)
- **`merge` refuses a many-to-many relation**, a key that repeats on both sides (Z0603; `relation:`
  names one of the three others to have it checked), needs `suffixes:` when the frames share a
  column that is not a key (Z0604), and never matches a key that is `NA`. `append` joins Int with
  Float and refuses any other pair of types for one column (Z0609). `aggregate` takes definitions
  that give one value per group and drops a panel declaration with a note, as `to_wide` does.
  (Since 0.6.0; by design, section 6.)
- **Four functions planned in Zeff are written in Rust** (five until `row_mean` and `row_sum`
  became `row` at step 8k of 0.8.0), each with the reason in its catalogue
  row: `row` (the kernel's compensated row reduction, which `+` over columns
  does not reproduce), `diff` (its `lag` reads the panel of the frame around the call, which a
  body does not pass on), `n_missing` (a list holding failed values reaches it), `summary` (its
  table's formatting and combined warning need `format` and `join` of `text`, its title the
  frame's name, and it takes `weights:`) and `duplicates` (its pieces came later in 0.6.0);
  `vif` stays in Rust too though `design()` exists (open decision #136, not before 1.0).
  `drop_missing` returned to Zeff at step 7b of 0.8.0, once a body could raise the engine's
  codes and see a list of variables resolved against the frame (open decisions #89 and #90). `fill_missing` and
  `quantile_group` returned to Zeff at steps 4.1 and 4.4 of 0.7.0; `quantile_group` became
  the option `n:` of `bin`, in Rust, at step 8h of 0.8.0, and `fill_missing` took in
  `fill_forward` and moved to `data`, in Rust, at step 8i (open decision #97). Of the functions of 0.7.0
  that were planned in Zeff, `t_test`, `proportion_test`, `chi2_test`, `kruskal_test` and
  `p_adjust` are in Rust, since a body has no way to build a test's result (open decision #92,
  decided at 0.8.0: the tests stay in Rust), and so is `coef_plot`. Nothing a script sees differs, and section 8.2's totals follow
  the catalogue. (Since 0.5.0; the list as of the close of 0.7.0.)
- **Eight conditions carry codes numbered at this release**, the next free numbers of their
  families, each logged in `docs/spec_changes.md` and listed in section 11 of the Language
  Reference: Z0507 (`event`'s `ref:`), Z0601 and Z0602 (the panel declaration and the panel
  functions), Z0609, Z0610 and Z0611 (`append`, `to_long`, `to_wide`), W0210 (`bin`) and W0701
  (a data root's file changed since the last run). W0701 compares hashes kept in the project's
  cache, which stand in for the run record until 0.11.0. (Since 0.6.0. The run record of
  0.11.0, version 1, keeps the hash of every file a run read and wrote.)

## As of 0.5.0

- **The constructs the grammar has but this release does not run** are a `model { }` block
  (1.3), a `dag { }` block (0.10.0), a label written with `as` (1.3) and `use` of a third-party
  package (1.11); each is refused with Z0304, whose explained page lists them. Everything else of
  sections 5.1 to 5.5 runs: `if`, `case`, `for`, `[for ...]`, `break`, `continue`, `fn`, `use
  functions::`, spreads, `attempt` and `iterate`. (Since 0.5.0; by the build order.)
- **A project function is not applied row by row to a column.** A column given to a scalar
  parameter of a function written in a script or a module is refused (Z0218), where a built-in
  written in Zeff applies to the column in one pass; a `Column` parameter or `[for ...]` is the
  way. A function may not call itself (Z0108) and sees its parameters and other functions only.
  (Since 0.5.0; by design, section 5.3.)
- **`case` over rows evaluates every arm on the whole frame**, as R's `ifelse` does, so a warning
  such as a division by zero may count rows the arm does not supply; a Category column is refused
  as a value of `case` (Z0214; `to(x, Str)` gives its labels). (Since 0.5.0; a Date or DateTime
  column is accepted from 0.6.0.)
- **A failed value reaches six functions**: `is`, `type_of`, `print`, `report`, `len` and
  `n_missing`; anywhere else it is Z0220 reporting the failure it holds, so a list of fits made
  under `attempt` is read in a loop that steps over the failed ones. (Since 0.5.0; by design,
  section 3.7.)
- **A message raised inside a built-in written in Zeff may name an inner function, not the one
  the script called**: `median` needs a Bool, Int or Float, from `mad`; `mean`, from `skewness`
  and `kurtosis`. The body's own column is no longer named: from step 8o of 0.8.0 `winsorize`,
  `standardize` and `center` name the argument as written and warn once, and from 0.9.0 `mad`
  does, where it warned a second time of `deviation`. The message is placed at the
  script's call and its code is on the function's page. (Since 0.5.0; the warning of `skewness`
  and `kurtosis` for too few values carries W0205 from step 4.3 of 0.7.0.)
- **The mean of values that cancel is within a rounding of the largest input, not of the
  result.** The kernel's mean corrects the compensated quotient by the mean of the deviations,
  whose own rounding is the unit in the last place of the largest value: on a row holding 1e12,
  −1e12 and 1e7 the mean is 8e-12 relative from the exact 3,333,333.33…, where the plain quotient
  and R's long-double sum are exact. Every `mean` of the engine shares it; it is harmless on data
  that does not cancel to a small residual. Reviewed at 0.6.0 with the demeaning kernel (step
  17), as promised: `mean` keeps its corrected form and this entry stands as a documented
  property; the group means of a fixed-effects fit do not use it (a plain compensated quotient),
  so values that cancel within a group lose nothing there. (Since 0.1.0; found at 0.5.0, step
  17; reviewed at 0.6.0.)
- **`vif` gives one factor per column of the design**, so each dummy column of a categorical
  regressor has a row of its own and the generalised factor of the whole term is not given; a
  term dropped as collinear has no row and is named under the table. (Since 0.5.0.)
- **`equal` compares values, not columns or frames** (Z0401 for a column); `sorted` takes lists
  of Bools, Ints, Floats or Strs only; `seq` refuses a count above ten million values and a step
  of zero or of the wrong sign (Z0418), where R counts down by itself; `drop_missing` names its
  variables, the whole frame being `[first..last]`. (Since 0.5.0; by design.)
- **`iterate` prints its number of passes as a note** under the result, since no run record keeps
  it before 0.11.0. (Since 0.5.0. At 0.11.0 the note stays where `done:` is given. Without
  `done:`, which is new, the passes are exactly `max:` and nothing is said.)

## As of 0.4.0

- **A regression refuses an outcome it cannot compute with.** An outcome above 1e150 in size has
  a square the arithmetic cannot represent, and an outcome so small against its regressors that
  an estimate falls below 2.2e-308 (the smallest normal number) keeps a few digits of that
  estimate only; both are refused with Z0803 and the advice to rescale the outcome by a power of
  ten. From 0.10.0 an outcome whose residuals cannot be squared (below about 1e-154 in size) is
  refused under the same code, where 0.4.0 to 0.9.0 fitted it and printed standard errors of 0;
  see the section of 0.10.0. A regressor above 1e150 or below 1e-150 in size is dropped with a note instead. Weights
  more than 1e150 apart are refused (Z0224), as are frequency weights whose total exceeds 2^53,
  the largest count held exactly. (Since 0.4.0; limits of the arithmetic, found by the formula
  fuzz target.)
- **`predict` gives no standard error of prediction**, only the fitted values on new data; the
  interval of a prediction arrives with the panel models. (Since 0.4.0.)
- **The result of `test` or `compare` has no interval**: `std_errors()` and `ci()` on it give
  `NA`, and `estimates()` one row. The tests of `stats` carry their intervals from 0.7.0, at the
  level the test was made at. (Since 0.4.0.)
- **`test` reads linear restrictions only.** Constants, coefficients, their sums and
  differences, and products and quotients by a constant, on both sides of one `==`; a product or
  quotient of two coefficients, a power or a function is refused (Z0415), and `derive` is the way
  to such a quantity. `derive` differentiates `+`, `-`, `*`, `/`, `^` and eight functions of one
  argument (`log`, `exp`, `sqrt`, `log1p`, `expm1`, `log10`, `log2`, `abs`); `log` with a base
  and any other function are refused (Z0417). (Since 0.4.0; by design, section 7.2.)
- **`compare` needs two fits on the same rows, one nested in the other** by its term names;
  fits on frames with different rows dropped for `NA` are refused (Z0416) with the advice to drop
  those rows first. (Since 0.4.0; by design.)
- **`report` labels terms by identifier.** `labels: {educ: "Years of schooling"}` renames a term
  whose name is an identifier; a term such as `industry=Retail` or `(intercept)` keeps its name,
  since a text key in a record is a syntax question for a later release. (Since 0.4.0.)
- **`influence` gives no Cook's distance or studentized residual with one residual degree of
  freedom**, nor for a row of leverage one; under frequency weights the leverage printed is the
  per-observation one, h/w, as R computes on the replicated rows. (Since 0.4.0; by design.)
- **Mutation testing of a slow package against the whole workspace's tests needs a wide budget.**
  cargo-mutants takes each mutant's budget from a baseline measured on the mutated package alone,
  so the floor is the whole budget under the workspace's tests; the weekly job's floor is four
  minutes since 0.5.0 (two before, which timed out 689 mutants on the release's first run), its 34
  shards run 74 to 201 minutes against a limit of 340 at 0.6.0 (39 to 284 at 0.5.0), and a local
  rerun passes a floor of ten minutes. The twelve recorded hangs (eight in the numeric kernel, two
  in the pivoted QR, two in the demeaning kernel's singleton loop) are caught by the limit alone,
  and six mutants that make a fit slow without hanging it (five send the loop of the fixed effects'
  estimates to its cap, one leaves the demeaning kernel's rows unordered) time out on a slow runner
  and are caught when given their time. Since 0.6.0 the job draws its property-test cases from a
  fixed seed: a property test that failed by chance (about once in 350 runs, a fault of the test's
  own data, corrected) had left its failing case in a shard's working copy, where it marked later
  mutants as caught; the clean rerun matched the records. (Since 0.3.0; understood at 0.4.0, the
  budget repaired at 0.5.0, the seed fixed at 0.6.0.)
- **An exactly perfect fit prints `Inf` t values.** When every residual is exactly zero (a
  constant outcome on an intercept, or data on an exact line in dyadic numbers) the standard
  errors are zero and the t values print as `Inf` with p < 0.001, under the note that the fit is
  essentially perfect. R prints the same quantities. Until 0.10.0 an outcome of very small values
  (fitted values below about 1e-139) got the `Inf` without the note, since the rule's threshold
  was then nought; from 0.11.0 the rule follows the units and the note is given. An exact fit of an
  outcome below about 1e-162 in size is still said in a second note to have no variation, with
  `NA` for its R², because the total sum of squares is formed in the units of the data. (Since
  0.4.0.)
- **The Edgeworth series of Spearman's exact tail is pinned only by the stats package's
  comparison with R**, not by the kernel's own tests, so a mutation run against the kernel alone
  reports its lines as missed. (Since 0.4.0, step 22d; a gap in the kernel's tests to close.)

## As of 0.3.0

- **The incomplete beta function is beyond its class at a very large parameter.** Its continued
  fraction has a stopping rule that cannot see below a unit in the last place, and at such
  parameters it converges slowly. Until 0.10.0 this entry said "about 1e-10" of the beta and the
  gamma function alike, that a t distribution with a million degrees of freedom meets it, and that
  R's own values there carry errors of the same order. Measured at 0.10.0 against values of seventy
  digits, none of the three holds: the gamma function was never beyond its class, Student's t no
  longer reads the beta function above 10,000 degrees of freedom, and R 4.6.0 is right to fifteen
  digits there. What is left, with its figures, is in "As of 0.10.0"; the expansions for large
  parameters close it at 0.11.0 (open decision #317). (Since 0.3.0, step 2; corrected at 0.10.0.)

- **Distribution functions return `NA` where their series cannot converge.** The gamma family,
  and the Poisson and chi-square distributions through it, need about 8√a terms near the centre
  with shape a (or λ, or df/2); past two million terms, from a shape of about 1e11, the answer is
  `NA` rather than a wrong partial sum, and a quantile or a draw that would need it is `NA` too
  (a quantile of the gamma and chi-squared distributions only from 0.10.0: see "Resolved at 0.10.0")
  (a discrete draw beyond the Ints is `NA` as well). The incomplete beta function, behind the
  beta, t, F, binomial and negative binomial distributions, lost digits slowly near its centre
  at such parameters until 0.11.0: see "Resolved at 0.11.0". (Since 0.3.0.)
- **A quantile within 1e-13 of one does not round-trip to six digits.** For a beta distribution
  with a small second shape the quantile of a middling probability lies within 1e-13 of one, where
  the doubles are so far apart that even the nearest one gives back a probability a few parts in a
  million off: `d.cdf(d.quantile(0.92))` prints 0.92094 for such a `d`. The quantile itself is
  right to a few units in the last place (the inverse stops when its bracket is within 4ε of x),
  and R's `qbeta` has the same limit. (Since 0.3.0; a property of doubles, not of the engine.)
- **`correlation` with `method: kendall` costs time quadratic in the rows.** 1,200 rows take a
  moment and 18,412 a few seconds; Knight's O(n log n) algorithm replaces the counting loop later.
  (Since 0.3.0.)
- **Draws are keyed by position.** As in R and Stata, inserting a statement that draws changes the
  draws after it, and inserting a drawing call into a statement changes the later calls of that
  statement. A `seed:` given to one call is a stream of its own, so two calls with the same `seed:`
  in one statement repeat each other. From 0.7.0 the key is the statement's place among the
  statements that draw, as section 8.3 has it, so that `seed(n)` at the top repeats a run and a
  statement that draws nothing moves no draw; the numbers under a script-wide `seed(n)` are
  therefore not those of 0.3.0 to 0.6.0. (Since 0.3.0; by design, section 8.3.)
- **The reference for `dist.truncated` is written from base R's functions**, not the `truncdist`
  package, which the rules do not allow to be installed; a discrete truncation keeps the mass at
  `lower:` (the package drops it). (Since 0.3.0.)
- **The fuzz target for distribution parameters runs slowly** (some thousands of inputs in ten
  minutes), since huge parameters make the kernel work to its limit; it is a smoke test of
  termination and of internal errors, not a search of the whole parameter space. (Since 0.3.0.)

## As of 0.2.0

- **Printed tables count width in characters.** An East Asian wide character takes two cells in a
  terminal, so a frame or table holding such text misaligns by one cell per character. Values are
  never cut. A Unicode width table is a dependency decision for a later release. (Since 0.1.0.)
- **`summary` and the grouped tables print fixed three-decimal statistics.** Values below 0.0005 in
  magnitude print as `0.000` and very large values print every digit before the point (section
  10.2's form). A statistic on its own (`mean`, `sd`, `quantile`, …) prints seven significant digits
  and is the way to read such columns. `quantile` with a list of probabilities prints one value per
  line, not a table. (Since 0.1.0.)
- **Dates are read from CSV only in ISO form or with a declared format.** A column that looks like
  dates in another form is read as text, with a note proposing the `types:` entry. (Since 0.1.0.)
- **A line beginning with `-` is refused (Z0305).** The grammar of section 3.4 ends a statement
  at the line break, so `-7` on its own line has nothing on its left; write `print(-7)` or
  `let x = -7`, and continue a long expression with the operator at the end of the line. (Since
  0.1.0; by design.)
- **`import` reads delimited text only** (UTF-8 or a declared encoding, with every option of
  section 6.1 for delimited text). The other formats arrive at the releases section 6.1 names:
  fixed width, Excel, OpenDocument, Parquet and Arrow, Stata and JSON at 0.11.0; SPSS, SAS, R and
  HTML tables at 1.1; local databases after 1.1. The `zeff:` data root holds the two shipped
  datasets as CSV and Arrow IPC; their Parquet copies arrive with the reader and writer of 0.11.0.
  (Since 0.1.0; the formats narrowed at 0.2.0; the releases corrected at 0.3.0. From 0.11.0
  `import` reads the formats named for it: see "Resolved at 0.11.0". No Parquet copy of a
  dataset is shipped: `dataset(wages).save("wages.parquet")` writes one. SPSS and SAS files are
  now of 0.12.0, R's own files after 1.0, and no release is planned to read a web page.)
- **The console's `:undo` re-runs the whole session** without its last statement, so a long
  session with large imports takes a moment to undo; the result cache that makes it immediate is
  0.11.0. (Since 0.2.0. The result cache of 0.11.0 serves `zeff run`, an interface that keeps the
  last run, and the browser. The console does not use it yet, and `:undo` is as it was.)
- **The build a browser loads is 2.5 MB compressed** (2,535 kB with Brotli, 3,659 kB with gzip,
  13.4 MB before compression), measured from 0.7.0 on the engine's worker build, which is what
  an interface loads; until 0.6.0 the measure was the conformance build's (1.65 MB at 0.6.0,
  1.46 MB at 0.5.0, 1.34 MB at 0.4.0, 1.15 MB at 0.3.0, 1.10 MB at 0.2.0, 355 kB at 0.1.0;
  1.93 MB at 0.7.0). The three datasets are embedded, and this release adds the plot renderer
  with its three faces of type (about 0.6 MB), the tests and the regular expressions (216 kB).
  It stays under the 5 MB warning level of risk R4, with a little under half its room left. The
  cold start is 52 ms against 1,000 ms: the module loads in 11 ms and a one-line script on a
  project just opened takes 41 ms. (Since 0.2.0; the figures are those of 0.7.0, on the
  development machine.)
- **Each project pins the exact engine version** (`zeff = "0.2.0"`). An engine of another
  version refuses the project with exit code 4; there is no launcher yet to pick the pinned engine
  (0.9.0). (Since 0.1.0.)
- **The function catalogue's status column** is updated at each release close, not per function,
  so between releases it lags the registry; `zeff help <package>` shows what is shipped. (Since
  0.1.0.)

## Resolved at 0.12.0

- **A damaged Arrow file could end the engine in a browser.** On a computer an Arrow file
  that is not as the format says is refused as damaged (Z0612), a stop inside the Arrow crate
  among the refusals. The engine built for the browser cannot catch such a stop: it ended, and
  the page started it again. From 0.12.0 the browser's engine reads every Arrow file a script
  imports through the readers' file, as it reads Parquet files and workbooks (open decision
  #454; step 11). A stop ends the readers, which the page starts again, and the engine refuses
  the file with Z0612 in the words of the native engine, "a batch of the file is not as the
  format says". Three files, each with one byte changed so that the crate stops in one of the
  three ways it does, are read in the tests of the browser's build, and the engine goes on
  after each. An Arrow file imported in a browser before the readers have come is now told so
  (Z0723), as a Parquet file is: at 0.11.0 only an Arrow file packed with zstd waited for
  them. The copies the engine keeps of its own frames and results stay with the engine. No
  result was wrong. (Since 0.11.0, the release that reads Arrow files. Found by the fuzz
  target of that release.)
- **A damaged Parquet file could be read with text that is no text.** The Parquet crate
  checks that the text of a column is UTF-8 only where the Parquet schema marks the column as
  text. In a file where that mark was gone, and the Arrow schema the file carries still said
  text, the bytes were taken as text unchecked: a file of seven rows with one byte of its
  footer changed was read without a word, a category had a level of two bytes that are no
  character, shown as two marks of replacement, the level was counted in a table, and the
  frame could be saved again. From 0.12.0 every column the crate gives is held to its type
  value by value, and such a file is refused as damaged (Z0612), in the words "a text column
  holds bytes that are not UTF-8" (step 7e). No file a program writes is so made: every writer
  marks its text. (In 0.11.0, the release that reads Parquet files. Found by the fuzzing of 31
  December 2026.)
- **A table of very many columns was slow to build.** Each column's name was compared with
  the name of every column before it, so a file of 100,000 columns took 19 seconds to become a
  table after it was read, whatever its format. From 0.12.0 the names of a table of more than
  32 columns are looked up, and the same file takes under a tenth of a second (step 8a). No
  result was wrong. (In every release to 0.11.0. Found at step 8a by timing the SPSS reader on
  a made-up file of 100,000 variables.)
- **A Parquet file whose schema nested its columns thousands of levels deep stopped the
  engine.** The Parquet crate builds the schema of a file by a function that calls itself once
  for each level of nesting, with no limit. A damaged or made-up file of 100 kilobytes whose
  schema nested 12,000 groups one inside the other overflowed the stack, and the engine stopped
  where it stood with no message of its own, in `zeff run` and `zeff check` alike. A file of 48
  kilobytes with 3,000 levels and 3,000 columns under them took 500 megabytes. From 0.12.0 a
  schema whose columns lie in more than 64 groups, one inside the other, is refused at once as
  damaged (Z0612), before the crate builds it (step 7d). No file a program writes for data
  nests so deep (a list of lists of lists takes six groups), and no result was wrong. (In
  0.11.0, the release that reads Parquet files. Found by reading the Parquet crate at step
  7c.)
- **A damaged footer of a Parquet file could keep the reader at work for seconds, or ask for
  gigabytes.** Where the footer has a field the Parquet crate does not know, the crate passes
  over it, and a list of truth values there takes no bytes, so a list that says it holds
  2,147,483,647 of them was passed over one at a time with nothing to stop it. A damaged file
  of 496 bytes took 5.5 seconds to be refused (Z0612), and each further such list in a footer
  added as much. A group of the schema that says it has 1,000,000,000 columns under it asked for
  eight gigabytes in one block before the file was refused. From 0.12.0 the footer is read
  first as the crate will read it, and refused at once where it says it holds more than its
  bytes can be: more truth values than it has bytes, a list of more items than the bytes after
  it can hold, or a group with more columns than the schema has left. The heads of a column's
  pages are held the same way, together (step 7c). No result was wrong. (In 0.11.0, the release
  that reads Parquet files. Found by the fuzz target of the reader on 25 December 2026, and by
  reading the Parquet crate.)

- **A damaged Parquet file could take two gigabytes of memory before it was refused.** The head
  of each page of a Parquet file says how many bytes the page unpacks to, and the Parquet crate
  made room for that many before it unpacked one. A damaged head can say up to 2,147,483,647
  bytes, so a file of a few thousand bytes took some two gigabytes of memory, whatever
  `--memory` or `memory` in `zeff.toml` allowed, and was then refused as damaged (Z0612). No
  result was wrong, and on a computer with that much memory free the engine did not stop. From
  0.12.0 a page that says it unpacks to more than its packing can give is refused before room
  is made for it: at most 64 bytes for a byte of Snappy, 1,032 for a byte of gzip, 255 for a
  byte of LZ4, and a block of 131,072 bytes for three bytes of zstd. A page packed with Brotli
  that says more than 1,032 times its bytes is unpacked once and counted. A list of the footer
  that says it holds more items than the footer has bytes is refused the same. So is a page
  whose head holds a list that says it is longer than the rest of the file: one of
  2,147,483,647 truth values kept the reader at work for seconds before (step 7a). (In 0.11.0,
  the release that reads Parquet files. Found by the nightly fuzzing of the reader on 27, 29
  and 30 December 2026.)

- **An Arrow file of no rows whose schema has a list of a negative fixed size was read.** A
  damaged schema can give a list, or bytes, of a fixed size a negative size. With rows in the
  file the Arrow crate refuses it. A file with no rows was read as a table of no rows, and
  `save` then wrote an Arrow file that `import` refused (Z0612). From 0.12.0 such a file is
  refused as damaged, by `zeff check` and by the run alike (step 7a). No result was wrong. (In
  0.11.0, the release that reads Arrow files. Found by the nightly fuzzing of the reader on 29
  December 2026.)

- **An Int joined with a Float in a list, an `if` or a `case` stayed an Int.** `[3000000, 2.5]`
  was a `List<Float>` to the checker and its first item an Int to the engine, so
  `xs[1] * xs[1] * xs[1]` stopped with an Int overflow (Z0211) where section 3.7 gives a Float.
  From 0.12.0 each Int that a list, a comprehension, an `if`, a `case`, a mapping or `append`
  joins with a Float becomes a Float, and `type_of` of a list agrees with that of its items
  (open decision #440; step 5a). A list of whole numbers alone holds Ints as before. (From 0.1.0
  to 0.11.0; found at 0.11.0.)

- **A project function's declared types were not held to a value the checker could not type.**
  A column read by name from a frame whose variables are not known before the run, a field of a
  record and an item of a list passed a declared type unseen:
  `fn f(x: Column<Float>) -> Column<Float> { x }` given a column of text gave it back, and where
  the body computed with the value the script stopped inside the body. From 0.12.0 each
  argument is held to its parameter's declared type where the function is entered (Z0401 at the
  call) and what the body gives to the declared result (Z0225 at the call) (open decision #439;
  step 5b). (From 0.5.0 to 0.11.0; found at 0.11.0.)

- **A message about an argument of a module's function was shown in the module's file.** A
  column given where one value is declared (Z0218), a failed value given as an argument (Z0220)
  and a variable left out by the caller's own caller (Z0406), found when the script ran and the
  function was one of `functions/`, were shown at the caller's line and column in the text of
  the module, so the lines under the message were lines of the module. From 0.12.0 they show
  the caller's line in the caller's file. No result was affected. (From 0.5.0 to 0.11.0; found
  at step 5b of 0.12.0.)

- **An item of `interact` that is an expression named its terms without its brackets.** In
  `interact([w, ((x + z) * 2)], order: 2)` the terms were named `x + z * 2` and `w:x + z * 2`,
  which read as other arithmetic than was done; the estimates were right. From 0.12.0 an item
  is named as the script has it, `((x + z) * 2)` and `w:((x + z) * 2)`, as the same terms
  written out are (open decision #449; step 5c). A script that reads a coefficient by the old
  name, `m.coef()["x + z * 2"]`, writes the new one. (From 0.4.0 to 0.11.0; found at 0.11.0.)

## Resolved at 0.11.0

- **A wrong result, corrected.** From 0.7.0 to 0.10.0, `lower` and `upper` left as it was a
  letter whose full case mapping is longer than one letter, where the pages promise Unicode's
  simple mapping. `lower("İstanbul")` gave `İstanbul` for `istanbul`, as R's `tolower` gives,
  and `upper("ᾀ")` and `upper("ῳ")` gave the letters back for `ᾈ` and `ῼ`. Of every character
  of Unicode, 28 were affected: the Turkish capital `İ` under `lower`, and the 27 Greek small
  letters with an iota written beneath under `upper`. An analysis is affected only if its text
  held one of them, as a Turkish name lowered for matching does. `ß`, `ﬁ` and the other letters
  with a longer full mapping have no simple one and stay as they are, as before. Found by the
  function-level audit against R (#418) and corrected at step 64d of 0.11.0.

- **A wrong result, corrected.** From 0.3.0 to 0.10.0, `quantile` of a count distribution at a
  probability that is the distribution function's own value at a count could come out one too
  high, and `draw`, which is the quantile at a uniform number, with it.
  `dist.binomial(n: 1, p: 0.5).quantile(0.5)` gave 1 and
  `dist.binomial(n: 10, p: 0.5).quantile(0.376953125)` gave 5, where the definition on the page,
  the smallest count whose distribution function reaches p, gives 0 and 4, as R's `qbinom` does.
  The computed distribution function stood a few units of its last place below p, and the
  search allowed for nothing. It touched `dist.binomial`, `dist.poisson` and `dist.negbinomial`,
  and a `dist.truncated` or a `dist.mixture` of them. An analysis is affected only where the
  probability asked is, to about sixteen digits, the distribution function's value at a count, as
  one half is of a symmetric binomial: a critical value at 0.05 or 0.975 of a distribution with
  no jump there was right, and a draw changes only where its uniform number falls that close to
  a jump. `dist.hypergeometric`, new at 0.10.0, had the allowance from the start. The quantile
  now takes the distribution function to reach p when it is within about a thousand roundings of
  the smaller of p and 1 − p, a relative 2.3e-13, and each page says so. Of 103,981 probabilities
  at and beside the jumps of 600 small distributions, each checked in exact arithmetic, 9,447
  had an answer one too high before and one has now, a binomial probability of 7e-258. Found by
  the function-level audit against R (#418) and corrected at step 64c of 0.11.0.

- **A wrong result, corrected.** From 0.1.0 to 0.10.0, `import` compared a missing-value code
  of `na_values:` with a cell as two Floats, and a Float holds about sixteen digits. A code that
  is a long whole number therefore also read as missing every cell that holds another whole
  number of the same Float. `na_values: [9007199254740993]` read the cells that hold
  9007199254740992 as missing too, and an identifier of nineteen digits given as a code took
  with it the hundreds of identifiers nearest to it, in a column of any type, text included. The
  note that counts the values read as missing counted the neighbours with the rest, which was
  the one sign of it. An analysis is affected only if a code was a whole number beyond
  9007199254740992 in size, of sixteen digits or more, and the file held another whole number
  that rounds to the same Float: a code such as `-99` or `999999999`, and a file with no such
  neighbour, were read as they should be. A code and a cell that are both written as whole
  numbers are now compared by their digits, however many, in a CSV file, in tab-separated and
  fixed-width text and in a JSON file. A code or a cell written with a decimal point or an
  exponent is compared as a Float, as before, so that `-99` still names a cell of `-99.0`. A
  cell of a workbook holds a Float and no digits, and is compared as one. Found while step 55a3
  of 0.11.0 read the long whole numbers of a JSON file, and corrected at step 55a4.
- **A wrong result, corrected.** From 0.1.0 to 0.10.0, `import` matched a missing-value code
  given in `na_values:` as a number by the text the number prints as, of six significant digits,
  where the code was no whole number. `na_values: [-9999.9999]` read every cell that holds -10000
  as missing and kept the cells that hold -9999.9999, and `na_values: [0.12345678]` matched no
  cell at all. The note that counts the values read as missing named the code as it prints,
  `-10000`, which was the one sign of it. An analysis is affected only if a code was given as a
  number with more than six significant digits and a decimal part, or with more than six and a
  size of 1e15 or more: a whole number such as `-99` or `-9999`, a code of six digits or fewer
  such as `-999.99`, and a code given as text, `"-9999.9999"`, were matched as they should be. A
  code is now matched as the number it is, to its last digit, by every reader that takes the
  option. Found when the printed form went to seven digits at step 55a of 0.11.0, and corrected
  at step 55a2.
- **A wrong result, corrected.** From 0.9.0 to 0.10.0, `chi2_test` with `p:` placed each value
  of the variable by the text it prints as, so that two numbers that differ beyond the sixth
  significant digit were counted as one category. The first took the rows of both and the second
  counted 0, each against its own expected count. Of four rows of 7.5, three of 1000000.1 and
  five of 1000000.2, fitted to shares of 0.4, 0.3 and 0.3, the table had 4, 8 and 0 and
  chi-squared was 9.11 with p = 0.011, where the counts are 4, 3 and 5 and chi-squared is 0.78
  with p = 0.678, as `chisq.test` of R 4.6.0 gives. An analysis is affected only if the variable
  fitted was a Float holding two such values: text, a category, whole numbers, true and false
  were counted right, and so was the test of independence of two variables. The printed table
  showed two rows of one name, the second with a count of 0. Each value is now a category of its
  own, as `tabulate` has always counted them. With it, a level given as a number in `levels:`
  names the rows that hold exactly that number, as the `levels:` of `category` does, where it
  had named the rows that print as it prints: a level of 0.3 no longer names a value computed as
  0.1 + 0.2, which is refused with the value written in full. Found and corrected at step 55a2
  of 0.11.0.
- **A wrong result, corrected.** From 0.2.0 to 0.10.0, `quantile` between two equal values could
  give a number one rounding unit from that value. The quantile was formed as two shares of its two
  neighbours, and two shares of one number need not sum to it: of two values of 5.8, `quantile`
  with `p: 0.8` gave 5.799999999999999. In `quantile` itself that is the last digit. But `bin` with
  `n:` (`quantile_group` until 0.8.0) cuts at these quantiles, and a cut point one unit below a
  value puts every row of that value in the next group. Thirty values to one decimal place in five
  groups came in groups of 6, 5, 7, 6 and 6 where R 4.6.0 has 6, 7, 5, 6 and 6: the two rows of 0.9
  were above a cut point of 0.8999999999999999. `winsorize` capped at the same numbers. An analysis
  is affected only if the variable had equal values, as data rounded to a decimal place have, and a
  quantile's place fell between two of them at a share other than a quarter, a half or three
  quarters: the median, the quartiles and groups by halves or quarters were right. In a trial of
  the old arithmetic on 2,000 samples of rounded data, 66 had rows in another group than R's in
  five groups, 137 in ten and none in four. Between two equal values the quantile is now that
  value under each of the nine types, as in R. Found and corrected at step 52c of 0.11.0.
- **A wrong result, corrected.** From 0.10.0 to 0.10.0, the one release that had it, `calibration`
  could put a row in another group than R's `hoslem.test` rule does, where the end of a group fell
  within rounding of a row. The ends are the default quantiles of the fitted probabilities at k/g,
  and the place of one among N rows, 1 + (N − 1) k/g, can be a whole number but for the rounding of
  k/g: with 18 rows in 17 groups the third end has the place 3.9999999999999996. R takes the place
  as it is computed, so that end is a hair below the fourth row, which is in the next group. Zeff
  allowed four rounding units and took such a place for the whole number, and the row was on the
  other side of the end. The table then had a row more in one group and a row fewer in the next,
  and the statistic followed. With twenty groups or fewer it could happen only with 6, 7, 9, 11,
  12, 14, 17, 18 or 19 groups, at twenty-four pairs of a number of rows and a number of groups, all
  of 86 rows or fewer (8, 15 or 22 rows in 7 groups, 56 rows in 11, 13, 19, 25 or 37 rows in 12).
  With more groups there are more such pairs. A table in ten groups, the default, was not affected
  at any number of rows up to a million. Under frequency weights the rows are counted by their
  weights. Noticed at the close of 0.10.0 and corrected at step 52c of 0.11.0, with the default
  `quantile`, which had the same allowance and now has R's place to the bit.
- **A fit that is essentially perfect printed figures that were rounding.** Where the residual
  variance of a regression is nothing but rounding, `reg` said in a note that the standard errors
  and t values say nothing, and the measures of `influence` (for `y = [2, 2, 2, 2]` on a constant,
  four studentized residuals of -1 and Cook's distances of 0.333), the standardized residuals that
  `residual_plot` draws, and the log-likelihood, AIC and BIC of such a fit were made of the same
  rounding and printed without a word of their own. Each is now `NA`, the plots of such residuals
  say why they draw nothing, the warning W1006 is not judged of such a fit, and the note names
  them all. R gives no number where its residuals come out exactly nought and figures of rounding
  where they do not. The rule that finds such a fit lost its threshold for fitted values below
  about 1e-139, so an exact fit of a very small outcome had no note: it is now applied in units
  that follow the data. (From 0.4.0 to 0.10.0; open decision #375.)

- **A wrong result, corrected.** From 0.4.0 to 0.10.0, `reg` printed a standard error of 0 and an
  infinite t for an estimate whose standard error had a square below 2.2e-308, the smallest normal
  number, though the residuals could be squared, and an infinite standard error with a t of 0 and a
  p-value of 1 for one whose square was above 1.8e308, the largest number. `ivreg`, from 0.8.0, did
  the same. An outcome near 1e-140 on a regressor near 1e100 has a slope near 4.3e-242 whose
  standard error is 8.5e-243 and whose t is 5.01, and it was printed with 0 and Inf, as `lm` of R
  4.6.0 prints it. An analysis is affected only if the outcome and a regressor were more than about
  150 orders of magnitude apart in size. Such a fit is now refused (Z0803) with the estimate named
  and the advice to change the unit of one variable. A fit that is exact stands, and so does a
  variance that is nought exactly, as that of a level of a category with one observation under
  robust errors. Left open at step 48a of 0.10.0 and corrected at step 52a of 0.11.0 (open decision
  #362).
- **A wrong result, corrected.** From 0.4.0 to 0.10.0, `reg` with `se: robust`, `se: hc2`, `se: hc3`
  or `cluster:` gave wrong standard errors, with no message, where the outcome and a regressor were
  both in very small units. `ivreg`, from 0.8.0, did the same. These standard errors square the
  scores, a regressor times the residuals, and a square below 2.2e-308 was lost. With both variables
  near 1e-140 the robust standard error of a slope came as 0.0023 where 0.0119 is right, and its t
  as 18.8 where 3.59 is right. `vcovHC` of R's sandwich 3.1.1 gives 0 there. With both near 1e140
  the squares were infinite and the fit stopped with an internal error (Z9001), where R gives no
  number. An analysis is affected only if the size of a regressor times the size of the residuals
  was below about 1e-154, as with both below about 1e-77. The estimates, the classical standard
  errors and R² were right. The sandwich is now formed in scaled units: it is right wherever the
  standard errors are numbers, and to the bit what it was for variables of ordinary size. Where the
  scores themselves are below about 1.6e-291 and have lost their digits, the fit is refused (Z0803)
  with the advice to change a unit. Found and corrected at step 52a of 0.11.0.
- **A wrong result, corrected.** From 0.2.0 to 0.10.0, `sd` with `weights:` gave 0 for a variable
  whose values were all below about 1e-154 in size though they varied, and `summary` with `weights:`
  gave the same in its column of standard deviations. On the test file the frequency-weighted
  standard deviation of the values near 1e-301 came as 0 where 2.799e-301 is right. Above about
  1e154 in size the two gave `NA` with a warning of a value too large. The weighted variance was
  formed first and its root taken, and no number holds that variance. The unweighted `sd` scales its
  deviations and was right. An analysis is affected only if it weighted a variable in a unit that
  made every deviation smaller than about 1e-154. The weighted standard deviation is now the root of
  the variance of the scaled deviations, and the weighted variance of values of ordinary size is to
  the bit what it was. Found and corrected at step 52a of 0.11.0.
- **`variance` of values too small to square gave 0.** (From 0.2.0 to 0.10.0; open decision #362.)
  The variance of values near 1e-301 is near 1e-602, which no number holds, and 0, the nearest
  number, was printed without a note. It is now `NA` with the warning W0205, as the variance of
  values above about 1e154 has been since 0.2.0, weighted or not. Values that are all equal have a
  variance of 0, printed as before. `sd` of such values is right, and so is their variance once the
  unit is changed.
- **A wrong result, corrected.** From 0.3.0 to 0.10.0, `pdf`, `cdf`, `quantile` and `draw` of a
  negative binomial distribution given by its mean, `dist.negbinomial(size:, mu:)`, were wrong
  where the size was far above the mean. The probability of a success, size / (size + mu), was
  formed first and rounds towards one, so that the chance of a failure lost about 1e-16 times
  size / mu of itself. At a size of a million million and a mean of 1 the probability of nought
  came as 0.3678876 where it is 0.3678794, and at a size of 1e18 and a mean of 5 every count but
  nought had probability nought, where the probability of 3 is 0.1404. `dnbinom` and `pnbinom` of
  R 4.6.0 are right at both. An analysis is affected only if the size was more than about ten
  thousand times the mean, and in its sixth digit only from about ten thousand million times; a
  distribution given by `p:` is as it was. The two probabilities are now each a quotient of its
  own. Found when the families were compared with values of seventy digits at large parameters,
  and mended at step 50b of 0.11.0.
- **A wrong result, corrected.** From 0.3.0 to 0.10.0, `cdf` of a binomial distribution with
  `upper: true` lost digits where the probability of a success was minute, by about 1e-16 / p of
  the tail: `dist.binomial(n: 5, p: 1e-10).cdf(0, upper: true)` gave 5.0000004e-10 where
  4.999999999e-10 is right, as `pbinom` of R 4.6.0 gives. The function was read at 1 - p, which
  a number holds to sixteen digits of one and so to few of p. An analysis is affected only if it
  asked for the upper tail at a p below about 1e-4, and in its sixth digit only below about
  1e-10; the lower tail, the probabilities and the quantiles were right. The function is now read
  at p itself. Found by the same comparison, and mended at step 50b of 0.11.0.
- **The incomplete beta function was beyond its class at a very large parameter.** (From 0.3.0 to
  0.10.0; open decision #317.) Against values of seventy digits it lost up to 8.7e-9 at a hundred
  million against 2 and 2.5e-10 with both parameters a million million, and the validation record
  showed the limit under `dist.beta`, `dist.f`, `dist.binomial` and `dist.negbinomial`. The
  families added to it by rounding the argument they gave: at a parameter of a million million F
  was 1.4e-10 out and the probability of a binomial count 8.5e-10, as R 4.6.0 is in its tenth to
  twelfth digit there. From 0.11.0 the function, the four families' distribution functions and
  their densities and probabilities are within 1e-12 to a parameter of a million million (steps
  50a and 50b), and the limit has left the record.
- **The quantile of Student's t was a little beyond its class near 10,000 degrees of freedom.**
  (From 0.3.0 to 0.10.0; found at step 50a of 0.11.0.) From about 3,000 to 10,000 degrees of
  freedom and at probabilities near 0.1 and 0.2 it was up to 3.6e-12 from its value, against
  1e-12: `quantile(dist.t(df: 10000), 0.2)` gave -0.8416571791447 where -0.8416571791417 is
  right, as `qt` of R 4.6.0 gives. It was found from a number within 1e-4 of one, less one. It is
  now within 2.4e-15 from 5 degrees of freedom upwards (step 50c).
- **The inverse of the incomplete beta function did not arrive deep in an upper tail.** (From
  0.3.0 to 0.10.0; found at step 50a of 0.11.0.) Below a probability of about 1e-150 the search
  gave the place it had reached. No function of the engine asked for it there, so no result was
  affected. It arrives now, by the search in logarithms on the mirrored tail (step 50c). Where the
  root is below a hundred millionth, as it is beside a second parameter of a million million and
  more, one minus the mirrored root holds few of its digits, and the search is made on the root
  itself (step 68b, found when the surviving mutants of the pre-release run were read).
- **`import` read delimited text only, and `save` wrote CSV and TSV only.** (Since 0.1.0 and
  0.6.0; by the build order.) `import` now reads Arrow and Feather files, Parquet files, Excel and
  OpenDocument workbooks, Stata files of versions 102 to 119, JSON and JSON Lines, fixed-width
  text, and any of them packed with gzip or as a zip archive. A file whose bytes are of another
  kind than its name says is refused by its real kind (Z0612) and never read as text. `save`
  writes Parquet, Arrow, Stata and Excel files. A column of lists, of records or of bytes is kept
  in an Arrow file. What each does not take is under "As of 0.11.0".
- **The record of a run was provisional.** (Since 0.6.0.) The run record is of version 1: the
  seeds, the clock's readings, every file read and written with its hash, each statement's result
  hash, every message with those silenced and the reason, each pass of a loop, and the most memory
  held. `zeff runs` lists, shows and compares runs, `zeff run --replay` gives the clock's readings
  of the last run again, `zeff export replication` packs a project and `zeff verify` runs a
  package again and compares.
- **A script could write over its own inputs.** (Since 0.1.0; open decision #231.) A script
  writes into `output/` and the folders `zeff.toml` declares writable, and nowhere else. A file a
  run has read is not overwritten (Z0718), `.zeff/` is not read (Z0719), and a data root that
  opens the whole disk, the home folder or the project is refused (Z0720).
- **Calls that ended in an internal error.** `map`, `filter` or `reduce` given a value that is
  no function, as `map(xs, k)` after `let k = 3`, stopped the run with an internal error (from
  0.7.0). It is refused at the check (Z0401). Two runs that started together could each try to
  make `output/`, and the second stopped with Z0707. Each now takes the folder the other made.
- **Advice and messages that were not right, none of them a figure.** W0213 of `reliability`
  named the items to reverse by each item's correlation with the others, which on a scale of one
  strong item and several weak ones named the wrong items: it names the items whose loading on
  the first principal component is negative, as `psych` does, and following the advice once
  leaves nothing to advise (#329). `plot` on a result of `margins`, `confusion`, `calibration` or
  `reliability` called the result a test and sent the user to `reg`. A refused argument of a
  call was followed by a second error about the call's result, and the run showed the second.
  `fit.check` did not name a path that a regressor opens when the regressor is a mediator too.
  A note raised by a step inside a project function was printed under the call, as if the
  script had such a step: it is kept in the record under the function's name and not printed
  (#284). The pages of `coef` and its
  kin read as if `educ:female` could be written bare. Six help pages said of R, Stata or SPSS
  what the program does not do, the ties of `round` among them (#418).
- **A printed figure that read as nought.** (Open decisions #319, #334 and #307.) A standard
  error or a limit that is not nought is never printed as zeros: it is written to two significant
  digits, `(0.000050)`. So is a small value in `summary` and `aggregate`. The least and the
  greatest of a variable of whole numbers print whole in `summary`.
- **92 of the 173 works the functions cite named their authors by family name alone** (since
  0.10.0; #418). Each has its initials, and `zeff cite` writes the references of a project.

## Resolved at 0.10.0

- **A wrong result, corrected.** From 0.4.0 to 0.9.0, `reg` fitted an outcome whose values
  were all of very small size (near 1e-300) with the estimates right and every standard error
  0, every t infinite and R² undefined, under a note that the outcome did not vary; `ivreg`,
  from 0.8.0, did the same. The squares of the residuals are less than the arithmetic holds and
  were taken for nought. R's `lm` prints the same. An analysis is affected only if the outcome
  was in a unit that made every value smaller than about 1e-154. Such a fit is now refused
  (Z0803) with the advice to multiply the outcome by a power of ten; a fit that is exact stands.
  Found at step 48a of 0.10.0, when the correlation below was mended (open decision #362).
- **A wrong result, corrected.** From 0.3.0 to 0.9.0, `correlation` with `method: pearson`
  gave `NA`, with no note, for a variable whose values were all of very small size (near
  1e-300), though the variable varied: on the test file the coefficients are 0.036 and 0.078.
  R's `cor` gives `NA` too. From the same cause `skewness` and `kurtosis` (from 0.5.0) gave `NA`
  with a warning of "0 / 0", and `t_test`, `anova` and `variance_test` (from 0.7.0) refused
  such a variable as one whose values were all equal. The correlation, the skewness and the
  kurtosis are now computed on the values scaled and are right at both ends of the scale; the
  tests refuse such a variable under Z0803, as they refuse one too large, and say how to change
  its unit. Found by a review against R on 5 December 2026 and mended at step 48a of 0.10.0
  (open decisions #324 and #362).
- **A wrong result, corrected.** From 0.3.0 to 0.9.0, `quantile` of a distribution with a large
  first parameter gave a wrong value at a probability below about 1e-100: `quantile(dist.chi2(df:
  1000), 1e-250)` gave 5.6e16, where the value is 134.06, and `quantile(dist.beta(500, 0.5),
  1e-100)` gave 0.651 for 0.635; the quantile of Student's t at 1e-300 was wrong by half from 1,000
  to 400,000 degrees of freedom. The search for the root stopped after 200 steps and gave the place
  it had reached. An analysis is affected only if it asked for a quantile that far in a tail (beta,
  gamma, chi-squared, t and F, with degrees of freedom or a shape in the hundreds and more); a
  quantile that arrived before is the same to its last bit. Found when the families were compared
  with values of seventy digits for the validation record, and mended at step 46a2 of 0.10.0.
- **A wrong result, corrected.** From 0.3.0 to 0.9.0, `cdf` of a gamma, a chi-squared or a Poisson
  distribution was `NA` at about one value in five far above the shape, from a value of about 1e17
  (for the Poisson, a `lambda` that large): `cdf(dist.chi2(df: 3), 1e30)` was `NA` where the value
  is 1, and `cdf(dist.poisson(lambda: 1e30), 3)` was `NA` for 0. The terms of the continued
  fraction vanish there, and its test of arrival, a ratio of exactly one, was never met at the
  values whose reciprocal does not multiply back to one. The function is now 1 (for the Poisson,
  0) at every such value, as `pchisq`, `pgamma` and `ppois` of R 4.6.0 give. An analysis is
  affected only if it asked for the distribution function at a value above about 1e17; every
  value given before is the same to its last bit. Found when the survivors of the weekly mutation
  run were read, and mended at step 49a2a of 0.10.0.
- **A wrong result, corrected.** From 0.3.0 to 0.9.0, `quantile` of a gamma or a chi-squared
  distribution with a shape of about 1e11 or more (`df` of 2e11) gave a number where the list
  below promised `NA`: the place its search stood at when the function could not be computed.
  Near the centre that was the starting approximation, right to fifteen digits at a shape of 1e12;
  far in a tail it was wrong: the upper quantile at 1e-100 of a gamma distribution with a shape
  of 1e13 came as 9.99991e12, below the mean, where the value is 1.0000067e13. A quantile that
  lies where the function cannot be computed is now `NA`, and one that lies where it can (the
  upper half at a shape of 1e12, or far enough into the lower tail) is given and agrees with
  `qgamma` of R 4.6.0 to thirteen digits. A script is affected only if it asked for a quantile of
  such a distribution: where it had a number it may now have `NA`. Found and mended with the
  entry above, at step 49a2a of 0.10.0.
- **A wrong result, corrected.** From 0.4.0 to 0.9.0, `reg` kept a variable that the formula took
  out of a range: `productivity ~ age..tenure - distance` was fitted with `distance` among the
  regressors, under a note that the removal removed nothing; `ivreg` (from 0.8.0) and `glm` (from
  0.9.0) did the same. The model fitted had one regressor more than the one written, and the note
  said so in other words. A script is affected only where a formula took a variable out of a range
  written with `..`; such a formula now leaves the variable out, as section 7.1 of the Language
  Reference says. Passed on by the owner on 1 December 2026 and mended before step 34 of 0.10.0
  (noted beside open decision #292).
- **A wrong result, corrected.** From 0.4.0 to 0.9.0, `influence` gave a row that the fit passes
  through (an indicator that is one in that row alone) a huge Cook's distance and a studentized
  residual made of rounding, where its page says that such a row has neither: its leverage is
  0.9999999999999998 as a computer stores it, and was not taken as one. A leverage within ten
  rounding units of one is now one, as R's `lm.influence` takes it. The other rows of such a fit
  were right. Mended in passing at step 35 of 0.10.0.
- **A wrong result, corrected.** From 0.7.0 to 0.9.0, `t_test` under frequency weights whose total
  was above 2^53 (9,007,199,254,740,992), the largest count a number holds exactly, printed a count
  that had stopped there, no interval and "p = 1.000"; `anova` and `chi2_test` printed "p = NA". The
  fits refused such weights and nothing else did. Every function that takes weights now refuses the
  total, in the words the fits use. An analysis is affected only if its weights stood for more than
  nine thousand million million observations. Found on the edge-case dataset of extreme weights at
  step 46h of 0.10.0 (open decision #318).
- **The separation check gave no answer on one kind of large, exactly balanced design.** (Since
  0.9.0; open decision #226.) The program now passes over a column that prices to enter and has
  no row that could leave for it, which is rounding and not a way down; and a run that still
  ends without an answer, as on seventy balanced columns where thousands of steps do not move,
  is made again from weights that differ from row to row, which the theorem behind the check
  allows and which leave no column in balance. Designs of 40, 70 and 100 balanced columns are
  answered, and the same designs with one separating column added are refused with Z0803's
  direction, checked row by row. A design the check answered before is answered as it was.

- **`margins` took a slope through a term that jumps as if it were smooth.** (Since 0.9.0;
  open decision #227.) Where a row's value sits on a jump of a term whose slope is a central
  difference, `margins` now warns (W1009), names the term and counts the rows; the estimate is
  still printed, and the line under the table says how many rows are at a jump. A corner,
  where a term bends without jumping, is as before: the mean of the two slopes, and no
  warning.

- **A message raised inside a built-in written in Zeff named an inner function.** (Since
  0.5.0.) A text or a category given to `mad`, `iqr`, `skewness` or `kurtosis` was refused
  as "`median` needs a Bool, Int or Float" (or `quantile`, or `mean`), the function the body
  calls. The refusal now names the function the script called, where the variable is one the
  script gave.
- **Student's t with very many degrees of freedom lost its late digits.** (From 0.3.0 to 0.9.0.) Up
  to 400,000 degrees of freedom the tail lost about the degrees of freedom times 1e-17 (6e-12 at
  400,000), and above it the engine took a normal approximation that was wrong by up to 5e-7 of a
  far tail. Above 10,000 degrees of freedom the tail is now by Hill's expansion and agrees with
  values of seventy digits to 1e-13; at 10,000 and below it is bit for bit as before. Draws from
  `dist.t` with more than 10,000 degrees of freedom differ in their last digits from those of 0.9.0.
- **Calls that ended in an internal error, or never ended.** `to_long` on a frame with no rows (from
  0.6.0 to 0.9.0); a bare `NA` where a variable is named, in `mean`, `tabulate`, `t_test`, `label`,
  `dataset`, `lag`, `lead` and `diff`; and `zeff fmt` on a block whose last line is a comment that
  ends in a full stop, which was refused as a fault of Zeff with the file left as it was (0.8.0 and
  0.9.0; found by the fuzzing job). `wilcoxon_test` and `kruskal_test` under frequency weights that
  stand for hundreds of millions of rows took ten gigabytes, and Fisher's test of a 2 × 2 table with
  margins in the thousands of millions did not end: both are refused now (see "As of 0.10.0").
  `select(NA)`, `sort(NA)` and `drop(NA)`, which ran as if given nothing, are refused.
- **Two calls refused without cause, and two refused too late.** A distribution held in a record and
  called inside `add`, `w.add(q = f.d.quantile(p))`, was refused for want of `p:`. A block whose
  value begins with a minus sign was refused under two other codes than the one the specification
  gives (it is still refused: see "As of 0.10.0"). `curve()` without `type:`, and `size:` or
  `notes:` on the export of a table, were refused only when the script reached them, and are refused
  at the check, before anything runs (open decision #338).
- **Lines that said something untrue, none of them a figure.** The exact interval of `wilcoxon_test`
  was labelled with the level asked for, where the interval reaches another: the label gives the
  level reached. `ks_test(estimated: true)` named one approximation for every p-value, where above
  0.1 it is another's. The note on rows dropped named variables that held no missing value. `Inf` in
  a tested variable was refused as "too large to compute with" and is refused by its rows (Z0223).
  `chi2_test` blamed the sum of `p:` for a share that was not positive. The help of `t_test` said
  that its interval for Hedges' g agrees with the exact one to the third decimal, and
  `proportion_test(ci: exact)` did not say that its p-value is the score test's. A table of `report`
  in LaTeX carried the codes and backticks of its notes. The usage line of a help page
  read `PI()` and `E()` for the two constants. In the sample `plots`, the line "at the mean" of figure 9 stood at
  3.02 where the mean is 2.987 (since 0.7.0), and nine comments of the samples promised what the
  output does not show. (Open decisions #325, #326, #335 and #338; found by the reviews against R of
  December 2026 and by the readers of the samples.)
- **The 61 help pages that were not of the quality of the rest are revised**, and the list of them
  is closed (open decision #103): every page now carries what release 0.8.0 asks. At the read of all
  274 pages that followed, 72 were mended, about twenty of them for a sentence that a run of the
  engine or of R contradicts: among them that `percent:` of `tabulate` is refused for one variable,
  that R's `nchar` gives 2 for a missing value, two sentences on Stata's bandwidth under `density`,
  and that the likelihood measures of a fit are `NA` under sampling weights. The Stata column stays
  written from Stata's documentation and not run (see "As of 0.10.0").
- **`curve` drew the ROC curve alone.** (Since 0.9.0; open decision #218.) `curve(type: pr)` draws
  precision against recall, the area under the ROC curve has DeLong's interval, and `calibration`
  compares observed and predicted shares in groups.
- **One digit of F on NIST's hardest analyses of variance.** `anova` and `posthoc` take the
  group means about a constant, the first value of the outcome: SmLs07 to SmLs09 agree to 4.4, 4.2
  and 4.2 digits in F where they agreed to 3.3, 3.3 and 3.2 (over all their certified values the
  least digits are 4.0, 3.9 and 3.9, from 3.3, 3.3 and 3.1), and the other eight problems gain up
  to a digit (AtmWtAg 10.2 from 8.8). What remains is the limit of the stored values,
  kept in the list above.

## Resolved at 0.9.0

- **A wrong result, corrected.** From 0.4.0 to 0.8.0, `compare` took two regressions to be on
  the same rows whenever their frames had as many rows and the same places in them were used,
  and did not ask whether the two were fitted to the same data. Three kinds of pair were
  compared where the function promises a refusal (Z0416). Two regressions of different
  outcomes on one frame: on the first 9,000 complete rows of the shipped wages,
  `log(wage) ~ educ` against `wage ~ educ + exper` printed F(1, 8,997) = -8985.04, p = 1.000.
  Two regressions fitted to different frames of one size, such as the two halves of a frame or
  two samples: an F of 928.53 where the same rows give 1,238.34 (R's `anova` compares such a
  pair as well). And two regressions on the same rows under different weights, or one weighted
  and one not: weights read as counts against precision weights printed F = 339,304.58 on 8,997
  degrees of freedom. An analysis is affected only if it compared such a pair: two models
  fitted to one frame with the same `weights:`, which is the usual case, were compared rightly
  and print as before. Corrected at step 42c4b7 of 0.9.0: the outcome of every row used is set
  against the other fit's, and the weights and their kind, and each case is refused in its own
  words. `compare` of two `glm` fits, new at this release, had the first two faults before it
  was released (a chi-squared of 0.00, p = 1.000). Found while the wording of one of its
  refusals was being mended.
- **The gaps that the review against R met**, listed at 0.8.0 with a way round each, are closed,
  each as its open decision recommends: the length of each text value, `n_chars` (#165, step
  31a); a row number, `row_number()` (#167, step 31b); a count of missing values across
  variables in each row, `row(vars, stat: n_missing)` (#166, step 31c); one value taken out of
  a column, `x[i]`, `first` and `last` (#168, step 32a); a column guessed as whole numbers on
  import that meets a decimal further down, now read as Float with a note (#169, step 32b);
  the six smaller refusals (#170, step 33); and the six printed layouts (#171, step 34): a
  coefficient of `report` that printed as `0.000` is written to two significant digits with
  its sign, `labels:` reaches the parts of an interaction, degrees of freedom have thousands
  separators, a facet of a number is titled `kids = 0`, hypotheses too long for the page have
  their symbols under their words, and `estimates()` of a t-test gives the standard error.
  Each was an error or a layout, never a wrong number. Printed output changed with the
  layouts, and the release notes say where.
- **A warning repeated word for word in the passes of a loop** was printed in every pass. It
  is said once, with the count of passes, as a note has been since 0.8.0 (#149, step 30).
  Warnings of two statements are still two. Listed since 0.8.0.

- **A test said nothing of a row its weight left out.** Under `weights:`, a row whose weight was
  missing or zero was left out of `t_test`, `wilcoxon_test`, the one-way `anova`,
  `kruskal_test`, `chi2_test`, `fisher_test` and `proportion_test` without a word, so the note
  on the rows dropped counted too few: 26 where 29 were left out, in a weighted t-test on the
  wages of 2019. The N of the table and every figure of the test were right. The note counts
  such rows and names the weight, and says how many rows a zero weight left out (step 40b).
  From 0.7.0 to 0.8.0.
- **Three calls that were refused or failed without cause.** `update(x = NA, where: …)`, typed
  or alone, was refused with a message that advised the very form it refused (step 38e).
  `merge` with `suffixes:` kept a panel declaration that named a variable the suffix had
  renamed; the declaration is dropped with a note (step 38e). `x.attempt()`, the method form,
  ended in an internal error or let the failure through; it is `attempt(x)` (step 42a). Each
  was an error or a wrong header, never a wrong number.
- **84 help pages were brought to the quality of the rest**: those of `data`, `datasets`, `dist`
  and `stats` (steps 38a1 to 40), of the 145 listed at 0.8.0. The 61 that remain are in the
  section of 0.9.0.
- **The exact rank-sum test on heavily tied samples took minutes.** Two groups of 38 and 36
  scores on a scale of five took two minutes in the test build; a run of equal shifts is now
  counted once (step 42d), and they take a quarter of a second in the released build. The
  figures did not change. What remains slow is in the section of 0.9.0. Since 0.7.0.

## Resolved at 0.8.0

- `winsorize` warned twice and named `value`, the column of its own body, where the script's
  variable was meant, and refused a share outside 0 to 0.5 through an `assert`. Since step 8o a
  built-in written in Zeff names the argument as the script wrote it and its warning is said
  once: `warning[W0201]: 211 rows with NA in wage were skipped`; the share is refused with
  Z0401 and the reason. Listed since 0.6.0.
- **Wrong results, corrected, none of them in a released version unless said.** A count
  distribution truncated beside a whole number ended in an internal error (0.8.0 only, step
  20n). With no more clusters than instruments the first-stage F and the Kleibergen–Paap F of
  `ivreg` printed numbers of seventeen digits; fixed effects that leave no residual degree of
  freedom ended in an internal error, in `reg` since 0.6.0; a dropped instrumented regressor
  was still counted in the statistics of the first stage (steps 24a2a and 24a2c). The
  probability of a truncated distribution close to its bound kept five digits where thirteen
  are right, since 0.3.0 (step 20i). `wilcoxon_test` stored every pair of two groups, 662 MB
  for the shipped wages by sex, and now stores none (step 20d).

## Resolved at 0.7.0

- The pages of the built-ins written in Zeff list the warnings and errors they can raise, and
  no others (listed at 0.5.0 as listing more than they can raise). Each of the fourteen carries
  the codes of the functions it calls that its body cannot raise, with the reason, and the codes
  of its own operators and conditions; the tests raise every code left on a page through the
  function, and no test raises one a page leaves out. Since step 32f; open decision #139.
- **A wrong result, corrected.** From 0.5.0 to 0.6.0, `mad`, `skewness` and `kurtosis` gave a
  wrong number on a frame that had a variable called `centre`, whatever variable was asked for:
  the bodies bound that name and used it inside a method of the frame, where the frame's
  variable came first. The run carried the warning W0102 ("`centre` is both a variable of data
  and a binding; the variable was used") and no error. `skewness` and `kurtosis` of a variable
  itself called `dev2` were also wrong, under a note that `dev2` replaced a variable. An
  analysis is affected only if its data had a variable of one of those two names and it called
  one of the three functions; such a run printed the warning or the note. Corrected at step
  32d of 0.7.0: on every other frame the three give the same bits as before. `iqr`, `center`,
  `standardize`, `winsorize` and `quantile_group` were not affected.
- A loop over a range walks it: `for i in a..b` and `[for i in a..b { ... }]` take the next
  number at each pass and hold one item (listed at 0.5.0 as holding every item before the first
  pass, 184 bytes each, 1.8 GB for ten million passes). A loop of three million passes now runs
  in 24 MB; it begins at once and can be cancelled before its first pass; the results and the
  draws of every pass are the same. Under a memory budget such a loop counts one item, and a
  list built by one counts its values with the room a growing list takes. Since step 38g.
- **A wrong result, corrected.** From 0.3.0 to 0.6.0, `correlation` with `method: pearson`
  printed a coefficient of 0.000 for a variable that held a value above 1e150 in size, whatever
  the data: the products of the deviations overflowed. R prints the same. An analysis is
  affected only if a variable had such a value, which is seldom a measurement and often a code
  for a missing value that was not declared. `t_test` and the one-way `anova`, new at 0.7.0,
  had the same fault before they were released (a standard deviation of `Inf`, t = 0, p = 1;
  an F of `Inf`). The three now refuse the variable (Z0803), as `reg` and the factorial `anova`
  do, and at 1e150 itself give what the same data give at their ordinary size. Found by the
  mutation job at step 40a of 0.7.0, through a mutant of `anova` that no test caught.
- `zeff run` says why it will not run when the engine's own registry does not build (found at
  step 38d of 0.7.0: it ended with exit code 2 and printed nothing, where `zeff check` printed
  the reason). Only a development build can be in that state. Since step 40c: the command looks
  at the registry first, as `zeff check` does.
- `iqr`, `mad`, `skewness` and `kurtosis` take a frame that has a variable called `var` or
  `type` (listed at 0.6.0 as refused with Z0106), and a function of a project gives the same
  result whatever the variables of the frame it is given are called (listed as depending on
  them: Z0106 for a parameter, the variable under the warning W0102 for a `let`). Inside the
  body of a function the names the function binds come first, inside a frame's methods too; a
  script is unchanged. Since step 38c; open decision #140, option A.
- A function written in a script sees, by its short name, a module function the script brought
  in with `use` (listed at 0.6.0 as refused with Z0103 unless written `checks::positive(x)`):
  the script's `use` lines are read before the bodies of its functions, so a body sees what the
  top level sees, as section 5.3 of the Language Reference says. Since step 38b.
- A misspelt name is compared with the project's own functions (listed at 0.6.0 as compared
  with the engine's alone): after `use functions::clean`, `twise(2)` is answered with "did you
  mean `twice`?". A public function of a module the script has not brought in is answered with
  the `use` line that brings it in, and a private function of another file with the reason it
  is not seen. Since step 38b.
- The examples of a module function's page are run: `zeff test` runs every `/// >` example of
  every function of `functions/` in the project and compares what it prints with the lines under
  it (listed at 0.5.0 as parsed and syntax-checked but not run). Since steps 32a and 32b.

## Resolved at 0.6.0

- A `Var` parameter of a project function is checked at `zeff check`, against the frame the
  function uses it with, when that frame's columns are known (listed at 0.5.0 as checked only
  when the statement runs). Since step 20, the schema pass.

## Resolved at 0.4.0

- `label`, `category` and `recode` attach labels, value labels and categories from a script
  (listed at 0.2.0 as missing). A CSV still carries none, as its import note says; a labelled
  variable prints its labels, and its stored number is what computes.

## Resolved at 0.2.0

- `by:` on every statistic, on `summary` and on `describe` (listed at 0.1.0 as missing).
- `thousands:`, `encoding:`, `quote:` and `decimal:` on `import` (listed at 0.1.0 as missing).
