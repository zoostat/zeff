# Specification changes

While the specification freeze is in force (open decision #40), the normative text in `docs/spec/` changes only to correct an error found while coding. This file logs every such change with the date, the section and the reason.

| Date | Document and section | Change | Reason |
| --- | --- | --- | --- |
| 18 October 2026 | Language Reference, section 11 (the Z0701 example) | The marker under `"../shared/wages.csv"` had 22 carets; it now has 21. | The marked text, with its two quotation marks, is 21 characters long. Found when the diagnostic renderer was tested against the specification's printed examples (step 5 of release 0.1.0); the other nine examples reproduce exactly. |
| 18 October 2026 | Help examples, the `where` page (`zeff_help_examples.md`) | In the last example the note printed before the value `7902`; it now prints after it. | Section 10.2 of the Language Reference says that warnings and notes print under the output they belong to, and the engine prints them so; the example was the one place in the documents with the other order. Requested by the owner after the example runner of step 14 made the order visible. |

## 18 October 2026 — zeff_risk_register.md, summary table and a new review section; zeff_functions.csv, status column

The register's first scheduled review, at the close of 0.1.0, as the register itself and the standing release procedure require: the ratings of R2, R4, R7, R9 and R12 updated with the figures measured, a dated review section added, no risk added. In the catalogue, the status of the ten functions of 0.1.0 changed from `planned` to `implemented`. Neither is a change of normative language text.

## 18 October 2026 — zeff_open_decisions.md, status, summary table and entries #40 to #44

The owner's decisions at the close of 0.1.0 recorded in the register: #40 to #44, each as recommended. The register is the place the freeze itself names for design questions; no normative text changed. The accepted codes go into section 11 of the Language Reference at 0.3.0, when the freeze ends.

## 18 October 2026 — zeff_open_decisions.md, new entry #46

Two provisional diagnostic codes for expressions over values (Z0221, Z0222), recorded as an open decision with deadline 0.3.0, as the freeze requires; no normative text changed.

## 18 October 2026 — zeff_open_decisions.md, entry #45

The owner's decision recorded in the register: a warning under a result prints without its code until the pragma of 0.7.0, with the code in `--format json` and the explained-code pages. No normative text changed.

## 18 October 2026 — zeff_engine_specification.md, section 2.1, "The console"

The sentence on the session script said a second `let m` in the console is refused. Section 3.1 of the Language Reference says a later `let` shadows the earlier one, and the console runs its session as a script, so the two texts disagreed. The sentence now reads "a later `let m` shadows the earlier one, as in any script". Found while coding step 9 of 0.2.0; the Language Reference is the authority on the language.

## 19 October 2026 — zeff_functions.csv, row 97 (`import`), usage

The usage of `import` lacked `quote: Str`, although section 6.1 of the Language Reference names `quote:` among the options of delimited text ("Delimited text | `delim:` (`;` and tab detected), `header:`, `skip:`, `quote:`, `decimal: ","`"). The option is added to the usage after `delim: Str`, since the registry refuses a parameter the usage does not list. Found while coding step 14 of 0.2.0.

## 19 October 2026 — zeff_risk_register.md, summary table and a new review section; zeff_open_decisions.md, status

The register's second scheduled review, at the close of 0.2.0: R1 lowered to Medium likelihood with the figures measured, the other ratings confirmed, a dated review section added, no risk added. The open-decisions register gains a status line saying that nothing fell due at this release and that #46 is due at 0.3.0. Neither is a change of normative language text.

## 19 October 2026 — zeff_functions.csv, row 426 (`dist.mixture`), usage

The usage was written `dist.mixture([d1, d2, ...], probs: List)`, an example literal in the place of the first parameter, where every other row names its parameters (`name(required, optional: Type = default)`, section 9); the help contract's check that a page documents every parameter of the usage therefore had no name for the list of components. Corrected to `dist.mixture(parts, probs: List)`. Found at release 0.3.0, step 10.

## 21 October 2026 — zeff_functions.csv, rows 506 to 524 added; zeff_open_decisions.md, new entry #53

Nineteen roadmap rows added, release "after 1.0", from a review of the method catalogue against what a reviewer expects beside its neighbours: seven classical tests (`levene_test`, `bartlett_test`, `mcnemar_test`, `cochran_q_test`, `friedman_test`, `sign_test`, `jarque_bera_test`); two residual diagnostics (`durbin_watson`, `ljung_box_test`); two classification diagnostics on binary fits (`roc`, `confusion`); inequality and concentration measures (`gini` as reducer and by group, `theil`, `atkinson`, `herfindahl`, `lorenz`); `rolling`; and `bland_altman`. No name of 1.0 changes and no release row of section 14 changes: roadmap rows after 1.0 are additions the plan allows. Two further suggestions that are options, not functions, are recorded as open decision #53.

## 21 October 2026 — zeff_functions.csv, rows 525 to 528 added

Four multivariate tests added as roadmap rows, release "after 1.0": `manova` (in the list-of-outcomes spelling that open decision #2 recommends, so the row does not pre-empt the decision), `hotelling_test`, `box_m_test` and `mardia_test`. Additions only; no name or release row of 1.0 changes.

## 22 October 2026 — zeff_language_reference.md, section 11; zeff_open_decisions.md, #40 and #46

Section 11 gains a table of the codes numbered while the engine was built: Z0301, Z0303, Z0304 (#41), Z0712 to Z0715 (#42), Z0103, Z0105, W0101, Z0401, Z0404 to Z0409 (#43), W0201, W0204 (#44), Z0221, Z0222, Z0410, W0102 (#46), and Z0413 and Z0111 from the distributions. Reason: each of those decisions asked for its numbers to be added to section 11 once the freeze ended, and the owner took #46 and ended the freeze (#40) on 22 October 2026. The register's rows and decision texts record both, and its status line is added. No behaviour changed; every code was already in use and has its message snapshot and explained page.

## 22 October 2026 — zeff_risk_register.md, status line, R3 mitigation and a new review section

The register's third scheduled review, at the close of 0.3.0: every rating confirmed; R3's mitigation extended with reference parameters from 1e7 to 1e12 and a fuzz target for extreme parameters, after the review before the tag found faults the ordinary grids could not see; R9's first early warning recorded (the weekly mutation run outgrew one runner); R12 noting the end of the freeze; no risk added. A non-normative edit.

## 23 October 2026 — zeff_open_decisions.md, summary table and status

At the start of release 0.4.0 the summary table gains the rows of #47 to #53, which were recorded as entries on 21 October 2026 without a row each; the deadlines are those of the entries (#47 to #50 and #52 at 0.4.0, #51 at 0.6.0, #53 at 1.1), where the status line of 22 October and the 0.3.0 notes said "#47 to #53 by 0.4.0". A status line records the start of the release. A non-normative edit; no decision is taken by it.

## 23 October 2026 — zeff_open_decisions.md, status, summary table and entries #30, #47 to #50 and #52

The owner's decisions after step 1 of release 0.4.0 recorded in the register: #30, #47, #48, #49, #50 and #52, each as recommended; #51 and #53 wait for their own deadlines. The register is the place the decisions belong; no normative text changed. What each decision asks of the engine is in `docs/releases/0.4.0.md` (steps 2, 8 and 21) and `docs/decisions.md`.

## 23 October 2026 — zeff_functions.csv, rows 36 (`to`) and 37 (`is`), usage

The usages were written `x.to(Type)` and `x.is(Type)`, the parameter's type where every other row writes the parameter's name (`name(required, optional: Type = default)`, section 9), so the registry, which checks each registered parameter against the usage, had no name for the type argument; the same slip as `dist.mixture`'s at 0.3.0. Corrected to `x.to(type)` and `x.is(type)`. Found at release 0.4.0, step 4.

## 23 October 2026 — zeff_functions.csv, rows 122 (`label`) and 123 (`recode`), usage

The usages were written `data.label(var, [code => ""text"", ...])` and `data.recode(var, [old => new, ...])`, an example literal where every other row writes the parameter's name (section 9), so the registry had no name for the second argument of either; the same slip as `dist.mixture`'s at 0.3.0 and `to`'s at step 4. Corrected to `data.label(var, labels)` and `data.recode(var, mapping)`, as the owner's decision on question 6 of release 0.4.0 says. Found at release 0.4.0, step 6.

## 23 October 2026 — zeff_language_reference.md, section 5.6, a row for W0206

The owner's decision on question 6 of release 0.4.0 makes a key of `recode` that is no value or level of the variable a warning naming it, as forcats warns; the table of section 5.6 had no row and no code for it. A row is added with the code W0206, the next of the W02xx family (types and values), the warning carrying on with the other keys applied. The specification freeze ended at 0.3.0; the row implements a decision the register records and settles nothing else.

## 23 October 2026 — zeff_language_reference.md, section 4.1 ("Models"): the code of an `Inf` in a model variable

Section 4.1 makes `Inf` in a model variable an error listing the rows but gives it no code, and section 11 lists none. The model matrix of release 0.4.0 (step 8) raises it as Z0223, the next code of the Z02xx family (types and values), where an infinite value in data belongs; the row of section 4.1 now names it. The specification freeze ended at 0.3.0; the code settles nothing else.

## 23 October 2026 — zeff_functions.csv, row 238 (`reg`), usage

The usage was written `data.reg(y ~ x1 + x2, fe: fe1 + fe2)`, an example where every other row writes the parameters' names (section 9), so the registry had no name for the formula and none of the options of section 6. Corrected to `data.reg(formula, fe: Terms, se: classical | robust | hc2 | hc3, cluster: Var, weights: Var, weight_type: frequency | analytic | sampling = sampling, level: Float = 0.95)`, the options of section 6 and the `fe:` of section 7.1 (`bootstrap` joins `se:` at 1.1, as section 6 says). Found at release 0.4.0, step 10.

## 23 October 2026 — zeff_language_reference.md, section 11: the codes Z0801 and Z0802

Section 5.6 makes a model that cannot be estimated a Z08xx error with the diagnosis, and section 11 names only Z0803 (separation) and Z0804 (under-identification). The first regression of release 0.4.0 (step 10) assigns Z0801 to a model with no row left after the rows with `NA` are dropped and Z0802 to a model with no residual degrees of freedom or no regressor at all, and section 11's table gains a row naming them. The freeze ended at 0.3.0; the codes settle nothing else.

## 23 October 2026 — zeff_language_reference.md, section 4.1 ("Weights"): the code of a negative weight

Section 4.1 makes a negative weight an error listing the rows but gives it no code. The variance layer of release 0.4.0 (step 11) raises it as Z0224, the next code of the Z02xx family after Z0223 of step 8; the row of section 4.1 now names it. The freeze ended at 0.3.0; the code settles nothing else.

## 23 October 2026 — zeff_language_reference.md, section 11: the code Z0414

Section 3.7 ("Resolution by parameter type") says a term name is looked up in the result's model matrix, and section 4 that a `Term` is checked against the result, but neither gives the error a code. Step 12 of release 0.4.0 assigns Z0414, the next free code of the Z04xx family (arguments), to a term name the result does not have, listing the fit's terms; a test's result has no terms, so a term asked of one is the same code. The row is added to the table of codes numbered while the engine was built. The checklist calls the code provisional; the change settles nothing else.

## 23 October 2026 — zeff_language_reference.md, section 11: the code Z0716

Section 3.8 says `.export()` writes a table and the catalogue (row 165) that the format comes from the extension, but neither gives a code to a path whose extension names no format. Step 13 of release 0.4.0 assigns Z0716, the next free code of the Z07xx family (projects and paths), to an export path with no extension or with one Zeff does not write, the formats listed in the message; the row is added to the table of codes numbered while the engine was built. The checklist calls the code provisional; the change settles nothing else.

## 24 October 2026 — zeff_language_reference.md, section 11: the code W0207

The checklist of release 0.4.0 (step 16) has `predict` give `NA` with a warning for a row of new data whose level the fit never saw, a condition the specification describes without a number (one of those listed for open decision #54's successors). Step 16 assigns W0207, the next code of the W02xx family (types and values), and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 24 October 2026 — zeff_language_reference.md, section 11: the codes Z0415 to Z0417

The checklist of release 0.4.0 (step 18) refuses a nonlinear restriction given to `test`, a `compare` of models on different rows or not nested, and an expression `derive` cannot differentiate, three conditions the specification describes without a number (listed among those for open decision #54's successors). Step 18 assigns Z0415, Z0416 and Z0417, the next codes of the Z04xx family (arguments), and adds their rows to the table of codes numbered while the engine was built. The change settles nothing else.

## 24 October 2026 — zeff_testing.md, new section 6: the benchmark suite

Open decision #52, decided on 23 October 2026 (option B), asked for the benchmark suite to be written into a new section of the testing handbook once the freeze allowed it, and step 21 of release 0.4.0 builds the suite. Section 6 describes it: the four cases (`import`, `summary` and `mean` by a group, `reg`), the three sizes, the generated data, the digest checked before each timing, where the suite runs and that it reports rather than fails, with the targets of open decision #30 set from the first measurements. The row "Benchmarks" of section 1 keeps its 5 per cent rule as the aim once the public suite exists; until then section 6 governs. No other text changes.

## 30 October 2026 — zeff_language_reference.md, section 11: Z0803 names the outcome too small as well

The formula fuzz target of step 22e (release 0.4.0) found that an outcome of 1e-300 against a regressor of 1e16 has an estimate below the smallest normal number (2.2e-308), which keeps a few digits only, and that the fit's self-check then reported an internal error. The engine now refuses a fit with such an estimate with the same code Z0803, whose row names the second condition (the outcome too small against its regressors); a regressor below 1e-150 in size was already dropped with a note. Provisional, as every code of that table.

## 24 October 2026 — zeff_language_reference.md, section 11: the code Z0803

The formula fuzz target of step 21 (release 0.4.0) found that an outcome above about 1e154 in size, whose square cannot be represented, left `reg` with an infinite residual sum of squares and an internal error. The engine now refuses such an outcome with Z0803, the next code of the Z08xx family (estimation), and drops a regressor of that size with a note, as it drops one below 1e-150; the row is added to the table of codes numbered while the engine was built. Provisional, as every code of that table.

## 24 October 2026 — zeff_language_reference.md, section 11: Z0802 names one more condition

The formula fuzz target of step 21 found that an observation with leverage one (a category level with one observation, under a model without an intercept) made HC2 and HC3 divide by zero and end in an internal error. `reg` now refuses `se: hc2` and `hc3` in that case with Z0802, whose row gains the condition; no new code.

## 24 October 2026 — zeff_language_reference.md, section 4.1 (Weights): Z0224 names one more condition

The formula fuzz target of step 21 found that weights more than about 1e150 apart (a sampling weight of 1e300 beside ordinary ones) underflow the rows with the small weights into noise, which the variance layer's self-checks reported as an internal error. `reg` now refuses such weights with Z0224, the code of a negative weight, naming the two extremes; the Weights row of section 4.1 gains the condition (the code has no row of its own in section 11's table, which lists Z0221 and Z0222 of its family). A correction found while coding, under the freeze.

## 28 October 2026 — zeff_open_decisions.md, status, summary, notes on #3 and #20, entries #55 to #66; zeff_engine_specification.md, section 14.1

The owner's requests of 28 October 2026 for later capabilities (psychometric and other latent-variable models; Bayesian models in the manner of Stan and BUGS; machine learning from stacking to deep and reinforcement learning) were checked against both volumes and the catalogue. The register records the owner's decision #55 (results stay bit-identical; large and pretrained models reach a result only through packages under the determinism contract, frozen files whose hashes the run records, or `external`) and eleven open questions, #56 to #66, each with its options, a recommendation and a deadline; #3 and #20 gain a note pointing to the entries that build on them. Section 14.1, which is not normative, extends its Measurement and Bayesian rows, adds a row for prediction and decisions, and adds a sentence on the routes of #55 to its Engine paragraph. No rule of either volume changes: the wording that #55 and #64 call for waits for their deadlines.

## 30 October 2026 — zeff_open_decisions.md, status, summary rows and entries #4, #5, #13 and #17

The owner took the four decisions due by 0.5.0 on 30 October 2026, each as recommended, when release 0.5.0 opened (step 1 of `docs/releases/0.5.0.md`): no variadic parameters in `fn` (#4); `equal(a, b)` in `core` (#5); `iterate` adopted with the catalogue's default `max: Int = 1000` (#13); panels before tests and plots (#17). A status paragraph, the summary rows and a decided line under each entry record them. Non-normative.

## 30 October 2026 — zeff_functions.csv, row 529; zeff_engine_specification.md, sections 8.2, 9.2 and 14; zemp_specification.md, section 11

Open decision #5, taken on 30 October 2026, adds `equal(a, b)` to `core` at 0.5.0: catalogue row 529 (Collections, exact, Rust, `R identical()`). The counts follow: `core` has 69 functions in 1.0 (68 before), 1.0 has 258 (257), of which 228 in Rust (227); 244 of the 258 ship by 0.7.0 (243 of 257); the 0.5.0 row of section 14 lists 33 functions with 14 collection functions (32 and 13); the Zemp Specification's scale line reads 258 functions, 170 tagged only `general`, 506 in all (257, 169, 505). A decision recorded in the register, not a correction.

## 30 October 2026 — zeff_language_reference.md, section 11: the code W0208

Section 5.1 says that a `case` without `_` gives `NA` in the rows no arm matched, "and a warning gives the count", without a number. Step 2 of release 0.5.0 assigns W0208, the next code of the W02xx family (types and values), and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 30 October 2026 — zeff_language_reference.md, section 11: Z0222 names a record's fields as well

Step 4 of release 0.5.0 brings the spreads of section 3.4 (`..opts` in a call, `..r` in a record). A record field written twice, or supplied by two spreads, is a condition the text describes nowhere; it takes Z0222, the code of a mapping key written twice, whose row gains the condition. A field written out beside a spread overrides the spread's, as section 3.7 says of arguments. No new code.

## 30 October 2026 — zeff_language_reference.md, section 11: the code W0209

Section 3.7 ("Failed values") says that a method called on a binding that may hold a `Failed` value is a check-time warning unless the call is guarded by `x.is(Failed)`, without a number. Step 5 of release 0.5.0 assigns W0209, the next code of the W02xx family (types and values), and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 30 October 2026 — zeff_language_reference.md, section 11: the code Z0225

Sections 3.7 ("Inference") and 5.3 say that a function's result must match its declared return type, without a number. Step 6 of release 0.5.0 assigns Z0225, the next code of the Z02xx family (types and values), for a body or a `return` whose type is not the declared one, or that gives nothing where a value is declared, and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 30 October 2026 — zeff_language_reference.md, section 11: the code Z0323

Section 5.3 says that a module file holds only `///` text, `fn` definitions and `use` lines, and section 3.6 that `use functions::clean` names the file `functions/clean.zeff`, without numbering a file that breaks either rule. Step 8 of release 0.5.0 assigns Z0323, the next code of the Z03xx family (syntax and layout), for a statement in a module file and for a file whose name is not a name of the language or is a package's, and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 30 October 2026 — zeff_language_reference.md, section 11: the code Z0418

The catalogue's row for `seq` (row 54) says that a zero step or a step of the wrong sign is refused, without a number. Step 13 of release 0.5.0 assigns Z0418, the next code of the Z04xx family (arguments), for a `seq` that cannot be built: a zero step, a step pointing away from `to`, an argument that is `NA` or infinite, or a count above ten million values, and adds its row to the table of codes numbered while the engine was built. The change settles nothing else.

## 31 October 2026 — zeff_functions.csv, rows 56 and 58: the layer of `fill_missing` and `n_missing`

The catalogue planned `fill_missing` and `n_missing` in Zeff. A function written in Zeff names one type per parameter (section 3.4, `type`), and the loader of release 0.5.0, step 9, checks a scalar parameter in its column forms only: `fill_missing(x, value)` takes a value of any scalar type, Bool, Int, Float or Str, and `n_missing(x)` a list or a column, which no single-typed parameter covers. By the ruling of the 0.5.0 checklist, each is written in Rust at step 15, its `layer` corrected to Rust with the reason in the notes column, and the missing piece, a parameter of several types in a Zeff signature, is open decision #68 with the deadline 0.7.0. The change settles nothing else; the count of functions written in Zeff in section 8.2 of the Engine and Project Specification (30) is reviewed at the close of the release.

## 31 October 2026 — zeff_functions.csv, rows 136 and 137: the layer of `row_mean` and `row_sum`

The catalogue planned `row_mean` and `row_sum` in Zeff. Both stand inside `add` or `update` and read the variables named from the frame whose method encloses the call; a function written in Zeff sees its parameters and other functions only (section 5.3 of the Language Reference, "Scope"), so a body has no handle on that frame and cannot be written without a door the language does not have. By the ruling of the 0.5.0 checklist, each is written in Rust at step 17, its `layer` corrected to Rust with the reason in the notes column, and the missing piece, access to the enclosing frame from a Zeff-written built-in, is open decision #69 with the deadline 0.7.0. The change settles nothing else; the count of functions written in Zeff in section 8.2 of the Engine and Project Specification is reviewed at the close of the release.

## 31 October 2026 — zeff_functions.csv, row 121: the layer of `drop_missing`

The catalogue planned `drop_missing` in Zeff. Its contract is a fold of `where(!is_missing(v))` over the variables with one note naming the rows dropped and the variables (`228 rows with NA in educ or exper dropped`, the form decided for the release); a body written in Zeff has `warn`, which prints a warning and not a note, and no way to write the variables' names into a text, so the note cannot be produced without a door the language does not have. By the ruling of the 0.5.0 checklist it is written in Rust at step 18, its `layer` corrected to Rust with the reason in the notes column, and the missing piece, a note raised from a Zeff-written built-in with variable names as text, is open decision #70 with the deadline 0.7.0. The change settles nothing else.

## 31 October 2026 — zeff_functions.csv, row 248: the layer of `vif`

The catalogue planned `vif` in Zeff. Its contract is 1 / (1 − R²ⱼ) from the regression of each column of the fitted design on the others, and no method of the result interface gives a script the design a fit used (section 8.1, rule 5 lists the interface; the 0.5.0 checklist named `vif` as at risk for this reason), so it cannot be written in Zeff without a door the language does not have. By the ruling of the 0.5.0 checklist it is written in Rust at step 21 on the Gram matrix of the kept design, which the fit value now carries (`gram`, `inverse_gram`, from the scaled R factor at the fit), its `layer` corrected to Rust with the reason in the notes column, and the missing piece, the fitted design through the result interface, is open decision #71 with the deadline 0.7.0. The change settles nothing else.

## 31 October 2026 — zeff_engine_specification.md, section 14, the 0.5.0 row; zeff_functions.csv, row 153

The 0.5.0 row of section 14 counted "17 functions written in Zeff (and `summary` rewritten in Zeff)". At step 22 the rewrite of `summary` met the limit the checklist named at the release's start: a `summary` builds a `Table` with a title, formatted counts and decimals, a `by:` column and one combined warning, and the language of 0.5.0 has no table constructor (the first, `aggregate`, arrives at 0.6.0), no formatting of numbers into text, and no coded warning from a function. By the fallback the checklist wrote for this case, the Rust body stays, the row now reads that the 17 functions were written in Zeff where the language expresses them (11: `clamp`, `logit`, `inv_logit`, `assert`, `between`, `center`, `standardize`, `iqr`, `mad`, `skewness`, `kurtosis`) and in Rust otherwise (6: `fill_missing`, `n_missing`, `row_mean`, `row_sum`, `drop_missing`, `vif`, open decisions #68 to #71), with `summary` in Rust until a table constructor exists (open decision #72, deadline 0.6.0); row 153's `layer` returns to Rust with the reason in its notes. The count "30 in Zeff" of section 8.2 is reviewed at the close of the release. The change settles nothing else.

## 31 October 2026 — zeff_samples.zeff, section 6: the page of the `robustness` module

The comment showing `functions/robustness.zeff` carried only the summary line above `fn robustness`, which section 5.3 of the Language Reference refuses in a module (Z0319: a module function carries the complete page of section 9.1). Found at step 23 of release 0.5.0, where the sample script is first checked with that module through the project check. The comment now shows the complete page (description, the three parameters, `returns:` and one example), and the `fn` line is unchanged. Nothing else in the file changes.

## 1 November 2026 — zeff_engine_specification.md, section 8.2, the totals

The totals counted 228 functions written in Rust and 30 in Zeff among the 258 of 1.0. During release 0.5.0 seven rows planned in Zeff were corrected to Rust, each logged above on 31 October (`fill_missing`, `n_missing`, `row_mean`, `row_sum`, `drop_missing`, `vif` and `summary`; open decisions #68 to #72 record the pieces the language lacks), and the catalogue now counts 235 in Rust and 23 in Zeff, which the totals follow, as the record of step 22 said they would at the close of the release. The change settles nothing else: a row returns to Zeff when its decision is built, and the totals follow it then.

## 1 November 2026 — zeff_risk_register.md, status line and a new review section; zeff_open_decisions.md, status

The review of the register at the close of release 0.5.0 (every rating unchanged; the watch item of R4 closed; R5's first test recorded; the runners' faults of the release noted under R9) and the status of the open decisions at the close (none due; #67 to #72 raised during the release; six due by 0.6.0). The routine updates of the companion documents at a release, as at 0.2.0 and 0.3.0; the change settles nothing.

## 1 November 2026 — zeff_open_decisions.md, status, summary row and entry #73

A design question raised by the owner after the close of release 0.5.0, recorded as an open decision rather than an edit to the normative text: #73, typst as the typesetting engine of exports and of the report document of Zemp Specification section 8, with a live preview in both editions (deadline 0.8.0, a spike proposed at 0.7.0). Sections 5, 8 and 15 of the Zemp Specification and section 14.1 of the Engine and Project Specification are unchanged until the decision is taken.

## 1 November 2026 — zemp_specification.md, sections 1, 2, 3, 4, 5, 6, 7, 9, 10, 14, 15 and 17; zeff_engine_specification.md, sections 2.1, 14 and the decisions log; zeff_open_decisions.md, #38, #39 and #73; zeff_risk_register.md, R4

The owner named the full edition **Zemp Studio** on 1 November 2026. The rule, written into section 2 of the Zemp Specification: Zemp alone is the application and the product line, which both editions share; Zemp Studio and Zemp Lite are its editions, named where the two are told apart. The full edition is therefore renamed wherever it is named as a product or set against Zemp Lite (the product-line table, the editions table, the layouts, Open in Zemp Studio, the engine store, the lock across editions, the dialogs, the plot viewer, the desktop and web sections, the start-up target, the release plan, the Lite entry of section 17), and the installer identifiers follow: `zeff app install studio` and the `zemp-studio` package names in place of `zemp`. Every other mention of Zemp (the specification's name, the version line, the licence, the framework, the trademark, what both editions share) stands. The Language Reference, the testing handbook, the help pages and the code's comments speak of the application and are unchanged. The copies of these documents in the Zemp repository are brought to the same text in a Zemp session.

## 1 November 2026 — zeff_open_decisions.md, status, summary rows and entries #74 to #78

Five design questions from the owner's interface requests, recorded as open decisions rather than edits to the normative text, each with its options and recommendation: #74 a Help pane in the Viewer (deadline 0.8.0); #75 the data viewer and the environment browser (0.8.0); #76 traceback, run to here and the loop inspector (0.7.0); #77 schema-aware completion and extract function (0.7.0); #78 Git history, the diff of a script and a diff of results (1.1). Sections 5 and 8 of the Zemp Specification and the language server's table in section 10 of the Engine and Project Specification are unchanged until the decisions are taken.

## 1 November 2026 — zeff_open_decisions.md, status, summary rows and entries #14, #26, #51, #54, #67 and #72

The owner took the six decisions due by 0.6.0 on 1 November 2026, each as recommended, when release 0.6.0 opened (step 1 of `docs/releases/0.6.0.md`): `event()` adopted (#14); Zemp at 0.7.0 with the framework spike during 0.6.0 (#26); chunked reading in the reader rewrite of 0.11.0 unless the 0.6.0 benchmarks show otherwise (#51); the grammar stands, a second range in brackets (#54); `ci()` defaults to the fit's level (#67); `table(title:, columns:)` in `core`, the rewrite of `summary` waiting for #70 (#72). A status paragraph, the summary rows and a decided line under each entry record them. Non-normative.

## 1 November 2026 — zeff_functions.csv, rows 163 and 530; zeff_engine_specification.md, sections 8.2, 9.2 and 14; zemp_specification.md, section 11

Open decision #67, taken on 1 November 2026, corrects row 163's usage to `fit.ci(term: Term?, level: Float = the fit's level)` (0.4.0 shipped `level: Float = 0.95`, which the notes column records). Open decision #72, taken the same day, adds `table(title: Str, columns: Record)` to `core` at 0.6.0: catalogue row 530 (Collections, exact, Rust). The counts follow: `core` has 70 functions in 1.0 (69 before), 1.0 has 259 (258), of which 236 in Rust (235); 245 of the 259 ship by 0.7.0 (244 of 258); the 0.6.0 row of section 14 lists 37 functions (36); the Zemp Specification's scale line reads 259 functions, 171 tagged only `general`, 507 in all (258, 170, 506). The Collections line of section 9.2 also gains `equal`, which the line had omitted since 0.5.0 added it (an error corrected). A decision recorded in the register, not a correction, apart from that omission.

## 1 November 2026 — zeff_language_reference.md, section 11 (the table of codes numbered while the engine was built)

Z0601, a panel declaration refused: a unit observed twice at one time, `NA` in the unit or the time variable, or a time variable that is not an Int or a `Date`. Section 6 ("Panels") describes the declaration and names no code for its refusal; `panel` is built at step 7 of release 0.6.0, and the condition takes the next free number of the data family, as the checklist's ruling on provisional codes says. A code added, not a rule changed.

## 1 November 2026 — zeff_language_reference.md, section 11 (the table of codes); zeff_functions.csv, row 127

Z0602, a panel function (`lag`, `lead`, `diff`, `fill_forward`) outside `add` or `update`, or on a frame with no panel declaration: section 6 ("Panels") says the functions follow the declared panel and names no code for the call that has none; the next free number of the data family, as the checklist's ruling says (step 8 of release 0.6.0). Row 127's `layer` goes from Zeff to Rust with the reason in its notes: `diff` is `x - lag(x, n)` and reads the enclosing frame's panel, which a body written in Zeff cannot reach (open decision #69, as `row_mean` and `row_sum` at 0.5.0). The totals of section 8.2 are reviewed at the close of the release, as before.

## 2 November 2026 — zeff_language_reference.md, section 11 (both tables of codes)

W0210, a value of `bin` outside every interval of its breaks, which becomes `NA` with a warning giving the count: section 4.2 describes `bin` by R's `cut` and names no code for the values `cut` makes `NA`; the next free number of the values family, as the checklist's ruling on provisional codes says (step 9 of release 0.6.0).

## 2 November 2026 — zeff_functions.csv, row 131

Row 131's `layer` goes from Zeff to Rust with the reason in its notes: `quantile_group` needs the probabilities 1/n to (n − 1)/n as a list, and a body written in Zeff has no arithmetic over lists and no function to map over one, while `seq` with a fractional step reaches each probability within a rounding, which is not the exact value R's `quantile` is given (open decision #79, as `row_mean` and `row_sum` at 0.5.0 and `diff` at step 8). The status column records the function as implemented.

## 2 November 2026 — zeff_functions.csv, row 113

Row 113's `layer` goes from Zeff to Rust with the reason in its notes: `duplicates` was planned in Zeff over `aggregate`, `where` and `table`, and at step 11 of release 0.6.0 neither `aggregate` (step 12) nor `table` (row 530, open decision #72) exists yet; the Rust body groups the rows through the kernel and builds the table of question 5 (a) directly. The status column records the function as implemented; the note says the Zeff body can replace it once both pieces exist.

## 2 November 2026 — zeff_language_reference.md, section 11 (the table of codes)

Z0603 and Z0604 added to the table of codes: section 6 ("Combine") and the example of section 11 name both for `merge`, but the table that lists every code lacked their rows (step 13 of release 0.6.0). No behaviour changes.

## 2 November 2026 — zeff_language_reference.md, section 11 (the table of codes)

Z0609, Z0610 and Z0611 added to the table of codes, the next free numbers of the data family, as the checklist's ruling on provisional codes says (step 14 of release 0.6.0): `append` with a column of two types, `to_long` with stub columns it cannot turn into rows (no column with the stub, types that differ, a name that does not parse), `to_wide` with two rows for one cell. Section 6 describes each condition without a number.

## 2 November 2026 — zeff_open_decisions.md, entry #72

A non-normative note that `table` was built at release 0.6.0, step 16, added to entry #72, as entry #67 already carries for `ci()`.

## 2 November 2026 — zeff_language_reference.md, section 7.1 (the table of forms)

The row of `x1..x9` gains the rule of open decision #54, taken on 1 November 2026 as recommended (step 18 of release 0.6.0): `..` binds more loosely than `+` and does not chain, so one formula holds one bare range and a second is written in brackets, `(z1..z3)`, which the engine has read since release 0.4.0. A rule the checker already applied, written down; no behaviour changes.

## 2 November 2026 — zeff_language_reference.md, section 11 (the table of codes)

Z0507, `event` given a `ref:` that is not a relative period of the data: question 2 of release 0.6.0 (decided 1 November 2026) says the condition is an error listing the periods present and names no code; the next free number of the formula family after the Z0504 to Z0506 the text already uses, as the checklist's ruling on provisional codes says (step 19). A code added, not a rule changed.

## 2 November 2026 — zeff_language_reference.md, section 11 (the table of codes)

W0701, a data root's file changed since the last run: section 2 of the Engine and Project Specification ("Data roots": each run records the hash of every file it read and warns when a file has changed since the last run) describes the warning and names no code; the next free number of the projects family, as the checklist's ruling on provisional codes says (step 21 of release 0.6.0). A code added, not a rule changed.

## 6 November 2026 — zeff_engine_specification.md, section 8.2 (the counts and the totals); zemp_specification.md, section 11 (the scale)

The counts of section 8.2 had fallen behind the catalogue, which the section names as holding every function. (1) The 23 roadmap rows added on 21 October 2026 (rows 506 to 528, logged above) were never counted: the roadmap column goes to 13 for `data` (6), 21 for `stats` (10), 9 for `regress` (7), 14 for `glm` (12) and 14 for `measure` (13), and the totals to 271 on the roadmap and 530 in all (248 and 505); the scale in section 11 of the Zemp Specification follows (271 roadmap methods, 530 in all; it read 248 and 507). (2) During release 0.6.0 three rows planned in Zeff were corrected to Rust, each logged above (`diff`, row 127, on 1 November; `quantile_group`, row 131, and `duplicates`, row 113, on 2 November), so 239 of the 259 functions of 1.0 are written in Rust and 20 in Zeff (236 and 23). Found at step 24c of release 0.6.0, where the catalogue's rows are counted. Counts only; no name, release or rule changes.

## 6 November 2026 — zeff_risk_register.md, status line and a new review section; zeff_open_decisions.md, status and the summary rows of #12, #15 and #16

The review of the register at the close of release 0.6.0 (every rating unchanged; R3 at its first model release since 0.4.0; R5 with the schema pass; one item to watch under R7, the time of the full suite on the development machine; two faults of the project's own checks, found and corrected, named under R9) and the status of the open decisions at the close (none due; #73 to #84 raised since 0.5.0; those due by 0.7.0 listed, #24 with its trial outstanding). The summary rows of #12, #15 and #16 are brought into line with the status paragraph of 16 October, which records them as taken. The routine updates of the companion documents at a release, as at every release since 0.2.0; the change settles nothing.

## 6 November 2026 — zeff_open_decisions.md, status, summary rows and entries #80 to #84 (made on 5 November, logged now)

The five entries recorded on 5 November 2026 from the owner's proposal of 4 November (`each`, model sets, `size:` in `export`, the sentence on bare words, the two reserved words) were added to the register without an entry in this file, unlike #73 and #74 to #78 before them; the omission was found at the release's review and is made good here. The entries changed no normative text and settle nothing.

## 6 November 2026 — zeff_open_decisions.md, status, summary rows and entries #68 to #71, #76, #77, #79, #80 and #83; new entries #85 to #87

The owner took the decisions due by 0.7.0 on 6 November 2026, each as recommended, when release 0.7.0 opened (step 1 of `docs/releases/0.7.0.md`): the pieces a Zeff-written built-in lacks (#68, #69, #70, and #79 as `map`, `filter` and `reduce` over a function value); `design()` on a fit (#71); the traceback at 0.7.0 (#76); completion from the schema pass at 0.7.0 (#77); `each` adopted and built after the tests (#80, option B); the row of section 3.7 corrected (#83). #24 stays open until its trial is run. A status paragraph, the summary rows and a decided line under each entry record them. Three questions raised at the opening are entered with options and recommendations: #85 (the Games–Howell comparison), #86 (the release of folding, snippets and the statement ranges behind **Run**) and #87 (a variable name in an option record). The catalogue rows and the counts that the adopted pieces bring are added, and logged, in the steps that build them. Non-normative.

## 6 November 2026 — zeff_language_reference.md, section 3.7 (the row "Words and types") and section 4 (the row "Word")

An error corrected under open decision #83. Section 3.7 said a bare word "exists only as an argument whose parameter lists its allowed values", while sections 3.1 and 3.2 write option records with bare words (`{se: robust}`); the engine has followed section 3.1 since step 4 of release 0.5.0. The row now says what the engine does: in a record literal a bare name that is no binding and that some parameter accepts as a word is that word, checked against the parameter's list when the record is spread, and a name no parameter accepts is Z0101 where it is written. It also says what the check of 6 November found about a variable: a record literal holds no bare variable name and carries a variable only through a binding that holds a `Var` (whether that should change is open decision #87). The row "Word" of section 4's table follows. No behaviour changes.

## 6 November 2026 — zeff_engine_specification.md, section 2.1 ("Installing") and the decisions log of section 15; zeff_open_decisions.md, status, the summary row and entry #31

Not an error: the record of a decision. The owner chose the domain of open decision #31, `zeff-lang.dev`. Section 2.1 said host names were placeholders until the domain was decided and wrote the installer lines with `zeff.dev`, which a look-up the same day found registered by others; the sentence now names the host, the two installer lines use it, and the organisation names of the other channels stay marked as placeholders. The decisions log's entry on names records the domain and stays open for the organisation. The register gains a status paragraph, the summary row says what is decided and what is not, and entry #31 a paragraph giving the choice and the reasons for `.dev` over `.org` and `.io`.

## 6 November 2026 — zeff_language_reference.md, section 11.1 (the row "Deliberate exceptions")

An omission corrected while building the pragma (release 0.7.0, step 2). The row said that "an unknown code or a missing reason is an error (Z0317)" and defined a pragma by its two places, without saying what a `// zeff:` comment in another place, or with another word, is. Passed over as a comment it would leave the warning it was written for, with nothing to say why. The row now says that a pragma that cannot be applied is Z0317, and lists the cases: an unknown code, a missing reason, a word other than `allow`, or a place that is neither of the two (the end of a continuation line, or no statement below); and that a pragma names one code. No behaviour described elsewhere changes.

## 7 November 2026 — zeff_language_reference.md, sections 5.4 and 10.2 (the printed examples of warnings)

Not an error: the application of open decision #45 (decided 18 October 2026, "option A until the pragma arrives at 0.7.0"). The pragma arrived at step 2 of release 0.7.0, and at step 2b a warning or a note that carries a code prints it under the result, `warning[W0204]: 12 rows gave −Inf from log(sales) where sales = 0 (line 9)`, so that the code `// zeff: allow(CODE)` needs is at hand. The three printed examples that show a coded warning follow: section 5.4's `report(fits)` line (W0801) and section 10.2's skipped rows (W0201) and `log(sales)` (W0204). A message without a code, a `warn(message)` or the note of a format or a seed, prints as before, and the notes of section 10.2 and of the help examples are unchanged. The sentence of section 10.2 stands. No behaviour described elsewhere changes.

## 7 November 2026 — zeff_functions.csv (rows 115, 256, 260, 508, 515, 516 and new rows 531 to 533); zeff_engine_specification.md, sections 8.1 (rule 5), 8.2, 9.2, 14 and 15; zemp_specification.md, section 11; zeff_open_decisions.md, status, the summary row and new entry #88

Not an error: the record of a decision. After a study of 135 R packages against the catalogue, the owner brought nine items into 1.0 (open decision #88, option B). The catalogue moves `ar_test` to 0.8.0, `margins`, `roc` and `confusion` to 0.9.0 and `mcnemar_test` to 0.10.0, each from "after 1.0" to planned in Rust; gains `dist.weibull`, `dist.logistic` and `dist.hypergeometric` at 0.10.0; narrows the description of `margins` to the three models of 1.0; moves `ar_test` to the group of `first_stage`; and notes on `merge` that `join:` gains `semi` and `anti` at 0.10.0 (the usage line of an implemented function is left as the engine has it until then). Rule 5 of section 8.1 says `margins` from 0.9.0; the table of section 8.2 and its totals follow the catalogue (267 in 1.0, of which 177 in tier 1 and 14 in tier 2, 247 in Rust; 266 on the roadmap; 533 in all); the rows of 0.8.0, 0.9.0 and 0.10.0 in section 14 name the functions and the engine work, and its opening sentences say 267; section 15 logs the decision. The Zemp Specification's scale line and three cells of its goal table follow.

## 7 November 2026 — zeff_engine_specification.md, section 9.2 (the headings and roadmap lists of `data`, `stats`, `regress`, `glm` and `measure`)

An error corrected, found while applying the change above. The 23 roadmap rows added to the catalogue on 21 October 2026 were counted in section 8.2 at the close of release 0.6.0 but never written into section 9.2, whose headings still gave 6, 10, 7, 12 and 13 roadmap functions for these packages where the catalogue has 13, 21, 9, 14 and 14. The lists now name them (`rolling`, the two forms of `gini`, `theil`, `atkinson`, `herfindahl` and `lorenz`; the ten further tests of `stats`; `durbin_watson` and `ljung_box_test`; `bland_altman`), and the headings agree with section 8.2 after the decision of #88 (13, 20, 8, 12 and 14).

## 7 November 2026 — zeff_language_reference.md, sections 3.7 and 5.3 (the rows "Effects") and 5.4 (the first paragraph); zeff_engine_specification.md, section 9.1 (the row "Warnings and notes") and the counts of sections 8.2 and 14; zemp_specification.md, section 11 (the scale)

Not an error: the application of open decision #70 (decided 6 November 2026, option A) at step 3.1 of release 0.7.0. Section 5.4 said what `error`, `warn` and `assert` do and nothing of a note a script could raise, of a code a script's warning could carry, or of a variable's name as text; the paragraph now names `note(message)`, `code:` on `warn` and `note` (a warning's code of section 11, written bare, allowed by a pragma and refused by `--deny-warnings` as any coded message, Z0401 for a code no warning has) and `name_of(v)`. The two "Effects" rows list `note` among the functions a function may call. The row "Warnings and notes" of section 9.1 says how the page of a function written in Zeff gets its diagnostics: from the functions its body calls and from the codes it gives `warn` and `note`. The counts follow the two rows added to the catalogue (`note` and `name_of`, 534 and 535): 269 functions in 1.0, 72 in `core`, 249 in Rust, 535 in all, and 62 at 0.7.0. No behaviour described elsewhere changes.

## 7 November 2026 — zeff_language_reference.md, section 3.4 (the comment of `words`); zeff_engine_specification.md, section 9.1 (the paragraph "Sources")

Not an error: the application of open decision #68 (decided 6 November 2026, option A) at step 3.2 of release 0.7.0. Section 9.1 described the `fn` line of a built-in's file as a project's, one type per parameter; it now says that there, and there only, a parameter may be declared with several types (`x: Bool | Int | Float | Str`, `x: List | Column`) and the result typed `Join` or `Same`, that the body is checked once per type as it is once per column form under at most 256 forms, and that a call runs the form of its arguments' types. The grammar's `words` production carries the same in its comment, since the syntax is the one it already had. No behaviour of a project function changes: one declaring several types, or `Join`, is refused as before (Z0101), now with a help that names the rule.


## 7 November 2026 — zeff_language_reference.md, section 3.4 (the comment of `param`); zeff_engine_specification.md, section 9.1 (the paragraph "Sources")

Not an error: the application of open decision #69 (decided 6 November 2026, option A) at step 3.3 of release 0.7.0. Section 9.1 said nothing of how a built-in written in Zeff reaches the frame whose method encloses the call, which a Rust body reads from the call's context; it now says that in the `fn` line of a built-in's file, and there only, the first parameter may be written `data: Frame = enclosing`, the enclosing frame, which the engine supplies at the call (the group's rows under `by:`), which the usage line and the page leave out, and without which a call is refused (Z0401) as `n()` is. The grammar's `param` production carries the same in its comment. The decision had left the spelling open; `= enclosing` was chosen because the grammar is unchanged (a default is an expression) and the type the body sees stays written as `Frame`.

## 7 November 2026 — zeff_language_reference.md, sections 3.4 (`primary` and the new `fn_literal` production), 3.7 (the row "Functions as values"), 5.3 (the row "Values") and the overview row "Functions"; zeff_engine_specification.md, sections 8.2, 9.2 (the collections of `core`) and 14 (the counts and the 0.7.0 row); zemp_specification.md, section 11 (the scale)

Not an error: the application of open decision #79 (decided 6 November 2026, option B) at step 3b of release 0.7.0. Section 3.7 said a parameter typed `Fn(...)` accepts a named function and the overview said "closures after 1.0"; both now say that a function literal written where it is used, `fn(i) i / n`, is accepted there too, with its parameters typed by the function type unless written, its body one expression over the parameters and the bindings in sight, and that `map`, `filter` and `reduce` of `core` type their function by the list's items. The grammar gains `fn_literal` among the primaries. A literal bound to a name stays after 1.0, as the overview said of closures. The counts follow the three catalogue rows: 272 functions in 1.0, 75 in `core`, 252 in Rust, 538 in all.

## 7 November 2026 — zeff_functions.csv (rows 56 and 58); zeff_engine_specification.md, section 8.2 (the totals)

Not an error: the record of step 4.1 of release 0.7.0. `fill_missing` returns to Zeff on the parameter of several types of open decision #68, so its `layer` is `Zeff` again and the totals read 251 in Rust and 21 in Zeff. `n_missing` stays in Rust: a list holding failed values reaches it, skipped with W0801, and no function of the language takes such a list apart (every list function refuses a failed item at the call, section 5.6); its notes say so in place of the reason of 31 October.

## 7 November 2026 — zeff_functions.csv (rows 127, 136 and 137); zeff_open_decisions.md, entry #69

Not an error: the record of step 4.2 of release 0.7.0. `row_mean`, `row_sum` and `diff` stay in Rust although the enclosing frame of open decision #69 is built: the row functions reduce each row with the kernel's compensated sum and mean, which `+` over columns does not reproduce bit for bit, and `diff`'s `lag` reads the panel of the frame around the call, which a body written in Zeff does not pass on to the functions it calls. Their rows say so in place of the reasons of 31 October and 2 November, and the entry records the outcome under its application paragraph.

## 7 November 2026 — zeff_open_decisions.md, entry #70; docs/releases/0.7.0.md, steps 4.3 and 5b

Not an error: the record of step 4.3 of release 0.7.0. The warnings of `skewness` and `kurtosis` for too few values carry the code W0205, as the owner's answer to question 5 of 0.5.0 numbered them, so a pragma can allow them and `--deny-warnings` refuses them; the entry's application paragraph says so. `drop_missing` moves to a step of its own after `text`, part 1, since its note names the variables dropped and their count, which needs `join`; the checklist records the move.

## 7 November 2026 — zeff_functions.csv (row 131); zeff_engine_specification.md, section 8.2 (the totals); zeff_open_decisions.md (status, the summary rows of #79 and #89, entries #79 and the new #89)

Not an error: the record of step 4.4 of release 0.7.0. `quantile_group` returns to Zeff on `map` and a function literal (open decision #79), so its `layer` is `Zeff` again and the totals read 250 in Rust and 22 in Zeff. The entry of #79 records the application; the new entry #89 records the question the step raised, a coded error from a Zeff-written built-in, with its deadline.

## 7 November 2026 — zeff_functions.csv (row 153); zeff_open_decisions.md (the summary row and entry #72)

Not an error: the record of step 4.5 of release 0.7.0. `summary` stays in Rust although `table` (#72) and the pieces of #70 are built: its table's formatting needs `format` and its combined warning `join`, both of `text`, its title carries the frame's name, which no function gives a body, and it takes `weights:`. Its row says so, and the entry records it under its decision.

## 7 November 2026 — zeff_functions.csv (row 121); zeff_open_decisions.md (status, entry #70, the summary row and new entry #90)

Not an error: the record of step 5b of release 0.7.0. `drop_missing` stays in Rust although `join` can now write its note: a variable range reaches a body as its written token, which only a Rust body resolves against the frame, and the errors its page declares would be Z0001 from a body (#89). The row says so; #70 records the outcome; the new entry #90 records the question of variable ranges in a Zeff-written built-in, with its deadline.

## 8 November 2026 — zeff_functions.csv, rows 169, 170, 174, 175 and 176 (`t_test`, `wilcoxon_test`, `fisher_test`, `proportion_test`, `shapiro_test`)

Not an error: the application of open decision #91, which the owner raised and decided on 8 November 2026, before step 7 of release 0.7.0 builds `TestResult`, so that no shipped layout changes. The descriptions of the four directional tests name the shared argument `alternative:`; `fisher_test` says that only a 2 × 2 table takes it; `shapiro_test` says that more than 5,000 non-missing observations are refused, as R does, with `ks_test` and `qq_plot` suggested. The codes of the two refusals are numbered at the steps that raise them (13 and 14), by the release's ruling on provisional codes.

## 8 November 2026 — zeff_language_reference.md, section 7 (the shared-arguments table and the `Result` row) and section 10.2 (the `t_test` example)

Not an error: the same decision. The shared-arguments table gains `alternative: two_sided | less | greater = two_sided`; the `Result` row names the fields of a `TestResult`, including `h0`, `h1` and `alternative`; the `t_test` example of section 10.2 shows the `H0:` and `H1:` lines under the header and the decision line after Hedges' g, and a paragraph after it states the rule for every test. The `t_test` page of the help examples and the definition of done of the testing handbook were changed the same day (commit "Adopt open decision #91").

## 8 November 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", new row Z0419)

An omission corrected while building the pattern functions (release 0.7.0, step 6). Section 3.8 fixes the syntax of regular expressions and excludes back-references and look-around, but no code named the error of a pattern the engine cannot read. Z0419, the next free number of its family as the release's rule for provisional codes gives it, covers an unclosed group or bracket, a repetition with nothing to repeat, and look-around or a back-reference; its explained page says which was the cause.

## 8 November 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", rows Z0411 and Z0412)

An omission corrected while building `TestResult` (release 0.7.0, step 7). Section 6 gives the two codes in its rows for `group:` and `weight_type:`, and the release plan lists them among the codes the text already gives, but the table of section 11 had no row for either; the rows now say what each refuses, as the explained pages do.

## 8 November 2026 — zeff_language_reference.md, section 4.1 (the table of situations) and section 11 (the table "Codes numbered while the engine was built", row W0211)

An omission corrected while building `chi2_test` (release 0.7.0, step 10). The catalogue row says the test "warns when expected counts fall below 5", but no code named the warning. W0211, the next free number of its family as the release plan's ruling prescribes, is the warning, with its row in both tables and its explained page.


## 9 November 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", new row Z0420)

The code open decision #91 announced for `alternative:` on a Fisher table larger than 2 × 2, given at step 13 of release 0.7.0 as the release's ruling on provisional codes says. Z0420, the next free number of its family, refuses `less` or `greater` on such a table, whose exact test has no direction; `two_sided`, the default, is accepted since it is what the larger table computes. The row, the explained page and the catalogue row 174 name it.

## 9 November 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", new rows Z0422 and W0212)

Two conditions step 15 of release 0.7.0 (`ks_test`) needed numbers for, given by the release's ruling on provisional codes. Question 4 (c) of the release fixed that `estimated: true` applies to the normal distribution alone and is refused for any other with a message saying so, but named no code: Z0422, the next free number of its family. The checklist's step asks for ties "with their warning", as R warns that ties should not be present in the one-sample test, and no warning code covered it: W0212, the next free number of its family. The rows, the explained pages and the catalogue row 177 name them.

## 9 November 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", new row Z0421)

The code open decision #91 announced for `shapiro_test` above 5,000 observations, given at step 14 of release 0.7.0 as the release's ruling on provisional codes says. The catalogue row 176 already fixed the behaviour (the values are refused, as R refuses them, with `ks_test` and `qq_plot` suggested) but named no code. Z0421, the next free number of its family, refuses a variable with more than 5,000 non-missing values, the size up to which Royston's (1995) approximation of W's distribution was fitted. The row, the explained page and the catalogue row 176 name it.

## 9 November 2026 — zeff_language_reference.md, section 4 (the `Result` row of the types table); zeff_engine_specification.md, section 8.1 (the `results` package's result interface and count); zeff_help_examples.md (the VALUE of `t_test`)

An error found when the owner asked how a test's statistic is read (open decision #94, decided 9 November 2026, built at step 12b of release 0.7.0). The `Result` row said a `TestResult` "carries `statistic`, `df`, …", which a reader takes as record fields; a `TestResult` is not a record, and `t.statistic` is Z0213. The row now says what the value carries and that it is read by the result interface and by six methods of its own, `statistic()`, `df()`, `effect_size()`, `h0()`, `h1()` and `alternative()`. The engine specification's list of the result interface names the six, on a `TestResult` alone, and the package's count rises from 18 to 24. The VALUE of the `t_test` page of the help examples names the methods instead of the fields, and the catalogue gains rows 539 to 544 with `estimates` (row 160) widened by the columns `df` and `df2` and the effect-size row.

## 10 November 2026 — zeff_functions.csv, row 171 (`anova`)

The change open decision #98 and question 2 of open decision #99 announced for step 17 of release 0.7.0, made when the factorial form was built. The usage of the factorial form becomes `type: 1 | 2 | 3 = 2`, since the owner ruled that `anova` covers every type of sums of squares R and Stata give; the description names type 1, the sequential table of `anova(lm())`, and the numeric covariate allowed among the terms; the equivalents gain `anova(lm())`; the status becomes implemented, and the note records the step and points to open decision #100 for the one question the step left open.

## 10 November 2026 — zeff_functions.csv, row 171 (`anova`), second change; zeff_open_decisions.md, new entry #101

The change the owner's ruling on question 2 of open decision #99 announced for step 17b of release 0.7.0 ("Yes, add them."), made when the option was built. The usage of both forms gains `effect: eta | omega | epsilon = eta`; the description says that `omega` and `epsilon` give omega squared and epsilon squared in place of eta squared, partial in the factorial form; the equivalents gain R's `effectsize::omega_squared()` and `epsilon_squared()` and Stata's `estat esize`; the note records the step, the ruling that a negative estimate is printed as it is, and open decision #101. That decision is new: while the help page was written, Stata's manual showed that `estat esize, omega` computes partial omega squared from the F of the term alone, a figure that differs from the ruled formula for a term of a model with several terms. The ruled formula is built as ruled, the help page states the difference, and whether Stata's figure becomes one more word on `effect:` is for the owner, with a deadline of 0.7.0.

## 11 November 2026 — zeff_open_decisions.md, new entry #102

No normative text changes at step 18 of release 0.7.0: `dist.tukey` is built with the usage of the catalogue's row 494, whose status becomes `implemented`. R's `ptukey` and `qtukey` take one more argument, `nranges`, for the largest of several independent studentized ranges; the catalogued usage has no such parameter, and the question of adding one is recorded as open decision #102 with its summary row, deadline 0.7.0, rather than settled here. The step's checklist line asked for a grid of 2 to 100 groups and 1 to 1e6 degrees of freedom; the reference covers 2 to 200 groups and 1 to 1e12, and the class of 1e-12 holds on all of it.

## 11 November 2026 — zeff_functions.csv, row 178 (`p_adjust`)

The change the owner's ruling on question 2 of open decision #99 announced for step 18b of release 0.7.0 ("Yes, add them."), made when the methods were built. The usage becomes `p_adjust(p, method: holm | bonferroni | hochberg | hommel | bh | by | sidak | none = holm)`: the four words of step 12 keep their order, the default stays `holm`, and the four new words stand where `posthoc` lists them at step 19. The description names the eight methods and says that `sidak` is the single-step form 1 − (1 − p)^n; the equivalents gain Stata's `test, mtest()`, whose words are `bonferroni`, `holm`, `sidak` and `noadjust`; the note records the step. No other normative text names the methods of `p_adjust`, so nothing else changes. `n:`, the number of comparisons when it exceeds the p-values given (R's `p.adjust(n = )`), is an item of class B in the review of #99 and stays under its question 3, due at 0.8.0.

## 11 November 2026 — zeff_functions.csv, row 195 (`posthoc`); zeff_open_decisions.md, new entries #104 and #105

The change the owner's ruling on question 2 of open decision #99 announced for step 19 of release 0.7.0 ("Yes, add them."), made when the function was built. The usage becomes `fit.posthoc(method: tukey | bonferroni | holm | hochberg | hommel | bh | by | sidak | scheffe | none = tukey)`: the three words of the catalogue keep their order and the default stays `tukey`. The description names the two families of method as question 4 (f) of the release's checklist fixed them: Tukey's and Scheffé's on the pooled variance, and the pairwise t-tests with their p-values adjusted as `p_adjust`, Welch's tests after Welch's ANOVA and pooled tests after `equal_var: true`. The equivalents gain R's `pairwise.t.test()`, `DescTools::ScheffeTest()` and `emmeans`, and Stata's `pwmean` and `oneway`; the status becomes `implemented`; the note records the step. No other normative text names the methods of `posthoc` (section 5 of the Engine Specification lists the function only), so nothing else changes.

Two questions met while coding are recorded as open decisions rather than settled here. The step builds the form after a one-way `anova` only: what `posthoc` compares after a factorial `anova`, which means and of which term, is said by no normative text, and R's `TukeyHSD` on one side and R's `emmeans` with Stata's `pwcompare` on the other give different figures in an unbalanced design. That is open decision #104, deadline 0.7.0; the checklist's step 19 is split, step 19b building the factorial form once #104 is decided, and until then `posthoc` after an `anova` given a formula is refused with Z0401. Open decision #105, deadline 0.7.0, holds the confidence level: R's `TukeyHSD(conf.level = )` and Stata's `pwcompare, level()` give the intervals at any level, the catalogued usage has no `level:`, and the intervals of step 19 are at 95%.

## 11 November 2026 — zeff_open_decisions.md, new entry #106

No normative text changes at step 20 of release 0.7.0: `points` is built with the usage of the catalogue's row 461, whose status becomes `implemented`; row 460, `data.plot(…)`, stays `planned` until step 20c, since the step builds `x:` and `y:` as variables and the checklist's step 20 was split (expressions at 20b, the six other aesthetics at 20c). One disagreement between two normative texts was met and is recorded as open decision #106 with its summary row, deadline 0.7.0 before step 23, rather than settled here: section 7.6 says that a layer may override a mapping, and no mark of the catalogue has an option to do it. A defect of the engine found at the same step, that the seed noted for an unseeded run does not repeat it, is a fault of the code against section 8.3 and the help page of `seed`, not of the text; it is corrected as step 20a and changes no normative sentence.

## 11 November 2026 — zeff_open_decisions.md, new entries #107 and #108

No normative text changes at step 20b of release 0.7.0: expressions in `x:` and `y:` of `data.plot(…)` are built as the catalogue's row 460 types them (`Var | Expr`) and as the row "Data and aesthetics" of section 7.6 allows; row 460 stays `planned` until step 20c. Two questions met while coding are recorded as open decisions with their summary rows rather than settled here. #107, deadline 0.7.0 before step 25: section 7.6 does not say what "expressions over the frame" may call, and the step builds the operators and the row-by-row functions of `core` only. #108, deadline 0.8.0: section 3.7 does not say what a numeric function of `core` does with a column of a type it does not take, and the engine gives `NA` on every row without a message where R and Stata refuse.

## 11 November 2026 — zeff_open_decisions.md, new entry #109

No normative text changes at step 20c of release 0.7.0: `color:` and `fill:` of `data.plot(…)` are built as the catalogue's row 460 types them (`Var | Str`) and with the defaults section 7.6 fixes, the palette of Okabe and Ito for categories and viridis for a continuous scale; row 460 stays `planned` until step 20d, the checklist's step 20c having been split (size, shape, group and label are step 20d). Three questions met while coding are recorded as open decision #109 with its summary row, deadline 0.7.0 before step 25, rather than settled here: what a plot does with more categories than the palette has colours, whether a level with no row among the marks drawn keeps a colour, and which names of colours a string may hold. Section 7.6 is silent on each, and each is built in the way the entry recommends.

## 11 November 2026 — zeff_open_decisions.md, new entry #110

No normative text changes at step 20d of release 0.7.0: `size:`, `shape:`, `group:` and `label:` of `data.plot(…)` are built as the catalogue's row 460 types them (`Var | Float`, `Var | Str`, `Var`, `Var`), and with every aesthetic of the row now built its status becomes `implemented`. Five questions met while coding are recorded as open decision #110 with its summary row, deadline 0.7.0 before step 25, rather than settled here: where a scale of sizes starts, which shapes categories are given and by which names a shape is written, what is done with a size of 0 or below, how `group` and `label` are shown before a mark reads them, and whether shapes of one size are drawn with equal area. Section 7.6 names the aesthetics and is silent on each of these, and each is built in the way the entry recommends, except that six shapes are built where F9 of open decision #118, adopted the same day, asks for eight; the entry recommends two more and leaves their choice to the owner.

## 11 November 2026 — zemp_specification.md, sections 2 and 5; zeff_open_decisions.md, entry #114

The table of parts in section 2 gains a row for **Copy as Zeff** in Zemp Lite's data, plot and variable viewers, and section 5's paragraph on Zemp Lite names it. The reason: the owner's decision on open decision #114 (option C); the specification did not say whether a control that only puts a statement on the clipboard counts as one that writes a statement, which section 2 leaves out of Lite.

## 11 November 2026 — zemp_specification.md, sections 3, 5 and 17; zeff_open_decisions.md, entries #24 and #115

Section 3 names the interface framework, Svelte 5 bundled by Vite, where it read "chosen when interface work starts at Zeff 0.7.0"; section 17 moves the item to the decided list; section 5 gains "The look": the colour tokens of both themes, the syntax colours, the contrast rule, type and shapes. The reason: the owner's decisions on open decision #24 (Svelte 5) and #115 (option A), which provided that the look be written into the specification when the framework was chosen.

## 11 November 2026 — zemp_specification.md, sections 5 and 17; zeff_open_decisions.md, entry #33

Section 5 gains a paragraph on density, icons, desktop menus and screen size, after "The look"; section 17 moves the four decisions of the interface revamp to the decided list. The reason: the owner's decision on open decision #33, "as recommended".

## 11 November 2026 — zemp_specification.md, sections 2, 10, 12 and 17; zeff_open_decisions.md, entry #39

Section 2's table of parts and section 12 say AI assistance is not offered in Zemp Lite through 1.0, and is decided with #27 and #28, where they left it open; section 10 fixes Zemp Lite web at a path (`…/lite`) on Zemp Studio web's origin with its own manifest scope, the domain waiting on #27 and #37; section 17 moves the item to the decided list. The reason: the owner's decision on open decision #39, as recommended.

## 11 November 2026 — zemp_specification.md, sections 9 and 13; zeff_open_decisions.md, entry #116

Section 13 gains a paragraph on what is counted about downloads and visits, what is collected only from those who register for wrong-result alerts, and what is never collected, with no login required to download or use; section 9's telemetry row points to it. The reason: the owner's decision on open decision #116, option A.

## 11 November 2026 — zemp_specification.md, sections 5 and 10; zeff_open_decisions.md, entry #117

Section 5's welcome screen gains **Open a replication package…** with **Verify**, in both editions, from 0.11.0; section 10 says where Zemp web's projects are stored, that the storage can be lost, and that Zemp web asks for persistent storage and reminds the user to export. The reason: the owner's decision on open decision #117, option A. The matching change to `import` (`file:`) in section 6 of the Language Reference and its catalogue row is made at the step of 0.11.0 that builds it.

## 11 November 2026 — Language Reference, section 7.3; Zemp Specification, sections 5 and 6; zeff_functions.csv, row 501; zeff_open_decisions.md, entry #121

The owner adopted option A of open decision #121. The text made the layout of a causal graph view state, kept in `.zemp/views.json`, which a replication package omits, so a figure exported from dragged positions could not be reproduced from the script. Section 7.3 now gives `g.plot()` the options `direction:`, `layout:`, `at:`, `same_rank:` and `spacing:` and says an export uses only the positions the script holds; the Zemp Specification says dragged positions stay view state until **Add to script** writes them as `layout:` or `at:`, and that the viewer says when they differ; the catalogue row says the same.

## 11 November 2026 — Engine Specification, sections 1.3, 2, 8.1, 8.3, 8.4 and 15; Language Reference, section 16; Zemp Specification, sections 3, 4, 5 and 13; zeff_risk_register.md, R10; zeff_open_decisions.md, entries #8 to #10 and #123

The owner decided that no third-party package ships before release 2.0.0 (open decision #123). The text said packages arrive "after 1.0" and, in section 8.4 and risk R10, at 1.11. Every such place now says "not before 2.0": the not-goals of section 1.3, the project files, `zeff.toml` and the command table of section 2, the tier diagram, rule 9 and tier 4 of section 8.1, point 6 of section 8.3, the heading and opening paragraph of section 8.4, the glossary, and the Zemp Specification's architecture table, project files, Packages panel and security list. The item on Zeff-source packages before 1.11 in section 15 is ticked as decided, and registry hosting is to be settled when 2.0.0 is planned. The format of section 8.4 is unchanged. The after-1.0 table of section 14, the Zemp release table and the engine's Z0304 and Z0713 messages are corrected in the documentation step of 0.8.0 that #113 already schedules.

## 12 November 2026 — Zemp Specification, opening paragraph and sections 2, 6, 15, 16 and 17; zeff_open_decisions.md, entries #125 and #25

The owner adopted the recommendations of open decision #125: Zemp Lite is built and released alone, and Zemp Studio's work starts when a review at the close of Zeff 1.5 decides, possibly after Zeff 2.0.0. Section 15's release table now plans Lite alone: the dialogs for data, statistics, regression, IV and DiD of the 0.2 alpha, the logistic and probit dialogs of 0.3, the graph builder, reliability dialog and dialog-against-code check of 0.4, the import dialog of the 0.5 desktop beta, the bootstrap dialogs of 1.1, the DiD and event-study dialogs and guides of 1.2 and the dialogs of 1.3 to 1.10 move to one row for Zemp Studio; the convention that Zemp's minor number follows the Zeff release it supports stays. Section 2 gains the rule "Lite first" and the Document settings dialog of a report in Lite (#124); section 6 says Studio is deferred; section 16 records the private repository, Lite free of charge and not open source at least until 1.0, and Studio proprietary, which settles #25; section 17 moves the licence to the decided items.

## 12 November 2026 — zeff_functions.csv, row 178

Step 18c of release 0.7.0 builds open decision #111 (option A, decided 11 November 2026): `p_adjust` given a column gives a column, and inside `add` or `update` each `by:` group is a family adjusted on its own. The usage line of row 178 does not change, since `by:` is an option of the verb and not of the function. Its description, which said "a numeric column accepted beside a list", now says what each form returns, and its note records the step. No other normative text changes.

## 12 November 2026 — zeff_functions.csv, row 195

Step 19b of release 0.7.0 builds open decision #104 (option A, decided 11 November 2026): `posthoc` after an `anova` of a formula compares the estimated marginal means of one term. The usage line of row 195 gains `term: Term?`, as the checklist's step says. It is written after `method:` and not before it as the step's sentence has it, because `method:` was the first option since step 19 and an option may be given without its name: `fit.posthoc(holm)` must go on meaning the method. The description gains a clause on the form after a formula, the equivalents name `pairs()` of emmeans, and the note records the step. No other normative text changes.

## 12 November 2026 — zeff_open_decisions.md, entry #110 (question 2)

The owner decided question 2 of open decision #110, "Yes, add both": eight shapes for the categories of `shape:`, the six built at step 20d followed by `triangle_down` and `star`. The register records the decision in a status paragraph, in the row of the summary table and under the question; the other four questions of the entry stay open. No text of the Language Reference or of the Engine Specification names the shapes, so none changes; the help page of `plot` lists them.

## 12 November 2026 — zeff_open_decisions.md, new entry #126

Step 21 of release 0.7.0 was opened and split into steps 21a to 21d in `docs/releases/0.7.0.md`. One design question that section 7.6 of the Language Reference does not settle was met before any code: whether the text of an exported SVG is drawn as outlines or written as text with the font embedded, which decides how a figure looks in programs that ignore a font carried in an SVG. It is recorded as open decision #126, with a recommendation and the deadline "0.7.0, before step 21c". No normative text changes until the owner decides.

## 12 November 2026 — Language Reference, section 7.6

Step 21a2 of release 0.7.0 builds three of the fixed points the owner adopted with open decision #118 on 11 November 2026 (F2, F3 and F4), and that decision says section 7.6 gains each rule when its step is built. A paragraph, "What a scene keeps for the viewer and reserves for later", follows "Rendering and export": each layer of a scene names its frame and the row behind each mark, which no exported figure carries; version 1 reserves `frame`, `z` with `projection`, and `crs`, and a reader that does not draw one refuses the scene; a layer may be flagged `raster`. F1 follows at step 21b and F7 at step 21d.

## 12 November 2026 — Language Reference, section 7.6 (the primitives)

Step 21b of release 0.7.0 builds F1 of open decision #118, adopted by the owner on 11 November 2026 with the amendment D3 of the proposal on diagrams: the closed set of drawing primitives. As that decision says, section 7.6 gains the rule when its step is built: a paragraph, "What a figure is drawn with", after the paragraph on what a scene keeps and reserves. It lists the eight primitives, says there are no gradients, images from files or blur, and that a primitive may carry a name that becomes a named group of an SVG and never names rows of the data.

## 12 November 2026 — Language Reference, section 7.6; zeff_open_decisions.md, entry #126

The owner decided open decision #126 ("Yes, outlines"). The sentence of section 7.6 on the embedded fonts said that a figure's SVG and PDF bytes are identical on every machine and did not say how an SVG carries its text. It now adds that a PDF carries the fonts inside it and that an SVG draws its text as the outlines of the embedded fonts and keeps the words in the file for search, so that it looks the same wherever it is opened. The register records the decision in a status paragraph, in the summary row and under the entry. Built at step 21c.

## 12 November 2026 — Language Reference, section 7.6 ("Defaults"); zeff_functions.csv, row 165

Step 21d of release 0.7.0 builds the export of a plot. F7 of open decision #118, adopted by the owner on 11 November 2026, enters section 7.6 with the step that builds it: the row "Missing values" of the table of defaults now says that the note on rows not drawn is printed with the plot and stays off an exported figure unless `export` is given `notes: true`. The usage line of catalogue row 165 was `x.export(path, size: one_column | two_column | slide)`; it gains the option of that rule, `notes: Bool = false`, and `List<Float>` beside the three words of `size:`, because section 7.6 gives the sizes as the three names "or a width and a height in millimetres" and the usage line had no way to write the two lengths. The note of the row records the step.

## 12 November 2026 — Language Reference, section 7.6 ("Rendering and export"); zeff_functions.csv, row 165

Step 22b2 of release 0.7.0 built the engine's own rasteriser and the PNG writer, and settled the question the opening of the release left for that step: whether the bytes of a PNG are held identical on every machine or only its scene is. They are held identical. The decision is one the owner would take; it was taken on the recommendation under his standing instruction of 12 November 2026 ("If at any point any decisions to be taken by me, I will go by your recommended decisions"), and the identity jobs of the commit of that step agreed on the four targets and on WebAssembly. The sentence of section 7.6 read "so a figure's SVG and PDF bytes are identical on every machine, as the numbers are"; it now names the three formats, "a figure's SVG, PDF and PNG bytes". The note of catalogue row 165 said "PDF and PNG at step 22b"; it now says that both are written, at step 22b3a. The usage line of the row is unchanged.

## 12 November 2026 — zeff_functions.csv, row 461

Open decision #106 was taken on 12 November 2026 as option A, on the register's recommendation under the owner's standing instruction of that day: every mark takes `x:` and `y:`, and each other aesthetic it draws, for its own layer. Section 7.6 of the Language Reference already says that a layer may "override a mapping", and the catalogue gave the marks no option to do it with; the decision settles the disagreement in favour of the sentence. Step 23a of release 0.7.0 builds it on `points`. The usage line of catalogue row 461 was `p.points(data: Frame, alpha: Float = 1, size: Float, jitter: Float = 0)`; it is now `p.points(data: Frame, x: Var | Expr, y: Var | Expr, color: Var | Str, size: Var | Float, shape: Var | Str, alpha: Float = 1, jitter: Float = 0)`. The usage lines of the other catalogued marks gain their options as each is built, and each is logged here.

## 12 November 2026 — Language Reference, section 7.6 ("Defaults")

Decision #118, F9, adopted by the owner on 11 November 2026, fixes "the default order of eight shapes and six line types, distinguishable in greyscale", and asks that the line types be written into section 7.6 at the step that builds lines. Step 23b of release 0.7.0 builds them in the three writers of figures. The table of defaults gains the row "Line types": the six names in their order (`solid`, `dashed`, `dotted`, `dash_dot`, `long_dash`, `dash_dot_dot`), the lengths of ink and gap of each in widths of the line, and the rule that the ink begins where the line begins with its ends cut square. Which six, their names and their lengths were chosen at this step on the recommendation, under the owner's standing instruction of 12 November 2026; the catalogue is unchanged, the option that names a line type arriving with `lines` at step 23c.

## 12 November 2026 — zeff_functions.csv, row 462

Step 23c1 of release 0.7.0 builds `lines`. Under open decision #106 (option A, taken on 12 November 2026) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer, and decision #118, F9, gives a line a type. The usage line of catalogue row 462 was `p.lines(data: Frame, width: Float = 1)`; it is now `p.lines(data: Frame, x: Var | Expr, y: Var | Expr, color: Var | Str, group: Var, linetype: Var | Str, width: Float = 1)`, and its status is `implemented`.

## 12 November 2026 — zeff_functions.csv, row 463

Step 23c2 of release 0.7.0 builds `step`. The usage line of catalogue row 463 was `p.step(data: Frame)`; it is now `p.step(data: Frame, x: Var | Expr, y: Var | Expr, color: Var | Str, group: Var, linetype: Var | Str, width: Float = 1, direction: hv | vh | mid = hv)`, and its status is `implemented`: the options of `lines` under open decision #106 and decision #118, F9, and `direction:` for the three ways R's `geom_step` has, under the owner's rule of open decisions #98 and #99 that what R or Stata offers for a procedure is an option.

## 12 November 2026 — zeff_functions.csv, rows 465 and 466

Step 23d1 of release 0.7.0 builds `area` and `ribbon`. Under open decision #106 (option A, taken on 12 November 2026) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer; a filled mark draws `fill` and is parted by `group`. The usage line of catalogue row 465 was `p.area(data: Frame, alpha: Float = 0.6)`; it is now `p.area(data: Frame, x: Var | Expr, y: Var | Expr, fill: Var | Str, group: Var, alpha: Float = 0.6)`. That of row 466 was `p.ribbon(data: Frame, low: Var | Expr, high: Var | Expr, alpha: Float = 0.3)`; it is now `p.ribbon(data: Frame, x: Var | Expr, low: Var | Expr, high: Var | Expr, fill: Var | Str, group: Var, alpha: Float = 0.3)`, without `y:`, which a band does not read. The status of both is `implemented`.

## 12 November 2026 — zeff_functions.csv, row 465

Step 23d2 of release 0.7.0 gives `area` the three ways R's `geom_area` places the areas of several groups, under the owner's rule of open decisions #98 and #99 that what R or Stata offers for a procedure is an option. The usage line of catalogue row 465 gains `position: overlay | stack | fill = overlay` after `alpha:`, in the words of `position:` of `bars` (row 464) with `overlay` for the areas that each reach down to zero.

## 12 November 2026 — zeff_functions.csv, rows 470 and 471

Step 23e1 of release 0.7.0 builds `hline` and `vline`. Under open decision #106 (option A) a mark takes each aesthetic it draws for its own layer, and decision #118, F9, gives a line one of six types. The usage line of catalogue row 470 was `p.hline(data: Frame, at: Float | Var, style: solid | dashed | dotted = dashed)`; it is now `p.hline(data: Frame, at: Float | Var, color: Var | Str, style: solid | dashed | dotted | dash_dot | long_dash | dash_dot_dot = dashed, width: Float = 0.5)`, and row 471 (`vline`) is changed in the same way. `style:` keeps its name and its default and gains the three further types of line that `lines` has. The status of both is `implemented`.

## 12 November 2026 — zeff_functions.csv, row 469

Step 23e2 of release 0.7.0 builds `rug`. Under open decision #106 (option A) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer. The usage line of catalogue row 469 was `p.rug(data: Frame, sides: x | y | both = x)`; it is now `p.rug(data: Frame, x: Var | Expr, y: Var | Expr, color: Var | Str, sides: x | y | both = x, alpha: Float = 1)`, and its status is `implemented`.

## 12 November 2026 — Language Reference, section 3.7 ("Resolution by parameter type")

Open decision #127 (option B, taken on 12 November 2026 on the recommendation under the owner's standing instruction) settles what a bare name means where a parameter takes a variable or a value, which the table did not say. Step 23f of release 0.7.0 builds it. The table gains the row "A variable or a value (`Float | Var`, `Var | Float`, `Var | Str`)": a column; where the frame has none of that name, a script binding that holds a number or text, as the parameter takes; where both exist the column, with W0102; a loop variable or parameter holding such a value is that value, a clash with a column being Z0106; looked up in the frame the call draws when the statement runs, then in the enclosing scopes. This is the order the "Name lookup" row already gives for a frame method. No script that ran before changes its meaning: a name that was no column was refused (Z0101). A script in which a `let` binding of a number or of text has the name of a variable given to such an option now has the warning W0102, and draws what it drew.

## 12 November 2026 — Language Reference, section 7.6 ("Mappings and constants")

The same decision (#127, option B) touches the sentence of section 7.6 that says a bare name maps a variable and a string sets a constant. It gains the sentence: "A bare name that is no variable of the frame and is bound to a string, or for `size:` to a number, is that value (section 3.7, "Resolution by parameter type")." Until step 23f of release 0.7.0 such a name was refused (Z0101), which steps 20c and 20d had tested on purpose; those tests now hold a binding of another type, which is still refused.

## 12 November 2026 — zeff_functions.csv, row 464

Step 24b of release 0.7.0 builds `bars`. Under open decision #106 (option A) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer; a bar draws `fill` and is parted by `group`. The usage line of catalogue row 464 was `p.bars(data: Frame, position: stack | dodge | fill = stack, width: Float)`; it is now `p.bars(data: Frame, x: Var | Expr, y: Var | Expr, fill: Var | Str, group: Var, position: stack | dodge | fill = stack, width: Float = 0.9, alpha: Float = 1)`: the default of `width:` is written, 0.9 of the gap between two values of `x` as in ggplot2, and `alpha:` is added. Its status is `implemented`.

## 12 November 2026 — zeff_functions.csv, row 468

Step 24c of release 0.7.0 builds `tile`. Under open decision #106 (option A) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer. The usage line of catalogue row 468 was `p.tile(data: Frame, fill: Var)`; it is now `p.tile(data: Frame, x: Var | Expr, y: Var | Expr, fill: Var | Str, alpha: Float = 1)`: `fill:` also takes a string for one colour, as on `plot`, and `alpha:` is added. Its status is `implemented`.

## 12 November 2026 — zeff_functions.csv, row 467

Step 24d of release 0.7.0 builds `text`. Under open decision #106 (option A) a mark takes `x:` and `y:` and each other aesthetic it draws for its own layer. The usage line of catalogue row 467 was `p.text(data: Frame, label: Var, size: Float, nudge: List)`; it is now `p.text(data: Frame, x: Var | Expr, y: Var | Expr, label: Var, color: Var | Str, size: Float = 8, nudge: List)`: the default of `size:` is written, 8 points, the size of the labels of an axis. Its status is `implemented`.

## 12 November 2026 — Language Reference, section 7.6 (the row "Scales" of the grammar table)

Three rules decided earlier are written into the section at the step that builds them, step 25b of release 0.7.0. (1) Decision #118, F5, adopted by the owner on 11 November 2026: "`limits:` sets the visible range only: marks outside are clipped and counted in a note, statistical layers use every row, and removing rows is `where`". (2) and (3) Open decision #128, option C, taken on 12 November 2026: "a Str or a Category variable makes an axis of categories, and a number with value labels a linear axis with its breaks at the labelled values, written as their labels". The catalogue rows 476 and 477 keep their usage lines and are marked `implemented`; `date` and a pattern for `labels:` are refused until step 25c builds the axis of dates.

## 12 November 2026 — Language Reference, section 7.6 (the row "Scales" of the grammar table)

Step 25c1 of release 0.7.0 builds the axis of dates, of which the section named only the kind `date`. Under open decision #129 (option A, taken on 12 November 2026) the row gains, after the rule of the axis of categories: "a Date or a DateTime variable makes an axis of dates, placed in proportion to the time, with its breaks on the calendar, written in the ISO form of tables cut to the part they differ in". Nothing else in the row changes; `scale_x(date)` with its limits, breaks and labels is built at step 25c2.

## 12 November 2026 — zeff_functions.csv, rows 470 and 471; Language Reference, section 3.7

Step 25c2 of release 0.7.0 lets a reference line stand at one date on an axis of dates. The usage lines of catalogue rows 470 (`hline`) and 471 (`vline`) had `at: Float | Var`; they now have `at: Float | Date | DateTime | Var`. In section 3.7 the row "A variable or a value" gains that form among its examples, and "a script binding that holds a number or text" becomes "a number, text or a date": the rule of open decision #127 (option B) is the same, and now reaches the dates the parameter takes, so `let crash = date("2008-09-15")` and `vline(at: crash)` draw the line. Rows 476 and 477 keep their usage lines: `date`, and `labels:` as one string, were there since the catalogue was written and are built at this step.

## 13 November 2026 — zeff_functions.csv, row 484

Step 26c of release 0.7.0 builds `annotate`. Its usage line had `x: Float, y: Float`: a place on an axis of numbers alone. Since steps 24a and 25c1 an axis may hold categories or dates, and a text is as often wanted at a category or at the date of an event. The line is now `p.annotate(text: Str, x: Float | Str | Date | DateTime, y: Float | Str | Date | DateTime, size: Float)`: the name of a category on an axis of categories and a date on an axis of dates, as `hline` and `vline` take a date since step 25c2. The row is marked `implemented`.

## 13 November 2026 — zeff_functions.csv, row 472

Step 28a of release 0.7.0 builds the layer `histogram`. Its usage line had `p.histogram(data: Frame, bins: Int, binwidth: Float)`. By the owner's ruling of 10 November 2026 on question 2 of open decision #99 ("Yes, add them"), which the checklist's step 28 carries, the layer takes the rule for the number of bins, where the first bin begins, and what the height of a bar shows. The line is now `p.histogram(data: Frame, bins: Int | sturges | scott | fd = fd, binwidth: Float, start: Float, scale: count | density | fraction | percent = count)`. The status of the row stays `planned` until step 28 is complete and the row is marked with the others of the statistical layers; the usage line of the shorthand, row 229, is amended at step 29.

## 13 November 2026 — zeff_functions.csv, row 473

Step 28b of release 0.7.0 builds the layer `density`. Its usage line had `p.density(data: Frame, bandwidth: Float, adjust: Float = 1)`. By the owner's ruling of 10 November 2026 on question 2 of open decision #99, which the checklist's step 28 carries, the layer takes the kernel. The line is now `p.density(data: Frame, bandwidth: Float, adjust: Float = 1, kernel: gaussian | epanechnikov | rectangular | triangular | biweight | cosine = gaussian)`. The status of the row stays `planned` until step 28 is complete; the usage line of the shorthand, row 234, is amended at step 29.

## 13 November 2026 — Language Reference, section 7.6 (the row "Statistical layers" of the grammar table)

Step 28d of release 0.7.0 builds the layer `errorbars`. The row of the grammar table had `errorbars(ci:)`, an option the layer does not have: the catalogue (row 475), the sample script (`.errorbars(low: mean_lwage - 1.96 * se, high: mean_lwage + 1.96 * se)`) and the checklist all give it `low:` and `high:`, the two ends of the interval, which the script computes. An error of the table, found while coding. The row now has `errorbars(low:, high:)`. The usage line of catalogue row 475 is as it was; rows 472 to 475 are now `implemented`, step 28 being complete.

## 13 November 2026 — zeff_functions.csv, rows 231 and 232; Language Reference, section 7.6 ("Shorthands")

Step 29a of release 0.7.0 builds the shorthands `line` and `bar`. The specification's sample script writes `wages.histogram(lwage, bins: 40, by: female)`, and no usage line of a shorthand had `by:`, nor did the text say what it means in a plot. By open decision #133 (option A, taken on 13 November 2026 under the owner's standing instruction, his to overturn) every shorthand that draws the rows of a frame takes `by: Var | Vars`, which parts the plot into panels as `facet(by:)` does. The usage lines are now `data.line(x, y, color: Var, by: Var | Vars)` and `data.bar(var, color: Var, by: Var | Vars)`, both rows `implemented`; the paragraph "Shorthands" of section 7.6 gains one sentence with the rule. The rows of the other shorthands are amended as steps 29b to 29d build them.

## 13 November 2026 — zeff_functions.csv, row 230

Step 29b of release 0.7.0 builds the shorthand `scatter`. By open decision #133 (option A) its usage line gains `by:`: it is now `data.scatter(x, y, fit: none | linear = none, color: Var, by: Var | Vars)`, and the row is `implemented`.

## 13 November 2026 — zeff_functions.csv, rows 229, 233 and 234

Step 29c2 of release 0.7.0 builds the shorthands `histogram`, `boxplot` and `density` on a frame. Row 229 had `data.histogram(var, bins: Int)`: by the owner's ruling of 10 November 2026 on question 2 of open decision #99, which the checklist's step 29 carries, the shorthand has the options of the layer, and by open decision #133 (option A) it has `by:`, which the sample script writes; it is now `data.histogram(var, bins: Int | sturges | scott | fd = fd, binwidth: Float, start: Float, scale: count | density | fraction | percent = count, by: Var | Vars)`. Row 234 had `data.density(var, color: Var)`: by the same two decisions it is now `data.density(var, color: Var, bandwidth: Float, adjust: Float = 1, kernel: gaussian | epanechnikov | rectangular | triangular | biweight | cosine = gaussian, by: Var | Vars)`. Row 233 had `data.boxplot(var, group: Var)`: by open decision #133 it is now `data.boxplot(var, group: Var, by: Var | Vars)`. The three rows are `implemented`.

## 13 November 2026 — zeff_functions.csv, row 235

Step 29d of release 0.7.0 builds the shorthand `qq_plot`. By open decision #133 (option A) its usage line gains `by:`: it is now `data.qq_plot(var, distribution, by: Var | Vars)`, and the row is `implemented`.

## 13 November 2026 — zeff_functions.csv, row 236

Step 29e of release 0.7.0 builds the shorthand `heatmap`. Its usage line, `data.heatmap(vars)`, is as it was; the row is `implemented`. With it rows 229 to 236, the eight shorthands, are all `implemented`, step 29 being complete.

## 13 November 2026 — zeff_functions.csv, row 545 (new); Engine and Project Specification, sections 9.1, 8.2 and 14

Step 30a of release 0.7.0 builds `fit.design()`. Open decision #71 (decided 6 November 2026, option A) has it built at step 30 "its catalogue row added there". The row is added: `545,design,regress,…,fit.design(),"The design the fit was computed on, as a frame: a variable for each term, of the fitted frame's length",…,0.7.0,implemented,exact,Rust`. The Engine and Project Specification names the function where it lists the package: `src/diagnostics.rs` and `help/design.md` in the layout of `regress` (section 9.1), `design` among the linear-model methods (section 8.2), and the row of release 0.7.0 in the build order (section 14), whose count goes from 65 to 66 and which gains "`design` on a fit (#71)".

## 13 November 2026 — zeff_functions.csv, row 248 (the note)

Step 30b of release 0.7.0. The note of the row of `vif` said that its layer is Rust because "the fitted design is not reachable through the result interface (open decision #71)". Since step 30a it is reachable, through `design()`. By open decision #136 (option A, taken on 13 November 2026 under the owner's standing instruction, his to overturn) the function stays in Rust at 0.7.0: a Zeff body can compute the factors from the design, and a test does, but it cannot print the lines under the table nor title it by the name of the fit, and it would pass over the data where the Rust function reads the Gram matrix the fit keeps. The note now says so. The usage, the release and the status of the row are as they were.

## 13 November 2026 — zeff_functions.csv, row 228

Step 30c of release 0.7.0 builds `fit.coef_plot()`. The row had its layer as Zeff. Decision #118, F11, adopted by the owner on 11 November 2026, has every layer that draws an interval record its kind and level in the scene and the caption state it; `errorbars` called from a script draws the two ends it is given and records `given`, and nothing a Zeff body can write tells it that the ends are a confidence interval at the level of the fit. The plot is therefore built in Rust, where the layer is told; the layer of the row is Rust, with a note saying why, and the row is `implemented`. The usage line is as it was.

## 13 November 2026 — zeff_functions.csv, row 227

Step 30d of release 0.7.0 builds `fit.plot()`. The usage line and the layer of the row are as they were; the row is `implemented`. With it rows 227 and 228, the two result plots, are `implemented`, the package `plot` stands at 35 of 35 functions, and step 30 is complete.

## 13 November 2026 — zeff_language_reference.md, section 3.5 (the example)

Step 31a of release 0.7.0 builds the formatter, and its first test is the section's own "Before and after `zeff fmt`". The example was in error against the table above it: its one line, once spaced as the table says, is 96 characters long, which fits in the 100 the table allows, and the table breaks a chain only "that does not fit on one line". The after of the example nevertheless showed it broken. The example is lengthened so that it shows what it was written to show: the before is now `let m=wages.where(year>=2010).reg(lwage~educ+exper+exper^2,fe:firm+year,cluster:firm,se:robust)`, 109 characters once spaced, and the after is the same chain broken one method to a line. The table is unchanged. The formatter's test reads the two blocks from the section and asks that the first be formatted to the second, so the example cannot drift from the formatter again.

## 13 November 2026 — zeff_engine_specification.md, section 2.1 (the row of `zeff fmt`)

Step 31b of release 0.7.0 builds the command. The table of commands had "`zeff fmt` | Format every script in the project (no options)", while the Testing Handbook (section 2, the routine on every change) runs `zeff fmt --check` and the row of release 0.7.0 asks for it: the two could not both stand. "No options" was written of the style, which has no settings (section 3.5 of the Language Reference), and the row now says so: it names the scripts the command formats (the `.zeff` files of `scripts/` and `functions/`), says that the style has no settings, and gives `--check`, which writes nothing, names the scripts that would change and exits with 1 if there is one.

## 13 November 2026 — zeff_samples.zeff (a change of form)

Step 31b formats every script of the repository with `zeff fmt`, the sample script of the specification among them, as open decision #137 (point 7) said it would be. Eleven of its 292 lines change, in spacing alone: nine comments at the ends of lines now start at column 55, or two spaces after their code where the code reaches further (lines 17, 27, 65, 77, 80, 199, 218, 231 and 232); the `by:` of line 71, which was aligned by hand, stands under the first argument of its call; and line 246, whose code was 105 characters long, is broken after its commas into three. No statement, name, value or comment is changed: the formatter checks that the script it writes has the tree and the comments of the script it was given. A test of the syntax crate holds the file to this form from now on.

## 13 November 2026 — zeff_engine_specification.md, section 9.1 (the row "Warnings and notes")

Step 32f of release 0.7.0 narrows the "Warnings and notes" of the built-ins written in Zeff, by open decision #139 (option A, taken on the recommendation under the owner's standing instruction, his to overturn). The row said that the list of such a function is "generated from the functions its body calls and from the codes it gives `warn` and `note`". That rule alone gave pages that named errors their bodies cannot raise (the page of `kurtosis` listed eighteen codes, eight of which it can raise) and left out the codes of a body's own operators and conditions (`winsorize(x, at: NA)` stops with Z0203, which its page did not list). The row gains two sentences: a built-in written in Zeff carries, beside its file, the codes of the called functions that its body cannot raise, each with its reason, and the codes of its own operators and conditions, each with when; a line that no longer applies fails the build, and the tests raise every code left on such a page through the function. Nothing changes for a function written in Rust, nor for a function of a project.

## 14 November 2026 — zeff_language_reference.md, sections 3.7 ("Name lookup", "Resolution by parameter type"), 5.3 ("Scope"), 6 ("Names inside a frame's methods") and 11 (the row of W0102)

Step 38c of release 0.7.0 builds open decision #140 (option A, taken on the recommendation under the owner's standing instruction of 12 November 2026, his to overturn). The text had one order of lookup inside a frame's methods, for a script and for the body of a function alike: a loop variable or a parameter first, a clash with a column being an error (Z0106); then the column; then a `let`, under the warning W0102. In the body of a function that order made the result depend on the names of the variables of the frame given, against section 5.3 ("a function gives the same result wherever it is called"): `mad`, `skewness` and `kurtosis` were wrong from 0.5.0 to 0.6.0 for that reason, and a frame with a variable called `var` could not be given to them at all. The five places now say that inside the body of a function a name the function binds (a parameter, a `let`, a loop variable, the parameter of a function written inside the body) is that binding whatever the frame's columns are called, with no error and no warning; that a name the function does not bind is a column, as before; and that a column sharing a bound name is written `data["name"]`. The order in a script is unchanged, word for word. No function's signature, no code and no message changes; Z0106 and W0102 keep their meanings and are no longer raised for a name bound in a function's body.

## 14 November 2026 — zeff_functions.csv (rows 539, 540 and 541) and zeff_language_reference.md, section 4 (the row "Result" of the table of types)

Step 38d of release 0.7.0 builds open decision #100 (option A, the owner's ruling of 13 November 2026). The usages of `statistic`, `df` and `effect_size` were `t.statistic()`, `t.df()` and `t.effect_size()`; they are now `t.statistic(term: Term?)`, `t.df(term: Term?)` and `t.effect_size(term: Term?)`, as `p_values` already was, and each description says that the figure is the whole test's or that of the row of the table named. The row "Result" of the types table gains one clause saying the same: where a test's result prints a table of several rows (the terms of a factorial `anova`, the comparisons of `posthoc`), the four methods read one row by its name, and without a name give the figure of the whole test. Nothing else changes: the four return what they returned without a name.

## 14 November 2026 — zeff_functions.csv (row 171, `anova`)

Step 38e of release 0.7.0 builds open decision #101 (option A, the owner's ruling of 13 November 2026). The usage of `anova` had `effect: eta | omega | epsilon = eta` in both forms; it now has `effect: eta | omega | omega_f | epsilon = eta`. The description gains one clause, that `effect: omega_f` gives the partial omega squared computed from F as Stata's `estat esize` and R's `F_to_omega2` give it, and the list of counterparts gains `F_to_omega2()`. `omega` stays the ruled formula and the default stays `eta`.

## 14 November 2026 — zeff_functions.csv (row 195, `posthoc`) and zeff_language_reference.md, section 11 (the codes numbered while the engine was built)

Step 38f of release 0.7.0 builds open decision #105 (option A, the owner's ruling of 13 November 2026). The usage of `posthoc` was `fit.posthoc(method: ..., term: Term?)`; it gains `level: Float = 0.95`, the level of the intervals of the five single-step methods. The ruling asks for a note where `level:` is written out with a step-wise method, which has no intervals, and the checklist for a code on it: the table of codes numbered while the engine was built gains the row W0401, "an option written out that changes nothing in the call, printed as a note". It is the first code of the W04 family, the warnings of the area of arguments (Z04xx), as the table of areas provides.

## 14 November 2026 — zeff_engine_specification.md, section 8.2 (the table's rows of `results` and `regress`, and the totals) and section 9.2 (the headings of `core` and `regress`, and the list of `core`)

Found at step 40c of release 0.7.0, where the counts of section 8.2 are held to the catalogue. Seven functions joined 1.0 during the release, each by an open decision and each with its row in `zeff_functions.csv`: `statistic`, `df`, `effect_size`, `h0`, `h1` and `alternative` in `results` (#94, 9 November 2026) and `design` in `regress` (#71, step 30a). The heading of the `results` package in section 9.2 already said 24, and the list of `regress` there already named `design`, but the summary table still had 18 for `results` and 9 for `regress`, the heading of `regress` in section 9.2 still said 9, the heading of `core` there still said 70 where the table and the catalogue have 75 and its list lacked `note` and `name_of` (#70; `map`, `filter` and `reduce` of #79 were named), and the totals 272 functions in 1.0 and 538 in all. The table now has 24 and 10, the headings 75 and 10, the list of `core` its two names, and the totals 279 in 1.0 (183 in tier 1, 15 in tier 2), 264 written in Rust and 15 in Zeff as the catalogue's `layer` column has them, and 545 in all. Every package's three counts, in the table of section 8.2 and in the headings of section 9.2, now equal the catalogue's, checked row by row. No function changes.

## 14 November 2026 — zeff_language_reference.md, section 11 (the row of Z0803)

Found at step 40a of release 0.7.0 by a mutant the tests did not catch. The row gave Z0803 to a regression's outcome too large to square, and the factorial `anova` already raised it for its outcome and its terms. `t_test`, the one-way `anova` and Pearson's `correlation` did not: on a variable with a value above 1e150 in size they printed a standard deviation of `Inf` with t = 0 and p = 1, an F of `Inf`, and a coefficient of 0, which are wrong results and not limits of a method. They now refuse the variable, and the row says so in one more sentence. The code keeps its meaning: a value too large for the arithmetic to square.

## 15 November 2026 — zeff_risk_register.md, summary table and a new review section; zeff_open_decisions.md, summary table

The register's review at the close of 0.7.0, as the register itself and the standing release procedure require: the likelihood of R8 lowered from Medium to Low after its first test (the figures' bytes agreed on every target through the release) and that of R9 raised from Low to Medium (the weekly and nightly jobs met the runners' time limits); the review section records each risk's figures. In the open-decisions register, the summary table gained the rows of fifteen decisions of this release that had entries and no row (#127 to #133, #136 to #140, #143, #145 and #147). Neither change touches the normative text of the language or of the engine.


## 15 November 2026 — zeff_open_decisions.md, status, summary rows and entries #73, #81, #86, #87, #89, #90, #92, #93, #108, #109, #130, #131, #132, #136 and #147

The owner took the decisions due at 0.8.0 on 15 November 2026, when release 0.8.0 opened (step 1 of `docs/releases/0.8.0.md`), each as the checklist recommended under his standing instruction of 12 November 2026: #86, #87, #89, #90, #108 and #147 adopted (option A each) and built at this release; #73 adopted in steps (`.typ` export now, the typst library measured before anything is linked); #81 adopted for 1.0 and built after 1.0 unless the owner asks otherwise; #92 closed with the tests in Rust; #93 deferred to the release that builds the `power` family; the second halves of #130 and #131 built, those of #132 and #136 and question 2 of #109 not before 1.0. A status paragraph, the summary rows and a decided line under each entry record them. #18 stays open until the close of the release. Non-normative; the amendment of section 9.1 under #103 follows at step 2.

## 15 November 2026 — zeff_engine_specification.md, section 9.1 (the table of parts, the Sources paragraph and a new paragraph, "The contract of 0.8.0")

Open decision #103, the owner's decision of 11 November 2026 (option A), applied as step 2 of release 0.8.0. The table of parts gains In brief (functions with more than one way of being called), Missing values (every function that reads data), A common mistake (every function with a coded diagnostic of its own), Coming from R or Stata (every function whose `equivalent` column names a function or command; its first line generated from that column) and Related tasks (where it helps); the Details row allows short headings; the Examples row asks for a caption on every example, every optional argument of the function's own in some example, and every example on the shipped datasets or on values written in the statement. The Sources paragraph names the three new pieces of markup (a level-three heading inside Details, a three-column table, a comment line as a caption) and the `///` keys of a function written in Zeff. A new paragraph says how the contract is enforced: in full on every function released at 0.8.0 or later and on every revised page, and through the list `kernel/zeff-registry/unrevised.txt` on the pages written before, which is empty at 0.10.0; a module in `functions/` is held to Z0319 and no more. The wording of each requirement is the decision's; what the decision left open (what "more than one form of call" and "reads data" mean to the build check, and that a mistake's diagnostic is shown without its source excerpt) is recorded in `docs/decisions.md` under this date.

## 15 November 2026 — zeff_help_examples.md, a new page, `zeff help tabulate`

Step 2 of release 0.8.0. The document's seven pages show the contract as it stood; the new page shows the contract of 0.8.0 as the engine prints it (open decision #103, decided 11 November 2026), taken from the engine's own output for the revised page of `tabulate`, the function the owner's approved sample described. The seven older pages are left as written, since the pages they stand for are on the list of unrevised pages until their packages are revised.

## 15 November 2026 — zeff_language_reference.md, section 3.2 (the record literal) and section 3.7 (the row "Words and types")

Open decision #87, decided 15 November 2026 (option A), applied as step 4 of release 0.8.0. The example record of section 3.2 is written `{ se: robust, cluster: vars(firm) }`, since a record literal holds no bare variable name (the correction of 6 November under #83), and the row of section 3.7 says what the engine now does: a list of exactly one variable, `vars(firm)`, is accepted wherever a parameter takes one variable, directly or through a spread, and stands for that variable; a list of two or more there is an error (Z0401). Nothing else changes.

## 15 November 2026 — zeff_language_reference.md, section 3.7 (the table "Resolution by parameter type", the row of a term name)

Open decision #147, decided 15 November 2026 (option A), applied as step 5 of release 0.8.0. The row says that inside the body of a function a name the function binds that holds a `Var` or a `Str` is the term it names, so `coef(on)` in a function with a parameter `on` reads the coefficient of the variable the parameter holds: one rule with the row above it and with #140, the function's names coming first everywhere. A name the function does not bind, and every name in a script, is the term of that name as before.

## 15 November 2026 — zeff_language_reference.md, section 3.7 (the row "Columns and scalars")

Open decision #108, decided 15 November 2026 (option A), applied as step 6 of release 0.8.0. The row said that a scalar function applies row by row when given a column and did not say what happens when the column's type is one the function does not take; it now says the column is refused when the statement runs (Z0401), as one value of that type is refused when the script is checked, with the conversion that would make it fit. Until this release such a column gave `NA` on every row without a message in `core`, and an internal error in `time` and `text`; the release notes of 0.8.0 list the change as breaking, with the rewrite.

## 15 November 2026 — zeff_functions.csv (row 61, `error`), zeff_language_reference.md, section 5.4, and zeff_engine_specification.md, section 9.1 (the Sources paragraph)

Open decision #89, decided 15 November 2026 (option A, with the argument's name), applied as step 7a of release 0.8.0. The usage of `error` was `error(message)`; it is `error(message, code: Code?, argument: Str?)`, and the description says that the two options are taken in the file of a built-in written in Zeff alone. Section 5.4 of the Language Reference says the same in one sentence (a script's error is always Z0001; the options written in a script are refused, Z0404), and the Sources paragraph of section 9.1 of the Engine Specification lists them with the other pieces that hold in a built-in's file only: the code is one of the engine's error codes with an explained page, checked when the registry is built, and joins the page's "Warnings and notes". Nothing changes for a script.

## 15 November 2026 — zeff_engine_specification.md, section 9.1 (the Sources paragraph) and section 8.2 (the totals); zeff_functions.csv (row 121, `drop_missing`)

Open decision #90, decided 15 November 2026 (option A), applied as step 7b of release 0.8.0. The Sources paragraph says that a list of variables given to a built-in written in Zeff is resolved against the frame the function works on before the body sees it (a range expanded by position, each name once, Z0101 and Z0401 as the verbs written in Rust give them), and that a project function receives the names as written. With that piece and the coded errors of #89, `drop_missing` is written in Zeff: the `layer` of row 121 returns to Zeff and its note says when, and the totals of section 8.2 read 263 functions written in Rust and 16 in Zeff, as the catalogue's `layer` column has them. No function, name or printed result changes.

## 15 November 2026 — zeff_functions.csv (row 481, `labels`) and zeff_language_reference.md, section 7.6 (the row "Guides and theme")

Open decision #131, option B, decided 12 November 2026 for 0.8.0 and applied as step 8a2 of that release. The usage of `labels` was `p.labels(title:, subtitle:, x:, y:, color:, caption:)`; it gains `fill: Str`, `size: Str` and `shape: Str`, the titles of the legends of those aesthetics, written after the six so that no call written by position changes, and the description names them. The grammar table of section 7.6 lists the nine. An addition: no script written for 0.7.0 prints or draws anything else.

## 15 November 2026 — zeff_functions.csv (the roadmap rows), and zeff_engine_specification.md, section 8.2 (the tier tables and the totals), section 9.2 (the roadmap lists) and section 14 (the table "After 1.0")

Open decision #113, decided 11 November 2026 (option A), applied as step 8c1 of release 0.8.0, with #123 of the same day. *The catalogue.* Every roadmap row names a release of the owner's plan of 29 releases after 1.0 in the place of "after 1.0" or of a number of the plan before it (two rows excepted, `levene_test` and `bartlett_test`, which step 8j of this release merges into `variance_test`, #97). The merges and renames the decision lists are made, a merged family being one row at the release its first form arrives, its usage listing every option word and its notes saying which words arrive later, and the other rows of the family removed, as #97 has it: `poisson`, `negbin`, `gamma_reg` and `fractional` into `glm` (one option row at 1.7, since `glm` itself arrives at 0.9.0, #112); `glmm` into `mixed(family:)`; `lasso` renamed `penalized` and `spec.lasso` `spec.penalized`; `conditional_logit`, `nested_logit` and `mixed_logit` into `discrete_choice`; `blp_demand` renamed `demand`; `heckman` renamed `selection`; `lee_bounds` renamed `bounds`; `ipw` and `entropy_balance` into `weighting`; `aipw` renamed `doubly_robust`; `late` and `cuped` into `experiment`; `oster` into `sensitivity(method:)`; `loess` renamed `kernel_reg`; `kmeans`, `kmedoids`, `hierarchical`, `dbscan` and `gaussian_mixture` into `cluster`; `tsne` and `umap` into `embed`; `jarque_bera_test` and `mardia_test` into `normality_test`; `box_m_test` and `sphericity_test` into `cov_test` (in `stats`); `parallel_analysis` renamed `factor_count`; `reset_test` renamed `spec_test`; `durbin_watson` and `ljung_box_test` into `serial_test`; `partial_dependence` renamed `feature_effects`; and `panel_reg(effects:)` written `panel_reg(method:)`. One row is removed because the owner's table leaves its method unplanned: `trend_forecast` (a forecast in the manner of Prophet). The catalogue has 527 rows where it had 545, 248 of them on the roadmap. A note that only said "planned for" an old release is dropped; the release numbers inside the notes of `cfa`, `sem`, `model`, `matrix`, `vector` and `transpose` follow the plan. Rows the plan does not list are placed by its rules, each confirmed when its release is planned: the date and index helpers `duration`, `to_timezone`, `growth_rate`, `index_number` and `rolling` with the time-series basics of 1.2; `ci_median`, the three rank tests and the inequality indices with the basic "other" methods of 1.5; `subgroups` with moderation at 1.6; `simulate`, `welfare` and `robust_decision` with the structural models of 1.22; `effect_convert`, `p_curve` and `replication_test` with meta-analysis at 1.17, and `meta_3level` and `network_meta` with synthesis at 1.24. *Section 8.2 and 9.2.* The roadmap counts of the tier tables and of each package's heading follow the catalogue, each package's roadmap list is written by release, and the totals say 248 on the roadmap and 527 in all; the counts for 1.0 are unchanged. *Section 14.* The table "After 1.0" is the 29 releases of the decision, each with its level, its domain, its contents as the decision words them, the catalogue's functions of that release and the engine work the table before it named, moved to the release its method went to; both this table and the Zemp release table are written without third-party packages, which ship with 2.0.0 at the earliest (#123), and user-defined types stay at 1.15. The paragraph after the table says where each release of the earlier plan went.

## 15 November 2026 — the release numbers after 1.0 written elsewhere: zeff_engine_specification.md (sections 8.2, 8.7, 14, 14.1 and the open items of section 15), zeff_language_reference.md (sections 4.1, 4.2, 4.3, 5.5, 6.1, 6.2, 7.1, 7.4, 7.5, 1.5 and 3), zemp_specification.md (sections 2, 3, 6, 7, 8, 10, 12, 15 and 17), zeff_testing.md (section 1.2), zeff_help_examples.md (the page of `t_test`) and zeff_samples.zeff (the comments on later releases)

The same decisions, applied in the same step: a correction of numbers, with no change of design. A sentence that named a release of the plan before 11 November 2026 names the release the plan of #113 gives the same thing: the survey design 1.17; WLSMV for ordered items and the fitting of `efa()` blocks 1.25; matrices and the user estimators 1.15; Bayesian estimation 1.17; `stream` 1.8; Poisson with fixed effects 1.7, written `glm(..., family: poisson)`; `mixed`, `growth` and random effects 1.11, the generalised mixed models being `mixed` with `family:`; model blocks, `cfa`, `sem` and omega in `reliability` 1.12; the splits, the folds and `score` 1.4 and the recipes, the specifications and tuning 1.14 (so section 7.5 is headed "from 1.4 and 1.14" and section 7.4 "from 1.12"); the staggered `did` 1.19 and the two-period one 1.9; the power functions, the designed experiments and `survey()` 1.17 and the repeated-measures ANOVA 1.16; a reader shipped by a third-party package, and every other mention of such packages, 2.0.0. `spec.lasso` is written `spec.penalized` and `partial_dependence` `feature_effects` wherever the text or the sample script names them. In section 14 of the Engine Specification the cadence table says "no new edition before 1.15", where the last release of the earlier plan, 1.11, stood; section 14.1 says that it was written when the dated releases ended at 1.11 and that the table of section 14 holds where the two differ, and its own numbers follow the plan; of the open items of section 15, the one on a file of several frames is due by 1.14 (the release of the heavy models, where 1.5 stood), the one on swapping the releases of difference-in-differences and latent variables is closed as overtaken by #113, and the one on Bayesian estimation names 1.17. In the Zemp Specification, section 15 says that the releases after 1.0 are those of #113 without third-party packages before 2.0.0, its row for Zemp 0.3 names the `glm` and `curve` of #112 (the owner's addition to #113), its row for the later releases runs from 1.2 to 1.29, and the report document and AI assistance carry no release of their own, being scheduled by the open decisions that row already names (#73, #124; #27, #28, #39), so the three mentions of "Zemp 1.11" elsewhere are taken out; the stress cases of section 17 are the double lasso of 1.18 and the Callaway–Sant'Anna estimator of 1.19. The decided entries of section 15 of the Engine Specification, which are history, keep the numbers they were written with.

## 15 November 2026 — zemp_specification.md, the opening paragraph and sections 2, 3, 15, 16 and 17

Open decision #148, the owner's ruling of 15 November 2026, which replaces the repository and licence parts of #125 and with them #25. Section 16 said that Zemp is developed in a private repository from its first commit and that Zemp Lite is free of charge but not open source, at least until 1.0; it says that Zemp Lite is developed in a public repository of its own under Apache 2.0, as Zeff is, and that Zemp Studio, once its work starts, is developed in a separate private repository under a proprietary licence and builds on Lite's code. The sentences that argued for starting private are taken out with it. Section 3's row "Editions" and section 2's row "One codebase" (now "One shared codebase") described one interface codebase built twice by a build flag; they describe Lite's public codebase as the shared interface, with Studio's point-and-click modules added from their own private repository, and keep the rule a build check enforces, that Lite never depends on Studio's modules. Section 2's row "Free" says Lite is open source under Apache 2.0. The opening paragraph and the sentence of section 15 on version numbers no longer say "one codebase" where they meant the two builds. Section 17 gains the decided entry, and the entry of 12 November points to it. Nothing else of #125 changes: Lite alone for now, and the review at the close of Zeff 1.5.

## 15 November 2026 — zeff_functions.csv (rows 546 to 680 added; the notes of 39 roadmap rows and the usage of `forest_plot` and `funnel_plot`), and zeff_engine_specification.md, sections 8.2, 9.2 and 14 (the counts, the roadmap lists and the table "After 1.0")

Open decisions #122 and #120, decided 11 November 2026 (each option A), applied as step 8c2 of release 0.8.0. The capabilities of the graphics proposal (`docs/proposals/zeff_graphics_capabilities.md`, sections 5 to 7, 9 and 11) that #122 places on a release are in the catalogue as roadmap rows: 100 functions (marks, statistical layers, shorthands and the plots of results) and 35 option rows, each the further options of a function that exists, named by that function and described as its extension. The releases are those of #122: the grammar extensions at 1.2; the basic shorthands with the layers they are built from at 1.5 (`violin`, `ecdf`, `hexbin`, `dotchart`, `dumbbell`, `likert`, the ordered `heatmap`); the further distribution and relationship layers at 1.16; a result plot at the release #113 gives its method; the families the proposal left for after the earlier plan's last release at 1.28; maps and networks with the spatial description and the networks of 1.15. Nothing of section 13 of the proposal has a row. By #120 a derived plot is a method named `<kind>_plot`, its variants a `kind:` option, and `fit.plot()` stays the one default view (rule 6 of section 8.1), so: the default view of a result that does not exist yet is a note on the row of its method and no row of its own (39 rows); the default views of results that exist (a test, post-hoc comparisons, a distribution) are one option row of `plot`; where the proposal wrote `kind:` on a default view the plot is named (`synth_plot`, `overlap_plot`, `surface_plot`); where it wrote two names for two variants of one figure they are one (`acf_plot(kind: acf | pacf)`, `seasonal_plot(kind: overlaid | subseries)`, `effects_plot(kind: main | interaction)`, `screening_plot(kind: half_normal | pareto)`, `trace_plot(kind: trace | rank)`, and binned residuals as `residual_plot(kind: binned)`); `rootogram` is `rootogram_plot`; and the coefficient path of a penalized regression is `penalty_plot`, since `path_plot` is the path diagram of a structural equation model. The ROC and precision–recall curves have no row: they are `fit.curve(type:)` of #112, which the first step of 0.9.0 writes. `predict` gains `se:` and `interval:` at 1.2 as an option row, which `prediction_plot` needs (#120). Sections 8.2 and 9.2 follow the catalogue (383 rows on the roadmap, 662 in all; the counts for 1.0 unchanged; `identify` has a roadmap line for the first time), and the functions column of the table of section 14 lists the new rows at their releases, the further options after the functions.

## 15 November 2026 — zeff_functions.csv (rows 681 to 693 added; the notes of `model`, `recipe` and `folds`), zeff_engine_specification.md, sections 8.2, 9.2 and 14, and zemp_specification.md, section 15 (the row of Zemp 1.1)

Open decisions #121 and #122, decided 11 November 2026, applied as step 8c3 of release 0.8.0. The capabilities of the diagram proposal (`docs/proposals/zeff_diagrams.md`, section 9) that come after 1.0 are roadmap rows at the releases #121 gives them: at 1.2 the `diagram { }` block (in `core`, where its type is declared), the drawing of a diagram with the placement options of the causal graphs and its export as Mermaid or DOT text (option rows of `plot` and `export`), `sample_flow` on a frame and on a fit (in `plot`), and `reason:` on `where`, `drop_missing`, `distinct` and `merge` (option rows); at 1.12 `path_plot` on a fitted CFA or SEM (in `latent`, with every option and template of sections 6.3 and 6.4 of the proposal, the ESEM display and the growth template noted for 1.25) and `path_plot` on a mediation result (in `mediate`); at 1.17 `consort_plot` (in `experiment`) and `prisma_plot` (in `meta`). The default views that are no rows of their own are notes: `plot()` on a model, on a recipe and on a set of folds. What #121 placed before 1.0 was written into the text and into row 501 when it was decided (the layout engine and the placement options of `g.plot()`, 0.10.0) and is unchanged. Identification checks and the fixed-parameter syntax are messages and grammar, not functions, and have no row; the viewer interactions and the builders are Zemp's. Sections 8.2 and 9.2 follow the catalogue (396 rows on the roadmap, 675 in all; `core` has four roadmap rows). In section 14, release 1.1 gains the command `zeff graph`, which is a command and so has no catalogue row, and the functions column lists the new rows; in the Zemp Specification, the row of Zemp 1.1 gains the Pipeline view that the command serves.

## 15 November 2026 — zeff_functions.csv (rows 79 and 80), zeff_language_reference.md, sections 3.7 (the row "Dates") and 3.8 (the rows "DateTime", "Month arithmetic" and "Differences"), and zeff_engine_specification.md, sections 8.2 and 9.2 (`time`, and the totals)

Open decision #96 as amended (decided 11 November 2026, "A, as amended"), applied as step 8d of release 0.8.0. The catalogue had `days_between(start, end)` and `months_between(start, end)`, both of 0.6.0; it has one row in their place, `time_between(start, end, unit: second | minute | hour | day | week | month | year = day)`, of 0.8.0, whose notes carry the rewrite (`days_between(a, b)` is `time_between(a, b)`; `months_between(a, b)` is `time_between(a, b, unit: month)`). Section 3.8 says what the function counts: whole units as an Int, truncated towards zero; two dates by their days, two DateTimes by their instants; months with the clamping of `add_months`, a year being twelve such months; a week seven days; `second`, `minute` and `hour` on two DateTimes only (Z0401). One sentence is more exact than the text it replaces: 0.6.0 counted the months between two DateTimes by their days alone, and the text did not say so; whole months between two instants now count the time of day, so that a month less an hour is no month, as "whole units, truncated towards zero" requires and as `lubridate` counts. Sections 8.2 and 9.2 follow: `time` has 13 functions in 1.0, the engine 278 (262 written in Rust), and the catalogue 674 rows. A breaking change, which section 14 allows in a minor release before 1.0; a script that still writes an old name is refused with the call to write (Z0103).

## 15 November 2026 — zeff_functions.csv (rows 68, 147 and 148 widened; rows 694 to 696 added), zeff_language_reference.md, section 3.8 (a row added), and zeff_engine_specification.md, sections 8.2 and 9.2 (`time`, and the totals)

Open decision #96 (decided 11 November 2026, "A, as amended"), applied as step 8e of release 0.8.0. Three rows are new: `hour(dt)`, `minute(dt)` and `second(dt)`, each an Int read from a `DateTime`. Two usages are widened: `datetime` has a second form, `datetime(s, epoch: seconds | milliseconds)`, which reads a number as Unix time; and the descriptions of `min` and `max` of a frame say that a `Date` or `DateTime` variable gives its earliest and latest value. Section 3.8 of the Language Reference gains the row "Parts, Unix time and extremes", which says which parts read which type, that `second` is the whole second, how `epoch:` reads an Int and a Float and what it refuses, and that `min` and `max` give a value of the variable's type alone, with `by:` and inside `aggregate`. Sections 8.2 and 9.2 follow: `time` has 16 functions in 1.0, the engine 281 (265 written in Rust), the catalogue 677 rows. Additions only: no script written for 0.7.0 changes what it prints.

## 15 November 2026 — zeff_functions.csv (row 67 widened; row 697 added), zeff_language_reference.md, section 3.8 (a row added), and zeff_engine_specification.md, sections 8.2 and 9.2 (`time`, and the totals)

Open decision #96 (decided 11 November 2026, "A, as amended"), applied as step 8f of release 0.8.0. `date` has a second form, written in the catalogue as `date(s, month, day: Int = 1)`: with a year in the first place and a month after it, the day those numbers name. `start_of(d, unit: hour | day | week | month | quarter | year)` is a new row. Section 3.8 of the Language Reference gains the row "A date from numbers; the start of a period", which says what both give, that numbers naming no day are `NA` with W0203, that a week starts on Monday and that `hour` needs a `DateTime`. Sections 8.2 and 9.2 follow: `time` has 17 functions in 1.0, the engine 282 (266 written in Rust), the catalogue 678 rows. Additions only.


## 15 November 2026 — zeff_functions.csv (row 77 renamed and widened; row 78 removed), zeff_language_reference.md, section 3.8 (the rows "Dates" and "Month arithmetic"), and zeff_engine_specification.md, sections 8.2 and 9.2 (`time`, and the totals)

Open decision #97 (decided 11 November 2026), applied as step 8g of release 0.8.0. `add_days(d, n)` and `add_months(d, n)` are one function, `add_time(d, n, unit: day | week | month | year = day)`: row 77 of the catalogue carries the new name and usage and, in its notes, the rewrite of each old call; row 78 is removed. Section 3.8 of the Language Reference names `add_time` where it named the two, and says that a week is seven days and a year twelve months, with the clamping of months unchanged (31 January and one month is 28 or 29 February; 29 February and one year is 28 February). Sections 8.2 and 9.2 follow: `time` has 16 functions in 1.0, the engine 281 (265 written in Rust), the catalogue 677 rows. A breaking change, for the release notes: `add_days(d, n)` is rewritten `add_time(d, n)` and `add_months(d, n)` is rewritten `add_time(d, n, unit: month)`; the values are the same.

## 15 November 2026 — zeff_functions.csv (row 132 widened; row 131 removed), and zeff_engine_specification.md, sections 8.2 and 9.2 (`data`, and the totals)

Open decision #97 (decided 9 November 2026), applied as step 8h of release 0.8.0. `quantile_group(x, n:, type:)` is the option `n:` of `bin`: row 132 carries the usage `bin(x, n: Int | breaks: List, labels: List, closed: right | left = right, type: Int = 7)`, its accuracy class is `closed_form` (the cut points of `n:` are sample quantiles; with `breaks:` the result stays exact, as its notes say), and its notes give the rewrite; row 131 is removed. Sections 8.2 and 9.2 follow: `data` has 58 functions in 1.0, the engine 280 (265 written in Rust and 15 in Zeff), the catalogue 676 rows. A breaking change, for the release notes, in three parts: `quantile_group(x, n: 4)` is rewritten `bin(x, n: 4)`, which gives an ordered category with levels `1` to `4` where the old function gave an Int, so a script that computes with the group writes `to(bin(x, n: 4), Int)`, the same numbers; and `breaks:` of `bin` is no longer the second positional argument (`n:` is), so `bin(x, [0, 10])` is rewritten `bin(x, breaks: [0, 10])`.

## 15 November 2026 — zeff_functions.csv (row 56 widened and moved to `data`; row 139 removed), zeff_language_reference.md, sections 6 ("Panels", twice) and 10 (Z0602), and zeff_engine_specification.md, sections 8.2 and 9.2 (`core`, `data`, and the totals)

Open decision #97 (decided 9 November 2026), applied as step 8i of release 0.8.0. `fill_forward(x)` is the option `method:` of `fill_missing`, which moves from `core` to `data`: row 56 carries the usage `fill_missing(x, value | method: forward | backward)`, the package `data` and the layer Rust, and its notes give the rewrite; row 139 is removed. The Language Reference names `fill_missing` with `method:` where it named `fill_forward`. Sections 8.2 and 9.2 follow: `core` has 74 functions in 1.0 and `data` 58, the engine 279 (265 written in Rust and 14 in Zeff), the catalogue 675 rows. A breaking change, for the release notes: `fill_forward(x)` is rewritten `fill_missing(x, method: forward)`; `fill_missing(x, value)` is unchanged, in a script, a mapping and a formula alike. `method: backward` is new.

## 15 November 2026 — zeff_functions.csv (row 506 renamed, widened and implemented; row 507 removed), and zeff_engine_specification.md, sections 8.2 and 9.2 (`stats`, and the totals)

Open decision #97 (decided 9 November 2026), applied as step 8j of release 0.8.0. The two rows planned for after 1.0, `levene_test(var, group:, center:)` and `bartlett_test(var, group:)`, are one implemented row of release 0.8.0: `data.variance_test(var, group: Var, method: f | levene | bartlett = levene, center: median | mean = median)`, with the `f` test of the ratio of two variances that was proposed on 9 November beside them. Sections 8.2 and 9.2 follow: `stats` has 15 functions in 1.0 and 17 on the roadmap, the engine 280 in 1.0 (266 written in Rust) and 394 on the roadmap, the catalogue 674 rows. An addition: nothing had shipped under the old names, so no script is rewritten.

## 15 November 2026 — zeff_functions.csv (rows 128 and 136 renamed and widened; rows 129 and 137 removed), zeff_language_reference.md, sections 3.7 ("Numbers") and 4.1 (the row of Z0211), zeff_samples.zeff (one call), and zeff_engine_specification.md, sections 8.2 and 9.2 (`data`, and the totals)

Open decision #99, question 4 (decided 11 November 2026, "Yes, merge both"), applied as step 8k of release 0.8.0. `running_sum(x)` and `running_product(x)` are one function, `running(x, stat: sum | product)`, on row 128; `row_mean(vars, min_valid:)` and `row_sum(vars)` are one, `row(vars, stat: mean | sum, min_valid: Int = 1)`, on row 136; rows 129 and 137 are removed. The Language Reference names `running` with `stat: sum` where it named `running_sum` among the operations that keep an Int and may overflow, and the sample script writes `row([eng1..eng6], stat: mean, min_valid: 5)`. Sections 8.2 and 9.2 follow: `data` has 56 functions in 1.0, the engine 278 (264 written in Rust), the catalogue 672 rows. A breaking change, for the release notes: `running_sum(x)` is rewritten `running(x, stat: sum)`, `running_product(x)` is `running(x, stat: product)`, `row_mean(vars, min_valid: k)` is `row(vars, stat: mean, min_valid: k)` and `row_sum(vars)` is `row(vars, stat: sum)`; the values are the same.

## 16 November 2026 — zeff_language_reference.md, section 4.1 (the row "Comparison") and section 11 (the code Z0226)

Found while coding step 8l of release 0.8.0. The row "Testing" of section 4.1 says that `x == NA` "is flagged as a mistake", without a code, and the engine did not flag it: `s.where(score == NA)` gave an empty frame with two notes. The checker now refuses `x == NA` and `x != NA` written with the literal `NA`, under Z0226, the next code of the Z02xx family, which section 11 gains with its meaning. The row "Comparison" of the same table gave `NA == NA` as its example of two missing values compared; written with literals that is now refused, so the row says the same thing in words: two values that are both `NA` compare as `NA`, not as equal. Nothing else in the rule of comparison changes: a value that is `NA` when the script runs compares as before.

## 16 November 2026 — zeff_functions.csv (row 59, the usage and description of `print`)

Open decision #95 (decided 9 November 2026, option A), applied as step 8p of release 0.8.0. The usage of `print` is `print(x, ..., sep: Str = " ")` and its description says that plain values given side by side share one line, `sep:` between them. A breaking change, for the release notes: `print(a, b)` with two plain values prints one line, `a b`, where it printed two; a script that wants two lines writes two `print` statements. A single value, and any value that is not plain (a frame, a list, a record, a column, a result, a table, a plot), prints as before. The Language Reference says nothing of how several values of `print` are laid out, and is unchanged.

## 16 November 2026 — zeff_language_reference.md, section 11 (the codes Z0504, Z0505 and Z0804)

Found while coding step 9 of release 0.8.0. Section 7.1 names three codes for the mistakes of `instruments:`, Z0504 (an instrumented variable missing from the formula, with its example in section 11), Z0505 (a variable on both sides) and Z0804 (under-identification), and the table of codes in section 11 had a row for none of them. The three rows are added, in the words of section 7.1. Nothing in the rule changes.

## 16 November 2026 — zeff_language_reference.md, section 11 (the row "Statistical warnings", the code W1007)

Applied at step 12c of release 0.8.0, under the release's ruling that a statistical warning for weak instruments is a new W1 code with its row, its explained page and its snapshot. The row listed W1001 to W1006; it gains "weak instruments, with the F statistic that shows it (W1007)", the next free code of the family. Nothing else in the text changes: section 7.1 describes the instruments and `first_stage`, and the conditions of the warning (the F printed under the fit under 10, or the effective F under its critical value) are the owner's answer to question 3(a) of the release, recorded in `docs/decisions.md`.

## 16 November 2026 — zeff_functions.csv (row 239, the usage and status of `ivreg`)

Applied at step 13b of release 0.8.0. The usage of `ivreg` listed `fe:`, `instruments:` and `first:`; the release's checklist gives the function the options every model shares with `reg`, and the registry holds a function to the parameters its catalogue row lists. The usage is now `data.ivreg(formula, fe: Terms, instruments: Instruments, se: classical | robust | hc2 | hc3, cluster: Var, weights: Var, weight_type: frequency | analytic | sampling = sampling, level: Float = 0.95, first: Bool = false)`, the formula and the instruments written by their types as `reg`'s row writes its own, and the status is `implemented`. The description and the equivalents are unchanged.

## 19 November 2026 — zeff_functions.csv (row 165, the description of `export`)

Applied at step 21a of release 0.8.0, under open decision #73 as decided on 15 November 2026 (option A in steps): `export` writes `.typ` beside `.tex` and `.docx`. The description listed "Word and LaTeX for tables, SVG or PDF (vector) or PNG (raster) for plots"; it now reads "Word, LaTeX and Typst for tables, SVG or PDF (vector), PNG (raster) or Typst for plots". The usage, the options and the status are unchanged. No other normative text names the formats of `export` as a closed list: the Language Reference shows `.docx` in its examples and says of `report` that "the exported .docx and .tex carry the same layout", which stays true and is true of `.typ` as well.

## 19 November 2026 — zeff_functions.csv (row of `clamp`, the column of equivalents)

Found while revising the page of `clamp` at step 22a of release 0.8.0. The row gave "None built in" as the equivalent in R and Stata, and the page said that Stata has no single function. Stata has one, `clip(x, a, b)`, among its programming functions; R has none and writes `pmin(pmax(x, low), high)`. The column now reads "R pmin(pmax()); Stata clip()", and the page has the table of three columns, with the one difference: `clip` returns missing when the lower limit is above the upper, where Zeff and the R form return the upper.

## 19 November 2026 — zeff_help_examples.md (the page `zeff help attempt`)

Found while revising the page of `attempt` at step 22b3 of release 0.8.0. The example page showed `attempt` as the contract stood before release 0.8.0. Section 9.1 ("The contract of 0.8.0") asks every page struck from the list of unrevised pages to carry the parts added at 0.8.0, and the registry's test holds the engine's rendering of this page to the example word for word; with `attempt` revised, the two could not both hold. The example gains what the contract asks of this function: the part A common mistake (the result used untested, with the error Z0220 as the engine prints it), the part Coming from R or Stata (the generated line of equivalents, a table of three columns and the difference that would surprise), and a caption on its example. Nothing else of the page is changed. The pages of `where` and `merge` in the same document are still in the earlier form, as their pages are still on the list; they are to gain their parts in the step that revises the pages of `data`.

## 20 November 2026 — zeff_engine_specification.md (section 14, its first paragraph) and zemp_specification.md (the sentence on scale)

Found at step 24c of release 0.8.0, when the counts of section 8.2 were checked against the catalogue by a small program: the table of section 8.2, its totals and the headings and lists of section 9.2 agree with `zeff_functions.csv` in every one of the 31 packages (278 functions in 1.0, none proposed, 394 on the roadmap, 672 in all). Two sentences elsewhere still carried counts of an earlier state. The first paragraph of section 14 said "The 272 functions of 1.0" and "By 0.7.0, 247 of the 269 functions have shipped"; it now says 278, and 249 of the 278, which is what the catalogue's release column gives. The Zemp Specification's sentence on scale said 272 functions in 1.0, 180 of them tagged only `general`, 266 roadmap methods and 538 in all; it now says 278, 184, 394 and 672. No rule, name or release changes: the numbers follow the catalogue, which the decisions of 7 to 16 November amended.


## 20 November 2026 — zeff_risk_register.md, status line and a new review section; zeff_open_decisions.md, status and the summary row of #150

The register's review at the close of 0.8.0, as the register itself and the standing release procedure require: a section "Review at 0.8.0" and the date of the status line. No rating changes: R3 stays at Medium after its release of instrumental variables (the figures agree with R; four faults were found in corners by the pre-release routine and corrected before the tag; no Stata output, and the Anderson–Rubin test held to base R alone), R4 stays at Low with the bundle at 56 per cent of its limit and the Typst library left out, R9 stays at Medium, and R10 is recorded as still untested, the alpha and the reader test both being ahead. The open-decisions register gains its status paragraph of the close, and the summary row of #150 says what its entry already said, that option A was taken on the recommendation at step 13. No normative text of the two volumes, the catalogue or the testing handbook is changed by the release commit.

## 20 November 2026 — zeff_open_decisions.md, status, summary rows and entries #18, #31 and #151

After the release of 0.8.0 the owner closed #18 as settled by the plan of #113 and moved #151 and the organisation of #31 from 0.9.0 to 0.11.0. The register records each with his words: a status paragraph, the three summary rows and a dated paragraph in each entry. No normative text of the two volumes, the catalogue or the testing handbook is changed, and the plan of releases is as it was.

## 20 November 2026 — zeff_open_decisions.md, status, 24 summary rows, a new group of entries #174 to #197, and a paragraph in each of #76, #146, #158 and #164

The notes the Zemp Lite sessions wrote for this register between 15 and 20 November 2026 are entered, on the owner's word: #174 records his ruling of 18 November that the margin editor is the editor of Zemp Lite from the 0.2 alpha, and #175 to #197 are proposals with deadlines, none decided. The Zemp Specification is not amended: #174 names the sections (2, 5, 7, 8 and 15) that are amended when the 0.2 alpha is planned, each change to be logged then. No normative text of the two volumes, the catalogue or the testing handbook is changed.

## 21 November 2026 — zeff_open_decisions.md, status, 21 summary rows, a dated paragraph in 22 entries (the opening of release 0.9.0)

The owner said "go" to the checklist of release 0.9.0 and its answers were taken as recommended under his standing instruction: #85, #149, #153, #161, #165 to #171, #175, #178, #180, #181, #184 to #186, #195, #196 and #197 are decided, each with its summary row and a dated paragraph, and the three definitions of `margins` that #88 left for this opening are written into #88. No normative text of the two volumes, the catalogue or the testing handbook is changed at the opening; #112 is applied to them at step 2.

## 21 November 2026 — zeff_functions.csv rows 260, 262, 263, 453 and 515; Engine and Project Specification, sections 8.2, 9.1, 9.2 and 14 and the table of section 8.3; Language Reference, sections 3.6, 5.4, 7.5, 10.1 and 11; zeff_help_examples.md; zeff_samples.zeff; Zemp Specification, section 11 (release 0.9.0, step 2)

Open decision #112 (the owner's, 11 November 2026, option A), applied as the first step of release 0.9.0, as the decision says. The catalogue's rows 262 (`logistic`) and 263 (`probit`) are one row, 262, `glm`: `data.glm(y ~ x, family: binomial, link: logit | probit = logit)`, with `family:` required; row 515 (`roc`) is `curve`: `fit.curve(newdata: Frame, type: roc)`; the roadmap row 453 `spec.logistic` follows as `spec.glm(family: binomial, link: logit | probit = logit)` under the rule of #97; row 260 (`margins`) says "for reg and glm in 1.0". 671 rows. In the Engine Specification: the totals of section 8.2 (277 in 1.0, 14 in tier 2, 263 in Rust, 671 in all, with the decision named), the `glm` package's count (3 / 0 / 12) in the table and in section 9.2 with its lists, the module example of section 9.1, the estimator interface's sentence on `margins`, the warm start in the table of section 8.3, the 0.9.0 row of section 14 (5 functions) and its count of 1.0 (277, twice), the roadmap list of `learn`. In the Language Reference: the naming example of section 3.6, the examples of `on_fail:` and `attempt` in section 5.4, the model specification of section 7.5, the binary model of section 10.1 and the Z0803 example of section 11 (`glm: ...`). The help examples of `reg` (see also) and `attempt`, the sample script's sections 10 and 11 and its preview of 1.1, written with `glm` and laid out by `zeff fmt`. The Zemp Specification's count of section 11 (277, 671). The checklists of section 15 keep the names they had when each item was decided.

## 21 November 2026 — zeff_open_decisions.md, status and 17 entries; Zemp Specification, sections 2, 5, 7, 8, 15 and 17; Engine and Project Specification, section 12 (the owner's answers from Zemp Lite 0.2)

The owner answered the seventeen questions of Zemp Lite's release 0.2 ("Go, as recommended", 21 November 2026); the Zemp Lite session, which may not edit this repository, wrote the answers and the amendments that follow from them in the shared notes (`zemp-lite-0.2-amendments-and-answers-for-zeff.md`, read against 08a18a4), and they are entered here as written. The register: a status paragraph, eleven summary rows and a dated paragraph in each of #27, #37, #74, #75, #76, #164, #176, #177, #178, #181, #183, #184, #185, #186, #187, #195 and #196. The Zemp Specification, for #146, #174 and these answers: in section 2 the row "Layouts" (the margin editor, Panes kept beside it at the alpha); in section 5 the paragraph "In Zemp Lite", the paragraph and table of the Inline layout replaced by "The margin editor" with its top bar, the first two sentences of "Stale output" and a sentence added to it, "Planned for Inline" replaced by "Planned for the margin editor", "The look" with its two tables and the paragraph on type replaced by the quiet look and its one table of tokens (the code colours keep the categories of the table it replaces, whose values the owner's design guide holds), the Data viewer's behaviour extended and a row "Help" added to the table of panels; in section 7 the row "Gallery strip" replaced by "List of plots"; in section 8 "Reports" becomes "Reports and papers"; in section 15 the 0.2 row; in section 17 the item on hosting and sync ticked. The Engine Specification, for R9 of #176: section 12's paragraph "Running code interactively", a statement run with every statement it reads that is out of date. No function, code or release of Zeff changes.

## 21 November 2026 — Language Reference, the table of codes numbered while the engine was built, row Z0803 (release 0.9.0, step 5b)

The row described Z0803 only as an outcome too large or too small for least squares, although section 11 of the same volume shows `glm`'s separation under Z0803 and section 5.6 makes "a model that cannot be estimated: no variation, perfect separation, ..., non-convergence" an error of the Z08xx area. The row gains a sentence for `glm`: a maximum of the likelihood that does not exist or is not found (an outcome with one value in every row used, estimates that diverge, a fit that has not converged in 100 iterations). Found while coding the refusals of `glm`; no new code is numbered.

## 21 November 2026 — Language Reference, section 11.1, the row "Statistical warnings (W1xxx)" (release 0.9.0, step 6b)

The row lists the statistical warnings by code, W1001 to W1007. The 0.9.0 row of section 14 of the Engine Specification requires the separation checks of a binary model, and a fit that converges with fitted probabilities numerically 0 or 1 is the fragile result the W1xxx area is for; it had no code. The row gains "fitted probabilities numerically 0 or 1 in a binary model, with their count (W1008)", numbered while the engine was built as the codes before it were.

## 21 November 2026 — zeff_functions.csv, row 262 (`glm`), usage; zeff_open_decisions.md, a new entry #198 (release 0.9.0, step 7b)

The usage of `glm` listed `family:` and `link:` only, although section 6 of the Language Reference gives `se:` and `cluster:` to every regression-type model, the sample script and sections 10 and 11 write `glm(..., cluster: worker)`, and the 0.9.0 row of section 14 requires "robust and clustered SEs from the variance layer"; `level:`, built at step 5a, was missing too. The usage now reads `data.glm(y ~ x, family: binomial, link: logit | probit = logit, se: classical | robust | hc2 | hc3, cluster: Var, level: Float = 0.95)`; `weights:` and `weight_type:` join it at step 7c. The register gains #198, the small-sample factor of robust and clustered errors on a likelihood fit, decided as recommended (A) under the owner's standing instruction; no normative text of the two volumes changes for it, since A is what section 8.3, point 2, says.

## 21 November 2026 — zeff_functions.csv, row 262 (`glm`), usage; zeff_open_decisions.md, a new entry #199 (release 0.9.0, step 7c)

The usage of `glm` gains the weights that section 6 of the Language Reference gives every regression-type model: `weights: Var, weight_type: frequency | sampling = sampling`. `analytic` is not among the words of `glm`'s usage, since it is refused on a binary model (the new #199, decided as recommended under the owner's standing instruction); the registry's parameter keeps the three words of the shared argument, so that the refusal is `glm`'s own message and not the checker's. `fe:`, a shared argument too, is taken by `glm` only to be refused by name until release 1.7 (catalogue row 264), and is not written in the usage of row 262.

## 21 November 2026 — zeff_functions.csv, rows 244 (`predict`) and 245 (`residuals`), usage; zeff_open_decisions.md, a new entry #200 (release 0.9.0, step 8a)

The usages `fit.predict(newdata: Frame)` and `fit.residuals()` had no way to say which of a likelihood fit's two scales of prediction and four kinds of residual is meant, though the 0.9.0 row of section 14 brings `glm` under the estimator interface. They now read `fit.predict(newdata: Frame, type: response | link = response)` and `fit.residuals(type: response | pearson | deviance | working = response)`. The defaults are the new #200, decided as recommended under the owner's standing instruction. The record of `fit_measures` (row 243, whose text already says "for any model ... R squared where defined") is, for a `glm` fit, the log-likelihood, AIC, BIC, deviance, null deviance and McFadden's R²; a regression's record is unchanged.

## 21 November 2026 — zeff_language_reference.md, section 11.1, rows Z0414 and Z0417 (release 0.9.0, step 11a)

The two rows named the result methods that existed when they were written. `margins`, which the 0.9.0 row of section 14 brings into the estimator interface, takes variables of the model, not terms, and has two refusals of its own; the rows now say so. Z0414 gains "`margins` raises it for a variable that no term of the model is a function of, and lists the model's variables". Z0417 gains "a variable whose effect `margins` cannot take (one that enters the model both as a number and as a category, or whose slope is not finite in some row)". No new code. The usage of row 260 is unchanged; `at:` and `type:` are registered at step 11b.

## 22 November 2026 — zemp_specification.md, sections 5, 7, 8 and 15; zeff_open_decisions.md, a new entry #203 and dated paragraphs in #174, #176 and #178

The owner's ruling of 21 November 2026, given in the Zemp Lite session and passed on in the shared notes, confirmed by him in the Zeff session on 22 November 2026 ("Yes, enter it"): Zemp Lite 0.2.1 has one layout of three panes on every place, in the place of the margin editor's two layouts, and the reader test moves to its hosted alpha. In section 15 the row of the 0.2 alpha loses "the reader test of Zeff syntax runs on this alpha", and a row for 0.2.1, on Zeff 0.8.0, follows it with the three panes and the reader test. Section 5 gains a paragraph before the margin editor's saying what the layout is from 0.2.1 and that the description of the margin editor holds except where #203 says otherwise, and its row of the data viewer the two panes of the Data place; section 7's row of the list of plots, the two panes of the Plots place; section 8's paragraph on the variable view, the read-only Variables pane without its **Copy as Zeff** buttons. Nothing of the Zeff language or engine is changed; step 45 of `docs/releases/0.9.0.md` names Zemp Lite 0.2.1 as the alpha the readers use.

## 22 November 2026 — zeff_language_reference.md, section 11.1, rows Z0414 and Z0417 (release 0.9.0, step 11b)

The two rows, extended to `margins` at step 11a, now cover `at:` and `type: mem`, which step 11b builds from the usage of catalogue row 260. Z0414: a variable "asked for or held by `at:`". Z0417: a variable whose effect `margins` cannot take "or that it cannot hold at a value or at its mean", with "a term with no value at the values asked for" among its cases. No new code, and the usage of row 260 is unchanged.

## 22 November 2026 — zeff_language_reference.md, section 11.1, new row Z0717 (release 0.9.0, step 18)

Section 2.1 of the Engine and Project Specification gives Z0711 to an archive that fails its checksum or its signature, and no number to an archive that cannot be installed for another reason: a file not named as an archive is, an engine for another kind of machine, a file that cannot be read, or an archive that is proved and still cannot be unpacked. The condition receives the provisional code Z0717, the next free number of its block, with its row after Z0716, as the release's planning provides for conditions the text describes without a number. Z0711 is unchanged.

## 22 November 2026 — zemp_specification.md, section 15; zeff_open_decisions.md, a new entry #208 and dated paragraphs in #74, #117 and #203

The owner's decision of 22 November 2026, given in the coordinating session and passed on by the Zemp Lite session in the shared notes, confirmed by him in the Zeff session the same day ("Yes, enter it"): Zemp Lite 0.2.2, on Zeff 0.8.0, saves a project to the computer and gives the actions on files, folders and projects that 0.2.1 has no control for. In section 15 a row for 0.2.2 follows that of 0.2.1, with **Export project…** as a zip and the opening of one, the request for persistent storage and the reminder to export, and the actions on projects, files and folders; and the row of the 0.5 desktop beta gains "**Open folder…**, on the desktop and in the browsers that allow it", which the plan had in no row. Nothing else of the specification is changed: sections 5 and 10 already describe the welcome screen, the storage and **Export project**, and say nothing of a release that the row now contradicts. In the register, #208 is the entry; #117 gains a paragraph saying which of its parts are built at 0.2.2 and which stay at 0.11.0; #74 gains a paragraph, with nothing normative in it, that the Help place of Zemp Lite 0.2.1 shows its pages set in type and what that asks of the engine's print; #203 gains a line pointing to both.

## 22 November 2026 — zeff_language_reference.md, section 3 (the rows on comments); zeff_engine_specification.md, section 12 (the table of the editor's features); zeff_samples.zeff (its headings)

Open decision #178, decided by the owner on 21 November 2026 (option A, with the comment `// # Title` and `// ## Title` a level below), and built at step 28 of release 0.9.0, whose checklist he approved with the words "the outline of the sample script shows its sections". The normative text carried none of it. Three changes, each the decision written where it belongs, and nothing else settled:

- *Language Reference, section 3.* The row "Comments" and the row of the comment forms name the fourth form: a comment written as a heading on a line of its own between two statements begins a section, for an editor's outline and folding; to the engine it is a comment.
- *Engine and Project Specification, section 12.* The row "Folding" adds sections, and a row "Sections" says what one is, that the sections are the document's outline, and that the formatter keeps each heading as written. The outline of bindings, functions and model blocks stays in the row "Navigation (1.1)".
- *The sample script.* Its sixteen headings were written `// ── 1. Import and clean ───`, the other form the editor's design had named and the owner did not choose; they are now `// # 1. Import and clean`, with the same titles on the same lines. No statement of the script changed.

## 23 November 2026 — zeff_functions.csv (row 698 added), zeff_language_reference.md, section 3.8 (the row "Unit"), zeff_engine_specification.md, sections 8.2, 9.2 and 14 (`text`, and the totals), and zemp_specification.md, section 11 (the scale)

Open decision #165 (decided 21 November 2026, option A, with the name `n_chars`), applied as step 31a of release 0.9.0. One row is new: `n_chars(s)` in `text`, the number of Unicode scalar values of a text, which applied row by row to a column is the length of each value. The row "Unit" of section 3.8 of the Language Reference says that `len` of a column is the number of its rows and that `n_chars` gives the length of each value. The counts follow: `text` has 14 functions in 1.0, the engine 278 (264 written in Rust, 184 in tier 1), the catalogue 672 rows; the Zemp Specification's scale reads 278, of which 185 are tagged `general` alone, and 672 in all. Additions only.

## 23 November 2026 — zeff_functions.csv (row 699 added), zeff_engine_specification.md, sections 8.2, 9.2 and 14 (`data`, and the totals), and zemp_specification.md, section 11 (the scale)

Open decision #167 (decided 21 November 2026, option A, with the name `row_number`), applied as step 31b of release 0.9.0. One row is new: `row_number()` in `data`, the position of each row from 1 in the order the rows stand, within each group under `by:`. The counts follow: `data` has 57 functions in 1.0 and `row_number` joins its column functions, the engine 279 (265 written in Rust, 185 in tier 1), the catalogue 673 rows; the Zemp Specification's scale reads 279, of which 186 are tagged `general` alone, and 673 in all. Additions only.

## 23 November 2026 — zeff_functions.csv (row 136 widened)

Open decision #166 (decided 21 November 2026, option A), applied as step 31c of release 0.9.0. The usage of `row` gains a word of `stat:`: `row(vars, stat: mean | sum | n_missing, min_valid: Int = 1)`, the count of the values missing among the variables in each row, with `rowSums(is.na())` and `egen rowmiss()` beside its equivalents. No row is new and no count changes.

## 23 November 2026 — zeff_language_reference.md, sections 3.1, 3.7 and 5.6 (the rows on indexing and conversion), and zeff_functions.csv (rows 36, 44 and 45 widened)

Open decision #168 (decided 21 November 2026, option A), applied as step 32a of release 0.9.0. The rows "Indexing" say that `x[i]` of a column is the value of its row `i`, `NA` where that is missing, with Z0207 outside its rows, that `first(x)` and `last(x)` give the value of a column's first and last row, and that a column takes no range; the row "Conversion" says that `to(x, List)` of a column is the list of its values; the row of Z0207 in section 5.6 names the column beside the list. The catalogue's rows of `first`, `last` and `to` say the same. No row is new and no count changes.

## 23 November 2026 — zeff_language_reference.md, sections 4.1 (the row "Import"), 5.6 (the row of Z0606) and 6.1 (the row "Delimited text")

Open decision #169 (decided 21 November 2026, option A), applied as step 32b of release 0.9.0. The rule was that any value after the first 1,000 rows that does not fit the guessed type stops the import. It now has one exception, written in the three rows: a decimal in a column guessed as Int widens the column to Float, with a note naming the row. Text in a numeric column, a value that is not a date in a Date column, and a decimal in a column declared `Int` stop the import as before.

## 23 November 2026 — zeff_language_reference.md, section 3.7 (the row "Nothing" and the paragraph "Failed values"), and zeff_functions.csv (rows 40, 99, 113, 173, 424, 529, 536 and 537 widened)

Open decision #170 (decided 21 November 2026, each item as its table recommends), applied as step 33 of release 0.9.0. Section 3.7 says that `error` may stand inside `attempt`, where it gives the failed value of its message, and that `map` and `filter` go over a list holding a failed value when their function is a test of its item by `is`. The catalogue's rows say what each function now takes: `equal` two columns, `category` a list of values, `n_rows` a printed table, `duplicates` its count and its frame, `chi2_test` the categories of `levels:`, `attempt` an `error`, `map` and `filter` a test by `is`. No row is new and no count changes.


## 23 November 2026 — zeff_language_reference.md, section 3.8 (the row "Result")

Open decision #171 (decided 21 November 2026, each layout as recommended), applied as step 34 of release 0.9.0. The row said that a `report` table rounds its estimates and standard errors to three decimals, and that counts have thousands separators. It now also says that a coefficient of a `report` table that is not zero and would print as zeros is written to two significant digits with its sign, its standard error to the same decimals, and that degrees of freedom have thousands separators as counts do. The other four layouts of the decision (labels on the parts of an interaction, the title of a facet of a number, long hypotheses, and the standard error among a t-test's estimates) are not described in the normative text, so nothing else changes; they are in the pages of `report`, `facet` and `estimates`.

## 23 November 2026 — zemp_specification.md, sections 7 and 15; zeff_open_decisions.md, entries #209 to #211

The owner's decisions of 23 November 2026 in the Zeff session. Open decisions #209 (what the Variables pane shows for each kind of variable) and #210 (symbolic data) are recorded as open, and change nothing of the specification. #211, the Help place redesigned, was decided on its mockup ("Yes as drawn, except …", with three later changes), and its first stage placed by the owner's "Yes, enter 0.2.3". In section 15 a row for Zemp Lite 0.2.3, on Zeff 0.8.0, follows that of 0.2.2: **Home**, **Back** and **Forward** with a trail, Home an **Index of functions** until the methods arrive, the **Topics** pane with the packages, the errors and warnings and **Using Zemp Lite**, and search as one types in the Help place's bar. In section 7 the row "Help" gains a clause naming them from 0.2.3. The second stage (the methods and the pages of the language, held in the engine) is not placed in any row; it is put to the owner at the opening of Zeff 0.10.0.

## 23 November 2026 — zemp_specification.md, sections 7 and 15; zeff_open_decisions.md, entry #211

The owner's decision of 23 November 2026 ("record it for 3.0"), on his own proposal that the examples of the Help place run in the page. Open decision #211 gains item 11. In section 15 of the Zemp Specification the row of 0.3 and 0.4, which said the preview had nothing of its own to add, now gives 0.3 a **Run** button under every example of the Help place, the output, warnings, errors and plots drawn by the app's engine in a session of their own, each example running by itself when its page opens, and **Copy to script**; the Help row of section 7 says the same from Zemp Lite 0.3. The engine's help pages keep their printed output, which the tests check and the command line and the website print.

## 24 November 2026 — zeff_testing.md, section 1 (a new row, "Certified-value tests") and section 1.1 (a new point)

Open decision #153 (decided 21 November 2026, option A: "the testing handbook gains the kind of test, logged"), applied as step 36c of release 0.9.0. Section 1 gains the kind of test that steps 36a and 36b built: NIST's Statistical Reference Datasets run through the whole engine as conformance cases, the log relative error of every certified value stored and the same on every target, a value below its function's accuracy class fixed or entered in the known issues. Section 1.1 says that NIST's certified values are a reference no program made, and that R's figures on the same problems are kept beside Zeff's as a comparison. No other text of the handbook changes; the routine of section 2 already runs the conformance cases on every push.

## 24 November 2026 — zemp_specification.md, section 7; zeff_open_decisions.md, entry #211

The owner's standing rule of 24 November 2026: "you must update the help pages (including codes and figures) as per the zeff engine". Open decision #211 gains item 12, and the Help row of section 7 of the Zemp Specification now says that at every release Help agrees with the engine the release carries: the code in Zemp's own pages runs on that engine at the build and prints what the page shows, every function, option or code they name exists in that engine, and every picture is made again from the running app, the build failing where one of these does not hold. In force from Zemp Lite 0.2.3.

## 24 November 2026 — zemp_specification.md, section 15; zeff_open_decisions.md, entry #211

The owner's decision of 24 November 2026 on the running 0.2.3: "remove "related functions" move search bar to right end, Move "on this pane" to the right pane". Open decision #211 gains item 13, and the row of 0.2.3 in section 15 of the Zemp Specification now says that the search field stands at the right end of the Help place's bar and that the right pane is **On this page**, the open page's sections with the one in view marked, in place of **Related functions**; the page's own See also keeps its links.

## 24 November 2026 — zeff_open_decisions.md, entry #211, item 13

The owner's addition the same day: "Also I want to remove "Help" from right to "Home"". The trail of the Help place no longer begins with the word Help; it begins with the first step under Home, and on Home there is none. The row of 0.2.3 in the Zemp Specification ("a trail saying where a page stands") needs no change.

## 24 November 2026 — zemp_specification.md, section 15; zeff_open_decisions.md, entry #211

The owner's decision of 24 November 2026, on five designs: "Soft panel is final and record it". Open decision #211 gains item 14. The row of 0.2.3 in section 15 of the Zemp Specification said that Home is an Index of functions by package until the methods arrive; it now says that Home is a landing page of panels: Zeff and Zemp Lite one after the other, each with its version and a few words, then a panel for each topic with its count and what it holds. The Index of functions is no longer a page of Help, since every function is reached from its package.

## 24 November 2026 — zemp_specification.md, section 15; zeff_open_decisions.md, new entry #215

The owner's decision of 24 November 2026 ("Yes, option A") on a name with two functions in the help, such as `histogram`. Open decision #215 is entered, decided. The row of 0.2.3 in section 15 of the Zemp Specification now says that such a name has a page for each function, titled by what it is called on, and that the bare name opens a short chooser of the two. The engine's part, `zeff help` printing the chooser, is left to Zeff 0.10.0; no normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, entry #215

Corrected the words of #215 for `plot`, whose second function is called on a `Result`, not only a fit, as Zemp Lite found when building it (step 9g of 0.2.3); added what was built and what the engine's part at 0.10.0 must give. No normative text changed.

## 24 November 2026 — zeff_help_examples.md, the example page `zeff help where`

Open decision #103 (the help contract of 0.8.0), applied to `where` as step 38a2 of release 0.9.0. The page of `where` left the list of pages not yet revised, so the specification's example of it gains the parts the contract asks of such a page: MISSING VALUES after VALUE, COMING FROM R OR STATA (the catalogue's equivalents, one row of the table and a sentence) after WARNINGS AND NOTES, and a caption on each of its two examples. The other words of the example are unchanged. `kernel/zeff-registry/tests/render.rs` holds the engine's rendering to it word for word, as before. The example of `merge` follows at step 38b.

## 24 November 2026 — zeff_help_examples.md, the example page `zeff help merge`

Open decision #103 (the help contract of 0.8.0), applied to `merge` as step 38b of release 0.9.0, as the example of `where` was at step 38a2. The example gains IN BRIEF before USAGE, MISSING VALUES after VALUE, and A COMMON MISTAKE and COMING FROM R OR STATA after WARNINGS AND NOTES; the call refused with Z0604, which stood among the examples, is the common mistake; the two examples have captions, and the second writes `join:` and `suffixes:`, as the contract asks of every optional argument. `kernel/zeff-registry/tests/render.rs` holds the engine's rendering to it word for word, as before.

## 24 November 2026 — zeff_open_decisions.md, new entry #216

Two things the help prints that mislead, found by the Zemp Lite session at the close of Zemp Lite 0.2.3: no command lists the packages `text`, `plot` and `datasets`, whose names are also functions', and a page's prose writes R's and Stata's functions in the same form as Zeff's. Recorded as an open decision with deadline 0.10.0, as the freeze requires; no normative text changed.

## 24 November 2026 — zemp_specification.md, section 8 ("Reports and papers", and the two mentions of the places of Zemp Lite) and section 15 (the row "0.3, 0.4", now two rows)

The owner's decision of 23 November 2026 on open decision #172 (option A: "Yes, as planned"), passed on by the planning session and confirmed by him in the Zeff session on 24 November 2026 ("Yes, enter them"). Section 15: the one row for Zemp 0.3 and 0.4 is two. The row of 0.3 keeps what it had (the release's methods through the engine, the examples of the Help place run in the page) and gains the first stage of Paper, for `.typ` files: the source beside its live page, a click on the page finding the source, an outline, tables and figures from scripts through `export` refreshed by **Run**, the PDF set by Typst in the browser with Typst a module of Zemp's own fetched on first use, and **Export script with output** as PDF. The row of 0.4 has the second stage: the settings file of #124, `refs.bib` with citations and cross-references checked as one types, and the Article template. Section 8: the sentence that had Paper arrive "from the release that builds the documents of #141" now gives the three stages, the third unchanged (`.zmd` papers, HTML and Word, and the Document settings dialog, after 1.0 as #141 places them); the two places that named Paper "from the release of #141" name Zemp 0.3. The register records the decision under #172 and points to it from #141 and #174. The Zemp Lite session copies the change into its repository, as before.

## 24 November 2026 — zeff_functions.csv, row 159 (`summary` of `results`)

Open decision #217, the owner's ruling of 23 November 2026 ("Yes, into 0.9.0"), built at step 8d of release 0.9.0. The usage gains `exponentiate: Bool`, and the description says what it gives: the odds ratios of a `glm` fit with a logit link, exp(b), with the interval exponentiated and the standard error by the delta method. No function is added and no count changes. The Language Reference does not describe the options of a fit's `summary`, so no other text changes.

## 24 November 2026 — zemp_specification.md, section 15 (a row for Zemp Lite 0.2.4); zeff_open_decisions.md, new entry #220

The owner's decision of 24 November 2026 ("Record for 0.2.4") on Zemp Lite's front page, its loading and project screens, and its name drawn as *Zemp* with a raised *Lite* badge, each drawn as a mockup and changed by him in three rounds. Open decision #220 is entered, decided; where the landing page lives (the root of the address, the app at `/app/`) is taken as recommended and is his to overturn. Section 15 gains a row for 0.2.4, on Zeff 0.8.0, between 0.2.3 and 0.3. The welcome screen's text in section 5 is unchanged: it names neither the zip action nor the layout. No normative text of the engine changed. The Zemp Lite session copies the change into its repository, as before.

## 24 November 2026 — zeff_open_decisions.md, new entry #221

The owner's decision of 24 November 2026 ("Yes and similarly revise other pages too") on the website's home page, drawn after a modern language's home page in the look of #146, with the other pages to follow in the same style. Entered decided for the home page; the other pages are recorded when he has seen them. No normative text changed.

## 24 November 2026 — zeff_open_decisions.md, entry #221

The owner, shown the other pages of the website revised in the style of the new home page, answered "Record them"; the entry now records them as settled and says what changed on every page. No normative text changed.

## 24 November 2026 — zeff_open_decisions.md, new entry #222

The owner's decision of 24 November 2026 ("Yes, switch them"): from Zeff 0.10.0 the engine draws figures in Atkinson Hyperlegible Next and JetBrains Mono, the fonts of the website and Zemp Lite, in place of IBM Plex. Entered decided with deadline 0.10.0. Section 7.6 of the Language Reference still names IBM Plex: under the freeze it is amended at the 0.10.0 step that changes the fonts, not now.

## 24 November 2026 — zeff_open_decisions.md, new entry #223

The owner's first answers on two mockups of Zemp Lite's Help (one page rather than tabs, long parts always whole, the line about the reader's own script kept, a release of its own after 0.2.4), passed on by the Zemp Lite session. Entered as partly decided; the order of a page's parts and the first mockup's Home and search are still open. No normative text changed.

## 24 November 2026 — zemp_specification.md, section 15 (the row of 0.2.4); zeff_open_decisions.md, entries #220 and #211

The owner added four things of the Help place to Zemp Lite 0.2.4, passed on by the Zemp Lite session: hover in a script shows the usage block alone; **On this page** is always shown as part of the Help page, without a button or a pane (this replaces #211 item 13, noted there); each start of the app opens the Script place and the first click on Help shows its landing page with Topics closed; Help's landing page takes the look of 0.2.4's screens. Entered in #220 as items 6 to 9, and in the row of 0.2.4. The Lite column of the table in section 3, which says hover gives every function's help page, is amended at the 0.2.4 step that builds the new hover, not now.

## 24 November 2026 — zeff_open_decisions.md, entry #220

The owner approved the drawing of the four Help changes of 0.2.4 ("Yes, as drawn"); noted in #220. No normative text changed.

## 24 November 2026 — zemp_specification.md, section 3 (the table's Zemp Lite column, the row of the Methods panel)

The Lite column said that `zeff help` and hover give every function's help page. From Zemp Lite 0.2.4 (#220, item 6, the owner's decision of 24 November 2026) the hover in a script shows the function's usage block alone, the one the call would run where a name has two functions, and F1 or the Help panel gives the whole page; a word that is not a function is shown as the language server describes it. The sentence is corrected to say so, at the step of 0.2.4 that built the hover, as agreed when #220 was recorded. Section 5's list of the ways to reach function help (hover, completion, F1, the Help panel, `:help`) stays true and is unchanged. No normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, entry #220 (item 10, the loading bar when the engine is kept)

The owner saw no moving bar on the live loading screen of Zemp Lite 0.2.4: his browser keeps the engine, so the steps finish in under half a second. Asked whether the bar should glide even then, he answered "Yes, make it glide". Item 10 is added to #220: the bar fills over about a second however fast the steps finish, **Open Zemp Lite** turns violet when it reaches the end, and the first step says "already in this browser" where nothing was fetched. Section 15's row for 0.2.4 is unchanged; it already names the loading screen. No normative text of the engine changed.

## 24 November 2026 — zeff_risk_register.md, R4 (its early warning, and a correction between reviews); zeff_open_decisions.md, entry #220 (the size that travels)

The Zemp Lite session found, at step 6b of 0.2.4, that the host serving Zemp Lite compresses the engine as it sends it, at a low Brotli setting: the engine of 0.2.3 travels as 4,080,713 bytes, not the 2,922,126 of Brotli's highest setting that R4's reviews and the Zemp Lite pages had given. R4's early warning now says that "compressed" means as the host sends it, which is what a visitor downloads; a dated section records the corrected figure (about 4.1 MB, 82 per cent of the 5 MB limit) and that the rating is put to the owner. In #220 the size given for the loading screen is corrected from 2.9 MB to 4.1 MB. No normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, entries #211, #215 and #220; zeff_risk_register.md, R4 (the release of Zemp Lite 0.2.4)

The owner said "Release 0.2.4", and Zemp Lite 0.2.4 is tagged v0.2.4 at commit `fc8567f` of zemp-lite. #220 is marked done, all ten items built, with the two details the build settled (the percentage rounded down; **Recent** alone until the list has been read). #211 notes item 13 built as changed, and #215 notes the hover showing the usage of the function the call would run. R4's section of 24 November gains the release's figures (about 4.1 MB as the host sends it, 0.9 MB of room, no early warning) and the run of seven red checks. The summary table of the risk register is unchanged; R4's rating is with the owner. No normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, new entry #224

The owner's proposal of 24 November 2026, after Zemp Lite 0.2.4 ("enter tight packing as a proposal for the next release"): the engine's WebAssembly packed once at Brotli's highest setting and sent as it is, about 2.9 MB in place of 4.1 MB, to be tried at the address before it is promised. Entered as proposed, with the deadline of the next Zemp Lite release opened. No normative text changed.

## 24 November 2026 — zemp_specification.md, section 15 (a row for Zemp Lite 0.2.5); zeff_open_decisions.md, new entry #225, and #220, #223 and #224 amended

The owner's decisions of 24 November 2026, after Zemp Lite 0.2.4: the app moves back to the root of `lite.zeff-lang.dev` and the landing page of 0.2.4 is removed ("Remove it"), in a small release, 0.2.5 ("A small release now, 0.2.5"), which carries #224 as its second step ("Yes, as a second step"). Open decision #225 is entered, decided. #220 notes that its items 1 and 2 are undone by #225. #224 is placed at 0.2.5. #223's deadline, "the release after 0.2.4", is read as its own release after 0.2.5, since 0.2.5 was opened for #225 and #224 alone. Section 15 gains a row for 0.2.5, on Zeff 0.8.0; the row of 0.2.4 stays as the record of what that release shipped. No normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, #225 (item 5) and #220; zemp_specification.md, section 15 (the row of 0.2.5)

The owner wrote: "open zemp lite ->" should be replaced by "Start". The loading screen's button is named **Start**, placed in Zemp Lite 0.2.5 as recommended. #225 gains item 5, #220 notes the new name of its item 3's button, and the row of 0.2.5 in section 15 names it. No normative text of the engine changed.

## 24 November 2026 — zeff_open_decisions.md, #224 (the trial held); zeff_risk_register.md, R4

The Zemp Lite session tried the tight packing of #224 at step 4 of 0.2.5: it held and is live, the engine travelling as 2,929,528 bytes in place of about 4,082,000 with the first start no slower. #224 records the trial and how it is done, to be marked done at the release; R4's section of 24 November records the new figure (about 2.93 MB of 5 MB) and the limit of the host's function (100,000 first fetches a day on the free plan). The summary table is unchanged. No normative text changed.

## 24 November 2026 — zeff_risk_register.md, R4 (the owner's rating)

The owner kept R4's likelihood at Low ("Yes, keep it Low"), once the tight packing of #224 had brought the engine to about 2.93 MB of the 5 MB limit. The summary table is unchanged. No normative text changed.

## 24 November 2026 — zeff_risk_register.md, new risk R13

The Zemp Lite session found, at the pre-release routine of 0.2.5, that the host answers a missing built file with the app's page under a year's keeping, so that a browser asking in the seconds after a deployment could keep a wrong file for a year. The engine is guarded from 0.2.5; the other built files are not. Entered as R13 (Low likelihood, Medium impact), its mitigation an engineering choice of the Zemp Lite session at its next release. No normative text changed.

## 24 November 2026 — zeff_open_decisions.md, #224 and #225; zeff_risk_register.md, R4 (the release of Zemp Lite 0.2.5)

The owner said "Release 0.2.5", and Zemp Lite 0.2.5 is tagged v0.2.5 at commit `b6ded13` of zemp-lite. #225 is marked done, its five items built; #224 is marked done, the tight packing released. R4's section of 24 November gains the release's figures (2.93 MB of 5 MB, the first start no slower, no early warning). No normative text changed.

## 25 November 2026 — zeff_open_decisions.md, new entry #228

The owner asked how to view the LaTeX table that the Scratch project's instruments script exports (`output/table_iv.tex`) in Zemp Lite; on 0.2.5 the file is listed and does not open, since the app opens only `.zeff`, `.toml`, `.txt` and `.md` files. At his word ("Yes, record it") #228 is entered, open, recommending that every text file of a project open read-only in a tab, with its deadline the Zemp Lite release that takes it. No normative text changed.

## 25 November 2026 — zeff_open_decisions.md, #228 (decided)

The owner took option A of #228 ("Take A"): every text file of a project that Zemp Lite does not already open is opened in a tab to be read, not edited, with **Save a copy…** kept. Placed in the next Zemp Lite release (that of #223 if it comes before 0.3, otherwise 0.3), as recommended and his to move. No normative text changed.

## 25 November 2026 — zeff_open_decisions.md, new entry #229; a pointer under #134

The owner had the replication strategy reviewed three times outside the project and asked that the points the specification does not answer be recorded ("Yes, record them"). #229 is entered, open, with eleven points on replication packages (the verdict of `zeff verify`, the first page, structured differences, the known-issues list's fields, data quoted in messages, stand-in data, results marked as planned or added, the author's key, anonymous review, a holder's certificate, and the run history of #134), recommending option A, deadline 0.11.0 with #134. #134 gains a paragraph pointing to it. No normative text changed.

## 26 November 2026 — zeff_open_decisions.md, #229 (the owner's ruling)

The owner ruled that a replication package is optional: the user chooses whether to make one ("replication in optional, user will choose whether to make replication package"). #229 records it: Zeff and Zemp never make a package unasked and never require one; the plan's levels bind only those who choose to make one; the run record is still kept in the project for `zeff audit`. The specification already has the package as a command of its own, so no normative text changed.

## 26 November 2026 — zeff_open_decisions.md, #229 (the owner's ruling on time)

The owner ruled that the time is recorded at each step of a run ("time should be recorded at each run step"). #229 records it: the run record of 0.11.0 keeps, for every statement, when it began and how long it took, widening #187; the times are never fingerprinted and never compared by `zeff verify`. No normative text changed.

## 26 November 2026 — zeff_open_decisions.md, new entries #226, #227 and #230

Three entries of the close of release 0.9.0, logged together here. #226 (25 November): the separation check of `glm` that ends without an answer on a large design in which every row is met with both outcomes; option A, a mend at 0.10.0, taken as recommended under the owner's standing instruction and his to overturn. #227 (25 November): a slope of `margins` through a term that jumps (`floor`, `round`) at values the data hold; open, recommended A (a warning at 0.10.0). #230 (26 November): the reader test of the testing handbook, section 2.4, item 4, moved by the owner from 0.9.0 to 0.11.0 ("Yes, pass it on", in the coordinating session). The handbook's item is not changed. No normative text changed.

## 26 November 2026 — zeff_risk_register.md, the review at 0.9.0; zeff_open_decisions.md, the status at the close of release 0.9.0

The risk register gains its review at 0.9.0: no rating is changed; the impact of R9 is put to the owner with a recommendation of Medium, and the keeping of the signing key is named as a risk for him to enter or not. The open-decisions register gains its status at the close: what was built as decided, what was taken as recommended and is his to overturn, and what is open with its release. No normative text changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #231

The owner asked for the rules of the project folder, their loopholes and remedies, and that the loopholes be recorded ("Yes, record them"). #231 is entered, open, with fifteen loopholes (six of them tried and seen on the engine of 0.9.0: raw data overwritten, writes into the engine's folders, reads of earlier runs, files a replication package leaves out, a data root that is the whole disk, a read-only root inside the project), recommending option A, deadline 0.11.0. No normative text changed.

## 27 November 2026 — zeff_open_decisions.md, #231 (L16 to L18 added)

The owner asked whether Zeff loads or saves projects from GitHub or Dropbox, and what it does with a folder chosen from the computer; shown three gaps, he said "Yes, add them". #231 gains L16 (no way to make an existing folder a project: `zeff new` refuses an existing folder, and the Zemp Specification does not say what **Open folder…** does with a folder without `zeff.toml`), L17 (a project inside another, which `zeff new` allowed on the engine of 0.9.0) and L18 (a project in a synced folder: the cache synced, a lock from another machine, files kept online only, conflicted copies). Option A becomes eighteen remedies at 0.11.0, with **Open folder…** of Zemp Lite 0.5, and the owner's choices gain one: what **Open folder…** offers for a folder without `zeff.toml`. The entry stays open. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, status, 20 summary rows, a dated paragraph in 20 entries (the opening of release 0.10.0)

Shown the checklist of release 0.10.0 with its eight questions, the owner answered "Go, as recommended". #152, #158, #159, #160, #162, #188 to #192, rule 1 of #194, #212, #213, #214, #216, #218, #219, #226 and #227 are decided as their entries recommend, and stage 2 of #211 is placed at this release; each has its summary row and a dated paragraph, and a status paragraph says what else his answer took (the reference packages, the dataset `engagement`, the names of question 6, where the validation report is kept, the two changes to the risk register). No normative text of the two volumes, the catalogue, the testing handbook or the risk register is changed at the opening; the decisions are applied to them at step 3.

## 27 November 2026 — the decisions of the opening of release 0.10.0 applied to the catalogue, both volumes, the Zemp Specification and the risk register (step 3)

Each change applies a decision the owner took with "Go, as recommended" at the opening of release 0.10.0 or earlier; nothing is built at this step.

- **zeff_functions.csv.** Three rows added: 700 `cite` in the new package `publish` (#135, #141), 701 `instruments` in `identify` (#159), 702 `calibration` in `glm`, a second home of the name beside that of `learn` (#218). Rows 624 `residual_plot` and 630 `influence_plot` brought from 1.2 to 0.10.0, planned (#218). Row 431 `implied_independencies` gains `data:` (#158). Row 623, the extension of `coef_plot` at 1.2, loses the form of several fits, which comes at 0.10.0 (#189). Notes on rows 165 `export` (#219), 166 `report` (#141, #188), 228 `coef_plot` (#189, #218), 339 `calibration` and 515 `curve` (#218) say what each gains or where it moves in this release; their usage follows at the step that builds it. 676 rows, 284 functions in 1.0, 392 on the roadmap.
- **zeff_engine_specification.md.** Section 8: 32 packages; `publish` thirteenth and last in tier 1, in the diagram and in the table of section 8.2; the counts of `plot` (36 / 94), `regress` (11 / 14), `glm` (4 / 12) and `identify` (7 / 1); the totals sentence. Section 8.5: `datasets` is "eleventh in tier 1" where it read "last in tier 1", which `web` had already made untrue. Section 9.2: the lists and headings of `plot`, `regress`, `glm` and `identify`, and a new list for `publish`. Section 14: 284 functions; the row of 0.10.0 (16 functions; the layout engine, the graph form and `publish` in its engine work); a new row, 0.12.0 "Bridges", with no function (#152, #162); `residual_plot` and `influence_plot` out of the row of 1.2.
- **zeff_language_reference.md.** Section 7.3: `g.implied_independencies(data:)` (#158) and `g.instruments(exposure:, outcome:)` (#159) in the table of functions; a paragraph that no function, option or viewer draws or proposes an arrow that a test points to (#194, rule 1).
- **zemp_specification.md.** Section 11, "Scale": 284 functions in Zeff 1.0, 187 tagged only `general`, 392 on the roadmap, 676 in all.
- **zeff_risk_register.md.** The impact of R9 raised from Low to Medium; R14 entered, the publisher's signing key as one key kept by one person (Low, High), with its early warning, mitigation and fallback; a dated paragraph at the end.

## 27 November 2026 — zeff_open_decisions.md, new entry #232

The owner asked what could be done to Zemp Lite's look without changing its design. Zemp Lite 0.3, as published, was gone through at a desktop's width in light and dark, and ten small changes of finish were listed (the engine named once in the status bar, wrapped comments, the data grid's decimals and headings, the case of **Start**, the empty state of Plots, the project screen's balance, even wrapping of headings, a shadow under Paper's page and a lighter sample figure, whole labels on hover). Asked whether they should be recorded, he said "Yes, record them". #232 is entered as decided, placed at Zemp Lite 0.4; the phone's width and the keyboard's focus are to be gone through when 0.4 is planned. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #233

The owner asked for Zeff's counterparts of R's `do.call`, `map`, `apply`, `sweep`, `outer`, `expand.grid`, `split` and `tapply`; each was run on the engine. Shown that `expand.grid` has only a workaround, he asked that it be recorded "and any new function that you would suggest based on above discussions". #233 is entered, open: `cross` and `data.cross` (every combination; the absent combinations added to a frame), `data.subsets(by:)`, `map(..., with:)`, an optional `start` for `reduce`, `data.append` of a list of frames, more statistics for `row`, all recommended at 0.12.0, and the names `outer` and `m.apply` reserved for the matrices of 1.15. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #233 (the owner's ruling)

The owner ruled on #233: "Go with A, names as recommended". The entry is marked decided: F1 to F6 at 0.12.0, F7 at 1.15, under the names `cross`, `data.cross`, `data.subsets`, `with:` of `map`, `outer` and `m.apply`; the catalogue's rows to be entered at the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — `merge(join: semi | anti)` in the catalogue, the Language Reference and the help examples (release 0.10.0, step 7)

Applies open decision #88 (decided 7 November 2026), which placed the two words at 0.10.0. zeff_functions.csv, row 115: the usage reads `join: left | inner | full | semi | anti = left`, the description says what the two keep, and the note that they were to come is replaced by the note that they came. zeff_language_reference.md, section 6, the row "Combine": a sentence that the two joins keep the left frame's rows that have, or lack, a match, each once, add no column, and refuse `suffixes:` (Z0410, a code of section 11 used as it stands). zeff_help_examples.md, the example page of `merge`: the usage, the argument `join:` and one example. No rule that stood is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #234

Raised at step 4 of release 0.10.0: Atkinson Hyperlegible Next, the face #222 gives the labels and titles of figures, has four letters of the Greek alphabet, no arrow, no Cyrillic and few superscripts, where IBM Plex Sans has them all, and the engine draws a character its face lacks as an empty box. #234 is entered, open, with four options and a recommendation (the missing letters taken from JetBrains Mono, letter by letter), for the owner to decide; step 4 waits on it. No normative text is changed, and the faces of figures are as they were.

## 27 November 2026 — zeff_open_decisions.md, new entry #235

The owner asked for Zeff's counterparts of R's `Reduce`, `Filter` and `Position`; each was run on the engine. Shown that the positions of matching items and the steps of a fold have only workarounds, he said "Yes, record them". #235 is entered, open: an option `give: positions` of `filter`, and options `steps:` and `direction:` of `reduce`, recommended at 0.12.0 beside #233. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #235 (the owner's ruling)

The owner ruled on #235: "Go with A". The entry is marked decided: `give: positions` of `filter`, and `steps:` and `direction:` of `reduce`, at 0.12.0 beside #233; the catalogue's rows to be amended at the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #236

The owner asked for Zeff's counterparts of R's `lapply` over a data frame, `by` and `ave`; each was run on the engine. Shown that one change over many columns and the groups' names in a table of fits have only workarounds, he said "Yes, record them". #236 is entered, open: an option `each:` of `add` and `update`, `map` over a mapping keeping its keys, and `report` taking a mapping whose keys title its columns, recommended at 0.12.0 beside #233 and #235. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #236 (the owner's ruling)

The owner ruled on #236: "Go with A". The entry is marked decided: `each:` of `add` and `update`, `map` over a mapping, and `report` titling its columns from a mapping's keys, at 0.12.0 beside #233 and #235; the catalogue's rows to be amended at the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #237

The owner asked for Zeff's counterparts of R's `aggregate`, `merge` and `reshape`; each was run on the engine. Shown that `merge` cannot join keys of different names nor match on the nearest date or within a range, and that five reshape and merge gaps of #99 stand after 1.0, he said "Yes, record them". #237 is entered, open: `on:` taking a mapping of key names, `nearest:` and `between:` of `merge`, and, amending #99's ruling on question 3 for those five items alone, several stubs and value columns in `to_long` and `to_wide`, `indicator:`, `join: right` and `relation: many_to_many`, recommended at 0.12.0 beside #233 to #236. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #237 (the owner's ruling) and #99

The owner ruled on #237: "Go with A". The entry is marked decided: `on:` with a mapping of key names, `nearest:` and `between:` of `merge`, several stubs and value columns in `to_long` and `to_wide`, `indicator:`, `join: right` and `relation: many_to_many`, all at 0.12.0 beside #233 to #236; the catalogue's rows to be amended at the opening of 0.12.0. #99 gains a dated paragraph, and its row a clause, saying that these five items of its section 3 leave its ruling on question 3, which otherwise stands. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #238

The owner asked for Zeff's counterparts of R's `mapply`, `Recall` and `Vectorize`; each was run on the engine. Shown that `with:` of `map` (#233) takes one further list only, and that a calculation column operations cannot express has no way to run once per row, he said "Yes, record them". #238 is entered, open: `with:` taking a record of lists, and `map` over a column giving a column, recommended at 0.12.0 beside #233. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #238 (the owner's ruling)

The owner ruled on #238: "Go with A". The entry is marked decided: `with:` of `map` taking a record of lists, and `map` over a column giving a column, at 0.12.0 beside #233; the catalogue's row to be amended at the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #239

The owner asked for Zeff's counterparts of R's `switch`, `ifelse` and `cut`; each was run on the engine. It was found that a row whose `case` condition is `NA` goes to the catch-all `_` with no message: 211 workers of `wages` with no wage were classed "low". Shown this, he said "Yes, record it". #239 is entered, open: a warning counting such rows (recommended), or R's rule that they stay `NA`; at 0.11.0. Deadline: the opening of 0.11.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #239 (the owner's ruling)

The owner ruled on #239: "A: keep it, warn". The entry is marked decided: the rule of section 5.1 of the Language Reference stands, and from 0.11.0 a warning counts the rows that reach `_` of a `case` because a condition was `NA`. No normative text is changed now; section 5.1 and section 11 gain their sentence and row at the step of 0.11.0 that builds it.

## 27 November 2026 — zeff_open_decisions.md, #234 (the owner's decision)

The owner chose option A, "A, from JetBrains Mono": a letter the label face of a figure lacks is taken from JetBrains Mono, letter by letter. The entry is marked decided and step 4 of release 0.10.0 split into 4a and 4b. No normative text is changed here; section 7.6 of the Language Reference is amended at step 4b.

## 27 November 2026 — zeff_open_decisions.md, new entry #240

Asked how 1.0's data management falls short of R's and Stata's, the session found that most of the cheap gaps are the options of #99, section 3, that its ruling on question 3 placed after 1.0. The owner said "Yes, propose it". #240 is entered, open: nine everyday options (the median and quartiles in `summary`, mixed directions in `sort`, two cut-offs in `winsorize`, `sample` by group and with weights, running maximum and minimum, rounding to a multiple, equal-width bins, centring without scaling) and a new `data.expand(times:)`, recommended at 0.12.0; the other eight after 1.0 as #99 ruled. Deadline: the opening of 0.12.0. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, #240 (the owner's ruling) and #99

The owner ruled on #240: "Go with B". The entry is marked decided: eight options of #99, section 3, and a new `data.expand(times:)` at 0.12.0; the other eight items of that section after 1.0. #99's paragraph on the items brought forward, and its row, now name these eight as well. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, new entry #241

The owner asked for a plan for rating scales (Likert with reversed items, semantic differential, numeric rating, visual analogue, dichotomous, Guttman, Thurstone), and, shown it, said "Yes, record it". #241 is entered, open: endpoints declared, never taken from the answers; a warning in `reliability` for an item that runs against the others, and KR-20 named, at step 10 of 0.10.0; `rescale(x, from:, to:, reverse:)` and `weights:` of `row` at 0.12.0; `scalability` at 1.26. It also records an error found while planning: section 12 of `zeff_samples.zeff` scores the `engagement` scale without reversing `eng4`, to be corrected where 0.10.0 runs that section. No normative text is changed here.

## 27 November 2026 — zeff_language_reference.md, section 7.6 (the fonts of a figure)

Applies open decisions #222 (the owner, 24 November 2026: "Yes, switch them") and #234 (the owner, 27 November 2026: "A, from JetBrains Mono") at step 4b of release 0.10.0, the step that changed the fonts, as the entry of 24 November said it would be. "Rendering and export": the fonts embedded are named as Atkinson Hyperlegible Next for labels and titles and JetBrains Mono for code and aligned digits, in place of IBM Plex Sans and Mono, both under the Open Font License, and a clause says that a character the first lacks is taken from the second, letter by letter. Nothing else of the paragraph is changed: the fonts are the engine's own and never the system's, and a figure's bytes are the same on every machine.

## 27 November 2026 — zeff_functions.csv, row 508 (`mcnemar_test`)

Applies question 6 of release 0.10.0, taken as recommended on 27 November 2026 under the owner's rule of decisions 98 and 99, at step 9. Row 508: the usage reads `data.mcnemar_test(a, b, correct: Bool = true, method: chi2 | exact = chi2)`, the description says what the two methods are and what is printed, the note records that `method: exact` is Stata's exact probability and that the correction is never larger than the difference of the two counts (equal counts give 0 where R gives 1 / (b + c)), and the status is implemented. No other normative text is changed.

## 27 November 2026 — zeff_functions.csv, row 315 (`reliability`); zeff_language_reference.md, sections 10.1 and 11; zeff_samples.zeff, section 12

At step 10 of release 0.10.0. Row 315: the usage reads `data.reliability(items, standardize: Bool = false, reverse: Vars, ci: feldt | duhachek = feldt, level: Float = 0.95)` (question 6 of the release, taken as recommended on 27 November 2026); the description says what is printed; the layer is corrected from Zeff to Rust, since a function written in Zeff cannot yet return such a result; the status is implemented. Section 11, the table of codes numbered while the engine was built: a row for W0213, an item of `reliability` that runs against the rest of its scale and is not named in `reverse:`, or that has one value in every row (S1 of open decision #241, whose three options all place it at this step). An error corrected, as #241 records it: section 12 of the sample script scored the survey's scale with its fourth statement as written, though the shipped `engagement` words it in reverse; the section now names the item in `reverse:` and scores the scale with `eng4r = 6 - eng4`, and the example of section 10.1 of the Language Reference names it in `reverse:`. No rule that stood is changed.

## 27 November 2026 — zeff_open_decisions.md, entry 242

A new entry, open: the size of release 0.12.0, which the rulings of 27 November 2026 on #233, #235 to #238, #240 and #241 have given four new names and some thirty-six options beside the bridges of #152, #161 and #162. It records that the row of 0.12.0 in section 14 of the Engine and Project Specification ("None" under Functions) and the count of 284 functions of 1.0 no longer hold, to be corrected at the opening of the release that carries the new names. No normative text is changed.

## 27 November 2026 — zeff_open_decisions.md, entries 241 and 243

Entry 241 decided by the owner ("Go with A, pass it on"): the status of its row and a paragraph *Decided* after its status of step 10. Entry 243 added, decided for phones and open for tablets: Zemp Lite is not built for phones for now, as #33 ruled for 1.0, and the phone rules of the design guide of #146 and #220 are withdrawn; whether a tablet is supported, and in which direction, is open, with its deadline the Zemp Lite release that next changes its layout. No normative text is changed: the catalogue's rows for #241 are amended at the opening of 0.12.0, and section 5 of the Zemp Specification at that Zemp Lite release.

## 27 November 2026 — zeff_functions.csv, row 508 (`mcnemar_test`), a correction

The note of row 508, written at step 9 of release 0.10.0, said that the continuity correction "is never larger than the difference of the two counts, so that equal counts give 0 where R gives 1/(b + c)". R gives 0 there too: `mcnemar.test` corrects only a table whose two counts differ. The note now reads "two equal counts are not corrected and give 0, as in R". The entry of this file for row 508 above repeats the wrong statement and is corrected by this one. No rule and no result is changed.

## 27 November 2026 — zeff_open_decisions.md, entry 244

A new entry, decided by the owner ("I choose cobalt."): the accent of the Zeff brand is cobalt, `#2448A8` in light and `#9db2ff` in dark, in place of the logo's violet of #146; function names in code turn teal and operators slate grey. No normative text is changed now: section 5 of the Zemp Specification and the editors' colour files are amended at the Zemp Lite release that next changes its layout.

## 27 November 2026 — zeff_open_decisions.md, entries 33 and 245

Entry 245 added, decided by the owner ("Yes, record it"): Zemp Lite revamped as drawn in the mockup of 27 November 2026, with the front page "Reproducible empirical research, in your browser.", the projects table, one slim top bar, a side menu of icons named on hover, a toolbar row in Script and Paper, and each place laid out for the most room; it revises #146, #203 and #220 where they differ. Entry 33, point 2 (no icons in 1.0), amended for that side menu alone: its row and a paragraph *Amended*. No normative text is changed now: section 5 of the Zemp Specification is amended at the Zemp Lite release that builds it.

## 28 November 2026 — zemp_specification.md, section 15; zeff_open_decisions.md, entries 243 to 245

Section 15 gains the row of Zemp 0.3.1 on Zeff 0.9.0, placed by the owner ("Now plan this visual changes for release 3.1", then "Yes, all three" to its plan): the revamp of #245, cobalt (#244) and computers only (#243), between 0.3 and 0.4. Entry 243's open part decided, option A (a tablet held sideways a small laptop, tested at 1,024 × 768); entries 244 and 245 placed at 0.3.1, and #245 completed: Plots keeps every layout it has, and the watermark stays behind the front page and the projects screen. Section 5 is amended at that release, as the entries say.

## 28 November 2026 — zeff_language_reference.md, sections 7.3 and 11 (Z0508); zeff_functions.csv, row 429 (`dag`)

At step 11 of release 0.10.0. Section 7.3 says that a directed cycle in a `dag { }` block "is an error naming it" and gives the error no code: it is Z0508, entered in the table of section 11 with the two other things that make a block no graph of causes, an edge from a node to itself and a node declared both `latent` and `selected`, and named in the sentence of section 7.3. An error corrected in row 429: its usage showed the lines of a block with commas between them (`dag { a -> b -> c, a <-> c, … }`), which the grammar of section 3.3 does not allow; the usage is now `dag { a -> b -> c }`, valid as written, the description carries the other forms, and the status is implemented. No rule that stood is changed.

## 28 November 2026 — zeff_language_reference.md, section 7.3 (`g.implied_independencies`); zeff_functions.csv, row 431; zeff_open_decisions.md, new entry #246

At step 13 of release 0.10.0. Section 7.3 said the function lists "the basis set, as dagitty returns it". dagitty's manual names three lists, and what it calls the basis set is one statement to a variable about several others at once, which is not what the catalogue's row 431 ("each names two variables and the conditioning set") nor open decision #158 (each "tested by a partial correlation") describe. #246 is entered with three options; option A is taken as recommended under the owner's standing instruction for the steps of a release, his to overturn: the list is dagitty's default one, a statement for each pair of observed variables with no edge between them that some set of observed variables separates, with a smallest such set. The sentence of section 7.3 now says that. Row 431: the status is implemented and the note says what step 13 builds and what waits for step 18 (`data:`). No other normative text is changed.

## 28 November 2026 — zeff_help_examples.md, the example page of `adjustment_sets`; zeff_functions.csv, row 430

At step 14 of release 0.10.0. The example page showed the answer "no adjustment set among observed variables" as two bare lines. Its own Value part calls it a note beside an empty list, and a note is printed by the engine in one form everywhere (`note: ...`, its advice under it as `= help: ...`), as the page of `where` in the same document shows; an empty list prints as `[]` (Language Reference, section 3.8). The example now shows what the engine prints: `[]`, the note with its prefix, the advice as its help. The words of the note and of the advice are unchanged. Row 430 of the catalogue is `implemented`, with a note of how it was built and what it is held to.

## 28 November 2026 — zeff_language_reference.md, sections 7.3 and 11 (W0510, W0511); zeff_functions.csv, row 432 (`check`); zeff_open_decisions.md, new entry #248

At step 15 of release 0.10.0. Section 7.3 names the warnings W0510 and W0511 of `fit.check`, and the table of section 11 had no row for either: both are entered. The example of section 7.3 set `= note:` under W0510; the engine prints one kind of line under a message, `= help:`, and the example is corrected to it, the words unchanged (open decision #248, part 1, option A taken as recommended, the owner's to overturn). Row 432 of the catalogue is `implemented`, with a note of what the check gives back and how it treats an instrumented exposure (#248, parts 2 and 3).

## 28 November 2026 — zeff_language_reference.md, sections 7.3 (`iv.exclusion_check`) and 11 (W0512); zeff_functions.csv, row 436 (`exclusion_check`); zeff_open_decisions.md, new entry #249

At step 16 of release 0.10.0. The specification says what `iv.exclusion_check` checks and gives a failure no code: it is W0512, entered in the table of section 11 (open decision #249, part 1, option A taken as recommended, the owner's to overturn). Row 436 of the catalogue is `implemented`, with a note of what the check gives back and of the line on the instrument's relation to the exposure (#249, part 2). The rule of section 7.3 gains a condition, an error found while coding: asked in the graph without the arrows out of the exposure, the rule passes an instrument beside a regressor that the exposure brings about, though to hold such a regressor fixed opens the path through whatever confounds the exposure with the outcome; a regressor that is a descendant of the exposure now fails the check (#249, part 3, option A taken as recommended, a statistical definition and the owner's to overturn).

## 28 November 2026 — zeff_language_reference.md, section 7.3 (`g.instruments`); zeff_functions.csv, row 701; zeff_open_decisions.md, new entry #250

At step 17 of release 0.10.0. The row of `g.instruments` in section 7.3 said what is listed and not by what definition. It now says: an observed variable that would pass `exclusion_check` with a set of observed variables held fixed, and that the graph relates to the exposure given that set, listed once with the smallest such set (open decision #250, option A of each part taken as recommended, the owner's to overturn). Row 701 of the catalogue is `implemented`, with a note of the definition and of what it is held to.

## 28 November 2026 — zeff_language_reference.md, section 7.3 (`g.implied_independencies(data:)`); zeff_functions.csv, row 431; zeff_open_decisions.md, new entry #251

At step 18 of release 0.10.0. Row 431 of the catalogue left the adjustment of the p values to this step. The usage gains `adjust:`, with the methods of `p_adjust` and `holm` by default, and `level:`; section 7.3 says how a statement is tested and when it is contradicted (open decision #251, option A of each part taken as recommended, the owner's to overturn).

## 28 November 2026 — zeff_language_reference.md, section 7.6 (a new paragraph, "Diagrams")

At step 19 of release 0.10.0, applying the owner's decision on open decision #191 (27 November 2026, option A: every diagram lowered to one graph form, a versioned section of the scene format, fixed at this step). Section 7.6 now says what the graph form holds, that the layout reads it alone, how its elements are named, that the scene keeps it as its section `graph`, and that a scene with the section is version 2 while a plot of data stays version 1.

## 28 November 2026 — zeff_language_reference.md, section 7.6 ("Diagrams", three sentences more)

At step 22a of release 0.10.0, still applying the owner's decision on #191. The paragraph now says that the graph form holds the placement the script asks for, and how a diagram is drawn: the marks for a latent variable, a selected one, the exposure and the outcome, the three kinds of edge, the line at the foot, and that a diagram is drawn smaller to fit a page and never enlarged.

## 28 November 2026 — zeff_language_reference.md, section 7.3 (`g.plot`); zeff_functions.csv, row 501

At step 22b of release 0.10.0. The row of `g.plot()` in section 7.3 named its placement options without their forms, and said that the exposure and the outcome are marked without saying how the call names them. It now gives the usage with `exposure:` and `outcome:`, the form of `at:` (a column and a row by name), that `layout:` and `at:` place every node, the unit and the form of `spacing:` (two lengths in millimetres, as the proposal behind #121 has them), and that the value is a plot that `labels`, `theme` and `export` take. The catalogue's row 501 has the same usage and is `implemented`.

## 28 November 2026 — zeff_language_reference.md, section 7.6 ("Diagrams", its last sentence)

At step 23 of release 0.10.0, correcting an error found while measuring the layouts. The paragraph said that a diagram too large for the page is drawn in smaller type so that it fits, with no limit; the table of the same section says that text is never below 8 pt in an export, and the engine as built at step 22a drew a large diagram in type as small as the page asked for. The sentence now says that an export never sets a diagram in type below 8 pt: it is refused with Z0401 and the message says the page the diagram needs. The behaviour follows the table, and the paragraph is corrected to agree with it.

## 28 November 2026 — zeff_engine_specification.md, section 8.2 (`results`, `publish`); zeff_functions.csv, row 166 (`report`)

At step 24 of release 0.10.0, applying the owner's decision on open decision #141 (option A): `report` is in the package `publish` from this step. Row 166 of the catalogue names `publish` (tier 1, package 13), its note saying where the function was before. In section 8.2 the table gives `results` 23 functions in 1.0 and `publish` 2, the list of `results` loses its line "Tables and export" (its `export` is in the result interface already), and the list of `publish` names `report` where it said the move was to come. Nothing `report` takes or prints changed.


## 28 November 2026 — zemp_specification.md, sections 5 and 7; zeff_open_decisions.md, entries 232 and 247

At the close of Zemp Lite 0.3.1, the amendment that #243, #244 and #245 place at the release that changes Zemp Lite's layout. In section 5: a new paragraph, "From Zemp Lite 0.3.1: the layout redrawn", with the top bar, the side menu, the line at the foot and a table of each place's row, and the Project pane kept to Script and Paper; the welcome screen's paragraph gains the front page and the projects screen as a table; the row of the places in the top bar's table points to the side menu; the Data viewer's and the Help panel's rows say what 0.3.1 changed; the paragraph on the look names cobalt and the cool greys, and its table of tokens takes the values Zemp Lite 0.3.1 is built with (the accent, its hover, the text on the filled button and the logo's centre from #244; the greys from #245's mockup); the code colours give a function's name in teal and an operator in slate; the paragraph of #33 allows the side menu's icons and gives #243's rules for Zemp Lite (1,024 pixels, touch targets of 32, the notice below 1,000). In section 7, the row on the list of plots says that from 0.3.1 it is a strip, with **The plot** at the right. Each change describes what was ruled and built; nothing else in either section changes. In the register, a new entry #247 holds the eight questions the build left (a page "Coming from R or Stata", working with no network, a favicon, ⇧⌘E, the coloured dots of the notes, the front page's example, past runs, the numbering of a paper's figures), and #232 says which two of its ten #245 has done or overtaken.

## 28 November 2026 — zemp_specification.md, section 15 (rows 0.4 and 0.5); zeff_open_decisions.md, entry 247

The owner decided #247: A for all eight of its questions, the coloured dots on the notes (K5) included, against the recommendation. Section 15's row for Zemp Lite 0.4 gains the polish of #232 (its eight items left after 0.3.1, placed there by that ruling but not yet written in the row) and K1 to K6 of #247; K8 is kept as built. The row for 0.5 gains K7, the past runs, which need the run records of Zeff 0.11.0. The register's row and section say what was decided and where it is placed.

## 28 November 2026 — zeff_open_decisions.md, new entry #252; entries 15, 120, 163 and 242

The owner decided two releases of methods before 1.0: 0.13.0 "Everyday models and diagnostics" and 0.14.0 "Designs, panels and measurement", with the psychometric basics in place of regression discontinuity, and the bridges at 0.15.0. Entry #252 records the ruling, the functions moved and the engine work they bring. #242 is marked decided by it (the data and lists at 0.12.0, the bridges last); #15, #120 and #163 each gain a note on what #252 changes in them. No normative text changes now: section 14 of the Engine and Project Specification and the catalogue's release column are amended at the opening of 0.12.0 and logged then.

## 29 November 2026 — zeff_open_decisions.md, new entry #253

The owner kept `f["x"]` as the only way to take a column out of a frame, after `f{x}`, `f<x>`, `x@f` and `f$x` were weighed; how a column prints (across the line, as R prints a vector) is left open, recommended A, with its deadline at the opening of 0.12.0. No normative text changes: section 3.1 of the Language Reference already has `f["x"]`, and section 3.8's row on `Column<T>` changes only if the print is ruled.

## 29 November 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #254

The owner decided that Zemp Lite's editor and console line close brackets and quotes as they are typed (#254). The row of Zemp Lite 0.4 in section 15 names it; section 5's row on the Editor is amended when it is built.

## 29 November 2026 — zeff_open_decisions.md, entry #253 amended

The owner added the frame method `f.values(x)`, a variable's values by its bare name, giving the same column as `f["x"]`, after `f.lst(x)`, `f.v(x)` and `f.val(x)` were weighed. Placed at 0.12.0; its catalogue row and the count of 329 functions in 1.0 are written at the opening of that release, with #252's corrections. No normative text changes now.

## 29 November 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #255

The owner decided a run key, ⌘↵ alone, on the cursor's line at the right end of the code, and that a result's heading names what the statement binds or calls and never what it printed, which mends a fault of Zemp Lite 0.3.1 against section 5 (#255). The row of Zemp Lite 0.4 names both; section 5 is amended when they are built.

## 29 November 2026 — zeff_open_decisions.md, new entry #256

The owner decided that `frame(u)` defines a variable `u` from the binding of that name, as `frame(u = u)` does (#256). Placed at 0.12.0; the catalogue's row for `frame` is changed at the opening of that release. No normative text changes now.

## 29 November 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #257

The owner decided that ⌘↵ moves the cursor to the next statement, and that a result and its note stay with their statement as lines are added, which mends a fault of Zemp Lite 0.3.1 against section 5 (#257). The row of Zemp Lite 0.4 names both; section 5 is amended when they are built.

## 29 November 2026 — zeff_open_decisions.md, entry #256 amended

The owner added the method form: `u.frame()` is `frame(u)` and names the variable `u`, as the rule that `x.f(a)` is `f(x, a)` gives; an expression before the dot is refused as it is inside the brackets. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, new entry #258

The owner decided a clearer help for Z0315 where a value was to be changed in place, and `update(list, at:, to:)`, a new list with items replaced, as a second home of `update` (#258). Placed at 0.12.0; the catalogue gains the row at the opening of that release. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, new entry #259

The owner decided a frame method `data.rows(at:)` for rows by position, with a help in Z0221 that names it (#259), placed at 0.12.0; how a printed part of a frame numbers its rows is left open, recommended as now. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, entry #259 decided in full

The owner kept a printed part of a frame numbered from 1 (option A of #259). No normative text changes.

## 29 November 2026 — zeff_open_decisions.md, entry #259 amended

The owner added `positions:` to `rows`, `head`, `tail`, `where` and `sample`: with `true`, a first variable `row` holding each row's position in the frame it came from (#259). Placed at 0.12.0. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, entry #259, columns

The owner kept variables picked by name only, with no positions for columns (#259). No normative text changes.

## 29 November 2026 — zeff_open_decisions.md, new entry #260

The owner decided `drop(list, at:)`, a new list without the items at the positions given, as a second home of `drop` (#260). Placed at 0.12.0. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, entry #259, rows left out

The owner added `except:` to `rows`: every row but those given, in place of `!` before a list (#259). Placed at 0.12.0. No normative text changes now.

## 29 November 2026 — zeff_open_decisions.md, new entry #261

The owner kept lists as containers: statistics and arithmetic are taken of a frame's variable, and the messages for a reducer, arithmetic or a function of one value given a list say what works (#261). Placed at 0.12.0. No normative text changes now.

## 29 November 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #262

The owner decided how completion behaves as one types: when the list opens, what a row shows, and what comes first (#262); it also records the fault of Zemp Lite 0.3.1 against section 12 of the Engine and Project Specification, a plot's methods offered after a frame's name. The row of Zemp Lite 0.4 names it.

## 29 November 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #263

The owner decided where Zemp Lite's controls sit after a review of every place (#263): the top bar keeps only what every place needs; the code size, Check and Run go to the rows of Script and Paper; Export becomes a menu; the run's line stays at the foot alone; no label ends in an ellipsis; and Help's home says that functions are checked against R. The row of Zemp Lite 0.4 names it; section 5 is amended when it is built.

## 29 November 2026 — zemp_specification.md, section 15 (rows 0.4 and 0.4.1); zeff_open_decisions.md, new entry #264

The owner split Zemp Lite 0.4 in two (#264): 0.4 now carries Zeff 0.9.0 and holds the app's own work placed there on 27 to 29 November 2026; a new row 0.4.1 carries Zeff 0.10.0 with the release's methods, Paper's second stage and two items of #247. The default paper of the Article template is left open in #264.

## 29 November 2026 — zeff_open_decisions.md, entries #264 and #124

The owner set the Article template on A4 by default, US Letter one setting away (#264, option A), amending #124 in that point. No normative text changes now; Zemp Lite 0.4.1 builds it.

## 30 November 2026 — zeff_open_decisions.md, entry #253, how a column and a list print

The owner decided the open half of #253: a column, and a list of plain values, print across the line as R prints a vector, with the position of each line's first value in brackets, up to 100 values before the count; a list of frames, results or records keeps one item to a line. A function `to_row()` was weighed and not proposed. Placed at 0.12.0, where section 3.8 of the Language Reference is rewritten. No normative text changes now.

## 30 November 2026 — zeff_open_decisions.md, new entry #265

The owner decided that `describe` shows five examples of each variable: the first five distinct values that are not missing, in the order they first appear, fewer when there are fewer and `…` when there are more, in a column headed `examples` (#265, the first of four proposals, without repeats). Placed at 0.12.0 with #253. No normative text changes now.

## 30 November 2026 — zeff_open_decisions.md, entry #257 amended, the view after ⌘↵

The owner decided that after ⌘↵ the view shows the result of the statement run: it scrolls just enough when the result fits, puts the statement near the top when the result is taller than the place, does not move when the result is in view, and follows the result rather than the cursor; Run of the whole script does not move it (#257, amended, from a fault seen in Zemp Lite 0.3.1). At Zemp Lite 0.4. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, entry #262 amended, the look of completion

The owner approved a mockup of completion as decided in #262 and asked that it be recorded: what each row shows, the list's foot, what the panel beside the list shows for a function, a binding, a variable and a value, the order after `x.` with nothing typed, the values of a fixed list limited to the carried engine, and the signature help under the line. At Zemp Lite 0.4. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, entry #263 amended, the line at the foot

The owner chose option A of a mockup for the line at the foot: a bar of parts (the console; the run, as one coloured light and one sentence with its number, time, statements and length; its warnings or error as a button that goes to the line; the export; the engine), the same in every place, replacing 0.3.1's separate "in sync", run's line, warnings and storage sentence, and keeping the time of the run that only Script's row showed (#263, amended). At Zemp Lite 0.4. No normative text changes now.

## 1 December 2026 — zemp_specification.md, section 15 (row 0.4); zeff_open_decisions.md, new entry #266

The owner decided the redesign of the Data place (#266): Data shows the values, its column heads holding only the name, the type in words and the missing count, a column's card opened by its head, and **Columns ▾** for the columns shown; Variables is a dictionary after SPSS's Variable View; one card for the chosen variable serves both; and an edit of a variable's name, label, value labels, type or levels in Variables is shown as the statement it writes and written into the script with **Add to script**. The row of Zemp Lite 0.4 names it. Section 2's table of parts, which makes Lite's variable view read-only, section 5's paragraph on the variable view, #114 and #203 are amended in that point when it is built; no other normative text changes now.

## 1 December 2026 — zemp_specification.md, section 15 (rows 0.4 and 0.4.1); zeff_open_decisions.md, new entry #267, entry #264 noted

The owner asked that Zemp Lite's next work be divided between 0.3.2 and 0.4 so that one release can ship before Zeff 0.10.0 (#267, revising #264). Row 0.4 becomes row 0.3.2, on Zeff 0.9.0: the faults of 0.3.1, the editor, the controls and the foot, the polish, the favicon, ⇧⌘E and the notes' dots. Row 0.4.1 becomes row 0.4, opening on Zeff 0.9.0 when 0.3.2 is released with the Data place of #266, working with no network and Paper's second stage, and carrying Zeff 0.10.0 once it is tagged for the methods, the page "Coming from R or Stata" and the front page's regression. A correction of the plan's numbers and division, not of behaviour.

## 1 December 2026 — zeff_open_decisions.md, new entries #268 to #272

Writing a quantile regression in Zeff itself, before the built-in `quantile_reg` of 1.11, raised five suggestions, which the owner asked to have recorded: a constructor that makes a result from a project function's estimates (#268); a private helper in `functions/` needing only its summary line (#269); the variables of a formula inside a project function, with a clearer Z0101 (#270); `bootstrap` of a function that gives several numbers (#271); and comparing coefficients at 1.15 (#272). All open, with recommendations. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, new entries #273 to #282

Eight more functions written in Zeff 0.9.0, each from another domain and each matched against R, raised one fault and nine suggestions, which the owner asked to have recorded: a block whose value begins with a minus sign (#273, with the silent `Nothing` a fault to fix at once); formulas built inside a project function (#274); `iterate` of fixed length (#275); the words reserved for later use (#276); W0101 for `n` (#277); a frame from a list of records (#278); shuffling in `sample` (#279); a single time series (#280); `len` of variables and `data[v]` (#281); and variables through `args:` (#282). All open, with recommendations. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, new entries #283 to #287

Eight more functions written in Zeff 0.9.0 from other domains, each matched against R or theory, raised five suggestions, which the owner asked to have recorded: `digamma` and `trigamma` in `core` before it freezes (#283); the engine's notes from the steps inside a project function kept in the run record (#284); a list added as a column (#285); `cross` of two frames (#286); and a running minimum and maximum (#287). All open, with recommendations. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, new entries #288 to #290, entry #277 noted

Seven more files of functions written in Zeff 0.9.0, ten methods each matched against R, Zeff's built-ins or theory, raised three suggestions, which the owner asked to have recorded: noncentral t, chi-squared and F distributions (#288); two columns joined end to end with `append` (#289); and W0101 given only where a hidden function is then called, widening #277 (#290). All open, with recommendations. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, new entry #291

Eight of the functions written in Zeff were written again in R, Python and Stata to compare their length: 128 statements in Zeff, 96 in R, 86 in Python and 222 in Stata. The largest cause of Zeff's length, reducers that take only a named variable, is recorded as #291, recommending that a reducer also take an expression over the frame's variables. Open, with a recommendation. No normative text changes now.

## 1 December 2026 — zeff_open_decisions.md, new entries #292 and #293

Asked about R's `y ~ .`, the owner asked that two proposals be recorded: `.` in every model's formula, its expansion shown and the outcome's sources, roles, identifiers and constant columns left out (#292); and a term that takes a formula's controls from a causal graph's adjustment set (#293). Both open, with recommendations. A fault met while trying ranges (a term removed from a range is not removed) is passed to release 0.10.0 as engineering. No normative text changes now.

## 2 December 2026 — zeff_open_decisions.md, new entries #294 to #296

Five more files of functions written in Zeff 0.9.0, ten methods each matched against R, raised three suggestions, which the owner asked to have recorded: values taken out of a matrix result such as a correlation table, with a two-variable correlation as a number (#294); the hyperbolic functions in `core` before it freezes (#295); and a running sum or product from the last row (#296). All open, with recommendations. No normative text changes now.

## 3 December 2026 — zeff_language_reference.md, section 10.2 (a paragraph under the printed `report`); zeff_functions.csv, row 166; zeff_open_decisions.md, new entry #297

At step 25 of release 0.10.0, applying the owner's decision on open decision #188 (27 November 2026, option A). Section 10.2 showed the table of `report` and its legend and did not say what else its footer holds. A paragraph now says that the fits' notes and warnings follow the legend under the numbers of their columns, and that the footer says where a column cannot be read against the one before it, with the three lines of #188 as its examples; that columns which agree add nothing; and that every export carries the lines. Row 166 of the catalogue says the same in its note. What counts as another estimator and as other rows is recorded as open decision #297, option A of each part taken as recommended, the owner's to overturn.

## 3 December 2026 — zeff_open_decisions.md, new entry #298

The owner found that a project's Plots place shows the plots of one script only, the one run last, and approved a mockup that keeps every script's latest run, with arrows on the strip ("Record and pass on"). Entered as #298, decided, to be built at Zemp Lite 0.4. No normative text is changed here: section 7 of the Zemp Specification is amended at the step that builds it.

## 3 December 2026 — zeff_engine_specification.md, section 9.1 (a new paragraph, "References as entries")

At step 26 of release 0.10.0, applying the owner's decision on open decision #135 (option A: the references of the help pages kept as structured entries, one file per package, each page's References part generated from it, an option's references declared beside the help). Section 9.1 said that the References part is written; it now says how: the file of a package and its fields, the three forms of a line under References (a key with its place, the options that rest on the work, a remark), that the line the reader sees is written from the entry in one form, and what the contract refuses. Nothing else of the section changes.

## 3 December 2026 — zeff_open_decisions.md, new entry #299

The Zemp Lite 0.3.2 session found, at its step 6, that the language server offers every function after a dot where the checker has no type for the value at that line, which is the cause of #262's plot methods after `wages.`. Entered at the owner's word as #299, open, due at 0.11.0, with two smaller points of the server's completion. No normative text is changed: section 12 of the Engine Specification is amended at the step that builds it.

## 3 December 2026 — zeff_open_decisions.md, entry #257 amended

The owner found that after ⌘↵ on the last statement of a script the cursor stays inside the statement's closing brackets. #257 had the cursor stay on the last statement; it now goes to a new empty line under it, at Zemp Lite 0.3.2. No normative text is changed: section 5 of the Zemp Specification is amended at the step that builds it.

## 3 December 2026 — zeff_open_decisions.md, new entry #300

The owner asked whether Zemp Lite should have a settings button, saw a mockup, and asked for the top bar's word **Dark**, which reads the same in both themes, to become a switch of a sun and a moon without words ("Record and pass on"). Entered as #300, decided, to be built at Zemp Lite 0.4; it amends #33, point 2, for that one control. No normative text is changed here: section 5 of the Zemp Specification is amended at the step that builds it.

## 3 December 2026 — zeff_language_reference.md, section 11 (the row of the statistical warnings: W1009)

At step 29 of release 0.10.0, applying the owner's decision on open decision #227 (option A). The row of the statistical warnings names a new one: W1009, a slope of `margins` taken by a central difference through a term that jumps at values the rows hold, with the count of such rows. The estimate is still printed. Nothing else of the section changes.

## 3 December 2026 — zeff_open_decisions.md, entry #300 added to

The owner asked what happens to the settings in another session, browser or computer, and that the settings page say so plainly; the page ends with a short paragraph in the manner of a footer. Added to #300 as point 9. No normative text is changed here.

## 3 December 2026 — zeff_language_reference.md, section 3.8 (the row "Result" of the display rules)

At step 30 of release 0.10.0, applying the owner's decision on open decision #212 (option A). The row said that a coefficient of a `report` table that would print as zeros is written to two significant digits; it now says so of every table of estimates (a fit's own, `ci`, `margins`, a test's estimate and `report`), with the standard error and the limits of the interval at the same decimals, the exponent below one in a million, and the decimal points of a column kept one under another.

## 3 December 2026 — zeff_open_decisions.md, entry #232 added to, and new entry #301

From Zemp Lite 0.3.2, step 13. The keyboard's outline was gone through on every screen; four places that show no mark are added to #232 as P11 to P14, at Zemp Lite 0.4, as the owner chose. The sample paper's figure lost the band of its fitted line when drawn with see-through points; the owner chose to keep it so and to give `scatter` an option `alpha:`, entered as #301, decided, at Zeff 0.11.0. No normative text is changed here: section 7.6 of the Language Reference names the option when it is built.

## 3 December 2026 — zeff_open_decisions.md, entry #257 amended again, and new entry #302

The owner asked that after ⌘↵ the view follow the cursor, and for a key that brings back earlier commands as in bash. #257's view now always keeps the cursor's new line in sight, a tall result shown from its end, at Zemp Lite 0.3.2. #302, decided, gives the console line a searchable history on ⌃R and in ⌘K, at Zemp Lite 0.4. No normative text is changed: section 5 of the Zemp Specification is amended at the steps that build them.

## 3 December 2026 — zeff_open_decisions.md, new entry #303

The owner asked for a bar over a paper's source in Zemp Lite, saw a mockup, and said to record it. Entered as #303, decided, at Zemp Lite 0.4 with Paper's second stage; its **Insert ▾** amends, for Paper alone, the rule that no control of Zemp Lite writes for the user. No normative text is changed here: section 5 of the Zemp Specification is amended at the step that builds it.

## 3 December 2026 — zeff_open_decisions.md, new entry #304

The owner asked how Zemp Lite is used on a classroom laptop that several students share, saw a mockup, and said to record it. Entered as #304, decided, at Zemp Lite 0.4. No normative text is changed here: section 5 of the Zemp Specification is amended at the step that builds it.

## 3 December 2026 — zeff_engine_specification.md, section 2.1 (the row of `zeff help`)

At step 32 of release 0.10.0, applying the owner's decisions on open decisions #215 (24 November 2026, option A, the engine's part) and #216, part 1 (27 November 2026, option A). The row now says that `zeff help package <name>` lists a package whose name is also a function's and that the function's page says so; that a name two functions share is answered with a chooser; and that one of them is asked for as `zeff help <name> of a frame`, its page titled by what it is called on.

## 3 December 2026 — zeff_open_decisions.md, new entry #305

The owner asked whether Zeff can detect variable types, saw a mockup of suggested kinds for a plain CSV, and said to record it. Entered as #305, decided: the Variables view at Zemp Lite 0.4 and a new engine function, `suggest_kinds`, at Zeff 0.11.0. No normative text or catalogue row is changed here: both are added at the steps that build them.

## 3 December 2026 — zeff_open_decisions.md, new entries #306 and #307

From the owner's reading of the `female` line in Zemp Lite's Data place, entered at his word "Record both as recommended": #306, decided, the shares of a variable of two values or with value labels in the Data place, at Zemp Lite 0.4; #307, open with its recommendation, the minimum and maximum of a whole-number variable printed as whole numbers in `summary()`'s table, due at Zeff 0.11.0. No normative text is changed here.

## 3 December 2026 — zeff_functions.csv, row 624 (`residual_plot`), and zeff_open_decisions.md, new entry #308

At step 34 of release 0.10.0, applying the owner's decision on open decision #218 (27 November 2026, option A, the first move). The row's usage gains `type: response | pearson | deviance | working`, which the decision and the row's own note name and the usage had left out, and its status becomes `implemented`. Five statistical definitions the decision is silent on (the kind of residual in each panel of a `glm`, the band of the Q–Q plot, rows that share a fitted probability, weights in the binned form, a fit by `ivreg`) are entered as #308, each taken as recommended and the owner's to overturn. No count changes: the row was counted in 0.10.0 when it was brought forward.

## 3 December 2026 — zeff_functions.csv, row 630 (`influence_plot`), and zeff_open_decisions.md, new entry #309

At step 35 of release 0.10.0, applying the owner's decision on open decision #218 (27 November 2026, option A, the first move). The row's status becomes `implemented` and its note says where the function lives for a `glm` fit, which the note had left to this step: in `regress` for both kinds of fit, since it calls nothing of `glm`. Three statistical definitions the decision is silent on (the residual drawn for a `glm`, the rows named, a row under frequency weights) are entered as #309, each taken as recommended and the owner's to overturn. No count changes.

## 3 December 2026 — zeff_functions.csv, rows 228 and 623 (`coef_plot`); zeff_language_reference.md, section 7.6 (the row "Result plots"); zeff_open_decisions.md, new entry #310

At step 36 of release 0.10.0, applying the owner's decisions on open decisions #189 (27 November 2026, option A) and #218 (the third move). Row 228's usage gains `terms:`, `labels:` and `exponentiate:`, and its description the form `coef_plot([fits])`; row 623, the later extension, loses `terms:`, which came with the form of several fits, and keeps `standardize:` and `level:`. The row "Result plots" of section 7.6 names `coef_plot([fits])` and the two diagnostic plots of steps 34 and 35, which the owner's decisions brought to this release. Three questions #189 leaves open (how `terms:` is written, intervals at different levels, what the fits are called) are entered as #310, each taken as recommended. No count changes.

## 3 December 2026 — zeff_functions.csv, row 515 (`curve`), and zeff_open_decisions.md, new entry #311

At step 37 of release 0.10.0, applying the owner's decision on open decision #218 (27 November 2026, option A, the second move). The row's usage gains the word `pr` of `type:`, and its description the interval of the area under the ROC curve and the precision–recall curve with the average precision. Three statistical definitions the decision is silent on (the one number of the precision–recall curve, the form of the interval, weights) are entered as #311, each taken as recommended and the owner's to overturn. No count changes.

## 3 December 2026 — zeff_functions.csv, row 702 (`calibration`), and zeff_open_decisions.md, new entry #312

At step 38 of release 0.10.0, applying the owner's decision on open decision #218 (27 November 2026, option A, the second move). The row's status becomes `implemented`. Three statistical definitions the decision is silent on (how the groups are made, fitted probabilities that tie, weights) are entered as #312, each taken as recommended and the owner's to overturn. No count changes: the row was added and counted on 27 November.

## 3 December 2026 — zeff_functions.csv, row 165 (`export`)

At step 39 of release 0.10.0, applying the owner's decision on open decision #219 (27 November 2026, option A). The row's description and note say that `export` writes a record of named values as a `.typ` file of Typst definitions. Its usage is unchanged: the record is what `x` may now be. No count changes.


## 3 December 2026 — zeff_open_decisions.md, new entry #313

From the owner's question on how Zemp Lite could be better on larger screens, phones left out, entered at his word "Record and pass on after release of 0.12.0": #313, decided, five ways the size of the screen is put to use (two places side by side on a monitor, presentation mode, panes that give way on a small laptop, touch on a tablet, a place in its own window), each with a Classic switch in a new Screen group of Settings and Adaptive by default, built after Zeff 0.12.0 for Zemp Lite 1.0. No normative text is changed here.


## 3 December 2026 — zeff_open_decisions.md, new entry #314

Raised at step 42d of release 0.10.0 and entered in the register in that step's commit; logged here one step late. #314, open: a plot parted by a variable with very many values (`facet(by: wage)`) is drawn as asked, thousands of panels, slowly. Recommended, a refusal above 200 panels with the remedy named; not taken, since no step of 0.10.0 depends on it; due 0.11.0. No normative text is changed here.


## 3 December 2026 — zeff_engine_specification.md, section 9.1, "The contract of 0.8.0"

At step 43a of release 0.10.0. The paragraph said in the present tense that the pages written before 0.8.0 are revised through three releases and that the build holds an unrevised page to the contract as it stood through a list kept with the registry, naming the file. The last page was revised at step 42e, and the list and its check were removed at step 43a, so the paragraph now says so in the past tense and ends: "from 0.10.0 the build holds every page to the contract in full." The file is no longer named, since it no longer exists. The contract itself is unchanged.


## 4 December 2026 — zeff_open_decisions.md, new entry #315

Raised at step 44a of release 0.10.0, where the index of methods of #211 (stage 2) is first built: #315, three things the owner's decision on the mockup leaves open (how the index is asked for on the command line; the parts of a method's page; where what 0.10.0 added is listed), each taken as recommended under the standing instruction and his to overturn. No normative text is changed here: the index is built from the entry of #211, and the paragraph the Engine Specification owes it is written when the index is complete.

## 4 December 2026 — zeff_open_decisions.md, new entry #316

Raised at step 44g of release 0.10.0, where the pages of the language of #211 (item 8) are first written: #316, three things the entry leaves open (how the pages are asked for on the command line; the parts of a page; which words of the language open one), each taken as recommended under the standing instruction and the owner's to overturn. No normative text is changed here: the paragraph the Engine Specification owes the index and these pages is written when the index is closed, at step 44h.

## 4 December 2026 — zeff_engine_specification.md, section 9.1: the index of methods and the pages of the language

A paragraph added at the end of section 9.1, at step 44h of release 0.10.0, where the index is closed. It states what the owner decided in #211 (stage 2, the index of methods and the form of a method's page, on his mockup of 23 November 2026; item 8, the pages of the language) and what #315 and #316 took as recommended and left his to overturn (the forms of `zeff help methods`, `zeff help method <name>`, `zeff help language`, `zeff help language <name>` and `zeff help <word>`; the parts of each kind of page), with the three rules the tests hold: every example prints what its page says, every function and option named is the registry's, and every implemented function is reached from a method or a page of the language. Reason: section 9.1 said where a function's help is read and was silent on the two kinds of page the engine now holds beside it; the entry of #315 promised the paragraph for the step that closes the index.

## 4 December 2026 — zeff_open_decisions.md, new entry #317

Raised at step 46a4 of release 0.10.0: #317, when the loss of digits of the incomplete beta function at a parameter above 100,000 is closed, a known issue since 0.3.0 that the validation of this release measured against values at 70 digits. Recommended A, the large-parameter expansions at 0.11.0, with the limit stated in the validation record and in the known issues until then; taken as recommended under the standing instruction and the owner's to overturn. No normative text is changed.

## 4 December 2026 — zeff_open_decisions.md, new entry #318

Raised at step 46h of release 0.10.0, by the edge-case dataset of extreme weights: #318, frequency weights that stand for very many rows, which the rank tests write out one by one and Fisher's test of a 2 × 2 table walks through table by table. Recommended A, a stated bound at 0.10.0 (ten million rows; a million tables) and the rank tests computed from the counts at 0.11.0; taken as recommended under the standing instruction and the owner's to overturn. No normative text is changed.

## 4 December 2026 — zeff_open_decisions.md, new entry #319

Raised by the owner from samples of release 0.10.0: #319, a standard error that is not zero printed as zeros in `report`, `(0.000)`, which decisions #171 and #212 do not reach. Recommended A, the rule carried to the standard error and the limits of an interval, at 0.11.0; left open for the owner. No normative text is changed.

## 4 December 2026 — zeff_open_decisions.md, new entry #320

From the owner's request for a plan of Zemp Studio ("Zemp Studio Plan"), entered at his word "Yes, keep it": #320, Studio's start kept at the review at the close of Zeff 1.5 (#125), the plan kept outside the repositories, and five questions for that review: (a) and (b) already #125's; (c) the free and paid line inside Studio; (d) Studio web's address beside Lite's own; (e) how Studio's first public release is numbered. The row and the entry of #125 note the confirmation. No normative text is changed here.

## 4 December 2026 — zeff_open_decisions.md, new entry #321

Raised while the code of the owner's mockups of Zemp Studio was run on 0.10.0-dev: #321, an index inside a formula, `productivity ~ xs[1]` with `xs` made by `vars()`, stops the engine with an internal error (Z9001), where outside a formula the same index is refused with Z0221. An S2 bug of the testing handbook; recommended A, the same refusal when the script is checked, with a help line, at 0.10.0 as a step before the pre-release routine; left open for the owner. No normative text is changed.

## 4 December 2026 — zeff_open_decisions.md, new entry #322, and #320 noted

From the owner's list of roles for the mockups of Zemp Studio: #322, a location role and the spatial methods it would serve, which the catalogue has so far only for drawing maps (1.15). Recommended A, no location role before the release of the `spatial` package and from then a role of the data holding one `Geometry` column; left open for the owner, deadline 1.15. The row and the entry of #320 note the mockups of the same day: Inline preferred, the roles drawn as roles of the data and roles of a question, and the names drawn at the owner's word. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, new entry #323, and #320 and #321 noted

From the owner's choice of sets for Zemp Studio ("Yes, go ahead"): #323, a set of variables named in a script inside a formula and in `instruments:`. Section 6 of the Language Reference says such a binding stands for its variables; the table of section 3.7 and the engine of 0.10.0-dev refuse it (Z0101). Recommended A, section 6 right and the table corrected, built at 0.11.0 with #274; left open for the owner, deadline 0.11.0. The row and the entry of #320 note the design taken the same day: roles as one fixed list, sets as lines of the script. #321's note on the same gap points to #323. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, new entries #324 to #340

From two reviews of 0.10.0-dev (to step 46) against R 4.6.0, one on the shipped datasets and one on the owner's datasets folder, entered at his word ("Yes, record them"). The new entries are:

- #324: two S1 bugs, recommended for 0.10.0 before the pre-release routine:
  - the far-tail quantiles of the gamma and the exponential, wrong in the eighth digit against the 1e-12 of section 13 of the Engine Specification;
  - `correlation` of values near 1e-301, given as `NA`.
- #325: six wrong labels and notes.
- #326: seven faults in `import`'s messages and notes.
- #327: an empty column name read as `v1`.
- #328: separation in `glm`.
- #329: the rule of W0213.
- #330: `running` in a panel.
- #331: the base level of a text category.
- #332: a labelled 0/1 variable in a type-3 ANOVA.
- #333: `glm`'s log-likelihood under sampling weights.
- #334: seven printed layouts. Among them is the six significant digits of section 3.8, which says "as R and Stata print", although R 4.6.0 prints seven.
- #335: tables and figures out of Zeff.
- #336: joining text columns row by row.
- #337: seven smaller gaps.
- #338: two checker faults, and six messages and help pages.
- #339: speed and memory on large files.
- #340: canonical correlation.

All are open, and a status paragraph of the register lists them. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, new entries #341 to #344

Raised while writing a note for the owner on user-defined functions, entered at his word ("Yes, record them"), each checked on 0.9.0 and on 0.10.0-dev:

- #341: an optional `Var?` parameter cannot be tested inside a project function, though section 5.3 says it is `NA` when absent.
- #342: all eight words reserved for later use carry the help line written for `while`.
- #343: `%` in a function's body is reported as a wrong result type instead of Z0315.
- #344: how a body tests a word parameter. The specification is silent; the engines compare with text, and a misspelt word gives a wrong branch without a message.

Each is open and due at 0.11.0. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, new entries #345 to #348

Raised while writing a chapter on user-defined functions for the owner (kept outside the repository), entered at his word ("Yes, record them"), each case run on 0.9.0 and on 0.10.0-dev:

- #345: `Column<Category>` cannot be written in a signature, though `type_of` prints it.
- #346: `Range`, a type of section 4, is built as `List<Int>` and is unknown in a signature; a long range is held in memory item by item.
- #347: an Int given for a `Float` parameter or result stays an Int inside a project function, against the conversion rule of section 3.7.
- #348: five uses of a type in a signature that the specification does not describe: a word list as a result, a type name as a value, `List` and `Column` alone, a function as a result, and `Failed`.

Each is open and due at 0.11.0. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, entry #339 amended

The owner asked why `fread` reads large files so much faster than Zeff. Measured again on the two files of the reviews and read from the reader's code, the causes were put to him, and at his word ("Yes, add them") they are added to #339: a text of its own for every value before the columns are built, each number parsed twice, the columns built one at a time over every row, types guessed from the first 1,000 rows, and checks that `fread` does not make; threads explain less than half of the gap. The recommendation and the deadline are unchanged. No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, #324 corrected and decided; parts of #325, #326, #335 and #338 brought to 0.10.0

Asked whether a step of 0.10.0 should fix the mistakes the reviews against R confirmed, the owner said "Yes, add the step". Steps 48a and 48b are added to `docs/releases/0.10.0.md`, and the register records it:

- #324: decided A for the correlation of values near 1e-301. Its other item, the quantiles of the gamma and the exponential at p = 1e-300, is withdrawn: Zeff's values are right to 4e-14, and the error of 1.6e-8 came from R's `read.csv` reading Zeff's file, which turns `1.4285714285714286e-300` into 1.4285714052281634e-300. The entry's title and summary row say so.
- #325: every item brought forward to step 48b.
- #326: the first item (the data row named with the file's line beside it) brought forward to step 48b; the rest open for 0.11.0.
- #335: the second item (`report`'s notes in LaTeX) brought forward to step 48b; the rest open.
- #338: items 1 and 2 to step 48a, items 3 to 7 to step 48b; item 8, the ties of `round`, open and the owner's.
- The status paragraph of the group says so.

No normative text is changed.

## 5 December 2026 — zeff_open_decisions.md, #320, #322 and #323 noted

At the owner's word ("Now I am dropping idea of roles/sets/questions/ data etc. I am dropping other designs. Start afresh with inline design."), Zemp Studio's roles, sets, questions and Data page are dropped with the other four designs, and the Inline dialogs are drawn afresh as fourteen boxes, kept outside the repositories. The row and the entry of #320 say so. #322 and #323 note that the Studio design that raised them is gone; both stay open, #322 for the `spatial` package at 1.15 and #323 for the disagreement between section 6 and section 3.7, at 0.11.0. No normative text is changed.

## 7 December 2026 — zeff_open_decisions.md, new entry #349

At the owner's word ("add one more theme and that would be dafault for zemp. It will have two versions the capability to toggle automatically for (light and dark versions. anme it properly"), #349 records a fourth theme of figures, `screen`, in a light and a dark form (`theme(screen, mode: light | dark = light)`), which Zemp's plot viewer uses for every plot whose script names no theme, following the application's light or dark switch without a new run; `export` keeps the theme the script names, `journal` by default. The name, the look and the releases were taken on the recommendation: one engine step of Zeff 0.11.0, and Zemp Lite 0.5. The row of #142 notes that its `mode:` comes earlier for `screen`.

No normative text is changed: section 7.6 of the Language Reference and section 7 of the Zemp Specification are amended when the theme is built.

## 7 December 2026 — zeff_open_decisions.md, #349 sharpened and new entry #350

At the owner's word ("Want it more shaper and also interactive like plotly"), #349's look is sharpened (laid out at its size in whole pixels, the frame's lines on pixels, darker type and outlines; its colours updated), and #350 records an interactive plot viewer for Zemp: the values under the pointer, zoom, pan, groups hidden and shown from the legend, and saving the figure as shown with its statement, all view state, built on the engine's scene rather than on Plotly. Taken on the recommendation: an engine step of Zeff 0.11.0 (layout within limits and without groups, a mark's values in the scene) and the viewer in Zemp Lite 0.5.

No normative text is changed: section 7 of the Zemp Specification is amended when it is built.

## 7 December 2026 — zeff_open_decisions.md, #350 extended to diagrams

At the owner's word ("add dag and sem"), #350 gains a point 8: the causal graph and the path diagram answer the pointer as the other figures do. In the causal graph, the card of a variable or an arrow and dragging as #121 already has it, at 0.11.0; the paths from exposure to outcome listed with their state and a variable held fixed as a trial, with `g.plot(highlight: open_paths)` at 1.9. In the path diagram, the card of each estimate, a switch between standardized and raw estimates, and an effect the model defines picked out, with `fit.path_plot()` at 1.12. Taken on the recommendation; no release gains work it did not already have a row for.

No normative text is changed.

## 8 December 2026 — zeff_open_decisions.md, new entry #351

At the owner's word ("Yes, record them"), #351 records eighteen gaps found by mapping his tiered list of R's data-wrangling functions against Zeff: variables chosen by pattern or type, a text column split into columns, the order, lumping and dropping of a category's levels, the first rows of each group, more ranks, runs and group numbers, conditions across columns, renaming by a rule, text and date helpers, a "Table 1", empty columns and files compared, a folder of files, filling when widening, subtotals, three-way tables, a list's helpers and fuzzy matching. Recommended B: five at 0.12.0, seven more there if it has room, a "Table 1" as an entry of its own, the rest after 1.0. Open, the owner's, deadline the opening of 0.12.0.

No normative text is changed.

## 8 December 2026 — zeff_open_decisions.md, #351 decided

At the owner's word ("Go with B"), #351 is decided: W1 to W4 and W17 (variables chosen by pattern or type, a text column split into columns, the order, lumping and dropping of a category's levels, the first rows of each group, a list's helpers) at 0.12.0; W5 to W10 and W14 at 0.12.0 if its checklist has room, their words otherwise fixed before 1.0 and built at 1.1 or 1.2; W11, a "Table 1", to be raised as an entry of its own before 0.12.0 opens; W12, W13, W15, W16 and W18 after 1.0. The words as proposed; W3's rule for unused levels left to the owner at the step that builds it.

No normative text is changed: the catalogue is amended at the opening of 0.12.0.

## 8 December 2026 — zeff_open_decisions.md, new entry #352

Under #351 (W11), #352 records the "Table 1" of an applied paper as a question of its own, its layout drawn on the shipped `wages` data in `~/dev/handbook/zeff-table-one/table-one-mockup.html` with every figure checked against R. Eight questions, A recommended on each: `layout: wide` of `summary`; mean (SD) with `median:` naming exceptions; one row for a variable of two values; a "Missing" row of counts; "Total" last; `compare: p_value | smd` only when asked; one decimal; each group's N under its heading. Open, the owner's, deadline the opening of 0.12.0.

No normative text is changed.

## 8 December 2026 — zeff_open_decisions.md, #352 decided

At the owner's word ("A on all eight"), #352 is decided as recommended: a "Table 1" is `summary(vars, by:, layout: wide)`, with mean (SD) and `median:` for exceptions, one row for a variable of two values, a "Missing" row of counts, "Total" last, `compare: p_value | smd` only when asked, one decimal, and each group's N under its heading; built at 0.12.0 if its checklist has room, otherwise at 1.1.

No normative text is changed: the catalogue, section 6 of the Language Reference and the help page of `summary` are amended when it is built.

## 8 December 2026 — zeff_open_decisions.md, #353 new and decided

A new entry, #353, records a plan for preparing data for a model and measuring its predictions, after the owner asked which functions of R's `recipes`, `yardstick` and related packages Zeff lacks and ruled that the recipe design was too close to R ("Rename. Also dont use "step_""). Every preparation function stands alone and, inside a `features { }` block, learns its cross-row numbers on the training rows only; `normalize` is min–max, `make_normal` transforms towards a bell shape; new measures for `confusion`, `curve`, `fit_measures` and `score` are placed by release. At the owner's word ("Yes, record it") it is decided as recommended, A on all five questions, with the standalone functions and the reserved word `features` at 0.12.0 and the block at 1.14.

No normative text is changed: section 7.5 of the Language Reference and the catalogue's rows 337, 439 to 449 and 455 are amended at the steps that build each piece.

## 8 December 2026 — zeff_open_decisions.md, #354 new and decided

A new entry, #354, records a plan for a machine-learning pipeline, compared with tidymodels, mlr3, scikit-learn, caret, H2O and Spark and revised after a written review the owner brought: nesting, search by halving, intervals on metrics that follow the split's roles, `compare` by the corrected resampled t, recalibration, conformal prediction with a calibration role, a `protected:` role for fairness, the run-time leakage warnings W1107 and W1108 with a stated list of what the checker cannot see, a versioned `.zeffmodel` file, and speed targets on pinned benchmarks. At the owner's word ("Yes, record it") it is decided as recommended, A on all eight questions; 1.14 is narrowed, its rarer learners, Bayesian search and Cox boosting moving to 1.27, and the file format comes forward to 1.4. The determinism contract of section 8.3 is unchanged.

No normative text is changed: the rows 1.4, 1.14 and 1.27 of section 14, section 7.5 of the Language Reference and the catalogue's rows of `learn` are amended when the checklists of 1.4 and 1.14 are written.

## 8 December 2026 — zeff_open_decisions.md, #355 new and decided

A new entry, #355, records four methods found by comparing the plan of #354 with tidymodels, mlr3, scikit-learn, H2O and Spark: the interval from nested cross-validation (`compare(method: nested)`, `ci: nested`) at 1.14; a cutoff chosen by cost or by a metric in `curve` at 0.13.0 and inside `learn` at 1.14; racing as `search: race` at 1.27; a Bayesian comparison of models as `compare(method: bayes, margin:)` at 1.27. At the owner's word ("Yes, record them") all four are decided as recommended.

No normative text is changed: the catalogue's rows of `compare`, `curve`, `tune` and `learn` and section 7.5 of the Language Reference are amended at the steps that build them.

## 8 December 2026 — zeff_open_decisions.md, #356 new and decided

A new entry, #356, records `lineage()`, asked for by the owner as "a function which will print the workflow of any method like tidymodels workflow": on any result or frame it prints the path from the data file to the result, with each step's row counts, the rows dropped for missing values by variable, every option marked given or default, the warnings and what used the result; `plot()` draws it as a flow diagram and `as: sentences` writes a methods paragraph. At the owner's word ("Yes, record it") it is decided as recommended, A on all six questions, to be built at 0.13.0 in the result interface.

No normative text is changed: the catalogue, section 8.1 of the Engine and Project Specification and the testing handbook's definition of done are amended at the step that builds it.

## 9 December 2026 — zeff_open_decisions.md, #357 new and decided; #163 settled

A new entry, #357, records the owner's plan of releases: #252's four releases before 1.0 stand, with data import (the SPSS, SAS, R and HTML readers, SPSS in `save`, `unnest`) at 0.12.0 and basic time series (`moving_average`, `rolling`, `growth_rate`, `index_number`, `arima`, `ets`, `forecast`, `acf_plot`), the thread pool and the wild cluster bootstrap (`se: bootstrap, type: wild`) at 0.13.0; after 1.0, #113's twenty-nine releases become fifteen, mapped theme by theme, and 2.0 with packages (#123) follows 1.15. Decided at the owner's word ("Yes, record it"). #163 is marked settled: its last open parts, the wild cluster bootstrap and the staggered `did`, are placed by #357.

No normative text is changed: section 14 of the Engine and Project Specification, the catalogue's release column, the help line of W1002 and section 15 of the Zemp Specification are amended at the opening of 0.12.0 with #252's corrections.

## 9 December 2026 — zeff_open_decisions.md, #358 new and decided

A new entry, #358, records the releases 2.1 to 2.15 after 2.0: data sources, language and scale first, then spatial, networks, text, Bayesian estimation, measurement, causal methods, finance and macro, prediction and decisions, operations management, simulation studies, documents, and 2.15 as a long-term-support release; spatial, text and networks as first-party packages; a second edition, opt-in, with the language release if its syntax needs one. Decided at the owner's word ("Yes, record it"), A on all five questions.

No normative text is changed: section 14 of the Engine and Project Specification gains its table of 2.x releases, and its support policy the long-term-support rule, when 2.0 is planned.

## 9 December 2026 — zeff_open_decisions.md, #359 new and decided

A new entry, #359, records a direction for the releases 3.0 to 3.15: 3.0 removes the deprecations 2.15 collects and makes the latest edition the default; 3.1 to 3.14 take many machines, arriving data, deployment, privacy, official statistics, trials, online experiments, text, images and audio as measurements, earth observation, simulated social systems, results with error bounds, languages, teaching and collaboration; 3.15 is a long-term-support release. Decided at the owner's word ("Yes, record it"), A on all five questions, as a direction reviewed when 2.0 and 3.0 are planned.

No normative text is changed: section 14 gains a table of 3.x releases when 3.0 is planned.

## 9 December 2026 — zeff_open_decisions.md, #360 new and decided

A new entry, #360, names the functions of the R package `zeff` that #152 and #162 place at the bridges release: `zeff_run`, `zeff_eval`, `zeff_estimates`, `zeff_measures`, `zeff_lineage` and `zeff_verify`, with `print`, `tidy` and `glance` methods on Zeff results, and frames returned as plain data frames. Decided at the owner's word ("Yes, record it"), A on all three questions.

No normative text is changed: section 2.1 of the Engine and Project Specification is amended at the step of 0.15.0 that builds the package.

## 9 December 2026 — zeff_open_decisions.md, #361 new and decided

A new entry, #361, places Zemp Lite's releases up to Zeff 1.0: 0.4 on Zeff 0.10.0 as one release, the owner having asked to merge the 0.4 and 0.4.1 first drawn; the 0.5 desktop beta on 0.11.0; 0.6, 0.7 and 0.8 on Zeff 0.12.0, 0.13.0 and 0.14.0; a 0.9 release candidate on 0.15.0; Lite 1.0 with Zeff 1.0.0. Larger screens (#313) come at 0.6 rather than 1.0. Decided at the owner's word ("Yes, record it").

No normative text is changed: section 15 of the Zemp Specification gains its rows at the opening of Zemp Lite 0.4.

## 9 December 2026 — zeff_open_decisions.md, #357 amended

The owner confirmed that Zemp Studio's review stays at the close of Zeff 1.5 in #357's numbering ("Keep it at 1.5"), told that the boxes opened by `function(?)` and `?xx` come with Studio's first stages after that review. A sentence is added to #357; nothing else changes.

## 9 December 2026 — zeff_open_decisions.md, #349 and #361 amended; docs/releases/0.10.0.md

At the owner's word ("Yes, swap them"), the theme `screen` of #349 is brought from Zeff 0.11.0 into 0.10.0 as step 48c, so that Zemp Lite 0.4, which carries 0.10.0, shows it as the viewer's default; in exchange step 48b (the wrong labels, notes, messages and help lines of #325, #326, #335 and #338) moves to 0.11.0, ticked in 0.10.0's checklist with a note that nothing was built. #349 and #361 carry the change. Section 7.6 of the Language Reference and the catalogue's row of `theme` are amended at step 48c.

## 9 December 2026 — zeff_open_decisions.md, #349 and #361 amended again; docs/releases/0.10.0.md

At the owner's word ("Yes, keep both"), step 48b stays in Zeff 0.10.0 beside step 48c, the theme `screen`; the exchange recorded earlier the same day is undone and nothing moves to 0.11.0. 48b is unticked in 0.10.0's checklist; #349 and #361 say so.

## 10 December 2026 — zeff_language_reference.md, section 9 (the row of Z0803); zeff_functions.csv, the row of `export`; zeff_open_decisions.md, new entry #362

At step 48a of release 0.10.0, corrections of errors found while coding. The row of Z0803 named a variable too large for a test and an outcome too small against its regressors; it now also names what the code is given for from this step: a fit whose residuals cannot be squared, and a variable too small to square given to `t_test`, `anova`, `variance_test` or `reliability`, with `variance_test` and `reliability` added to the tests that refuse a variable too large, and says that Pearson's correlation, `skewness` and `kurtosis` are computed on such values scaled. The catalogue's usage of `export` listed `size:` and `notes:` for every kind of value, where they belong to the export of a plot alone (open decision #338, item 2); it now reads `x.export(path) or p.export(path, size: ..., notes: Bool = false)`. #362 is raised: what the functions beside `correlation` do with values too small to square, found when #324 was mended; recommended A, a figure with no unit computed and a result in the data's unit refused, taken as recommended under the standing instruction and the owner's to overturn.

## 10 December 2026 — zeff_language_reference.md, section 4.1 (the row Models) and section 11 (the printed example of Z0606); zeff_open_decisions.md, #325 and #335 noted

At step 48b of release 0.10.0, which applies the owner's decisions of 5 December 2026 on #325, #326, #335 and #338. The row Models of section 4.1 said that `Inf` in a model variable is an error listing the rows (Z0223); it now names beside it the variable of a test that squares its values (`t_test`, `anova`, `variance_test`, `reliability`, Pearson's `correlation`), which give the same error from this step (#325, item 5). The printed example of Z0606 in section 11 named "row 14,207", which was the line of the file; it now reads "data row 14,206 (line 14,207)" in its first line and "data row 14,206" under the call, as the reader prints it (#326, item 1). The rows of Z0606 and Z0607 elsewhere say "naming the row" and stand. Under #325 and #335 a note of what the step did and what it left: the table of `.ci()` of a test still names the level asked for, and the notes of `report` are rewritten for LaTeX only.

## 10 December 2026 — zeff_language_reference.md, section 7.6 (the row Guides and theme); zeff_functions.csv, the row of `theme`; zeff_open_decisions.md, new entry #363 and #349 noted

At step 48c1 of release 0.10.0, which applies the owner's decision of 7 December 2026 (#349), brought into 0.10.0 on 9 December. The row Guides and theme of section 7.6 named three themes, `theme(journal | minimal | slide)`, and one look; it now names the fourth, `screen`, its option `mode: light | dark`, and `base_size:`, which the function has had since 0.7.0, and says that the dark form is `screen`'s alone until the themes of print have theirs (#142). The catalogue's row of `theme` (483) gains `screen` and `mode: light | dark = light` in its usage and a clause in its description. A new entry, #363, records where the gridlines and the baseline of `screen` stand, which #349's words left wider than its drawing: taken as recommended (A, the drawing's own rule) under the standing instruction, the owner's to overturn. #349 carries a note of what step 48c1 builds and what is left to 48c2.

## 10 December 2026 — zeff_open_decisions.md, new entries #364 and #365, and #349 and #363 noted

At step 48c2 of release 0.10.0, which builds the marks and the sharpness of the theme `screen` (#349, point 3 and "Sharp"). No normative text of the two volumes changes: section 7.6 and the catalogue's row of `theme` say of `screen` what they said after step 48c1. A new entry, #364, records the rule written for each mark and for the sharpness, which #349 leaves to the building ("the widths in points are set when the theme is built, against the drawing"): taken as recommended (A, the drawing's marks on the marks Zeff has, and only where the script says nothing) under the standing instruction, the owner's to overturn. It also lists what the drawing has and the engine does not draw (round ends and joins of lines, caps on whiskers, the drawing's sizes of points), and leaves with the owner whether a `screen` figure should be exported as a PNG at another resolution than 300 dots to the inch. A second new entry, #365, records how a diagram is drawn in `screen` (the ground, the inks and the type alone) and holds for 0.11.0 the question whether it should take more. #363 carries an amendment: where the coordinates are flipped the baseline is drawn under bars and a tinted density alone, as the coefficient plot of the approved drawing has none. #349 carries a note that the step is built.

## 10 December 2026 — zeff_open_decisions.md, #366 new and decided; #361, #23 and #38 amended

A new entry, #366, moves Zemp Lite's desktop beta from 0.5 on Zeff 0.11.0 to 0.8 on Zeff 0.14.0, at the owner's word ("Now I want to move zemp 0.5 desktop in later version", then "Yes, record it"). Lite 0.5 becomes a web release with the interactive viewer, the new formats in the import preview, past runs and Help from the engine; `zeff app`, the offline bundle and the decision on code signing and setup files move with the desktop from Zeff 0.11.0 to 0.14.0. #361 carries a note; the deadlines of #23 and #38 become 0.14.0.

No normative text is changed: row 0.11.0 of section 14 of the Engine Specification is amended at the opening of 0.11.0, and section 15 of the Zemp Specification at the opening of Zemp Lite 0.4.

## 10 December 2026 — zeff_open_decisions.md, new entry #367

At the owner's word ("Yes, note it for 0.11"), a new entry records that the "Coming from R or Stata" tables of the help leave out add-ons in wide use, `reghdfe` above all, which `reg`'s table replaces with `areg` (one effect only). Recommended A, taken under the standing instruction: `reg`'s table gains `reghdfe`, and every table is swept for the add-ons the entry lists, at 0.11.0. No normative text is changed.

## 10 December 2026 — zeff_open_decisions.md, #368 new and decided; #161, #361 and #366 amended

At the owner's word ("Yes, record it"), after asking whether the playground is really important, a new entry, #368, replaces the browser playground of #161 with a page of the article's examples, each opened as a project in Zemp Lite's web app; the translation page made from the help stays, and the check against the article's output is `zeff verify` on the replication package. #161, #361 and #366 carry notes.

No normative text is changed: row 0.12.0 of section 14 loses the playground when #357's rows are written at the opening of 0.12.0.

## 10 December 2026 — zeff_open_decisions.md, #369 new

At step 49b2a of release 0.10.0 (the samples read by eye), a new entry lists thirteen wordings and layouts that the readers of the eleven samples questioned, none of them a wrong figure: the `AIC` row and two footers of `report`, the bare word "ties", the Anderson–Rubin line, the note of absorbed terms, the minus sign of a LaTeX table, a code tested as a number by `implied_independencies`, the line a message cites, the heading of `summary(by:)`, the rows of the `regression` sample, spelling, and a median in CSV. Recommended A, taken under the standing instruction: each at 0.11.0. No normative text is changed.

## 10 December 2026 — zeff_open_decisions.md, #370 new and decided; #116, #152, #357 and #360 amended

At the owner's word ("Yes, record them"), after a review of everything planned from 0.11.0 to 1.0 for features that duplicate another or serve few users, a new entry, #370, drops five (the optional registration of #116, `zeff dataset fetch`, Scoop, the HTML-table reader, and `save` to OpenDocument, JSON and fixed-width) and moves four (the extension interfaces and package manifest to 2.0, the reader of R's files and the GitHub Action to after 1.0, the Python wheel to 1.1). #116, #152, #357 and #360 carry notes.

No normative text is changed: section 2.1 and row 0.11.0 of section 14 are amended at the opening of 0.11.0, the row of the bridges and row 1.0.0 at the opening of 0.12.0.

## 10 December 2026 — zeff_open_decisions.md, #371 new and decided; #141, #354, #355, #357, #358, #359 and #370 amended

At the owner's word ("Yes, record them"), after a review of the releases after 1.0, a new entry, #371: spatial, network and text models out of 1.15, where they were planned a second time; `render` and `zeff render` brought to 1.1 from 2.14; GPU kernels dropped from 2.3, against the determinism contract; R's files placed at 1.1; machine learning narrowed to what empirical and causal work uses; `fetch` moved to 2.1, saving what it gets into the project; operations research gathered at 2.12. The entries it amends carry notes.

No normative text is changed: section 14 is amended release by release when each checklist is written.

## 10 December 2026 — zeff_open_decisions.md, #372 new and decided

At the owner's word ("Yes, record it"), a new entry, #372: `what_next()`, `x.what_next()` and `zeff next`, which give the next steps of an analysis from the project's facts by written rules, never reading a p-value; rules kept in a What next section of every help page and made part of the definition of done; the engine and sixty functions at 0.13.0, every function by 0.15.0, the card in Zemp Lite 0.7; the run-record fields it reads fixed at 0.11.0.

No normative text is changed: the catalogue, the help contract, the testing handbook and section 14 are amended at the opening of 0.13.0.

## 10 December 2026 — zeff_open_decisions.md, #373 new and decided; #357 amended

At the owner's word ("Yes, record it"), a new entry, #373: `study()`, the design declared once, setting the default standard errors and warning of controls measured after assignment, with the survey design of 1.17 folded into it (0.14.0); `m.coef(term)` an estimate that carries its uncertainty through arithmetic and across fits, and `interpret()`, results in words whose causal wording comes only from the study or the graph (0.15.0); three further ideas planned after 1.0. #357's row carries a note.

No normative text is changed: the catalogue, the help contract, the testing handbook and section 14 are amended at the openings of 0.14.0 and 0.15.0.

## 10 December 2026 — zeff_open_decisions.md, #374 and #375 new

Two entries from the pre-release routine of 0.10.0 (step 49a3, docs/decisions.md). #374 gathers twenty-six small wordings and behaviours, none a wrong figure, that the building of the validation record (steps 46c to 46h) and the reading of the untested places noticed and left; recommended A, each at 0.11.0 with #369. #375: a fit that is essentially perfect prints measures of influence, a log-likelihood and information criteria that are rounding, under a note that speaks of the standard errors alone; recommended A, `NA` in each with the note naming them, at 0.11.0, and a known issue until then. Both are taken as recommended under the standing instruction and are the owner's to overturn.

No normative text is changed.

## 10 December 2026 — zeff_engine_specification.md, section 8.2: the count by language

The sentence of totals said that 270 of the 284 functions of 1.0 are written in Rust and 14 in Zeff. The catalogue has 271 and 13 since step 10 of release 0.10.0, when `reliability`, planned in Zeff, was written in Rust (its row's layer was changed then; the sentence was not). Corrected to 271 and 13 at step 49c, when the catalogue was counted against the section: the 32 rows of the table and every other total agree with it (284 in 1.0: 74, 187, 16 and 7 by tier; 392 on the roadmap; 676 in all).

## 10 December 2026 — zeff_open_decisions.md, #321 taken as recommended and built

#321 (an index inside a formula stopped the engine with an internal error; an S2 bug with release 0.10.0 as its deadline) was open and in no step of the release's checklist. Taken as recommended (A) under the owner's standing instruction and built at step 49d of 0.10.0; its row and its section say what was built and what the other places showed. No normative text changes: section 7.1 of the Language Reference has no form for an index inside a formula, and the engine now says so when the script is checked.

## 10 December 2026 — zeff_open_decisions.md, #376 new and decided; #137 revised

At the owner's word ("record them and also I want automatic indentation (not entire formatting)"), a new entry, #376: the layout `zeff fmt` writes, reviewed against the formatters of nine modern languages and redesigned in ten rules. The formatter decides every break, with three signals the author can give; continued arguments go one to a line, four spaces in, with a comma after the last, never lined up under a bracket; lists of plain items are filled; a chain of three methods or more goes one to a line. Zemp's editor indents each line as one types and formats the whole script only when asked, never on save. Rulings 1, 5, 8 and 9 of #137 are overturned; #137's row and section carry a note.

No normative text is changed: section 3.5 of the Language Reference, the sample script and the passages that quote it, and the editor's table in section 12 of the Engine and Project Specification are amended at the opening of 0.11.0.

## 10 December 2026 — zeff_open_decisions.md, #377 new and decided

At the owner's word ("yes record it. but also note there is a run button at the very right. So there should not be any clash"), a new entry, #377: errors and warnings on the line in Zemp Lite's editor. A line with an error turns faint red, with a dot by its number and **Show error** in the notes column; the link opens the engine's message and help under the line, with the sure fix and the error's page as links, and reads **Fold** while it is open; warnings the same in amber; the line goes quiet while it is edited; the run key keeps its place and is not shown on a red line; nothing opens by itself. The fix link brings forward, for misspelt names and words alone, part of the quick fixes of 1.1. For Zemp Lite 0.4.

No normative text is changed: the Zemp Specification's editor rows are amended at the opening of Zemp Lite 0.4.

## 10 December 2026 — zeff_open_decisions.md, #378 to #381 new and decided

At the owner's word ("yes record them, but to be implemented later after 1.0"), four new entries from a comparison of Zemp with modern IDEs: #378, any number clicked shows where it came from; #379, what changed since the last run; #380, the sample flow in the notes; #381, the assumptions ledger. All four for Zemp after 1.0, placed when its releases after 1.0 are planned.

No normative text is changed: the Zemp Specification's sections 5 and 15 are amended when those releases are planned.

## 10 December 2026 — zeff_open_decisions.md, #382 new and decided; #356, #372, #373 and #381 amended

At the owner's word ("researchers first, but students matter too", then "Yes, record them"), a new entry, #382: `health_check()` for the script and for one result, at 0.15.0 in a small form, with the full assumptions of each method after 1.0; no `assumptions()` of its own; `sample_flow` folded into `lineage()`; one help section, Checks and next steps; `what_next()` smaller at 0.13.0. The index rows of #356, #372, #373 and #381 note the amendments.

No normative text is changed: the help contract, the catalogue and section 14 are amended at the openings of 0.13.0 and 0.15.0.


## 11 December 2026 — zeff_open_decisions.md, #383 new and decided; #175, #184, #185 and #186 amended

At the owner's word ("Do zeff really need debugging/traceback tools", then "yes, defer 184 and 185 to after 1.0"), a new entry, #383: the debugging tools rated against what researchers and students need. #184 (searching the passes of a block) and #185 (opening a call or a pass by replay) move from before 1.0 to after it, with #186 (the console line inside a replayed pass or call), which rests on #185; their engine items of #175 (C24, C25, C27 and the change of each field from the pass before, part of C23) leave 0.11.0. Kept before 1.0: the message on the line, the traceback through the script's own functions (built), and **Run to here** with the loop inspector of #76, whose fields of each pass stay at 0.11.0. Breakpoints and stepping stay rejected.

No normative text is changed: the Zemp Specification's list for the margin editor before Zemp Lite 1.0 (section 5) is amended when Zemp Lite 0.5 is planned, and the checklist of 0.11.0 is written without the deferred items.

## 11 December 2026 — zeff_open_decisions.md, #384 new and decided

At the owner's word ("Is it possible that zemp will load essentials only and later once entered silently load non essential part (like help pages)", then "Yes, record it"), a new entry, #384: Zemp Lite loads what a start needs first and the rest quietly afterwards. At Zemp Lite 0.4 the Paper module and its fonts are fetched in the background once the app is idle, unless the browser asks to save data. At Zeff 0.11.0 with Zemp Lite 0.5 the browser build of the engine leaves the full help pages and the sample datasets out of its file, as files of the same build checked by digest and fetched after the start; the messages, one lines, usages and names stay in the first load. Measured on the 0.3.2 build: about 0.5 MB of the engine's 3.07 MB.

No normative text is changed: section 2.1 of the Engine and Project Specification and section 15 of the Zemp Specification are amended at the openings of Zemp Lite 0.4 and Zeff 0.11.0.

## 11 December 2026 — zeff_language_reference.md, section 7.3 (`exclusion_check`) and the table of codes (W0512); zeff_open_decisions.md, #385 new

An error found while coding (release 0.10.0, step 49a2c). The row of `iv.exclusion_check` gave three conditions and left out the selection of the data, though the same section says of `selected` that it is "treated as conditioned in every criterion" and of `g.instruments` that a variable is listed "when it would pass `exclusion_check`": `instruments` lists nothing for a graph whose data are selected on a descendant of the exposure or of the outcome, and the check passed its instrument. The row now adds "and the data are not selected on a descendant of the exposure or of the outcome, which the selection holds fixed as a regressor would and for which `instruments` lists nothing". The row of W0512 adds the fourth reason: "or the data are selected on a descendant of the instrumented regressor or of the outcome". A new entry, #385, records the fault, the rule and how the result is printed (a fifth line of the table for a graph with `selected` variables), built as recommended and the owner's to overturn.

## 12 December 2026 — zeff_risk_register.md, the review at 0.10.0; zeff_open_decisions.md, the status at the close of release 0.10.0

The risk register gains its review at 0.10.0: no rating is changed; the likelihood of R4 (the engine as a browser loads it grew by 441 kB in one release) and that of R12 (155 entries of the register in sixteen days, and a plan that reaches three major versions beyond the code) are put to the owner, each with a recommendation of Medium. The open-decisions register gains its status at the close: what was built as decided, what was taken as recommended and is his to overturn, and what is open with its release. No normative text changed.

## 12 December 2026 — zeff_risk_register.md, the likelihood of R4 and of R12 raised to Medium

On the owner's word ("Yes, both"), given to the two ratings the review at 0.10.0 put to him: the summary table shows the likelihood of R4 (browser build limits) and that of R12 (the specification grows faster than the code) as Medium where each was Low, and a dated paragraph after the review gives the figures behind each. Neither early warning was seen. No normative text changed.

## 12 December 2026 — zeff_open_decisions.md, #386 new and decided

At the owner's word ("record decision 1 option A and decision 2 option A. Don't need to make any changes in "Plans", only applicable to zeff and zemp"), a new entry, #386: a house style for what users read in Zeff and Zemp. At Zeff 0.11.0 a printed result's heading takes a colon after its name and commas between its facts in place of the raised dot, a diagnostic page's title a colon in place of the long dash, and messages and help pages lose their semicolon chains, second colons, sentences over 40 words and four private words. In Zemp Lite and on the website the pill labels, small capitals above headings and coloured side bars go. No figure changes. Plans, checklists and the working records are left as they are. #146 and #221 are amended in those three points of look.

No normative text is changed now: the examples of printed headings in the Language Reference and in section 5 of the Zemp Specification are amended at the step of 0.11.0 that changes the printing.

## 13 December 2026 — zeff_open_decisions.md, #387 new and decided

At the owner's word ("Revisit the Help place and revamp the place design…", then "A with C's column" and "Yes, record it"), a new entry, #387: Zemp Lite's Help place redesigned at Zemp Lite 0.5. A page is one readable column with "On this page" at the right; the front of Help is a search field and plain lists; search opens as results with kinds and a preview. Beside the script, F1 opens a column that follows the cursor, shows an error on the cursor's line first, marks the options of the reader's own call and opens the whole page, which keeps the line it came from. It settles the Home and search left open by #223; the order of a page's parts stays open there. The button that writes a fix rests on #377.

No normative text is changed now: the Zemp Specification's description of Help is amended when Zemp Lite 0.5 is planned.

## 13 December 2026 — zeff_open_decisions.md, status, summary rows and entries #31, #151, #155 and #230

Shown the questions of the opening of release 0.11.0, the owner answered the five that ask something of him alone with "Postpone to later releases if possible". The register records it with his words: a status paragraph, the four summary rows and a dated paragraph in each of the entries #31, #151 and #155 (#230 has its row alone). The licence (#151) and the GitHub organisation (#31) move from 0.11.0 to the opening of 0.15.0; the article's case study (#155) from 0.11.0 to the opening of 0.15.0; the reader test (#230) from 0.11.0 to 0.14.0. The fifth question, the installs of R packages, is no entry of the register.

No normative text of the two volumes, the catalogue or the testing handbook is changed: item 4 of the handbook's section 2.4 stands as written (the freeze, #40), as at the first move of #230, and the notes of each release that does not run the test say so. The plan of releases is as it was.

## 13 December 2026 — zeff_open_decisions.md, status, summary rows and entries of seventeen decisions moved from 0.11.0

With his "go" for release 0.11.0 the owner asked: "check if anything can be postponed as number of steps is still above 60". Fourteen steps of the checklist were moved, and the register records it with his words: a status paragraph, the summary rows, and a dated paragraph in each entry that has one. To 0.12.0: #82, #268, #291, #294, #299, items 4 to 7 of #334, the open items of #335, #336, #337, #369 and #374. To 0.13.0: #283, #292, #295, the rank tests from the counts of #318, #328 and #333. In each the option is as recommended and only the release changes.

No normative text of the two volumes, the catalogue or the testing handbook is changed. Section 14 and the release column of the catalogue are brought to the register's plan when 0.12.0 is opened.

## 13 December 2026 — zeff_engine_specification.md, sections 2.1, 8.5, 12 and 14; zeff_language_reference.md, sections 3.5 and 6.1; zeff_testing.md, section 1

The amendments that four decisions of the owner place at the opening of release 0.11.0 (step 2), each the application of a decision and none a new design.

- **#366** (the desktop apps moved to 0.14.0). Engine Specification, section 14, row 0.11.0: `zeff app` and the offline bundle leave the row, and its last column reads "Replication packages". Testing handbook, the row on installation: `zeff app install` is tried on clean machines from 0.14.0, not from 0.11.0.
- **#370** (nine planned features dropped or moved). Engine Specification, section 2.1: the row of `zeff dataset fetch` is removed from the commands; Scoop is removed from the channels; the GitHub Action moves to the row of what comes after 1.0. Section 8.5, the row on size: the offline bundle, not `zeff dataset fetch`, serves a machine without network. Section 14, row 0.11.0: `zeff dataset fetch` leaves the row, and `save` writes CSV, Parquet, Arrow, Stata and Excel. Language Reference, section 6.1, Saving: JSON records leave the list of what `save` writes, and a sentence says that OpenDocument, JSON and fixed-width files are read and not written. Row 1.0.0 of section 14 and the releases of the readers in the table of section 6.1 are amended when 0.12.0 is opened, as #370 says.
- **#376** (the formatter's ten rules). Language Reference, section 3.5: the opening sentence says that Zemp indents as one types and formats only when asked; the rows on chains and on arguments are rewritten; rows on line breaks, lists, formulas and alignment are added. Engine Specification, section 12, the row Formatting of the editor's table: indentation as one types, formatting on request, never on save. The formatter follows at step 4 and the scripts are formatted again at step 5, where the change of spacing in the quoted passages is logged.
- **#384** (help pages and sample datasets out of the browser's engine file). Engine Specification, section 2.1, the row WebAssembly of the targets: what the engine's file for the browser holds, and that the full help pages and the sample datasets are files of the same build, checked against the engine's digest. Built at step 13.

## 13 December 2026 — zeff_open_decisions.md, the answers of the opening of 0.11.0; #388 and #389 new and decided

The owner's "go, as recommended" to the questions of `docs/releases/0.11.0.md` is recorded: a status paragraph; a clause in the summary rows of the entries it settles (#84, #229, #231, #338 and the entries taken as recommended and built at 0.11.0); a dated paragraph in #84, #160, #229, #231 and #338. Two entries are new and decided the same day: #388, a help page given as data, for Zemp Lite's Help (step 38), and #389, the printed table of `sample_flow` at 0.13.0 with `lineage()`, revising #160. No normative text is changed by them now.

## 13 December 2026 — zeff_samples.zeff formatted again; zeff_language_reference.md, section 3.5; zeff_open_decisions.md, #376

At step 4 of release 0.11.0, where the formatter takes the ten rules of open decision #376.

- *The sample script* (`zeff_samples.zeff`) is formatted again, as #376 said it would be: a change of spacing and of line breaks alone, with a comma after the last argument where the arguments stand one to a line. Thirteen passages are laid out afresh; no name, value or argument changes, and the script parses to the tree it had. Two comments that stood after a closing bracket, `// "Gross Wage" becomes gross_wage` and `// delta-method SEs`, are moved inside their calls, to the argument each speaks of, as the review's example 7 shows the first. The code quoted in the comments of the previews (from 1.19, 1.11, 1.4 and 1.14) is set in the same layout by hand. The passages of sections 3 and 6 that quote the script follow at step 5.
- *Section 3.5, four rows.* Line breaks: the brace of a block, of a `case`, of a model and of a graph is an opening bracket for the first signal, and a block of one statement that the author did not open stays on its line. Chains: the three-method rule is for the chain that is the value of a statement, and one method on a name keeps to the line of the name with its arguments broken. Arguments: a mapping, a record and the parameters of a function are laid out in the same way, and a last argument that opens a block stays beside the bracket. Lists: what counts as a plain item, and that a list of plain items is on one line wherever it fits. Each corrects a row that said less than the formatter must decide, or, for one method on a name, that disagreed with the example the owner read.
- *The register, #376.* Nine points found while building (A to I), each taken on the recommendation under the owner's standing instruction and his to overturn, with a clause in the summary row.

## 13 December 2026 — zeff_language_reference.md, sections 3, 4, 5, 6, 7 and 10; zeff_engine_specification.md, section 8: the code formatted again

At step 5 of release 0.11.0, as open decision #376 asks ("every script of the repository is formatted again with the new rules"). Every code block of the two volumes that is Zeff is now written as `zeff fmt` writes it: eleven blocks of the Language Reference and three of the Engine and Project Specification, a change of spacing and of line breaks alone, with a comma after the last argument where the arguments stand one to a line. No name, value or argument changes; each block parses to the tree it had. The example of section 3.5, the script before `zeff fmt`, stays as it is typed; the block after it was already the formatter's.

Two blocks were given a line break by hand before they were formatted, which the rules let an author do. In section 10.1 a line break after `.add(` keeps that call one argument to a line, as the same call stands in the sample script; without it rule G of #376 would set the first three arguments beside the bracket and the `case` after them. In section 8 of the Engine and Project Specification, the comment of the `fetch` example now stands after `records: "1"`, the argument it speaks of, as point H of #376 has the sample script's comments moved.

## 13 December 2026 — zeff_open_decisions.md, #390 new and decided

At the owner's word ("default data view freezes column 1. User can set choose columns to freeze. plan", then "Yes, as recommended"), a new entry, #390: in Zemp Lite's Data grid the row numbers and the first column stay frozen by default, a panel frame's unit and time columns in its place; the user freezes or unfreezes any column from its head's right-click menu, a pin in **Columns ▾** or ⌘K. Frozen columns gather at the left in the frame's order, take at most half the grid's width, and are view state kept for each frame and project, never written to the script. At Zemp Lite 0.4, a step after step 10. It amends #75.

No normative text is changed now: the Data viewer's "frozen first column" in section 5 of the Zemp Specification is amended at the step that builds it.

## 13 December 2026 — zeff_open_decisions.md, #376: point J

At step 6 of release 0.11.0, where the language server indents as one types (rule 10 of #376). A point the rule does not settle, J, is added to the entry with a clause in its summary row, taken on the recommendation under the owner's standing instruction and his to overturn: after a statement written over several lines ends, a new line starts where the statements of its block start, not under the line above; a dot typed at its start puts it under the chain. No normative text is changed: section 12 of the Engine and Project Specification says only that each line is indented as it is typed.

## 14 December 2026 — zeff_language_reference.md, sections 3.8 and 10.2; zemp_specification.md, section 5; zeff_help_examples.md: the headings of printed results

At step 7 of release 0.11.0, which applies point 1 of open decision #386 (decided by the owner on 12 December 2026): the heading of a printed result takes a colon after its name and commas between its facts. The entry named these examples to be amended at the step that changes the printing. No rule of the language is changed, and no figure.

- Language Reference, section 3.8, the row for `Column<T>`: `Column<Float> · 5 values` becomes `Column<Float>: 5 values`.
- Language Reference, section 10.2, the four printed examples: `wages: 18,412 rows × 13 variables, panel worker × year`; `summary: by female`; `reg: lwage ~ educ + exper + exper2 + female, fe: industry + year` with its last line `R² within 0.262, R² overall 0.301`; `t_test: Welch two-sample, lwage by female`.
- Zemp Specification, section 5, the notes of the margin editor: `wages Frame: 15,571 × 13` and `m3 RegFit: N 15,366`. The words "edited · not run yet" of the same section are Zemp's own screen text, and wait for the step of Zemp Lite that takes its screens.
- The help examples (`zeff_help_examples.md`): the seven printed headings in the pages of `t_test`, `dist.normal` and `tabulate`. The head lines of those pages keep their raised dots until the step that takes the help headings.

## 14 December 2026 — zeff_open_decisions.md, #386: the forms found while building

At the same step. The rule of point 1 is two marks, and the engine prints some sixty kinds of heading. Eight forms the rule does not settle (A to H: a distribution's parameters, a failed value, the instruments under an `ivreg` fit, a fit on one line, the note of a file saved, a plot without a frame's name, the key of a causal diagram, and the headings that keep a second colon) are added to the entry under "Found while building", taken on the recommendation under the owner's standing instruction and his to overturn. No normative text beyond the examples above is changed.

## 14 December 2026 — zeff_help_examples.md: the head lines of the help pages

At step 9a of release 0.11.0, which applies point 1 of open decision #386 (decided by the owner on 12 December 2026) to the help headings. The head lines of the eight example pages take a colon after the name and commas between the facts at the right: `reg: Linear regression by least squares, with fixed effects` and `regress, tier 2, since 0.4.0, 1.0, closed form`. The right edge of each line is kept where it was. No rule of the help contract is changed: the head line holds the same facts in the same order.

## 14 December 2026 — zeff_open_decisions.md, #386: the form of a message of two sentences

At step 9b of release 0.11.0. Point 1 asks for two sentences in place of clauses joined by a semicolon, and messages are written in small letters with no full stop at the end. Four forms (I to L: a full stop and a capital between the sentences, commas between facts, a joining word where a full stop would leave a fragment, and "since" or a new sentence for a colon that stood for "because") are added to the entry as found while building, taken as recommended under the owner's standing instruction.

## 14 December 2026 — zeff_language_reference.md, section 3.6; zeff_help_examples.md, the page of `attempt`: two messages

At the same step, which rewords the messages of the language under point 1 of #386. No rule is changed, and no figure.

- Language Reference, the printed example of Z0102: `no variable `Wage` in `wages`. Names are case-sensitive`, where a semicolon joined the two clauses.
- The help examples, the page of `attempt`: Z0220 reads `a failed value cannot be used as an argument. It failed with Z0801 at line 1: …`. The words after the last colon are those of `reg`, which step 9e rewords.

## 14 December 2026 — zeff_help_examples.md, the pages of `where`, `merge` and `tabulate`; zeff_language_reference.md, the example of Z0606: messages of the `data` package

At step 9c of release 0.11.0, which rewords the messages of `core`, `data`, `text` and `time` under point 1 of open decision #386, by forms I to L of the entry. No rule is changed, and no figure.

- The note of `where` on rows whose condition was NA: `… was NA. `wages.where(is_missing(exper))` lists them`.
- The two notes of `merge`: the counts are joined by commas, `18,201 rows matched, 0 left rows unmatched, 3 right rows unmatched`.
- Z0401 of `tabulate`: `… need two variables. One variable's table always shows the percentage of all rows`.
- Z0606, the label under the call: `column `hours` read as Float from the first 1,000 rows, and data row 14,206 holds "varies"`.

## 14 December 2026 — zeff_language_reference.md, sections 7.2, 7.3 and 11; zeff_help_examples.md, the page of `attempt`: messages of the models and graphs

At step 9e of release 0.11.0, which rewords the last messages under point 1 of open decision #386. No rule is changed, and no figure.

- Section 7.2, the note of a regressor absorbed by the fixed effects: the option is written as code, "absorbed by `fe: firm`". A message that names `fe:` as typed would otherwise hold a second colon.
- Section 7.3, the help of W0510: "adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect".
- Section 11, the example of Z0803: "estimates diverge. Maximum likelihood does not exist".
- The help examples, the page of `attempt`: the failure a failed value holds is a sentence of its own, "It failed with Z0801 at line 1. No row remains to fit the model: the frame has no rows".

## 14 December 2026 — zeff_open_decisions.md, #391 new

At the owner's word ("Add the estimates columns as an open decision"), a new open entry, #391. `estimates()` of a `margins` result with `at:` keeps the held values only inside the text of `term`, so the adjusted predictions cannot be plotted or read elsewhere without taking that text apart. It offers three options: columns named as the held variables (recommended), the same columns prefixed `at_`, or no change. Deadline 0.13.0, before `prediction_plot`. No normative text is changed.

## 14 December 2026 — zeff_open_decisions.md, #391 decided

At the owner's word ("A, as recommended"), #391 is decided for option A. When `at:` is given, `estimates()` of a `margins` result gains a column for each held variable, named as the variable (with the prefix `at_` only on a clash with the nine standard columns) and keeping its type and labels. It is built at 0.13.0, before `prediction_plot`. No normative text is changed now: the pages of `estimates` and `margins` gain the columns at the step that builds them, and that change is logged then.

## 14 December 2026 — zeff_open_decisions.md, #392 new and decided; summary rows of #391 and #392

At the owner's word ("In zemp lite 0.5 add: I dont want following buttons inside examples in Help places: Run, Reset, Copy to script, Try in the console"), a new entry, #392, decided. From Zemp Lite 0.5 no example in Help has those four buttons, in the Help place or in the column beside the script. An example shows its code, selectable, with its output and plots beneath. It revises #211, item 11, and the button #245 added. The summary table gains the rows of #391, left out when that entry was added, and of #392. No normative text is changed.

## 14 December 2026 — zeff_open_decisions.md, #393 and #394 new and decided

At the owner's word ("Rename delete open move create etc files and folders inside project", then "I want to do it from script using functions. also list, tree etc.", then "record"), two new entries, both decided. #393: six functions for files and folders from a script (`files` with `layout: list | tree`, `exists`, `move`, `copy`, `remove`, `make_folder`), changes allowed only where #231 lets a script write and never to a file a run has read, each change in the run record; at Zeff 0.12.0. #394: Zemp Lite's Project pane gains a right-click menu, **Open**, more kinds of new file, dragging, keys, several rows at once, Undo and **Recently deleted**, and the lines of scripts changed with a renamed file; at Zemp Lite 0.5, extending #208. No normative text is changed.

## 14 December 2026 — zeff_samples.zeff, comments in the house style (#386, release 0.11.0, step 10g)

Four comments of the sample script are reworded in the house style that open decision #386 sets for what users read: three semicolons become full stops (on the lines of `use functions::robustness`, of `engage.reliability` and of `.bars(position: dodge)`), and the second colon of the comment on bootstrap SEs from 1.1 becomes "the engine release of threads, bootstrap, lazy chains". No statement changes, and nothing it states about a release changes. Reason: the style check reads the script's comments as a front page, and from step 10g it refuses any place left in them.

## 14 December 2026 — zeff_open_decisions.md, #395 to #400 new and decided

At the owner's word ("Any other gaps can you identify", then "Yes, record all six"), six new entries, each decided as recommended. #395: several scripts run in an order listed in `zeff.toml` (Zeff 0.12.0). #396: text files read by `import(path, format: text)` and written by `export` (0.12.0). #397: `a.differences(b)`, the cells, rows and variables where two frames differ (0.12.0). #398: a file downloaded into a declared writable folder, with `fetch` (1.1). #399: **Find in project** with **Replace all** (Zemp Lite 0.6). #400: earlier versions of each file kept for 30 days with **Compare** and **Restore** (Zemp Lite 0.5). No normative text is changed.

## 15 December 2026 — zeff_open_decisions.md, #401 and #402 new and decided

At the owner's word ("Plan a complete yml file with all possible options. can yml file be colored?", then "Yes, record both"), two new entries, decided. #401: the 63 settings of a paper's settings file under #124's nine tabs, with their names, values and defaults, built in four parts from Zemp Lite 0.5. #402: YAML files coloured in Zemp Lite's editor (Zemp Lite 0.5). No normative text changes now; section 8 and section 5 of the Zemp Specification are amended at the building steps, logged.

## 15 December 2026 — zeff_engine_specification.md, section 2; zeff_language_reference.md, sections 3.8 and 11.1: where a script writes and reads (#231, L1 to L3 and L15; release 0.11.0, step 11)

The decision of 13 December 2026 on open decision #231 (option A, with the owner's two choices: `data/` not writable unless declared, and a file of `output/` from an earlier run read with a warning) is applied to the normative text, as the entry says it must be: "section 2's rules 'Writes' and 'Paths from the root' change".

- **Engine Specification, section 2, the rule "Writes".** Was: `save` and `export` write only under the project folder. Now: into `output/` and into a folder the project file names under `writable`, never into `scripts/`, `functions/`, `.zeff/` or `.zemp/`, never beside `zeff.toml`, and never over a file a run has read (Z0718). The example of `zeff.toml` gains the line `writable = ["data/derived"]`.
- **The rule "Paths from the root".** Added: a script reads nothing of `.zeff/` or `.zemp/` (Z0719), and a file read from where scripts write that the run did not write itself is warned about (W0704).
- **The rule "Recorded runs".** Added: the files a run read and the files it wrote, which the two rules above rest on.
- **Language Reference, section 3.8, the row "Paths"**, which now names the three rules, and **section 11.1**, which gains the rows of Z0718, Z0719 and W0704.

One reading of the decision is made here and recorded in `docs/decisions.md`: "a file that a recorded run has read is never overwritten" protects a file that a run found, and not a file that a recorded run wrote. Without that, a script could never again write a file once another script had read it, and L10 of the same entry keeps scripts joined through files. The key `writable`, under `[project]`, and the three codes are the engineering the entry left to this release.

## 15 December 2026 — zeff_engine_specification.md, sections 2 and 2.1; zeff_language_reference.md, sections 3.8 and 11.1: data roots and projects inside projects (#231, L5 to L7, L14 and L17; release 0.11.0, step 12)

The decision of 13 December 2026 on open decision #231 (option A) is applied to the normative text for its loopholes L5 to L7, L14 and L17.

- **Engine Specification, section 2, the example of `zeff.toml`.** Was: `lfs = { path = "D:/surveys/lfs" }`. Now: `lfs = {}`, with a second root `census = { path = "../shared/census" }` that shows a relative folder. One machine's folder no longer stands in the shared project file (L7).
- **The rule "Data roots".** Added: the project names a root and each machine gives its folder under `[roots]` in the user's `config.toml`. An absolute `path` in `zeff.toml` is an error (Z0713). A root is refused (Z0720) when it has no folder on this machine, or when its folder is a whole disk, the home folder, the user's Zeff folder, a folder holding the project, or a folder inside it, wherever its links lead (L5, L6).
- **The rule "Explicit sharing"** and **the row of `zeff new`.** Added: no project is made inside another, and a script neither reads nor writes into a folder below its project that holds its own `zeff.toml` (L17).
- **Section 2.1, the example of `config.toml`**, which gains the table `[roots]`.
- **Language Reference, section 3.8, the row "Paths"**: names are checked for the form of accented letters as for case (L14). **Section 11.1** gains the row of Z0720.

The entry left the names of the keys and the codes to this release. `[roots]` is the entry's own name. One more reading is recorded in `docs/decisions.md`: a machine's folder comes before a relative `path` of the project file, so that a collaborator whose folders lie otherwise needs no change to the shared file.

## 15 December 2026 — zeff_open_decisions.md, #403 new and decided

At the owner's word (five drawings of the Paper place, then "Record nd pass on and also in the help add a page on short keys"), a new entry, decided: Zemp Lite's top bar kept clean in every place; the project's files under Projects ▾ → Files ▸ and in a window opened by ⌘O or a click on the project's name, in place of the Project pane; Paper in two bars with Paper ▾, View ▾ and Insert ▾, no Run button, and problems in a temporary bar; Outline hidden; Settings → Bars; Help's Keyboard shortcuts page made easy to find. Zemp Lite 0.5. It revises #203, #245, #303 and #394. No normative text changes now; section 5 of the Zemp Specification and the design guide are amended at the building steps, logged.

## 15 December 2026 — zeff_language_reference.md, section 11.1: a code for sample data that have not arrived (#384, point 2; release 0.11.0, step 13b)

Open decision #384, point 2, takes the sample datasets out of the engine's file for the browser, and section 2.1 of the Engine and Project Specification has said so since step 2 of this release. The decision words what a help page says before its file has come and is silent on a script that reads a sample dataset before the data have come. A script must be told something, so the table of codes gains a row: Z0721, raised by `dataset(name)` and by a read of the `zeff:` root in a build for the browser until its sample data file has been given. The native engine has the data inside and never raises it. No other text changes.

## 15 December 2026 — zeff_engine_specification.md, section 2; zeff_language_reference.md, section 11.1: `zeff init`, the lock that names its holder, and what `zeff check` says of the folder (#231, L16 to L18; release 0.11.0, step 14)

The decision of 13 December 2026 on open decision #231 (option A) is applied to the normative text for its loopholes L16 and L18, and for the part of L17 that step 12 left: `zeff check` naming a project inside another. Section 2 gains the row of `zeff init [name]`, which the decision names, and of `zeff unlock`, the means by which a lock "is reported and may be cleared". The row "No duplicate opening" says what the lock records and how a lock whose process has ended and one from another machine are treated. The row "Explicit sharing" adds `zeff init` to the refusals, with a project made around another, and `zeff check` naming a nested project. The row of `zeff check` names W0705 and W0706. The table of codes gains Z0722, W0705 and W0706. Two choices go beyond the decision's words, each following from them: `zeff init` refuses the home folder, a folder holding it, a whole disk and the Zeff folder, which L17 names as the folders where one `zeff.toml` would make every folder beneath it one project. And a conflicted copy is recognised only by the names that Dropbox, Nextcloud, ownCloud, Box and Syncthing give, since iCloud and OneDrive add only a number or a machine's name, which cannot be told from a name chosen on purpose.

## 15 December 2026 — zeff_open_decisions.md, #404 new and decided

At the owner's word, after a study of how other editors show suggestions and the usage of a call, and a working mockup ("looks good. keep both and let user choose from setting (default is call's card, footer will be other choice)"), a new entry, decided, for the Script place of Zemp Lite:
- the cursor's line is never covered;
- the list of names opens after one letter and no longer by itself after `(`, `,` or a space, so ↵ after a comma is a new line, and its panel stands to its right;
- while a call is written, the call's card in the notes margin lists every argument as written, default, needed, being written or wrong, and writes an argument or a value at a click;
- a strip across the foot of the script is the other choice in Settings → Editing, and takes the card's place where there is no margin.

Zemp Lite 0.5. It revises #262 on when the list opens and on where the signature help stands. No normative text changes now; the Zemp Specification and the design guide are amended at the building steps, logged.

## 17 December 2026 — zeff_language_reference.md, sections 6.1 and 11.1: how a reader is chosen, and a code for a file no reader reads (#326, item 3; release 0.11.0, step 15)

Section 6.1, "Readers", said that `sniff` recognises a file from its extension and first bytes and did not say which of the two wins, or what becomes of a file whose bytes are of another kind. One passage now says it: `format:`, or else the extension, or else the first bytes where the extension is no format's, and delimited text where the bytes say nothing; a file whose first bytes are of another kind than the reader chosen is refused by what it is. Section 11.1 gains the code of that refusal, Z0612, which is also the code of a format that a later release reads. Reason: open decision #326, item 3, decided that a file that is not text is named by its first bytes and no longer called "not valid UTF-8" (Z0608), and the catalogue of codes had no code for it.

## 17 December 2026 — zeff_open_decisions.md, #51 and #339: built notes for the reader rewrite (release 0.11.0, step 16)

The notes say what was built and what was measured, and change no decision. Entry #51 gains the size of a chunk, the rule that fixes where a chunk ends, and how its sentence on types and `na_values` was met: the types are settled before any chunk is read and each value is parsed once, since #339 asks for one parse, and what depends on the whole column is settled at the join. Entry #339 gains the times and peak memory of the long and the wide file beside those of 0.10.0 and of `fread`, and says that causes 4 and 5 stand.

## 17 December 2026 — zeff_language_reference.md, sections 3.8, 4.1 and 11; zeff_open_decisions.md, #326 and #327: the messages and notes of `import` (#326, items 2 and 4 to 7; #327; release 0.11.0, step 17)

Section 3.8 ("CSV reading") said that an empty header name is an error (Z0605). It now names such a column by its position, as `header: false` does, with a note, as #327 decided, so that the file R's `write.csv` writes with row names is read. The same row gains the two new warnings, W0603 for a file read as one column of spaced values and W0604 for values that hold the replacement character U+FFFD. Section 4.1 ("Import") now says that the default missing codes are counted in a note and that Z0606 names every column with a value that does not fit. The code table of section 11 gains W0603 and W0604. Entries #326 and #327 record what was built.

## 17 December 2026 — zeff_open_decisions.md, #405 new and decided: Arrow files of other tools, and the identity of an opaque value (release 0.11.0, step 18)

Section 6.1 of the Language Reference says an Arrow file is read "whether Zeff or another Arrow tool wrote the file" and does not say what becomes of an Arrow type that is none of Zeff's. Section 4.3 keeps an opaque column through `distinct` "by identity" and does not say what the identity of a list is. Both had to be settled to build step 18, so the register gains #405, decided by the recommended option under the owner's standing rule of 12 November 2026 and announced at the step: each Arrow type is read as the Zeff type that holds the same values, with a note wherever a value changes; a type with no home is refused by name; an opaque value's identity is that of what it holds.

## 17 December 2026 — zeff_language_reference.md, sections 4.3, 6.1 and 11: Arrow files of other tools, the identity of an opaque value, and Z0613 (#405; release 0.11.0, step 18)

Section 6.1 gains the paragraph "Arrow files of other tools" before "Saving": the table of #405, the layouts read (one batch or many, a stream kept in a file, buffers packed with LZ4), what is refused by name (zstd until the ruling of step 19, Feather version 1, and on an Arrow file every option that reads text), and what `save` writes. Section 4.3, rule 2, gains four sentences. They say that identity is that of what a value holds, that `distinct`, `duplicates` and `equal` compare so, that no one value is taken out of an opaque column, and what `append` does with two opaque columns. The rule listed `append` among the row verbs and the engine filled an opaque column with `NA` there, which the opaque edge-case dataset of this step showed. Section 11 gains Z0613, for a column of a type no Zeff type holds, and Z0612 gains a clause for a file of the kind chosen that cannot be read as it stands. The behaviour the text describes is the correction of an omission found while coding, and no earlier script changes its result but one that read `NA` where a value stood.


## 17 December 2026 — zeff_open_decisions.md, #406 new and decided: how Parquet and Arrow files are packed (release 0.11.0, step 19)

Step 19 of the release plan says the compression ruling is taken there. The specification has `save` pack Parquet with zstd at level 3, and the Parquet and Arrow crates reach zstd only through its reference implementation in C, which the engine does not otherwise have and which did not build for the browser at step 13c. The one implementation in Rust unpacks the whole format and packs at a single setting, with which a shipped dataset came out larger than not packed. So the register gains #406 with the sizes measured, decided by the recommended options under the owner's standing rule of 12 November 2026 and announced at the step: no C code, every packing with an implementation in Rust unpacked, and `save` to pack with gzip at level 6.

## 17 December 2026 — zeff_language_reference.md, sections 6.1 and 11; zeff_engine_specification.md, section 8.7: zstd read, Parquet files of other tools, and gzip in the writer (#406; release 0.11.0, step 19)

Language Reference, section 6.1. "Arrow files of other tools" said that an Arrow file packed with zstd is refused, which was to hold until this ruling. It now says that LZ4 and zstd are unpacked, and it gains four sentences on `columns:`, which the table of formats named and nothing described: the names are the file's, the frame has the columns in the order asked, a range runs over the file's order, an unknown name is Z0101, and a panel declaration is kept only when both of its variables are read. A paragraph "Parquet files of other tools" follows it. It says that a Parquet file is read as an Arrow file is, which packings are unpacked and which refused, and where a category's levels come from. The last had to be written down because the format has no type for a category: the levels are the dictionaries of the row groups, joined in order, and a file written without dictionaries has none, which a note says. R reads such a file to the same levels and says nothing. "Saving" named zstd among the writer's fixed settings and now names gzip at level 6. Section 11: Z0612 loses the Arrow file packed with zstd and gains the encrypted Parquet file and the column packed with LZO, and Z0613 covers a Parquet file. Engine and Project Specification, section 8.7: the table of formats and "Parquet writing" name gzip at level 6 in place of zstd at level 3, with the reason. The profile and every other writer setting are untouched, and the writer itself is step 20.

## 17 December 2026 — zeff_language_reference.md, section 11; zeff_engine_specification.md, section 2.1: the readers' file of the browser's build and Z0723 (#384; release 0.11.0, step 19b)

Engine Specification, section 2.1, the WebAssembly row. The row named two files that travel after the engine, the help pages and the sample datasets. It now names the third, which step 19b of the release plan builds: the large readers of `import`, a WebAssembly file of the same build, fetched the first time a file of such a format is put into the project. The row says when the file is refused and what a script that needs it sooner is told. The row is corrected because the engine's file for the browser would otherwise grow by the Parquet reader, which the limit of risk R4 does not allow.

Language Reference, section 11. The table of codes gains Z0723, the code of a script that imports a Parquet file, or an Arrow file packed with zstd, before the readers have arrived. It follows Z0721, the code of sample data that have not arrived. The native engine never raises it.

## 17 December 2026 — zeff_engine_specification.md, section 8.7; zeff_language_reference.md, section 11; zeff_parquet_profile.md, new; zeff_open_decisions.md, #407 and #408: the Zeff Parquet profile as written (#407, #408; release 0.11.0, step 20)

Engine Specification, section 8.7, "The Zeff Parquet profile". Three corrections, each met while the writer was built. First, the category encoding named `zeff.ordered` and `zeff.contrast` and assumed that a file keeps a category's levels, which an Arrow file does and a Parquet file does not: the writer keeps only the levels its rows hold, in the order they are met. The sentence now names `zeff.levels`, the levels in their order in a Parquet file, and says that such a file does not mark the Arrow type as ordered (#408). Second, the sentence names the file key `zeff.columns`, which repeats every column's keys for the tools that show a file's keys and not a field's (#407). Third, the paragraph said a page is published and did not say where. It now names `zeff_parquet_profile.md`, beside the specification.

The profile's page, `docs/spec/zeff_parquet_profile.md`, is new: version 1, published with this step as section 8.7 requires. It gives every key, its form and its place, the types and their extension names, the rule for a category in each format, `zeff.columns`, the writer's fixed settings, and a few lines of R and of Python that read a file. It adds nothing to the specification beyond the exact forms, which the engine's tests hold. Its section 2 was corrected on the same day, after the first run of `pyarrow` in CI: a Parquet file has its own keys in the footer and on the Arrow schema inside the file, since Arrow's readers take them from either place.

Language Reference, section 11. The row of Z0723 said the code is raised when a Parquet file is imported in a browser before the readers have arrived. The writer of Parquet files travels in the same file of the browser's build, so `save` to a Parquet file before it has come raises the same code, and the row now says so.

The register gains #407 and #408, each raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. #407: R's `arrow` gives no way to a field's keys, so no label written as the specification says would reach R, and the keys are repeated in the file's metadata. #408: R read the ordered category of the reference sample from a Parquet file as an ordered factor in the wrong order, so a Parquet file no longer claims an order in its Arrow type and names the levels in its keys. Both are the owner's to overturn, and each entry says what he may change.

## 17 December 2026 — zeff_language_reference.md, section 11; zeff_open_decisions.md, #409: Excel workbooks written (#409; release 0.11.0, step 21)

Language Reference, section 11. The row of Z0723 said that the writer of Parquet files travels in the readers' file of the browser's build. The writer of Excel workbooks travels there too, as the ruling of step 13c placed it, so `save` to a workbook before that file has come raises the same code. The row now names both writers.

The register gains #409, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. A cell of Excel cannot hold every value a frame holds, and the specification said nothing of what the writer does with the rest. The entry records each case and the note that names it, and says what the owner may change.

## 17 December 2026 — zeff_language_reference.md, section 11; zeff_engine_specification.md, section 2.1; zeff_open_decisions.md, #410: Excel and OpenDocument workbooks read (#410; release 0.11.0, step 21b)

Language Reference, section 11, and Engine and Project Specification, section 2.1. The row of Z0723 and the WebAssembly row named the readers that travel in the readers' file of the browser's build: Parquet, and zstd in an Arrow file. The readers of Excel and OpenDocument workbooks travel there too, as the ruling of step 13c placed them, so a workbook imported before that file has come raises the same code. Both rows now name them.

The register gains #410, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. Section 6.1 gives the readers of workbooks their options and says what they keep. The entry records what it leaves open: the type of a column whose cells differ, a time of day, Excel's day 29 February 1900, what `range:` means when it names one cell, the cleaning options a workbook takes, and the workbook the `zeff:` root serves for the examples of `import`.

## 18 December 2026 — zeff_language_reference.md, section 6.1; zeff_open_decisions.md, #411: Stata files written (#411; release 0.11.0, step 22)

Language Reference, section 6.1, "Saving". The paragraph said that `save` writes "Stata `.dta` version 118 with labels", and the catalogue gives `save` an option `version:` whose default is 118, so the paragraph left out what the option is for. It now says that the file is of version 118 unless `version:` names 113, 114, 115, 117 or 119, the versions #411 settles.

The register gains #411, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. A Stata file cannot hold every value and every name a frame holds, and the specification said only that names are shortened and that a missing value is `.`. The entry records the versions written, the type each variable takes, the rules for names, labels, text, dates and periods, each case the note names, and what the owner may change.


## 18 December 2026 — zeff_language_reference.md, section 4.3; zeff_open_decisions.md, #412: Stata files read (#412; release 0.11.0, step 22b)

Language Reference, section 4.3, point 2. The row of `Period` named Stata's `%ty`, `%th`, `%tq`, `%tm` and `%tw` formats as its sources. A Period has the frequencies year, quarter, month, week and day, as the same row says, so it has none for Stata's half-year, `%th`. Its week is the week of ISO 8601, and Stata's `%tw` counts 52 weeks to a year from 1 January, so a `%tw` count read as a Period would name another week in nearly every value. The row now names `%ty`, `%tq` and `%tm`, and a count by `%th` or `%tw` is read as the number it is, with a note (#412).

The register gains #412, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. Section 6.1 gives the reader of Stata files one row. The entry records what the row leaves open: the thirteen versions read, the type each variable takes, value labels on a variable that stays a number, the letters of the missing values, dates, times with and without leap seconds, periods, the encoding of the text before version 118, and what of a file is not read.

## 18 December 2026 — zeff_open_decisions.md, #413: JSON files read (#413; release 0.11.0, step 23)

The register gains #413, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. Section 6.1 gives the reader of JSON files one row, and the entry records what the row leaves open: what holds the records and how `records:` names them, the order of the variables, the type each takes, a variable of values of more than one kind, arrays and objects inside a record, a key given twice, and the strict grammar of RFC 8259. The normative text is unchanged.

## 18 December 2026 — zeff_functions.csv, row 97 (import); zeff_open_decisions.md, #414: fixed-width text read (#414; release 0.11.0, step 23b)

The usage of `import` in the catalogue gave `widths: List` and no `positions:`, while section 6.1 offers fixed-width files `widths:` or `positions:`, with `names:`. The usage now gives `positions: List` after `widths: List`, as the release checklist planned. The type of `names:` was `keep | snake`, while section 6.1 names the fields of a fixed-width file with `names:`; it is now `keep | snake | List<Str>`, a list being taken for fixed-width text alone.

The register gains #414, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. It records what the row of section 6.1 leaves open: which files are read as fixed-width text, widths in characters and the negative width that passes over characters, positions counted from 1, the names, the trimming of each field, and the blank line passed over.

## 18 December 2026 — zeff_language_reference.md, sections 6.1 and 11 (Z0612, Z0704); zeff_functions.csv, row 97 (import); zeff_open_decisions.md, #415: packed files and `file:` (#117, #415; release 0.11.0, step 23c)

Section 6.1 said that a compressed file, a `.gz` or a `.zip` holding one file, is read as its content, and #117, decided on 11 November 2026, amended `import` with `file:` for a zip of several files and left the amendment of section 6 and the catalogue row to this step. The sentence of section 6.1 now says that a packed file is known by its first bytes, that the content of a gzip file is read by the reader its name without `.gz` chooses, that a zip archive of one file is read as that file and of several as the one `file:` names, with an error that lists them without it, that unpacking stops at a fifth of the memory budget, and that a file packed twice is refused. The usage of `import` in the catalogue gains `file: Str` after `format: Str`.

The Z0612 row of section 11 gave a zip archive named `wages.csv` as a file refused by its real kind; such a file is now unpacked, and the row names instead the packed files that cannot be unpacked. The row of the memory budget, Z0704, adds the packed file stopped as it unpacks.

The register gains #415, raised by this step and decided by the recommended option under the owner's standing rule of 12 November 2026. It records what section 6.1 and #117 leave open: unpacking by the first bytes, the reader chosen by the name inside, `file:` by a path or a name, the folders passed over, the limit, and the refusals.


## 18 December 2026 — zeff_functions.csv, row 124 (save): the formats written (#370; release 0.11.0, step 24)

The description of `save` said that it writes JSON. #370, item 5, dropped JSON, OpenDocument and fixed-width from `save`, and section 6.1 already says they are read by `import` and not written. The row now lists CSV, TSV, Parquet, Arrow, Stata and Excel, chosen by the extension or `format:`, and says the three are refused by name.

## 18 December 2026 — zeff_open_decisions.md, #416 new and decided; #61, #271 and #279 given the deadline 0.13.0

At the owner's request, Zeff's functions were audited against R, Stata and SPSS, area by area, every built function run in the engine of 0.11.0 being built. The audit is kept outside the repositories. Shown its five questions, the owner answered "Small ones before 1.0" and took the recommended answer to the other four. A new entry, decided:
- the 25 small routine gaps that no plan held are built before 1.0, at 0.12.0 and 0.13.0, and the 11 larger ones after 1.0 with their families;
- `ci: bootstrap` comes on every function that prints an interval, at 0.13.0, refused where the bootstrap is unsound;
- eleven routine items that #99's question 3, #53 and #104 had placed after 1.0 come to 0.12.0, 0.13.0 and 0.14.0;
- statistical process control is planned after 1.0 as a release of its own;
- weighted quantiles under frequency weights follow R's replicated rows and `type:`.

The deadlines of #61, #271 and #279, which serve the bootstrap of 0.13.0, become 0.13.0 in their summary rows. No normative text changes now; the catalogue rows, the help contract's definition of done and the sections concerned are amended at the building steps, logged.

## 18 December 2026 — zeff_open_decisions.md, #417 new and decided

At the owner's request, Zeff's `reliability` was set beside psych's complete output: `alpha`, `omega`, `reliability`, `splitHalf`, `guttman` and `scoreItems`, all run on the shipped `engagement` survey. Every figure Zeff prints matched psych's to six digits on the same rows. The owner recorded the additions:
- λ6, the median inter-item correlation, the scale score's mean and sd, and the standard error of alpha whatever the interval;
- the item–total correlation with the item included;
- the figures and the item table as data;
- a `missing: pairwise` option, with complete rows still the default;
- McDonald's omega total from a one-factor model.

All of these come at 0.14.0. The split-half figures, the greatest lower bound and the indices of unidimensionality come after 1.0. No normative text changes now; the catalogue row, the help page and the section concerned are amended at the building steps, logged.

## 18 December 2026 — zeff_open_decisions.md, #418 new and decided; #338 item 8 amended

At the owner's request, 241 of Zeff's functions were set beside R's complete output and against Stata's and SPSS's manuals, one function at a time. Wherever Zeff and R give the same figure they agree, and in the twelve places they differ R's figure is the less exact. Eight faults were found in Zeff. The owner decided:
- the 42 routine additions are built where the audit placed them: three faults at 0.11.0, sixteen at 0.12.0, twenty-two at 0.13.0, and EPS export after 1.0;
- `round` keeps deciding ties on the stored value. The record of #338 item 8, which said this is how R 4.6.0 decides them, is corrected, since R and SPSS differ on about one figure in a hundred of that kind; the help page of `round` is corrected at 0.11.0;
- the Kruskal–Wallis effect size is ε² alone;
- the class B and C items wait for the plans after 1.0, except the untrue sentences on help pages, which are fixed at 0.11.0.

No normative text changes now; the catalogue rows, help pages and sections are amended at the building steps, logged.

## 18 December 2026 — zeff_open_decisions.md, #339: built note for the join, the group sums and the stacking script (release 0.11.0, step 26)

The note says what was added to the benchmark suite and what was measured on the 0.10.0 engine, on the engine as it stands and in R, and that these first measurements are the targets of option A. It changes no decision.

## 18 December 2026 — zeff_result_schema.md, new; zeff_engine_specification.md, section 8.3, point 5; README.md: the Zeff result schema, version 1, for the plain kinds (release 0.11.0, step 27)

The page `docs/spec/zeff_result_schema.md` is new: version 1 of the schema section 8.3, point 5, requires, published with the step that builds it. It gives the rule of the schema, the description and its numbers, the types and their members, the tables, a printed table and a distribution. Fits, test results, plots, formulas, graphs and functions are added by steps 27b and 27c, and the page says so. Point 5 now names the page, as section 8.7 names the page of the Parquet profile. No behaviour the specification fixed is changed. The README's table of normative documents gains the two public pages, the profile's among them, which was not listed.

## 18 December 2026 — zeff_result_schema.md, sections 1, 3 and 7 to 10: fits and test results, the state, and the preview (release 0.11.0, step 27b)

The page gains section 7, the public members of a fitted model with its coefficient table, section 8, those of a test result, and section 9, the state: the engine's own files beside a result, which are no part of the schema. Section 3 lists the two types, and the old section 7 is section 10. Section 1 names the state's files and says that until Zeff 1.0 the schema is in preview with the language, as the edition is. No other document changes.

## 19 December 2026 — zeff_result_schema.md, sections 1, 3 and 9 to 14: plots, formulas, graphs and functions (release 0.11.0, step 27c)

The page gains section 9, a plot as its scene, section 10, a formula, section 11, a causal graph, and section 12, a function. The state is now section 13 and what a reader may rely on section 14. Section 3 lists the seven new types, says that a `Term` that is an expression has a state, and no longer says that kinds are still to come. Section 1 names a plot and a formula among the values with a state. No other document changes.

## 19 December 2026 — zeff_run_record.md, new; zeff_engine_specification.md, section 8.3, point 5; README.md: the Zeff run record, version 1 (#206, #134, #229, #372; release 0.11.0, step 28)

A new public page says what every run keeps of itself: where the record lies and how it is named, every member with its type and meaning, the members kept empty for later commands, what is said of times, and how the records of 0.9.0 and 0.10.0 are still read. Section 8.3, point 5, of the Engine and Project Specification names the page where it names run records, and the README lists it. The page is in preview with the language until Zeff 1.0, as the result schema is.

## 19 December 2026 — zeff_language_reference.md, section 10.2, the example of notes: a run's folder named to the second (release 0.11.0, step 28)

The example of notes named a run's folder `.zeff/runs/2026-10-15T21-04/`, to the minute. Two runs within one minute need two names, so the folder is named to the second, `2026-10-15T21-04-07/`, and the run record's page says how a second run within one second is numbered. An error found while coding.

## 19 December 2026 — zeff_open_decisions.md: new entry #419, `zeff run --replay` has no step (release 0.11.0, step 28)

The option is in section 2.1 and promised for 0.11.0 by the page of W0703; the checklist had no step for it. Entered with three options and decided A under the standing instruction: built at 0.11.0 as step 30b, since `zeff verify` needs it. No normative text changes.

## 19 December 2026 — zeff_result_schema.md, section 1: how the hash of a result is taken of its files (release 0.11.0, step 28b)

The page said that the hash of a result is the hash of its public files and did not say how several files make one hash. Section 1 now says it: each file hashed by itself with BLAKE3, the description first and then each table; the 64 digits of each hash written as a line; the hash of those lines. An omission found while coding the run record's result hashes.

## 19 December 2026 — zeff_run_record.md, section 10: the member `result` of a statement (release 0.11.0, step 28b)

The row of `result`, which was kept empty by step 28, now says what it holds, and a passage under the table says what a statement's result is (what a `let` binds, an expression gives, or a statement that gives nothing printed), which statements have none, that a name is part of a frame's or a fit's value, how `result` differs from `printed`, and that taking the hash changes nothing a run does.

## 19 December 2026 — zeff_run_record.md, section 8 and new section 16: the run that wrote a file read, a changed root file, and the data manifest (#231, L10 to L12; release 0.11.0, step 28c)

In section 8 the row of `written_by`, which step 28 kept empty, says what it holds, with a table of its two members, `run` and `script`; and `read` gains the member `changed`, true for a data root's file that was not the file the last run read. The new section 16 gives the data manifest, `.zeff/data.json`: what it lists, how each run brings it up to date, that it holds no time, its members, and what `zeff check` and a run say from it.

## 19 December 2026 — zeff_engine_specification.md, sections 2 and 2.1: the data manifest, the closing line and `zeff check` (#231, L11 and L12; release 0.11.0, step 28c)

The layout of a project gains the line of `.zeff/data.json`, and the table of section 2 the row "Data manifest". In section 2.1, "Running" says that the closing line also names each file of a data root that has changed since the last run, and the row of `zeff check` that it compares the project's data with the manifest (W0707, W0708).

## 19 December 2026 — zeff_language_reference.md, section 11, the table of codes: W0707 and W0708 (#231, L11; release 0.11.0, step 28c)

Two rows: a file the data manifest lists that is not there, and a file whose hash is not the one the manifest holds.

## 19 December 2026 — zeff_open_decisions.md: new entry #420, the audits' faults that #418 does not place (release 0.11.0, after step 28c)

Nine faults the owner's audits met and passed to the session building 0.11.0, with no place in any plan. Entered with three options and decided A under the standing instruction: all nine in the plan of 0.12.0. No normative text changes.

## 19 December 2026 — zeff_run_record.md, sections 2, 10, 13 and 15: each pass of a loop, partial runs, and the data a record holds (#175, C12 and C23; #76; release 0.11.0, step 29)

Section 2 gains the member `asked`, the statements a partial run was asked to run. Section 10 gains each statement's `loops`, and two parts: "Loops and their passes", with which loops are kept, the bound of 300 passes, and the tables of `statements.loops`, its `start`, `kept`, and each pass's `steps`, `state` and `messages`; and "Partial runs", with what such a run runs and why every drawing statement before the last one needed is run too. The row of `ran` says that a partial run leaves statements out. Section 13 adds each pass's `duration_us` to the times. Section 15's last point said that a record holds nothing of the data beyond what a message quotes; C23 asks for what a loop variable held and each state of `iterate`, so the point was an error of the page, written before the passes, and now names them.

## 19 December 2026 — zeff_engine_specification.md, section 2: the passes in a recorded run (#175, C23; release 0.11.0, step 29)

The row "Recorded runs" adds the passes of each loop a statement runs to what a run stores.

## 19 December 2026 — zeff_open_decisions.md, #421 new and decided

Asked whether reading several files at once was planned, including files of different formats, the owner brought it to 0.12.0 "with an upper limit", and took the recommended answer to four questions. A new entry, decided:
- `import` takes a pattern or a list of paths;
- each file is read by its own reader, so formats may be mixed;
- the rows are stacked with a first variable `file`;
- variables are matched by name, and one that some files lack is `NA` with a note;
- a type that differs between files is refused, naming the files, as are value labels that give one code two meanings;
- at most 1,000 files are read unless `max_files:` raises the limit;
- `file:` of a zip archive takes a pattern in the same way.

This moves the first half of #351 W13 from after 1.0 to 0.12.0. No normative text changes now; section 6.1, the catalogue row of `import` and the rows of section 11 are amended at the building step, logged.

## 19 December 2026 — zeff_engine_specification.md, section 8.3, point 4: the seed in a result's key, and the statements that are never cached (release 0.11.0, step 30a)

The point listed the seed among the parts every statement's result is stored under. Read to the letter, changing `seed(1)` to `seed(2)` would compute every statement of a script again, though a statement that draws no random number gives the same result under every seed; and the sentence left out a statement's place among the statements that draw, which its draws rest on as much as on the seed (section 8.3, point 3). An error found while building the key (step 30) and corrected where reuse is built: the seed and the place are kept beside the result of a statement that drew and compared before it is used, with the hash of each file the statement read. The point also named one kind of statement that is never cached, one that depends on `today()` or `now()`. A statement that writes a file must run for the file to be there; one that sets the seed, draws under a seed the engine chose, uses `timer`, or fails cannot be repeated from a kept result; one inside which a pragma silenced a warning has a record of that only from running; and a failure caught by `attempt` may be a file's or a cancelled run's and not the values'. These are added, with the sentences that a cached statement gives its output and messages again, that pragmas and `--deny-warnings` apply to them, and that a statement quicker to compute than to read back is not kept. "`zeff run --fresh` ignores it" now says what ignoring is: it takes nothing from the cache and keeps what it computes.

## 19 December 2026 — zeff_run_record.md, section 10: a cached statement's times and loops (release 0.11.0, step 30a)

The rows of `cached` and `loops` say what a statement taken from the result cache holds: its `began` and `duration_us` are those of reading the result back, and its `loops` is empty, since it ran nothing. Before this step no statement was cached, and the rows did not need to say.

## 20 December 2026 — zeff_open_decisions.md, #422 new and decided

Section 8.3, point 7, removes the least recently used results "when space runs short" and says neither when that is, nor what is counted, nor what "used" is counted by. A new entry, decided under the standing instruction for option A:
- one limit in bytes on the import cache and the result cache together;
- 10 GB unless the project sets `cache = "<size>"` under `[project]` in `zeff.toml`;
- last use counted in runs, not by the clock;
- what the run at hand used is never removed;
- a cache over its limit is brought to nine tenths of it.

The owner may overturn the size, the name of the key or the rule.

## 20 December 2026 — zeff_engine_specification.md, sections 2 and 8.3, point 7: the room of the cache (#422; release 0.11.0, step 30c)

Point 7 said "when space runs short, the least recently used results are removed first", which could not be built as written: the engine cannot ask a disk how full it is in the same way on every system, and the sentence named the results alone, though step 25 counts the import cache's copies with them. It now gives the limit, where a project sets it, that results and copies go together, how far a cache over its limit is brought down, and that nothing the run at hand used is removed. The example of `zeff.toml` in section 2 gains the key `cache`.

## 20 December 2026 — zeff_engine_specification.md, sections 5 and 8.7: what `zeff run --fresh` passes over (release 0.11.0, step 30c)

The row of `zeff run` in section 5 said that `--fresh` "ignores the result cache", while section 8.7 has it hash everything again, and neither named the copies of the import cache or the schema cache. An error found while building the fresh run: a run that distrusts what was kept must distrust all of it, or a file that was changed with its times put back is hashed again and then read through the columns and the copy that were kept of the file it was. Both places now say that a fresh run takes no result, no copy, no hash and no schema that an earlier run kept.

## 20 December 2026 — zeff_open_decisions.md, #423 new and decided

At the owner's word ("Adopt and record"), a new entry records the plain style of Zemp Studio's drawings. Its fifteen rules for the look and the words:
- no pills, badges, decorative dots, tints, glows or cards;
- figures in black;
- slogans and help sentences taken out of the panes;
- Zeff's printed results never reworded.

The rules are drawn as the eighth drawing and kept with the plan outside the repositories. They govern every Studio drawing until the review at the close of Zeff 1.5 (#320). No normative text changes.

## 20 December 2026 — zeff_open_decisions.md, #423 extended to Zemp Studio's window

At the owner's word ("Adopt them too"), #423 now also records the window that the plain style is drawn on, and is renamed to say so. The window has:
- four places with their own menus, as a menu bar after Docs and Sheets or as a ribbon;
- views inside each place, with a Results pane in Output, Change docked beside a result and a command line at the foot;
- split windows with six ready pairs;
- the tool finder, right-click menus, dataset tabs and the chosen variable's summary.

It is the design brought to the review at the close of Zeff 1.5 (#320), in place of the earlier windows. No normative text changes.

## 20 December 2026 — zeff_result_schema.md, section 4: a frame's table holds nothing under a missing value (release 0.11.0, step 30d)

The page said that a frame's table is the frame as `save` writes it, and that the hash of a result is taken of its files. It did not say what the file holds under a missing value, and the engine wrote what the column held there, which depends on how the frame was made: a zero in a column a script built, a neighbouring value in a column read from a Parquet file. Two equal frames then had two hashes, against "the same script on the same data gives the same hash wherever it runs" of the run record's page. An error found while building the result cache (step 20's finding, measured at step 30a). The paragraph now says what the file holds there, type by type.

## 20 December 2026 — zeff_run_record.md, sections 1, 3, 10 and a new section 17: a statement's key, the browser's records and the run's output (open decisions #175, C2, and #179; release 0.11.0, step 31)

Four additions, each needed by what an interface asks of a run, and none changing what a record written before holds:
- Section 10 gains the member `key` of a statement, its identity: the hash its result is kept under in the result cache. The page allows a member to be added to version 1. A record written before the member reads with no key.
- Section 1 said that every `zeff run` writes a record. A run in an interface's worker now writes one too, in the project the interface holds.
- Section 3 names `web` as the `target` of the engine that runs in a browser.
- A new section 17 says that a run keeps what its statements printed beside its record, in a file of its own, since the record names no value of a result; that the file is the engine's working file, with no promise of its form; and that an interface asks the engine for the last output of a script.

The Engine and Project Specification already has each run store its outputs in `.zeff/runs/` (section 2, "Recorded runs"). No other normative text changes.

## 20 December 2026 — zeff_open_decisions.md, #179 decided

#179 (the last run's output shown when a project is opened) is decided under the standing instruction by its recommended option A; the owner may overturn it. Its row and its body say so, and name the steps that build the engine's part (31 to 31b of release 0.11.0) and what is left to Zemp Lite. No normative text changes beyond those of the entry above.

## 20 December 2026 — zeff_engine_specification.md, section 8.3, point 7: the room of the cache in a browser (#424; release 0.11.0, step 31a)

Point 7 gives the cache 10 GB unless the project sets `cache`. An error found while building the cache in a browser: there the cache lies in the page's memory, which has at most 3.5 GB by default, so 10 GB is no limit. The sentence now adds that in a browser the room is an eighth of the memory budget where the project sets none.

## 20 December 2026 — zeff_open_decisions.md, #424 new and decided

A new entry records the room of the cache in a browser and what a run for an interface takes from the result cache: each binding that printed nothing is read, and each statement that prints or draws is run again, so that the interface is given the values and the plots it shows. Decided under the standing instruction by its recommended option A; the owner may overturn the share of one eighth.

## 20 December 2026 — zeff_open_decisions.md, #425 new and decided

At the owner's word ("Record as shown", after an audit of Zemp Lite's look against similar editors, with the landing page centred in the owner's words and no button with a double border), a new entry, decided: Zemp Lite's look revamped:
- every control one of five kinds, at one height, one corner and one size of words;
- no button or field with two lines round it, at rest or with the focus, in either theme;
- each place's colour only as a line, and Data's views called Grid and Variables;
- every grid and table as wide as its contents;
- the landing page the only centred screen: the mark, Zemp Lite, "Reproducible Statistical Analysis", "On your Browser", one bar and Start.

Zemp Lite 0.5, beside step 3 of its plan. It revises #146, #220, #225, #245, #247 and #266. No normative text changes now; the Zemp Specification and the design guide are amended at the building steps, logged.

## 20 December 2026 — zeff_run_record.md, section 17: whether a statement's result still stands (#175, C3; release 0.11.0, step 31b)

Section 17 said what an interface is given of the last output. It now also says the second thing the engine answers without a run: whether each statement's result in the last output still stands, by which rule, with which reasons, and that being kept in the result cache is a fact apart. The page was silent on it, and the Zemp Specification's "Stale output" rests on it.

## 20 December 2026 — zeff_engine_specification.md, sections 2 and 2.1: stale outputs, scripts joined through files and `zeff run --clean-output` (#231, L9 and L10; release 0.11.0, step 32b)

#231 took the remedies of L9 and L10 at this release (option A) and section 2 did not yet carry them. The row "Recorded runs" of section 2 now says that a file of `output/` that the latest run of no script still in the project wrote is stale, and that a script reading a file another writes is joined to it. In section 2.1 the row of `zeff run` gains `--clean-output`, which removes the stale files before the run and, after a run that reaches its end, those it then left; and the row of `zeff check` names both (W0709, W0710).

## 20 December 2026 — zeff_language_reference.md, section 11, the table of codes: W0709 and W0710 (#231, L9 and L10; release 0.11.0, step 32b)

Two rows: a file of `output/` that no script's latest run wrote, and a script that reads a file another script writes.

## 20 December 2026 — zeff_run_record.md, section 16: `zeff check` names scripts joined through a file (#231, L10; release 0.11.0, step 32b)

The paragraph on what `zeff check` reads from the manifest also says that it names each script that reads a file which another script writes (W0710), from the members `written_by` and `read_by`.

## 20 December 2026 — zeff_engine_specification.md, section 2.1: what `zeff export replication` puts in a package (#229, point 2; #231, L4, L8 and L10; #426; release 0.11.0, step 33)

The sentence on `zeff export replication` said the package holds `scripts/`, `functions/`, `data/` (or checksums for data roots) and the latest run record. #231 had already decided otherwise in three places, and the sentence is brought into line: the package carries every file the scripts read that no script writes, wherever it lies in the project (L4); the record of the latest whole run of each script, since scripts joined through files each have one (L10); and every file is read again in full and compared with its record, a project that no longer agrees being refused (L8). The sentence now also gives what the step settled: the package's name where `--out` gives none (`replication.zip` in the project folder), the first page's name (`REPLICATION.md`) and what it holds (#229, point 2, and the commit of #426), what each word of `--data` does and which is the default (`checksums`: the files of a data root are left out), where copied files of a data root lie (`.zeff/roots/<root>/`), and that the same project gives the same bytes on every target.

## 20 December 2026 — zeff_engine_specification.md, section 2.1: the example for continuous integration writes the package before it verifies it (release 0.11.0, step 33)

The example verified `output/replication.zip`, a file nothing in the example makes, in the folder where `zeff check` names every file no script wrote (W0709, step 32b) and `zeff run --clean-output` removes it. The example now runs `zeff export replication` and then `zeff verify replication.zip`.

## 20 December 2026 — zeff_open_decisions.md, #426 new and decided

A new entry records how the first page of a replication package comes by a Git commit while the run record's `git` member is still empty (#134, option A): the commit the project folder is at when the package is made is read from the files of `.git` alone, and the page says the files were not compared with it. Decided under the standing instruction by its recommended option A; the owner may overturn it.

## 21 December 2026 — zeff_run_record.md, sections 1, 12 and 13: `peak_memory_bytes` is filled (#229, point 2; release 0.11.0, step 33a)

`peak_memory_bytes` was among the members kept empty for later commands (section 12). The `zeff` program now counts the memory it holds and writes the most it held at one moment, so the member moves to the record's own: a number or null in section 1, its row gone from section 12, and section 13, now "Times and memory", says what is counted (not a file mapped into memory), where it is null, which commands print it and that nothing compares it. No other member moved and the record's version stays 1, as section 12 promised for a member filled later.

## 21 December 2026 — zeff_open_decisions.md, #427 new and decided

Step 33b builds the warning of #229, point 5, and found that a hash kept beside words left out gives a quoted value to whoever tries each candidate. The entry records the four options and the decision, A, taken under the standing instruction: the warning W0711, `--messages codes` leaving the words out with no hash, and `--deny-warnings` refusing the package.

## 21 December 2026 — zeff_engine_specification.md, section 2.1: `--messages full | codes` and the warning W0711 (#229, point 5; #427; release 0.11.0, step 33b)

The paragraph on `zeff export replication` gains the option in the command's form and three sentences: that a package which leaves data out names the words of its records that can quote that data, that `--messages codes` writes those records without them, and that `--deny-warnings` refuses the package. Nothing else of the paragraph changes.

## 21 December 2026 — zeff_language_reference.md, section 11.1: the row of W0711 (#229, point 5; #427; release 0.11.0, step 33b)

A new row in the table of warnings, after W0710.

## 21 December 2026 — zeff_run_record.md, sections 6 and 15: the record of a package made with `--messages codes` (#427; release 0.11.0, step 33b)

Section 6 said a message is kept in full. It still is, in the project. The section now adds that the record a replication package carries can hold `left out of the package` in place of a message's words, and nothing of what a loop held, and section 15 says the same of what a reader may rely on.

## 21 December 2026 — zeff_open_decisions.md, #428 new and decided

A new entry, raised at step 34 of release 0.11.0: what `zeff verify` gives a new run from the author's record. Decided under the standing instruction by its option A: the clock is given again and a seed the engine chose is not.

## 21 December 2026 — zeff_engine_specification.md, section 2.1: what `zeff verify` does, its four verdicts and its exit codes (#229, points 1 and 3; #428; release 0.11.0, step 34)

The paragraph said that `zeff verify` prints *identical* or a table of what differs, and exits 0 when identical and 1 when not. That was written before #229, whose point 1 gives four verdicts and leaves the exit codes to engineering, and whose point 3 asks for the differences as data. The paragraph now says what is compared and what is not, the order the scripts run in, what is given to a run from the author's record (#428), the four verdicts with what is printed under them, `--format json` and `--quiet`, and the exit codes: 0, 1, and 5 and 6 for the two verdicts that are neither, since 2, 3 and 4 have their meanings already (section 3 of the Language Reference). `--data <root>=<path>` is written `--data <root>=<folder>`, since it names a folder. The sentence on `--engine` stands.

## 21 December 2026 — zeff_language_reference.md, section 11.1: the row of `zeff export replication` and `zeff verify` (#229, point 1; release 0.11.0, step 34)

The row said "printing *identical* or what differs, exit code 0 or 1". It now names the four verdicts and their exit codes, as section 2.1 of the Engine and Project Specification does.

## 21 December 2026 — zeff_engine_specification.md, section 2.1: the engine the launcher starts for `zeff verify` (release 0.11.0, step 34a)

"The launcher and the engines" said the launcher selects the engine the project pins and, outside a project, the default engine. The paragraph on verifying says `zeff verify` installs the pinned engine if allowed and that `--engine` replays on another, which a launcher that looks only at the project could not do. The first paragraph now adds that for `zeff verify` the engine is the one the package pins, or the one `--engine` names, wherever the command is given.

## 21 December 2026 — zeff_engine_specification.md, section 2.1: the row of `zeff cite` (#135; release 0.11.0, step 35)

The command was decided on 13 November 2026, with its row in the table of commands to be written when it was planned, and the row was missing. It is added after the row of `zeff runs`.

## 21 December 2026 — zeff_run_record.md, sections 2, 9 and 15: the member `cites` (#135; release 0.11.0, step 35)

`zeff cite` reads the record of a run, and the record did not say which dataset a script named or the word an option was given (`se: robust`), so neither could be cited. The list `cites` holds both. It is an addition to version 1, which section 1 allows, and a record made before it is read as one with nothing in the list.

## 21 December 2026 — zeff_open_decisions.md, #429 new and decided

At the owner's word ("yes", to plan A with the recommended answers), a new entry, decided: where the functions of packages from outside Zeff stand in Zemp Studio's menus. Each stands in the menu of its task, after Zeff's own items, under "From packages", and there is no menu for packages alone. The entry also settles the mark on a package that is not validated, what a dialog writes, the registry in the tool finder, the codes, a method that repeats one of Zeff's own, the question before packages are fetched, and the place of a project's own functions. It goes to the review at the close of Zeff 1.5 (#125, #320); the package parts wait for Zeff 2.0.0 (#123), when the manifest of section 8.4 gains a field naming the menu. No normative text changes now.

## 21 December 2026 — zeff_open_decisions.md, #430 new and decided

At the owner's word ("Add it"), a new entry, decided: generalized quantile regression, the estimator of Powell (2020), joins the plan as `method: generalized` of `quantile_reg` at 1.14, beside quantile regression with instruments. It is an exception to #113's place for methods found only in Stata, since a Stata reference can be had; that reference is due at the opening of 1.14. The names of the options, the form of the probability and the search are left to that release's checklist. No normative text changes now.

## 21 December 2026 — zeff_functions.csv, rows 65 and 66: `version` and `help` implemented, and the usage of `help` (release 0.11.0, step 36)

The usage of `help` was three examples, `help(reg) or help("DidFit.combine") or help(regress)`, and named no argument. The usage line of a page is written from the function and held to the catalogue, so it now reads `help(name)`; the three forms are on the page. The status of both rows is `implemented`.

## 21 December 2026 — zeff_engine_specification.md, section 9.1, and zeff_language_reference.md, section 5.3: a private helper needs its summary line alone (#269; release 0.11.0, step 36)

Both said that every function in `functions/` carries the complete page. #269, taken as recommended on 13 December 2026, asks of a function whose name begins with `_` the summary line and no more, and says that the rule is written here when it is built.

## 21 December 2026 — zeff_open_decisions.md, #431 new and decided; #420 and #430 added to

At the owner's word ("yes, record them"), what a replication of a study in Zeff, kept outside the repositories, showed:

- #431, new and decided: the tests across quantiles (a constant effect, no effect, dominance, exogeneity) join the plan, with `quantile_reg` at 1.2 and with its instruments at 1.14.
- #430: six findings for the checklist of 1.14 at the end of the entry, among them the formula of Stata's robust standard error, and a warning when the search finds no value of the effect that fits.
- #420: point 6 now covers notes as well as warnings, and a tenth fault is added, a named value taken from a variable and refused by `hline`, `vline` and `points(size:)`. Both go to 0.12.0.

No normative text changes now.

## 21 December 2026 — zeff_language_reference.md, sections 3.1, 3.4 and 3.6: `each` and `diagram` reserved for later use, `Diagram` and `RichText` names of `core` (#80, #84, #119, #342; release 0.11.0, step 37)

As #84 and #119 decided for 0.11.0. The reserved words are 28, ten of them for later use: section 3.1 lists the two new ones and counts them where a reserved word names an argument, section 3.4 counts them in the token `KEYWORD`, and section 3.6 counts them in the kinds of word, says that a word reserved for later use is refused with a help line of its own (#342), and names `Diagram` and `RichText` among the built-in names.

## 21 December 2026 — zeff_open_decisions.md: #432 new, and the steps that built #80, #84, #119, #269 and #342

#432, new and open: catalogue row 488 writes the option word `each` for `arrange(legend:)`, at 1.2, and `each` is now reserved. Recommended: another word. The rows of #80, #84, #119 and #342 name step 37 of 0.11.0, and the row of #269 step 36. No normative text changes.

## 21 December 2026 — zeff_engine_specification.md, sections 2.1 and 9.1: a help page as data (#388; release 0.11.0, step 38)

As #388 decided. The row of `zeff help <name>` in the table of commands, and section 9.1 after the paragraph on the page's one source, say that `--format json` and the web host give the page in its parts, as one record with a version, and that a test holds that the parts of every page, joined, are its text. The row of #388 in zeff_open_decisions.md names the step.

## 21 December 2026 — zeff_language_reference.md, section 7.6: what a mark of a scene stands for (#350, points 2 and 7; release 0.11.0, step 39)

As #350 decided. The paragraph "What a scene keeps for the viewer and reserves for later" gains three sentences: a layer says in `values` the rows a bin, a counted bar or a box is drawn from, a counted bar's share, and the standard error and p value of an estimate; a layer whose marks are computed from several rows says so in `computed`, and its marks have no row of their own; both are new members of version 1. The row of #350 in zeff_open_decisions.md names the step.

## 21 December 2026 — zeff_open_decisions.md: six questions of release 0.12.0 answered (#286, #289, #335, #337, #351, #352, #369, #374)

Six questions were put to the owner with the draft plan of 0.12.0, and he answered: "Record all six as recommended". A dated paragraph in each entry, and its row:

- #351 (W3): a category keeps a level that no row has after `where`, as now;
- #337 (item 5): the columns `to_wide` makes keep the variable's name in front, as now, with an option to leave it out;
- #286 and #289: `cross` also takes frames, and `append` takes columns;
- #335: a plain zero on the axes of a figure, the faces of #222 and #234 unchanged;
- #351 (W5 to W10 and W14) and #352: built at 0.12.0, where the draft plan holds them in 59 steps;
- #369 and #374: the thirty-nine wordings stand as recommended.

No normative text changes now. Section 4.2 of the Language Reference, section 6 and the catalogue's rows are amended at the steps that build them, logged.

## 21 December 2026 — zeff_language_reference.md, section 7.6: a scene under a view (#350, points 3, 4 and 7; release 0.11.0, step 39a)

As #350 decided. A paragraph "A scene under a view" follows "What a scene keeps for the viewer and reserves for later": a kept plot is laid out again without a run within limits, with the other axis fitted and keys of a legend switched off; limits act as those of `scale_x` and `scale_y`; the scene lists the keys in `hidden`, a member of version 1 written only where there is one; the engine gives the frame of the layout with the figure; a view is never part of the plot.

## 21 December 2026 — zeff_open_decisions.md: six example projects (#433), and the article's case study (#155)

The owner recorded six example projects: Snow's cholera, the Challenger O-rings, the training course, engagement, working from home, and Project STAR. All six are listed with Zeff and Zemp Lite; each is opened once it is downloaded, and none is carried in the engine or the app. Each is a complete study, with its data, scripts, plots, tables and a paper that tells the history of the research with its results and findings. They ship at 0.15.0. Project STAR is also the case study of the article, which settles #155.

No normative text changes now. Section 8.5 and row 0.15.0 of section 14 of the Engine and Project Specification, and sections 5 and 15 of the Zemp Specification, are amended at the opening of 0.15.0, logged.

## 21 December 2026 — zeff_language_reference.md, section 7.6, "Diagrams": what a causal graph says of its variables (#350, point 8; release 0.11.0, step 39b)

As #350 decided. The paragraph gains the part `causal` of the section `graph`: what each variable causes and is caused by; under a question, the part of each variable, the first that holds of eleven, the paths between the exposure and the outcome with their kind and whether each is open, and for each edge the paths that run along it; worked out by the functions of the graph; a member of version 1 of the graph form.

## 21 December 2026 — zeff_open_decisions.md: eight example projects, five shown at random, and no Scratch project in Zemp Lite (#433, amended)

The owner added two studies to the example projects, the return to schooling and two drugs for sleep. Zemp Lite's projects screen shows five of the eight at random, and a **More** button opens the page of all eight. The Scratch project leaves Zemp Lite in the release that brings the studies (0.15.0, with Zemp Lite 0.9); one that a browser already holds stays as an ordinary project. The scratch session of `zeff repl` and `zeff eval` is not touched. The wording on the published gain of 22% in the paper of working from home stands as written (21 December 2026).

No normative text changes now. The places that name Zemp's Scratch project (section 2 of the Engine and Project Specification, the glossary of the Language Reference and sections 4 and 5 of the Zemp Specification) are amended with the rest of #433 at the opening of 0.15.0, logged.

## 21 December 2026 — zeff_open_decisions.md: the labels of the two drugs in the dataset `sleep` (#434, new)

Raised at step 39d of release 0.11.0. The labels are the headings Student printed in 1908, which Senn and Richardson (1994) show to be mistaken. The page of the dataset now says so. Whether the labels change is open, recommended B (the right names), due at 0.15.0. No normative text changes.

## 22 December 2026 — zeff_open_decisions.md: Zemp Lite's console as a pane (#435, new)

The owner asked for a better console and, shown a mockup, recorded it. Zemp Lite's console becomes a pane under or beside the script, its height dragged, with a line that grows, the answer shown before ↵, each answer under its statement, **Into the script** that brings the console's own `let` statements a statement needs, the console's names at the right, answers kept in view and asked again after every run, and ⌥↵ to ask a piece of the script. The history of #302 and the console's words stay. Zemp Lite 0.6, beside Zeff 0.12.0.

No normative text changes now. Section 5 of the Zemp Specification is amended at the step that builds it, logged.

## 22 December 2026 — zeff_open_decisions.md: a list of variables written to `describe` without a name (#436, new)

Raised after step 39d of release 0.11.0. `wages.describe([wage, hours])` takes the list as `by:` and prints 200,457 lines, where `summary` takes such a list as the variables to summarise. Recommended A, `describe` takes the variables first as `summary` does, due at 0.12.0 with #265. No normative text changes.

## 22 December 2026 — zeff_open_decisions.md: mathematics in Paper's Insert menu (#437, new)

The owner asked for mathematical and statistical notation, equations of several lines and matrices in Paper's Insert menu and, shown a mockup, recorded it. Insert's one Equation item gives way to a part headed Mathematics: inline, displayed and numbered equations, aligned lines, cases, a matrix by its size and brackets, 27 pieces of statistical notation, 16 whole formulas, symbols, structures, and a page of Typst beside LaTeX. A numbered equation is labelled, and the paper's first writes the line that numbers equations. Zemp Lite 0.6, beside Zeff 0.12.0.

No normative text changes now. Point 1 of #303 and section 5 of the Zemp Specification are amended at the step that builds it, logged.

## 22 December 2026 — zeff_language_reference.md, section 7.6, "Shorthands"; zeff_functions.csv, row 230: `scatter(alpha:)` (#301; release 0.11.0, step 40)

The paragraph on the shorthands says that `scatter` takes `alpha:`, the opacity of its points alone, and row 230 of the catalogue writes it in the signature, as #301 decided. Built at this step.

## 22 December 2026 — zeff_functions.csv, row 703; zeff_engine_specification.md, sections 8.2, 9.2 and 14; zeff_language_reference.md, section 6; zemp_specification.md, "Scale": `suggest_kinds` (#305; release 0.11.0, step 41)

Open decision #305 (decided 3 December 2026), point 4, applied. One row is new: `data.suggest_kinds()`, the kind each variable's values suggest (yes / no, category, a code, the unit and time of a panel, dates written as text), with what was seen and the statement that makes it so, changing nothing. The row "Look" of section 6's table of tasks names it. The counts follow: `data` has 58 functions in 1.0 and `suggest_kinds` joins its frames in section 9.2, the engine 285 (272 written in Rust, 188 in tier 1), the catalogue 677 rows; section 14 says 285; the Zemp Specification's scale reads 285, of which 187 are tagged `general` alone, as before, since the row is tagged `descriptive` too, and 677 in all. The page of `import` names `suggest_kinds` beside its note that a delimited file carries no labels, as #305 says. Additions only.

## 22 December 2026 — zeff_open_decisions.md: a code of two values other than 0 and 1, and a short scale, read as measurements by `suggest_kinds` (#438, new)

Raised at step 41 of release 0.11.0, from R's reading of the shipped files. Under the rules of #305, `sleep`'s `group`, coded 1 and 2, and the six items of `engagement`, each 1 to 5, read as measurements. Recommended B, two whole values of any size suggested as a code of two groups, due at 0.12.0. No normative text changes.

## 22 December 2026 — zeff_open_decisions.md: #438 decided

The owner: "Record #438 as recommended". B is taken: `suggest_kinds` suggests a whole-number variable of two values other than 0 and 1 as a code of two groups, labelled with two words to be typed over, so that `sleep`'s `group` (1 and 2) is no longer read as a measurement. 0 and 1 stay yes / no, and a short scale such as a questionnaire's 1 to 5 stays a number. Built at 0.12.0.

No normative text changes now. Point 2 of #305 and the page of `suggest_kinds` are amended at the step that builds it, logged.

## 22 December 2026 — zeff_language_reference.md, sections 3.7, 4, 5.3 and the row of Z0225 in section 11: what a signature may name (#343, #345, #348; release 0.11.0, step 42a)

Open decisions #343, #345 and #348 (each taken as recommended on 13 December 2026), applied. Section 3.7: "Functions as values" says that a literal is not bound, is no statement and is not given back, though a named function may be; "Words and types" says that a function may be declared to give one of a list of words, where its call stands, and that binding the call is Z0206, and that a type name is a value of type `Type`, bound, passed and given back. Section 4: the row "Column" says that `Column<Category>` is written in a signature and `Category` not by itself, and that `Column` alone takes any column; "Collection" that `List` alone takes any items; "Failure" that `Failed` is no parameter's type and no result's; "Type" as section 3.7. Section 5.3: the rows "Types" and "Values" say the same of a signature. The row of Z0225 says that a definition with an error of reading inside it is not checked for its types. No rule already written is withdrawn.

## 22 December 2026 — zeff_open_decisions.md: a value the checker could not type, at a project function's boundary (#439, new)

Raised at step 42a of release 0.11.0. A column or a value whose type is known only when the script runs is not held to the parameter's declared type: a Str column is taken for a `Column<Category>` or a `Column<Float>` parameter. Recommended A, the check made where the function is entered, due at 0.12.0. No normative text changes.

## 22 December 2026 — zeff_language_reference.md, section 3.7, "Conversions", the row "Int → Float": the change at a project function's boundary (#347; release 0.11.0, step 42b)

Open decision #347 (taken as recommended, A, on 13 December 2026), applied. The row said that the change is implicit for arguments and did not say what the parameter then holds; the engines kept the Int. It now says that where a project function is entered and left the Int becomes a Float: a `Float` parameter, a default, a `-> Float` result, a `Column<Int>` where `Column<Float>` is declared, the items of a `List<Float>`, a field of a record type and the values of a `Mapping`; that a parameter declared `Int`, or `List`, `Column` or `Record` alone, holds what it is given; and that a built-in function's page says which kind of number it gives. No other rule changes.

## 22 December 2026 — zeff_open_decisions.md: an Int joined with a Float in a list, an `if` or a `case` (#440, new)

Raised at step 42b of release 0.11.0. `[3000000, 2.5][1]` is an Int though the list is a `List<Float>`, and its cube stops the script. Recommended A, the change made at the join as section 3.7 says, due at 0.12.0. No normative text changes.

## 22 December 2026 — zeff_language_reference.md, sections 3.2, 3.7, 4, 5.2 and 5.3: `Range`, a type held as its two ends (#346; release 0.11.0, step 42c)

Open decision #346 (taken as recommended, A, on 13 December 2026), applied. Section 3.2, the row "Ranges": an Int range is a value of type `Range`, held as its two ends, and one with more items than an Int counts is Z0211. Section 3.7, "Conversions": a new row, Range to `List<Int>`, says where the change is made (an argument of a built-in function, a parameter or a result declared a list, an item, a field or a value, beside a list in an `if` or a `case`, under an operator, where a statement prints it) and where a range stays a range (bound, given for or given back by `Range`, an `if` or a `case` of ranges, run over by `for`, indexed, looked at by `len`, `type_of` and `is`), and that inside a frame's method a range under a name is the list. Section 4, the row "Collection": what a `Range` is, and that no list, record or mapping holds one, `List<Range>` being Z0101. Section 5.2: a range is walked and never listed, however it is given. Section 5.3, the row "Types": `Range` is a parameter's type and a result's. The grammar and the rule that both ends are included do not change.

## 22 December 2026 — zeff_result_schema.md, section 3: the type `Range` (#346; release 0.11.0, step 42c)

A new row of the table of types: a range is written as its two ends, `from` and `to`, and its items never. Version 1 of the schema has not been released, so its number stands. Found by measuring: a run from the command line keeps what each statement gave, and a range under a name was written to the record as the list of its items, at 4 GB for twenty million.

## 22 December 2026 — zeff_language_reference.md, sections 3.7, 4.1, 5.3 and 10.2: what the body of a function can ask and say (#341, #344, #284; release 0.11.0, step 43a)

Three open decisions (taken as recommended, A, on 13 December 2026), applied. #341: section 4.1, the row "Testing", and section 5.3, the row "Optional without a default", say that `is_missing` tells whether an optional variable or list of variables was left out, and that any other variable given to it outside a frame's method is Z0401. #344: section 3.7, "Words and types", says that the body of a function compares a word parameter with text, and that a text written there that is none of the parameter's words is Z0403 when the script is checked. #284: section 5.3, the row "Effects", and section 10.2 say that the notes the engine raises on the steps inside a project function are kept in the run record and are not printed, while the function's own `note` and every warning are.

## 22 December 2026 — zeff_run_record.md, sections 6 and 10: the member `inside` of a message (#284; release 0.11.0, step 43a)

A message of the record, of a statement and of a loop's pass, has a new member, `inside`: for a note of a step inside a project function it names the function, and the note was not printed. It is null for every message that was printed. Section 6 now says that the list holds these notes beside what the run printed. A member added to version 1, as section 1 allows; a record written before it reads as before.

## 22 December 2026 — zeff_open_decisions.md: #436 decided

The owner: "Record #436 as recommended". A is taken: `describe` takes the variables to describe first, as `summary` does, `data.describe(vars, by:)`, so that `wages.describe([wage, hours])` describes the two variables instead of grouping by them. A script that groups with a bare argument, `d.describe(female)`, is rewritten `d.describe(by: female)` at 0.12.0, a breaking change listed in its notes. A limit for tables parted by `by:`, as #314 sets for plots, is put to the owner at the opening of 0.12.0.

No normative text changes now. The page of `describe`, and any page of the specification that gives its arguments, are amended at the step that builds it, logged.

## 23 December 2026 — zeff_language_reference.md, sections 3.7 and 7.1: a list of variables under a name stands for its variables in a formula (#323, #274; release 0.11.0, step 43b)

Section 6 ("Names inside a frame's methods") says that a binding holding a `Var` or `Vars` stands for the variables it names, and that a bare name is a column, then a script binding, with a warning when both exist. The row "`Var`, `Vars`, `Terms`, `Formula`" of the table "Resolution by parameter type" in section 3.7 allowed only a loop variable or parameter holding a `Var`, and the engine followed the table: `let xs = vars(age, tenure)` and then `staff.reg(productivity ~ training + xs)` was Z0101, "no variable `xs`". #323 decided that section 6 is right. The row now says that a loop variable or parameter holding a `Var`, a `Vars` or, in a formula, `Terms` stands for what it names, and that a script binding holding a `Var` or a `Vars` does so where the frame has no column of that name, the column being used with W0102 where both exist. Section 7.1's table gains the row `y ~ d + xs`: such a name stands for its variables as terms of the formula, under `fe:`, on either side of `instruments:` and in `f + xs` and `f - xs`, and is not the outcome nor a part of an interaction or a product (Z0401). Section 6 is unchanged.

## 23 December 2026 — zeff_functions.csv, zeff_language_reference.md (section 7.1), zeff_engine_specification.md (sections 8.2, 9.2 and 14) and zemp_specification.md (section 11): `with_outcome` (#274; release 0.11.0, step 43c)

The second half of #274, taken as recommended on 13 December 2026. The catalogue gains row 704, `f.with_outcome(outcome)` in `core`, tier 0, release 0.11.0: the formula with another outcome, its terms and its intercept kept as written. Section 7.1 of the Language Reference gains its row in the table of forms. The counts follow: `core` has 75 functions in 1.0 where it had 74, 1.0 has 286 where it had 285 (273 written in Rust), the catalogue 678 rows where it had 677, and of the 286 the infrastructure tagged only `general` is 188 where it was 187.

## 23 December 2026 — zeff_open_decisions.md: the outcome of a formula, read by a function (#441, new)

Raised at step 43c of release 0.11.0. A function handed `union ~ educ + exper` can now fit its terms on another outcome, but cannot learn that the outcome is `union`, so an estimator written in Zeff still takes it a second time. Recommended A, `f.outcome()` as a `Var`, due at 0.12.0 with `result` (#268). No normative text changes.

## 23 December 2026 — zeff_open_decisions.md: Zemp Lite 0.4.1 on Zeff 0.10.0 (#442, new); mathematics and typed tables in Paper revamped (#437, amended); the example projects in Zemp Lite at 0.4.1 (#433, amended)

The owner asked for a release of Zemp Lite between 0.4 and 0.5, on the engine it carries and with no risk, taking the example projects in place of the Scratch project, and mathematics and tables in Paper; shown the plan and the mockup, the owner recorded both, except the ready-made equations, which he keeps to the desktop version. #442 records Zemp Lite 0.4.1: 24 steps under six tests, taking #425, Lite's screens of #386, #403, part of #394, the finding half of #399, #392, #401, #402, #437 and Zemp Lite's half of #433 from Zemp Lite 0.5, 0.6 and 0.9. #437 is revamped after Word, Google Docs, Overleaf and typst.app: a short Insert; the equation's own bar, with a find field and suggestions as one types; a palette under the text; tables typed in the paper, with a bar of their own; every change tried on the page before it is made. Its 16 ready-made equations go to Zemp Studio alone, and its release moves from Zemp Lite 0.6 to 0.4.1. #433 is amended: seven studies at Zemp Lite 0.4.1, working from home at 0.5, and a check at the build in place of `zeff verify` until 0.5.

No normative text changes now. At the first step of Zemp Lite 0.4.1, section 15 of the Zemp Specification gains its row and the moved decisions' releases are amended, logged; point 1 of #303 and section 5 of the Zemp Specification are amended at step 16b, logged.

## 23 December 2026 — zeff_language_reference.md (sections 3.1, 5.1, 5.5 and 11): a minus after `{`, rows of a `case` that reach `_` after `NA`, `iterate` of fixed length (#273, #239, #275; release 0.11.0, step 45a)

Three decisions, each amending the text it names, built at step 45a. Section 3.1, the Statements row (#273): a value that begins with a minus sign is allowed directly after the `{` of a block, on the same line, and `zeff fmt` keeps it there; elsewhere a statement that begins with a minus sign is Z0305 as before. Section 5.1 (#239, the owner's "A: keep it, warn"): the rule stands, and W0214 counts the rows that took the value of `_` because an earlier arm's condition was `NA`, names the variables and suggests a first arm; a row that `_` leaves `NA` is not counted. Section 11 gains the row of W0214. Section 5.5 (#275): without `done:`, `iterate` makes exactly `max:` passes with neither the note nor W0805; one of `done:` and `max:` must be given (Z0406); under `keep: true` the list begins with the starting state.

The register's entries #239, #273 and #275 each gain a paragraph saying what was built.

## 23 December 2026 — zeff_language_reference.md (sections 3.6, 3.7 and 11): W0101 at the first call beside a binding (#277, #290; release 0.11.0, step 45b)

Decided A for both entries at the opening of 0.11.0, built at step 45b. Section 3.6, the "Built-in names" row: a binding with the name of a function of another package draws no warning where it is made; the first call of that name while the binding is in force warns that it is to the function and not the binding (W0101), and inside a frame's method nothing is said. The row of section 3.7's table of names and the row of W0101 in section 11 are amended to match. The page of W0101 is rewritten.

The register's entries #277 and #290 each gain a paragraph saying what was built, with one finding: a call is never hidden by a binding, since a name in call position is a function, so the warning says which of the two the call reads.

## 23 December 2026 — zeff_open_decisions.md: Zemp Studio brought forward as a free web preview, 0.1 (#443, new; #125, #320 and #39 amended)

The owner asked whether Zemp Studio could be brought forward and released as 0.1 from where things stand and, shown a plan, recorded it.

#443 starts Studio's work now. First comes Zemp Lite 0.4.2, with the openings Studio needs. Then comes Zemp Studio 0.1 preview:

- web only, free and with no account;
- at an address of its own that nothing links to;
- in a private repository built on Lite's released versions, carrying Zeff 0.11.0;
- the window of #423 in its first form;
- for every method with a code, a box generated from the arguments given as data (#388), each passing parity with typed code.

The amendments:

- #125 and #320: the start is no longer held for the review at the close of Zeff 1.5, and points a, d and e of #320 are answered now;
- #39: Lite and Studio web stand at two addresses, and a project moves between them by a zip.

No normative text changes now. Sections 2, 10 and 15 of the Zemp Specification are amended when Studio's work opens, logged.

## 23 December 2026 — zeff_open_decisions.md: Zemp Studio free, with its code public (#443 and #148 amended)

The owner asked for Studio's repository to be public, so that its checks run on GitHub free of the limit on private repositories, and then for Zemp Studio to be free.

#443 is amended:

- Studio is free of charge in every release, with no paid edition.
- Its code is in the public repository `zemp-studio` under Apache 2.0, as Zeff and Lite.

#148's private repository and proprietary licence for Studio are withdrawn. Studio and Lite stay two editions in two repositories, and Lite never depends on Studio.

No normative text changes now. Sections 2, 3, 10, 15 and 16 of the Zemp Specification are amended when Studio's work opens, and logged.

## 23 December 2026 — zeff_open_decisions.md: the incomplete beta function built in part, and its small tail at a minute parameter (#317 built in part; #444, new; release 0.11.0, step 50a)

#317 gains a "Built in part" paragraph and its row says so: the function itself is within its class to a parameter of a million million, by an exact deviation from the mean, a continued fraction written with it and one expansion about the mean, each derived for the engine; the families' own arguments follow at step 50b. #444 is new and open, recommended A, due 0.12.0: with a parameter below about 0.004 the small tail just beside the mean is a complement and loses digits. No normative text changes.

## 23 December 2026 — zeff_open_decisions.md: the incomplete beta function at large parameters built (#317; release 0.11.0, step 50b)

#317 gains its second "Built" paragraph and its row says built: F, the binomial and the negative binomial give the function its argument, the complement and the deviation from their own parameters, and their density and probabilities are the function's own term. No normative text changes.

## 23 December 2026 — zeff_open_decisions.md: Zemp Desktop, and three products (#443 amended again; #148, #125, #320, #366, #39 and #423 amended)

The owner renamed the preview of #443 Zemp Desktop, a desktop app only, kept Zemp Lite in the browser, and set out three products. Shown the plan, the owner recorded it with the recommended answers.

#443 is amended:

- Zemp Desktop 0.1 is what #443 decided for Studio 0.1, as an app for macOS, Windows and Linux with no web version: Zeff's native engine inside it, projects as folders on disk, and installers on the releases page of `zemp-desktop`, the repository `zemp-studio` renamed. It is open to anyone as a preview, unsigned at 0.1, under a seventh rule: the same results as the browser and the command line.
- Zemp Lite is a web app only. Lite 0.8 becomes a web release, and its desktop beta and Lite 0.9's signed installers pass to Desktop (#366, #39).
- Zemp Studio is the later paid product, in a private repository and built on Desktop, its start at the review at the close of Zeff 1.5 (#125, #320), where #320's point (c) becomes the line between Desktop and Studio. #148's Studio part is restored for it.
- #423's window and look are read as Desktop's.

No normative text changes now. When Desktop's work opens, sections 2, 3, 9, 10, 15 and 16 of the Zemp Specification are amended, and section 2.1 of the Engine Specification at the opening of Zeff 0.14.0, each logged.

## 23 December 2026 — zeff_open_decisions.md: the example projects in Zemp Desktop (#443 amended a third time; #433 amended)

The owner asked that Zemp Desktop have all the example projects, and chose to carry them inside the app.

#443 is amended: Zemp Desktop 0.1 holds all eight studies of #433, carried inside the app (about 6 MB), listed in full in the start window and opened as a copy in a new folder; each passes `zeff verify` on the carried Zeff 0.11.0. One step is added, 31 in all. #433's row notes that Desktop carries them, while Zeff and Zemp Lite still fetch each only when asked.

No normative text changes now.

## 23 December 2026 — zeff_language_reference.md, section 11 (Z0803); zeff_open_decisions.md, #362 (release 0.11.0, step 52a)

The row of Z0803 gains two cases, as #362 left for 0.11.0: an estimate whose standard error has a square no number holds though the residuals can be squared, and, under robust or clustered standard errors, a regressor whose products with the residuals have lost their digits. Before, the first was printed as a standard error of 0 or of infinity. The second is the one corner left once the sandwich is formed in scaled units, which corrects robust standard errors that were wrong where the outcome and a regressor were both in very small units.

#362's row and entry say that its last part is built: the refusal above, and `variance` of values too small to square giving `NA` with W0205, the mirror of the large end, taken under the standing instruction and the owner's to overturn.

## 23 December 2026 — zeff_open_decisions.md, #375 built and #445, new (release 0.11.0, step 52b)

No normative text changes. #375's row and entry say that it is built as recommended (option A): `NA` for Cook's distances, studentized and standardized residuals, the log-likelihood, AIC and BIC of a fit that `reg` notes as essentially perfect, the note naming them, the warning W1006 not judged of such a fit, and the rule made to follow the units of the data.

#445 is new and open: an exact fit by `ivreg` gets no such note and prints figures of rounding, as fixest does. Recommended A, the rule and note of `reg` for `ivreg` and its first stages at 0.12.0.

## 23 December 2026 — zeff_open_decisions.md, #446, new (release 0.11.0, step 52c)

No normative text changes. #446 is new and open: the allowance for rounding in the place of a sample quantile under the eight definitions other than the default. Zeff has the fixed allowance R had until its version 4.5.0, R 4.6.0 has one that grows with the place and works from below only, and the two differ where a place is a whole number but for rounding. Recommended A, one rule for the eight at 0.12.0, with each departure from R held in the reference file. The default definition has R's place to the bit from this step.

## 23 December 2026 — zeff_language_reference.md, section 11, W0213; zeff_open_decisions.md, #329 (release 0.11.0, step 54a)

Open decision #329, option A, as built. The row of W0213 said that an item runs against the rest of its scale when its correlation with the sum of the other items is negative. It now says that its loading on the first principal component of the items is negative, the component turned so that its loadings sum to a positive number, as `psych::alpha` turns it. The reason is the decision's: on a scale with several items worded the other way round, the old rule named items that are worded the right way. One point of the decision's wording is made exact. It said the component is turned so that most loadings are positive. `psych` 2.6.5, tried on scales made for the purpose, turns it by the sum of the loadings, and two strong items against three weak ones tell the two rules apart: the three are named. The row follows `psych`, as the decision asks, and the entry in the register says so.

## 23 December 2026 — zeff_language_reference.md, section 6, "Panels"; zeff_functions.csv, row 128; zeff_open_decisions.md, #330 (release 0.11.0, step 54b)

Open decision #330, option A, as built. Section 6 said that after `panel` the functions `lag`, `lead`, `diff` and `fill_missing` follow each unit's time order, and did not name `running`, which ran down the frame across units. The paragraph on panels now says that `running` follows the declaration too: its value starts again in each unit and takes the unit's rows in time order; it passes over a gap in time; an `NA` ends it for that unit alone; under `by:` each unit is taken within each group; and a column taken out of its frame has no panel. The table of the verbs names `running` in its row on panels. Row 128 of the catalogue says the same in its description and its note. The reason is the decision's: it is what a user who has declared a panel expects, and what dplyr's `group_by` with `cumsum` and Stata's `by id (year):` give. The entry in the register records the three points the option left open and how each is settled.

## 23 December 2026 — zeff_language_reference.md, section 11, W0513, new; zeff_functions.csv, row 171; zeff_open_decisions.md, #332, and #447, new (release 0.11.0, step 54c)

Open decision #332, option A, as built. Section 11 gains the row of the warning W0513 in its table of codes numbered while the engine was built: a variable with value labels and two values among the rows used that enters an interaction of `anova` as a number under `type: 3`. The warning names the variable and the rows of the table that would differ with the variable as a category, and the table is not changed. The reason is the decision's: a labelled code prints as its labels in every table, a reader takes it for a category, and the F of the term it interacts with is then not the one expected (36.24 for `region` on the staff data where a category gives 86.49). The number is the next free one of the area of formulas, after W0512. Row 171 of the catalogue names the warning in its note. The entry in the register records where the warning stands: under type 3 alone, since car's tables under types 1 and 2 are the same either way; for any two values and not 0 and 1 alone; and not where 0 lies midway between the two values, where the two tests are one. #447 is new and open: a Bool, and a labelled code of three or more values, enter the formula of `anova` as numbers without a word. Recommended A for each, the same warning in its own words, at 0.12.0, with `category()` taking a Bool, which it refuses today.

## 23 December 2026 — zeff_language_reference.md, section 3.8, "Printing"; zeff_help_examples.md, `zeff help dist.normal`; zeff_open_decisions.md, #334 (release 0.11.0, step 55a)

Open decision #334, item 1, as built. The row of `Int` and `Float` in section 3.8's table said that a Float prints to six significant digits, "as R and Stata print", with the examples `0.975002` and `4.90671e-198`. R 4.6.0 prints seven at its default, which is the error the decision names. The row now says seven significant digits, with the examples `0.9750021` and `4.906714e-198`, "as R prints at its default". Two things are made exact with it. The words "and Stata" are dropped, since no run of Stata stands behind them. And the row now says what the engine has done since 0.1.0 and the row did not: from ten million (from a million, when six digits were printed) a Float is the nearest whole number with every digit before the point, so that 12345678.91 prints as 12345679 and not as 12345680, which is also what R prints. The rest of the row is as it was: trailing zeros dropped, an exponent below 1e-4 and from 1e15, `to(x, Str)` and CSV writing in the shortest text that reads back. The example page of `dist.normal` in zeff_help_examples.md shows its three results at seven digits: `0.9750021`, `1.959964` and `4.906714e-198`. The two results of the page of `reg` there are illustrations with fewer digits and stand. The entry in the register records the four points the item left open and how each was settled.

## 23 December 2026 — zeff_open_decisions.md: Create data in Zemp Desktop 0.2 (#448, new)

The owner asked for a menu and a box in Zemp Desktop that make a dataset for teaching. It asks for the size of the data, each variable's name, kind and distribution, and the parameters, with nothing conditional, after the Random Number Generation box of Excel's analysis tools. A mockup was drawn in the owner's handbook. Seeing it, the owner asked for a discrete uniform and where the File menu is, and then said "Record it". #448 is new and decided. The box opens from File ▸ Data files, Project ▸ Data files, the + beside the frame tabs and `?cd`. It has five kinds: Number from nine distributions, Whole number from a discrete uniform, Poisson, binomial or negative binomial, Yes/No, Category with shares, and Row number. It writes a `seed(n)` line and one `frame(...)` of draws into the script, so every run makes the same data. It needs nothing new in Zeff, and is one step of Zemp Desktop 0.2. No normative text changes (#40). The row of Desktop 0.2 in section 15 of the Zemp Specification will name it when that section gains Desktop's rows.

## 24 December 2026 — zeff_open_decisions.md: the name of the descriptive table in Zemp's menus (#352, amended)

The mockup of Zemp Desktop listed the table of #352 at Output ▸ Report ▸ Tables as "Table 1". The owner asked why, then asked for a short name, and chose **Descriptive** ("Descriptive, record it"). The item is Descriptive in the menus of Zemp Lite and Zemp Desktop, and its box is Descriptive table. "table 1" and "table one" stay as search words. "Table 1" is applied research's nickname for the first table of a paper, little known outside a few fields. It is also confusing beside Paper's own numbering of tables, under which a regression table set first is a paper's Table 1. Zeff is not changed: the table is `summary(..., layout: wide)`. No normative text changes now (#40). The Zemp Specification's list of guides in section 6, "descriptive table 1", reads "descriptive table" when that section is next amended.

## 24 December 2026 — zeff_open_decisions.md: the name of a term that an item of `interact` makes (#449, new) (release 0.11.0, step 55a2)

Found while step 55a2 read every place where a number becomes a text that is kept. An item of `interact` that is an expression names its terms from the expression as the checker holds it, without the brackets it was written with: `interact([w, ((x + z) * 2)], order: 2)` gives `x + z * 2` and `w:x + z * 2`, where section 7.2 says that a transformation keeps its written form, and a term written out does. The estimates are right. #449 is new and open, with A recommended: an item keeps its written form, at 0.12.0. The case is on the list of known issues as of 0.11.0. No normative text changes: section 7.2 already says what A builds.

## 24 December 2026 — zeff_open_decisions.md: a file of JSON Lines that holds one record (#450, new; #413, amended) (release 0.11.0, step 55a5)

Found at step 55a3, whose tests could not write a file of JSON Lines of one record. #413 has the reader know JSON Lines by a file's holding more than one value, so a `.jsonl` or `.ndjson` file of one line was taken for a JSON file that holds an object, and refused (Z0612). `jsonlite::stream_out` writes a frame of one row as such a file, and `stream_in` reads it as a frame of one row. #450 is new and decided by the recommended option, A, under the owner's standing rule of 12 November 2026: a file named as JSON Lines, by its extension or by `format:`, that holds one object is one record, and under another name it is refused as before. #413 gains a paragraph that says so. No normative text changes (#40): section 6.1 does not say how a file of JSON Lines is known.

## 24 December 2026 — zeff_language_reference.md, section 3.8, "Printing", and section 3.7, the row of Range → List<Int>; zeff_help_examples.md, `zeff help adjustment_sets`; zeff_open_decisions.md, #334 and #451 (new) (release 0.11.0, step 55b)

Open decision #334, item 2, as built. Section 3.8's table had one row for a list, a record and a mapping: one line per item or field, up to 20, then the count of the rest. The list now has a row of its own: in brackets with commas, on one line where the whole list fits the page; a list too long for its line written as the formatter writes one (section 3.5), the items four spaces in with a comma after each; text inside a list in double quotes; an item whose text has a comma of its own, or that is written over several lines, on a line of its own; up to 20 items, then the count of the rest. The record and the mapping keep the old row. The row of `Column<T>` said that a column's values print "as a list prints them: one per line"; it now says one per line without naming the list, since a column prints as it did. The row of Range → List<Int> in section 3.7 said that a range a statement prints is a list printed "one item to a line"; it now says "as a list prints". In zeff_help_examples.md the page of `adjustment_sets` printed its one set as `{ training }` and said the sets print one to a line; it now prints `[{ training }]`, and the VALUE paragraph says the list prints in brackets with each set in braces. The quotes are new entry #451 of the register, decided by its recommended option; #334 gains a paragraph on the five points the item left open.

## 24 December 2026 — zeff_language_reference.md, section 3.8, "Printing", the row of Result; zeff_open_decisions.md, #319 (release 0.11.0, step 55c)

Open decision #319, taken as recommended at the opening of 0.11.0, as built. The row of Result said that an estimate that would print as zeros is written to two significant digits, its standard error and limits at the same decimals, and said nothing of a standard error or a limit that rounds to zeros under an estimate that shows. It now says that such a standard error or limit is written to two significant digits too, `(0.00046)`, and names #319 beside #171 and #212. #319 gains a paragraph on how it was built and on two points settled as engineering: a figure no larger than the arithmetic's rounding of the largest number of its row prints as zeros, and `report(digits:)` gives two digits to a cell its decimals would show as zeros.

## 24 December 2026 — zeff_language_reference.md, section 3.8, "Printing", the row of Result, and section 10.2, the summary by `female`; zeff_open_decisions.md, #307 and #334 (release 0.11.0, step 55d)

Open decision #334, item 3, and #307, both taken as recommended at the opening of 0.11.0, as built. Section 3.8's row of a result gave descriptive statistics three decimals and said no more. It now says that one that is not zero and would print as zeros is written to two significant digits, `0.00027` (#334), and that the minimum and maximum of an Int variable print as whole numbers, `8` and `20` (#307), each column with its decimal points one under another. The summary by `female` in section 10.2 printed the minimum and maximum of `educ` and `exper`, both Int, as `0.000` and `20.000`; it now prints `0` and `20`, in the layout the engine prints. #334 and #307 gain a paragraph each on how they were built: a value no larger than the arithmetic's rounding of its row prints as zeros; `aggregate` needed nothing; a Bool keeps its decimals; and R's `summary()` writes a variable's six numbers in one form, whole only where all six are whole, so #307's "as R's `summary()` prints them" holds only of such a variable (`educ` reads `8.00` and `20.00` in R; Stata writes `8` and `20`).

## 24 December 2026 — zeff_open_decisions.md, #367 (release 0.11.0, step 63)

Open decision #367, taken as recommended at the opening of 0.11.0, as built: its row's status and a paragraph saying which help pages gained which add-on (`reghdfe` in `reg`'s, `stargazer` and `outreg2` in `report`'s, `ivreg2` in `ivreg`'s) and why the others needed nothing.

## 24 December 2026 — zeff_language_reference.md, section 11 (the table "Codes numbered while the engine was built", new row Z0423); zeff_open_decisions.md, #314 (release 0.11.0, step 64)

Open decision #314, taken as recommended at the opening of 0.11.0 (option A), as built. A plot parted into more than 200 panels by `facet` is refused under a new code, Z0423, the next free number of its family, as Z0421 was given to `shapiro_test`'s limit. The table of section 11 gains its row. #314 gains a paragraph on how it was built: a row with no value counts as a panel, a grid counts every cell, the count is of the plot's own frame, and the refusal comes before any panel is made.

## 24 December 2026 — zeff_open_decisions.md, #418 (release 0.11.0, step 64c)

Open decision #418, item A1, as built: a paragraph on the allowance the quantile of a count distribution gives at a jump (1,024 roundings of the smaller of p and 1 − p, the rule of `dist.hypergeometric` since 0.10.0, and why not R's 64 roundings of p). No normative text of the two volumes changes: the Language Reference defines the quantile as the smallest value whose distribution function reaches p, and the allowance is how the computed function is read against that definition, stated on the help pages.

## 24 December 2026 — zemp_specification.md, sections 9 and 15; zeff_open_decisions.md, #386, #392, #394, #399, #401, #402, #403 and #425 (Zemp Lite 0.4.1, amended)

Section 15 of the Zemp Specification gains the rows that #361, #366, #368 and #442 decided, read with #443 as amended: 0.4 on Zeff 0.10.0 as one release; 0.4.1, the app's own work taken early on the same engine; 0.5 to 0.9 as web releases, the desktop beta that #366 placed at 0.8 and the signed installers of 0.9 being Zemp Desktop's; and 1.0 a web release, Zemp Lite having no desktop app of its own. The row "0.5 desktop beta" is gone, and the descriptive table at 0.6 is named as #352 now names it. In section 9, the line on security names Zemp Desktop with Zeff 0.14.0 in place of the 0.5 desktop beta, as #366 asked. The release named in eight decisions is amended to 0.4.1, each with a paragraph and its line in the table, as #442 asked at the release's first step. The rows were drafted by the Zemp Lite session in its record of what was built and checked here against the register of this day. The rows before 0.4 and from 1.1 on, and every other section, are as they were (#40).

## 24 December 2026 — zeff_open_decisions.md, #418 (release 0.11.0, step 64d)

Open decision #418, item A2, as built: a paragraph on `lower` and `upper` taking, for the 28 letters whose full case mapping is longer than one letter, their simple mapping from the Unicode Character Database 17.0.0. No normative text of the two volumes changes: section 3.8 of the Language Reference already says that `upper` and `lower` apply Unicode simple case mapping, which is what they now do for every character.

## 24 December 2026 — zeff_engine_specification.md, section 9.1 (References as entries); zeff_help_examples.md (the page of `t_test`, References); zeff_open_decisions.md, #418 (release 0.11.0, step 64e)

Open decision #418, item A3, as built. Section 9.1's paragraph on the reference files says how a name is written: `Family, I. I.` with the initials as the work prints them, or in braces for an organisation or a name a work gives alone, so that no author lacks initials. The worked page of `t_test` in the help examples shows Welch and Hedges with their initials, its lines wrapped again to the page's width. A paragraph in #418 records what was built and the three works whose initials could not be read as first printed. Nothing else in the two volumes changes.

## 24 December 2026 — zeff_language_reference.md, section 6 (shared arguments `se:`, `cluster:`, `reps:`); zeff_help_examples.md (the arguments of `t_test`); zeff_open_decisions.md, #418 (release 0.11.0, step 64f)

Open decision #418, points 2 and 4, as built. In the table of shared arguments, `bootstrap` and `reps:` arrive at 0.13.0 (#357) in place of 1.1, and `cluster:` takes two variables from 0.13.0 (#416, L9) in place of "after 1.0". The worked page of `t_test` says the same of `se:`. These are numbers that lagged the register, corrected because the help pages print them. #418 gains a paragraph on what was built and corrects one sentence of its point 2: SPSS's `RND` rounds by the decimal digits, so it differs from `mode: away` on 745 of the 18,201 wages, not on about one in a hundred. No other normative text changes.

## 24 December 2026 — zeff_risk_register.md, at the release of Zemp Lite 0.4.1 (R4, R10, R12, R13)

On the owner's word ("Yes, add them"), the register gains a dated section after the review at 0.10.0: the review of four risks in the notes of Zemp Lite 0.4.1, with the figures behind each. No rating is changed and no early warning was seen. No normative text changed.

## 24 December 2026 — zeff_open_decisions.md: full results under every model and test, for Zeff 0.12.0 (#452, new)

The owner asked, in the Zemp Lite session, that every model's printed result give its full results without being asked: the overall F or chi-square, R², the residual standard error, the log-likelihood, AIC and BIC. He approved a design, three definitions and the t test as the pattern for tests, then outputs set beside those of R, Stata, SPSS and Python, changed three times at his word, with "Approved and record it". The entry records the heading, the table and the two columns of results; the tests each model prints; what is on request and what is left out; the check of every figure against R; and the frame's heading as not decided. No normative text changed (#40); section 10.2 of the Language Reference is amended at the step that builds it.

## 25 December 2026 — zeff_engine_specification.md, section 2.1 (Verifying and replicating); zeff_language_reference.md, section 5.6 (run-time errors, the row of the memory budget); zeff_open_decisions.md, #453 and #454, new (release 0.11.0, step 66a)

Three corrections found while the fuzz targets of the readers and of a package's unpacking were written. Section 2.1 said that `zeff verify` refuses a package holding a file whose name would leave the temporary folder; it now says that the refusal comes before a file of the package is written, and that a file that says it unpacks to more than 4,294,967,295 bytes is refused in the same way, that being the most a file of a package written by `zeff export replication` can be. Until this step each file of a package was unpacked whole into memory with no limit. The row of the memory budget in the table of run-time errors said that a packed file that unpacks past a fifth of the budget is stopped as it unpacks; it now adds that a workbook, which is a packed file of parts, is refused where its parts say they unpack to more. A workbook was unpacked by its reader with no limit. The register gains two entries, each decided by the recommended option: #453, a cell of a workbook shown as a date whose number is below zero or past 31 December 9999 is read as NA with a note, where the calendar of section 3.8 has no date for it; and #454, a damaged Arrow file in the browser, for Zeff 0.12.0. Neither entry changes normative text.

## 25 December 2026 — zeff_open_decisions.md, #455, new (release 0.11.0, step 68c)

A new entry of the register, raised while the known-issues list was brought up to date for the release. Section 7.6 of the Language Reference says that text in non-Latin scripts in a figure uses fonts fetched on first use, and names no release. The known-issues list had expected them at 0.11.0, which built no store of fetched files. #455 places them at 1.1, with `fetch` and the datasets fetched on first use, by the recommended option. No normative text changes.

## 25 December 2026 — zeff_open_decisions.md: Zemp Lite's version at the foot, loading the newest version, and an unchanged Scratch project removed (#456, new; #433 amended)

The owner found, in his own Chrome after Zemp Lite 0.4.1, no version at the foot, no notice of a newer version, and the Scratch project still listed, which a private window did not show. The site was found to serve 0.4.1; inside a project the version stands in the top bar, and the Scratch project of 0.4 is kept as its user's by #433, point 4. At his word ("Record all three") #456 records three changes for Zemp Lite 0.5: the version at the foot of every screen; **Load the newest version** in Settings, which touches the app's own copies and never a project; and a Scratch project with nothing of its user's in it removed at the first start of 0.5. #433 gains a paragraph and its row a clause saying that point 4 is so amended. No normative text changed.

## 25 December 2026 — zeff_open_decisions.md: Zemp Lite's theme switch, the sun and moon of 0.4 again (#457, new; #425 amended)

The owner found the theme switch of Zemp Lite 0.4.1, the word Dark alone (#425, point 4), unclear in the light theme, and asked why the sun and moon switch had gone. Four ways were drawn in the app's colours; he chose the switch of 0.4 ("B, the 0.4 switch"). #457 records it for Zemp Lite 0.5, the one pill of the app, with its focus as #425's point 3 has it. #425 gains a paragraph and its row a clause saying that point 4 is so amended. No normative text changed.

## 25 December 2026 — zeff_open_decisions.md: six findings of a test against R on an IPL auction study (#458 to #463, new)

Zeff 0.11.0-dev (commit 2cf9383f) was tested against R 4.6.0 on the files of an IPL auction study: reading 279 CSV and 19 Parquet files, group statistics, the data functions, 12 linear regressions, 8 binary models, 29 test results, instrumental variables and fits on 2.5 million rows. The figures agreed to 10 to 17 significant digits; each larger difference was traced to R's approximation or to another definition. At the owner's word ("Record them") six findings become open entries: a column empty in the rows the types are guessed from (#458) and the warning on times written with `Z` (#459), both at 0.12.0; the p-values of a correlation as numbers (#460, 0.12.0, beside #294); Fisher's exact test of tables too large to enumerate (#461, 1.1); two messages and a line of `glm`'s help page (#462, 0.12.0); interval and truncated regression (#463, 1.2). Two further findings were already planned and are not entered: several files read by one `import` (#421, 0.12.0) and additive models (at 1.2 under #357). No normative text changes.

## 26 December 2026 — zeff_open_decisions.md: nine findings of a test against R on the owner's datasets folder (#464 to #472, new; #339 and #458 given new figures)

The test of #458 to #463 was extended to the 250 data files of the owner's datasets folder outside the IPL study, on Zeff 0.11.0-dev (commit 2cf9383f) against R 4.6.0: every file read and compared with R value by value, and reliability, regressions with robust and clustered errors and absorbed effects, binary models, the textbook tests and post-hoc comparisons, 59 million rows stacked, joined and summed, dates and times, survey weights, correlations with missing values and text functions run against R. The figures agreed to 10 to 16 significant digits, and where they did not the fault was R's (a probit stopped short, the far tail of the studentized range, a sum in floating point, a regressor absorbed by the effects). At the owner's word ("Record them") nine findings become open entries: files that are not text, of kinds the reader does not know (#464); the checker's type of a statistic by group (#465); two columns of one name and `names:` for delimited text (#466); a date and time as a panel's time (#467, A at 0.12.0, B at 0.13.0); Z0802's help in a plain regression (#468); R's and Stata's names for later functions and for names with two homes, and `zeff help` (#469); Python's `and`, `or` and `not` (#470); Excel files called damaged that are not (#471); and two help pages (#472). All are due at 0.12.0 except #467's option B. #339 gains the figures at ten times its benchmark's size, and #458 thirteen more columns read as text for its cause. Findings already planned are not entered: SPSS files, several files read by one `import` (#421), splitting a text column (#351, W2), tables saved as CSV (#335), a correlation's values (#294, #460), and the methods of later releases. No normative text changes.

## 26 December 2026 — zeff_open_decisions.md: two findings of a second test against R on the datasets folder (#473 and #474, new; #461 given more evidence)

The test of #464 to #472 was taken to the functions it had not reached, on thirteen files of the owner's datasets folder it had not used, on Zeff 0.11.0-dev (commit 2cf9383f) against R 4.6.0. It covered joins of every kind, reshaping, stacking, ranks, bins, sorting and the panel functions against dplyr, data.table and base R; twenty-two distributions at forty sets of parameters chosen for their tails; cross tables and their tests; and the checks after a fit (influence, Wald tests, the delta method, predictions, nested models) against `car` and `sandwich`. Everything agreed, row for row or to 11 to 16 digits. Where a distribution did not, the case was settled by an exact identity or by direct integration, and the fault was R's: `ptukey` and `qtukey`, `qf`, `qt`, `qhyper` and `qbeta` in the far tails. At the owner's word ("Record them") two findings become open entries: partial and semi-partial correlation (#473, 0.12.0), and six messages of joins, ranks, a fit's table and the help command (#474, 0.12.0). #461 gains two more tables refused and the advice of W0211. Findings already planned are not entered: the upper-tail quantile (L5, 0.12.0), noncentral distributions (#288), probabilities on the log scale (#173), and the methods of later releases. No normative text changes.

## 26 December 2026 — zeff_risk_register.md, the review at 0.11.0; zeff_open_decisions.md, the status at the close of release 0.11.0, and #475 (new)

The risk register gains its review at 0.11.0: no rating is changed and none is put to the owner. The early warning of R6 was seen (Arrow 60.2.0 changes the bytes of every Arrow file written, and the family stays at 60.0.0), and that of R9 again in time. The open-decisions register gains its status at the close: what was built as decided, what was taken as recommended and is the owner's to overturn, what he moved, and what is open with its release. One entry is new, #475, open for 0.12.0: the hash of a frame read from a file that Zeff saved follows the engine that saved it, seen when the version was set. No normative text changed.

## 26 December 2026 — zeff_open_decisions.md: five points of Zemp Lite found on 0.4.1, and its console brought forward to 0.5 (#476 and #477, new; #243, #245, #403 and #435 amended)

The owner raised five points on Zemp Lite 0.4.1, on an iPad and with an example study run, and decided them once shown a mockup, recorded as #476 for Zemp Lite 0.5: the projects screen's left pane no longer drawn over itself on a short window, and a project's row giving the count of its scripts; Script's bar with the script's name and **Open script ▾** at its left and the owner's order at its right, **Margin** for **Notes**; Data's bar with **Open frame ▾** and the count of frames, the size and the line at the grid's foot, a general example in **Keep rows where**, and no raised dots in the app's own words; Paper with no paper open laid out like the projects screen, under **Imported from the project**; and **Home** a button in Help. It amends #243 (a test at 1,180 × 640), #245 (a project's row and Data's bar) and #403 (points 1 and 9). At the owner's word the console of #435 moves from Zemp Lite 0.6 to 0.5, recorded as #477, which amends #435's release. No normative text changed.

## 26 December 2026 — zeff_open_decisions.md: distributions for teaching before 1.0 (#478, new; #99, #252, #288 and #448 amended)

The owner asked which further distributions should come before 1.0, for teaching, and recorded the proposal as #478: `mean()`, `variance()` and `sd()` on every distribution; `distribution.plot` with its shading, brought from 1.2; a discrete uniform as `whole: true` on `dist.uniform`; `dist.cauchy`, `dist.laplace`, `dist.pareto` and `dist.triangular`; `dist.mvnormal`, whose draws are a frame; and `ncp:` on `dist.chi2`. The noncentral chi-squared comes at 0.13.0 and the rest at 0.14.0; the Bernoulli, geometric, Erlang and standard Cauchy are help examples, and the other families wait until after 1.0. It amends #99 (section 4's new families), #252 (the rows of 0.13.0 and 0.14.0), #288 (all three noncentral distributions at 0.13.0) and #448 (Create data's discrete uniform). No normative text changed.

## 26 December 2026 — zeff_open_decisions.md: the releases before 1.0 restated to cover two textbooks (#479, new; #252, #357, #360, #368, #416, #418, #113 and fifteen others amended)

The owner had two textbooks set against the plan (Anderson, Sweeney and Williams, *Essentials of Statistics for Business and Economics*; Wooldridge, *Introductory Econometrics*), asked for a plan that covers every method they teach without removing anything planned before 1.0, and recorded it as #479. Zeff has six releases before 1.0.0 in place of four: 0.12.0 and 0.14.0 as they stood; 0.13.0 without its time series, its bootstrap and the audits' tests; a new 0.15.0, "Tests, resampling and teaching"; a new 0.16.0, "Time series, limited outcomes and systems"; and 0.17.0, "Understanding and examples", the former 0.15.0 without the R package and the examples page, which go to 1.1. Twenty-eight methods come before 1.0 that were in no plan or planned after it; `mixed`, `mle` and `gmm` stay after 1.0. It amends #252 and #357 (the line-up), #360 and #368 (the bridges at 1.1), #416 and #418 (the tests at 0.15.0), #113 (the rows brought forward), and the release named by #31, #61, #151, #155, #230, #271, #279, #318, #372, #373, #382, #433, #434, #463 and #467; the reader test of #230 is run at 0.16.0, where the last model arrives. No normative text changed: section 14 and the catalogue are amended at the opening of 0.12.0.

## 26 December 2026 — zeff_open_decisions.md: the reader test at 0.16.0 confirmed by the owner (#479 and #230 amended)

#479 had moved the reader test of #230 from 0.14.0 to 0.16.0, the last release that adds a model, by #230's own reasoning; the move was not in the plan the owner had been shown, and was recorded as the owner's to overturn. Asked, the owner confirmed it the same day: "Keep at 0.16.0". Point 9 of #479 and the rows of #230 and #479 say so. No normative text changed.

## 26 December 2026 — zeff_open_decisions.md: the releases before 1.0 reorganised, with multivariate methods, structural equations, penalized regression, splines and additive models (#480, new; #479 and thirty-six others amended)

The owner added five textbooks on multivariate methods and structural equations to the two of #479, took the three parts offered before 1.0 and asked for ridge, lasso and elastic net, additive models and splines beside them, then had the plan reorganised and recorded it as #480. Zeff still has six releases before 1.0.0, 0.12.0 to 0.17.0, now of one subject each: "Data and lists"; "Foundations, tests and resampling"; "Regression in full"; "Designs, panels and time"; "Measurement and multivariate methods"; "Structural equations, and the last look". Every step of 0.13.0 to 0.17.0 is listed in the entry with its source, tag and level, about 313 steps with 0.12.0. What every model uses is built first, at 0.13.0; one step on distributions moves there from 0.12.0; the reader test of #230 stays at 0.16.0, with a short second one at 0.17.0. The entries amended are #3, #23, #38, #56, #57, #61, #113, #120, #121, #230, #252, #271, #279, #318, #328, #333, #337, #340, #353, #354, #355, #357, #366, #372, #373, #382, #391, #401, #416, #417, #418, #444, #448, #463, #467, #478, #479. No normative text changed: section 14, the catalogue, the help contract and the testing handbook are amended at the openings of 0.12.0 and 0.13.0, as the entry says.

## 27 December 2026 — zeff_open_decisions.md: the browser's engine made smaller before it is cut into files, and how it is to be cut (#481, new; #224, #384 and #480 amended)

The owner feared that the engine's size would break the rules on size and on the time to load, and proposed help fetched apart and packages loaded by choice. A first plan was audited at his request and revised, and he had the revision recorded as #481. Measured on 0.11.0: this repository holds the engine's file for the browser to 5,000 kB at a low packing (91 per cent) where a visitor receives it packed tight (68 per cent); the first start in WebKit is at its goal of 2 s; the readers' file is at 87 per cent of its own limit; and the model packages built so far are four per cent of the file. Decided: at the opening of 0.12.0, as its first two steps of building, the browser's engine and readers' file built for small size with the numeric kernel crates for speed and the list of internal names left out, the identity check run on that build, and the help-like text still inside the start file sent with the help file; together about 70 per cent of the limit, with the conformance report unchanged in the build for size. The cut into files stays at step 2 of 0.13.0 (#480, point 8), after a trial of the cutting tool, along the tiers of section 8.1, with nothing for a user to choose; the native `zeff` stays whole. Which limits hold what is fetched after the start is put to the owner at the opening of 0.13.0. Nothing is built. No normative text changed: rule 7 of section 8.1 of the Engine and Project Specification is corrected at that step if the trial holds, as the entry says.

## 31 December 2026 — zeff_open_decisions.md: the owner's answers at the opening of release 0.12.0 (#482, new; twenty-three entries taken as recommended)

The owner opened release 0.12.0 with "Go, as recommended. Start step 1 with all 66 steps and every recommended answer". The register gains a status paragraph with the nine answers. The summary rows of #439 to #441, #445 to #447, #449, #458 to #460, #462 and #464 to #475 say that each is taken as recommended and name the step of 0.12.0 that builds it; of #467 option A is taken and option B stays open for 0.15.0. One entry is new: #482, the question #436 left for this opening, decided A: a table parted into very many groups by `by:` is not refused; its print is cut with a count and the whole table is had as a frame. No normative text changed.

## 31 December 2026 — zeff_engine_specification.md, section 14: the releases 0.12.0 to 0.17.0, the row of 1.0.0, the row of 1.1 and the lists after 1.0 (#357, #368, #370, #371, #479, #480)

The owner's decisions placed these amendments at the opening of 0.12.0. The paragraph above the table says that the functions of 1.0 arrive over seventeen releases and that the bridges follow 1.0. The row "0.12.0, Bridges" gives way to six rows, "Data and lists", "Foundations, tests and resampling", "Regression in full", "Designs, panels and time", "Measurement and multivariate methods" and "Structural equations, and the last look", as #480 has them, with a sentence saying where their steps are listed. "Why this scope" names the hard pieces that now come before 1.0. The row of 1.0.0 loses Scoop, the GitHub Action and the extension interfaces (#370). The row of 1.1 gains the bridges (#479), the page of the article's examples (#368), R's own files and `render` (#371), and loses the readers of SPSS and SAS files and `unnest` (0.12.0), the bootstrap and the thread pool (0.13.0), the HTML reader (dropped, #370) and data from APIs (2.1, #371). In the table after 1.0 each function that now comes before 1.0 has left the list of its row, 93 catalogue rows in all; the engine work of 1.6, 1.7, 1.12 and 1.19 follows; `outer`, `apply` and `scalability` join the rows of 1.15 and 1.26. A new paragraph says that the owner has regrouped the twenty-nine releases after 1.0 into fifteen (#357) and that the table keeps the numbers of 11 November 2026 for what stays after 1.0 until release 1.1 is planned, as #371 has it.

## 31 December 2026 — zeff_engine_specification.md, sections 8.2, 8.7 and 9.2: the counts and lists that follow the catalogue, and the import cache's list

Section 8.2: the last cell of each package's row and the totals are those of the catalogue as amended, 385 rows in 1.0 (286 built, 99 planned for 0.12.0 to 0.17.0), 302 on the roadmap, 687 in all; the sentence on packages with no function says which gain their first before 1.0; the focus of `latent` names 0.16.0 and 0.17.0. Section 9.2: each package's header carries the new counts, a function placed before 1.0 leaves its "Roadmap, by release" line, and a line "Planned before 1.0, by release" lists it. Section 8.7: the import cache's list names SPSS and SAS from 0.12.0 and R's own files from 1.1, without HTML.

## 31 December 2026 — zeff_language_reference.md, sections 3.6, 4.3 and 6.1: SPSS, SAS and `unnest` at 0.12.0, and no reader of HTML tables (#357, #370)

The rows of SPSS and SAS in the table of formats give 0.12.0 as their release. The row of HTML tables is taken out: #370 dropped the reader, and the engine already says that no release is planned to read them. `unnest` arrives at 0.12.0 in the row of JSON and in the table of opaque columns. `save` writes SPSS `.sav` and `.zsav` from 0.12.0. Labels come from SPSS and SAS files from 0.12.0.

## 31 December 2026 — zeff_functions.csv: 93 rows placed before 1.0 and nine rows entered (#233, #240, #241, #253, #357, #480)

Each catalogue row that a table of #480 names is given its release, 0.13.0 to 0.17.0, and the status `planned`, with a note of the release it had; `unnest` is given 0.12.0 (#357). Two of the 93 are rows of further options: of `predict` and of the families of `glm` (0.14.0). Nine rows are new: `cross` in `core` and in `data`, `subsets`, `expand`, `rescale` and `values` for 0.12.0 (#233, #240, #241, #253), and `outer`, `apply` (1.15) and `scalability` (1.26) as names kept for later releases. A method that #480 names only in words keeps its row until the opening of its release, where its name is put to the owner. The rows of functions that are built (`add`, `map`, `merge`, `summary` and the others of #233 to #241) are amended at the step that builds each option, with the help page, since the registry's build holds a built function's row to its signature. `zeff help did` now answers "arrives with release 0.15.0".

## 31 December 2026 — zeff_risk_register.md, R4: the note of the opening of 0.12.0

R4 gains a dated note: the SPSS and SAS readers come at 0.12.0 and are the engine's own, in Rust, so ReadStat's path to the browser needs no spike; the two files' sizes at the opening; and the steps of 0.12.0 and 0.13.0 that make room. No rating changes.

## 31 December 2026 — zeff_risk_register.md, R4: the figures after step 2 of 0.12.0

The note of the opening of 0.12.0 gains a sentence with the sizes of the browser's two files as step 2 leaves them (3,689 kB and 1,885 kB, 74 and 75 per cent of their limits) and the speed given for them. No rating changes.

## 31 December 2026 — zeff_risk_register.md, R4: the figures after step 3 of 0.12.0

The note of the opening of 0.12.0 gains a sentence with the size of the browser's start file as step 3 leaves it (3,548 kB, 71 per cent of its limit) and the size of the help file, which grew by what left the start file. No rating changes.

## 31 December 2026 — zeff_language_reference.md, sections 3.1, 3.4 and 3.6: `features` reserved

The word `features` joins the words reserved for later use, for the block that prepares data for a model (zeff_open_decisions.md, #353; release 0.12.0, step 4a). Section 3.1's rows on calls and on reserved words, the grammar's line on KEYWORD in section 3.4 and section 3.6's row on reserved names now count 29 words, eleven of them for later, and section 3.6 says from which release the word is reserved and why.

## 31 December 2026 — zeff_open_decisions.md: #353 and #470 built

The index rows of #353 and #470 gain what step 4a of 0.12.0 built: the word `features` reserved, and Python's `and`, `or` and `not` answered by Z0315. The specification has no text on the three words (#470 asked for none); the page of Z0315 names them.

## 31 December 2026 — zeff_engine_specification.md, section 12: what completion offers after a dot, and how names are matched

The row "Completion" of the table of the language server gains what #299 decided and step 4b of 0.12.0 built: what follows a dot after a name the script binds only further down and after a value of no type, that names are matched by their beginning and then by the starts of their words, and that a name is not offered inside its own `let`. The row said nothing of any of the four. The index row and the section of #299 in zeff_open_decisions.md gain that it is built.

## 31 December 2026 — zeff_language_reference.md, section 3.7 (Conversions): an Int joined with a Float becomes a Float

The row "Int → Float" gains a sentence saying that at a join the Int becomes a Float, as it does where a project function is entered: in a list written out, a comprehension, an `if`, a `case`, the values of a mapping and what `append` gives. The row called the change implicit at "list and `case` joins" and did not say that the value changes, and the engine kept each value as written (#440, taken as recommended at the opening of 0.12.0 and built at step 5a). The index row and the section of #440 in zeff_open_decisions.md gain that it is built.

## 31 December 2026 — zeff_language_reference.md, section 5.3 (Types) and the row of Z0225: a declared type is held when the script runs

The row "Types" of section 5.3 gains the sentences #439 asked for: each argument of a project function is held to the declared type of its parameter by what the value is (Z0401 at the call), and what the body gives to the declared result (Z0225 at the call). The row of Z0225 in the list of codes gains that it is raised at the call when the script runs. Before, the declared types were held by the checker alone, and a value it could not type passed them (#439, taken as recommended at the opening of 0.12.0 and built at step 5b). The index row and the section of #439 in zeff_open_decisions.md gain that it is built.

## 31 December 2026 — zeff_open_decisions.md, #449: built, with no change to the normative text

The index row and the section of #449 gain that it is built at step 5c of 0.12.0. Section 7.2 of the Language Reference already said that a transformation keeps its written form; the engine now does so for an item of `interact`, and no sentence of the two volumes changes.

## 31 December 2026 — zeff_language_reference.md, section 3.8 (Printing): a column across the line, and a hundred plain items of a list

The row of `Column<T>` is rewritten as #253 decided and its deadline, the opening of 0.12.0, asks: the values across the line as R prints a vector, with the position markers, the one width and the one number of decimals, text in double quotes, up to 100 values. The row of a list keeps its brackets (#334, item 2) and gains that up to 100 items show where every item is a plain value. How the two decisions are fitted together is the new #483.

## 31 December 2026 — zeff_open_decisions.md, #483: a list beside a column, once a column prints across the line

New entry, decided by the recommended option under the owner's standing rule. #253 and #334 (item 2) both speak of how a list prints; a column takes #253's layout and a list keeps #334's. The index row and the section of #253 gain that the print of a column is built at step 6a of 0.12.0.

## 31 December 2026 — zeff_help_examples.md, the page of `dist.normal`: its draws in the new layout

The five draws under `dist.normal(mean: 100, sd: 15).draw(5, seed: 42)` are shown across the line under their heading, `[1] 107.4  93.1 104.8 122.9  96.5`, as section 3.8 now prints a column (#253, built at step 6a of 0.12.0). The numbers are the page's own, unchanged.

## 31 December 2026 — zeff_functions.csv, row 710 (`values`): built, and its Stata entry corrected

The row's status becomes `implemented` and its layer `Rust` (release 0.12.0, step 6b). Its column of equivalents read "R f$x, dplyr::pull(); Stata none", which the engine took for a Stata command called `none`, so that a script calling `none(...)` would have been told that Stata's `none` is `values`. Stata has no counterpart, and a row with none names R alone, as the other rows do: "R f$x, dplyr::pull()". An error found while coding.

## 31 December 2026 — Language Reference, sections 3 and 6, and Engine Specification, section 8.2: `values` named among the frame's methods

Open decision #253 added `f.values(x)`, built at step 6b of 0.12.0. The Language Reference names it in the row on indexing ("or by the frame method that takes the name bare, `wages.values(lwage)`") and in the Look row of the table of the `data` package. The Engine Specification moves it from the functions planned for 0.12.0 to the list of frame functions. The counts of section 8.2 are brought up at the close of the release, as at every release.

## 31 December 2026 — zeff_open_decisions.md, #253: a note that `f.values(x)` is built

A paragraph under #253 says what was built at step 6b and how it is held. No decision is changed.


## 31 December 2026 — Language Reference, section 11.1 (the row "Repeated warnings"), with sections 5.2, 5.4 and 5.6: one line for each kind of warning or note

The row said only that a warning raised many times "prints once with its count and the first few cases". It is renamed "Repeated warnings and notes" and now says what the engine does: a message raised word for word in several passes is said once with the count (built at 0.8.0 and 0.9.0, #149, and never written into the row), and, from step 7 of 0.12.0, a statement that raises three or more messages of one kind prints one line with the range of each number that differs and the count (#420, point 6, a decision of the owner's; its words are #484). Section 5.2 gains the row "Warnings and notes" in the table of the loop, section 5.4 a sentence on what the script writes with `warn` and `note`, and section 5.6 a clause that points to the row. Section 10.2 shows no repeated message and is not changed.

## 31 December 2026 — zeff_open_decisions.md, #484: the one line a statement prints for a kind of warning or note

New entry, decided by the recommended option under the owner's standing rule: from three messages of a kind, the range as "1 to 9", the count as "894 times in 999 passes", and "in each of 999 passes" where a loop's message read "the same for each of 999 passes". The index row and the section of #420 gain that point 6 is built at step 7 of 0.12.0, and that the way to leave out the notes of a function's own body is #284, built at 0.11.0.

## 31 December 2026 — Language Reference, section 6.1: the readers of SPSS and SAS files are the engine's own, and which SPSS variables are categories

The sentence after the table of formats gave "ReadStat for SPSS and SAS" as an example of a permissively licensed reader. The readers are the engine's own, written in Rust (the opening of 0.12.0, `docs/releases/0.12.0.md`; #406 keeps C code out of the engine), so the sentence now names `calamine` alone and says that the readers of Stata, SPSS and SAS files are the engine's own. The row of SPSS said "nominal and ordinal measurement levels as categories"; it now says a nominal or ordinal variable is a category where every one of its values has a label, and that the others keep their codes with the labels and the level beside them (#485). The sentence is corrected because it was no longer true; the row because it did not say what a nominal text without labels becomes.

## 31 December 2026 — zeff_open_decisions.md, #485: which variables of an SPSS file are read as a Category

New entry, decided by the recommended option under the owner's standing rule: a Category where the level is nominal or ordinal, the variable has value labels and every value in the file has one, the labels distinct; the levels in the order of their codes, ordered where the level is ordinal; any other variable keeps its codes with its labels and its level in the metadata.

## 1 January 2027 — zeff_open_decisions.md, #486: the website redrawn, its home page a study the reader changes

New entry, decided by the owner ("Record it") on the second mockup: the home page is a study on the dataset `staff`, changed by pressing the variables of its causal graph, and one number is followed from the graph to the paper, to R and to `zeff verify`; ten main pages and one for each function; built at 1.0.0. The index rows and the sections of #221 (its layout replaced, its headline and its rule of true output kept, its line on Stata not used, being untrue) and of #146 (no watermark on the website) say so. No normative text changes.

## 1 January 2027 — zeff_open_decisions.md, #487: a SAS transport file that holds several tables

New entry, decided by the recommended option under the owner's standing rule: `import` reads the first table of a transport file and a note names them all (release 0.12.0, step 9c), and `table:` names another by its name in the file (step 9e). The row of SAS in the table of formats of section 6.1 of the Language Reference is amended at step 9e, when the option exists. No normative text changes now.

## 1 January 2027 — zeff_open_decisions.md, #486: the reasons to use Zeff and Zemp on the website

The entry and its index row gain what the owner asked to be added to the mockup ("Record it"): one sentence under the headline, five reasons to use Zeff on the home page and five to use Zemp on its page, each with a way for a reader to check it, and under each table a line on what is not there yet; with the rules that each reason is true of the release the site advertises and that no reason says no other program does the same. No normative text changes.

## 1 January 2027 — zeff_functions.csv, row 97 (`import`): the usage names `catalog:`

The usage of `import` gains `catalog: Str`, after `records:`, at step 9d of release 0.12.0, where the option is built. The row of SAS in the table of formats of section 6.1 of the Language Reference has named `catalog:` since #357; the catalogue's usage had not followed it, and the help contract holds every parameter of a function to that usage. No other text changes.

## 1 January 2027 — zeff_open_decisions.md, #488: reliability, validity and common method variance in one check

New entry, decided by the owner ("Record it") on a plan with four recommended answers: `validity_check` prints the reliability and validity of a fitted `cfa` or `sem`, common method variance and the modification indices, in place of `composite_reliability`, `ave`, `fornell_larcker` and `htmt`; `method_variance` comes from after 1.0 to 0.17.0, with marker questions as its default; 0.17.0 has 49 steps, its step 31 made six. The index rows and sections of #57, #113, #358 and #480, and the section of #417, say so. No normative text changes; the catalogue and the Engine and Project Specification follow at the opening of 0.17.0.

## 1 January 2027 — zeff_language_reference.md, section 6.1: the row of SAS names `table:` and the value labels

The row of SAS in the table of formats read "`catalog:` for formats" under the options and "Labels; date formats applied" under what is kept. It now reads "`catalog:` for formats; `table:` for one of the several tables of a `.xpt`" and "Labels; date formats applied; value labels from the formats catalogue". Decision #487 (option A, by the recommended option) gave a SAS transport file of several tables the option `table:` and set its amendment of this row for step 9e of release 0.12.0, when the option exists; the value labels have been read since step 9d. The catalogue's usage of `import` has carried `table: Str | Int` since the plan of formats was drawn, for the tables of an HTML page at 1.1 too; at 0.12.0 the option takes a name, and whether it may also be a number stays the owner's to say (#487). No other text changes.

## 1 January 2027 — zeff_open_decisions.md: decision #489

Factor analysis and structural equation models were planned in full by the owner and settled with the recommended answers: six steps more (0.16.0 has 51, 0.17.0 has 54); chi-square printed with Swain's correction for small samples beside it; composite reliability as the squared correlation of the score with its factor; moderation between two factors before 1.0; ordered items in `cfa` and `sem` at 1.5 in place of 1.15; a model block that may begin with another; the dataset `burnout`. The index rows and sections of #58, #113, #357, #480 and #488 say so. No normative text changes; the catalogue, the Engine and Project Specification and section 7.4 of the Language Reference follow at the openings of 0.16.0 and 0.17.0.

## 1 January 2027 — zeff_functions.csv, row 124 (`save`), and Language Reference, section 6.1, "Saving"

The catalogue row of `save` read "and SPSS from 1.1", an error found while coding step 10b of release 0.12.0: the Language Reference, section 6.1, has said "SPSS `.sav` and `.zsav` from 0.12.0" since the plan of #357, and the row had not followed. It now names SPSS among the formats written, "`.sav` or `.zsav` with labels, missing codes and measurement levels, from 0.12.0". Both places listed the formats that `import` reads and `save` does not write as OpenDocument, JSON and fixed-width files, a list written before the readers of steps 8c and 9 of this release arrived. Both now name SPSS portable files and SAS files too, which `save` refuses by name under the same rule (#370, item 5).

## 1 January 2027 — zeff_open_decisions.md: decision #490

The path diagram of `cfa` and `sem` was planned in full by the owner and settled with the nine recommended answers: colour, shade, width and dashes with one meaning each and a key; every part movable, its place kept by the script; items folded and correlations in a table when there are many; groups, people in teams, one source or several, and moderation on the same diagram; a model that cannot be estimated refused, with the parameters that cannot be told apart; RMR and sixteen more measures in `fit_measures`, and the five largest residual correlations in the main print; standard errors for people in teams at 0.17.0; two-level `cfa` and `sem` at 1.5. Five steps more: 0.17.0 has 59. The index rows and sections of #58, #113, #121, #194, #350, #357, #358, #480, #488 and #489 say so. No normative text changes; the catalogue and the Engine and Project Specification follow at the opening of 0.17.0.

## 1 January 2027 — Engine and Project Specification, section 2.1 (the WebAssembly row), and Language Reference, section 11 (Z0723)

Both sentences listed what the readers' file of the browser's build reads as "Parquet, zstd in an Arrow file, and Excel and OpenDocument workbooks". Decision #454, taken at 0.11.0 for 0.12.0, moves every Arrow file a script imports to the readers' file, so that a stop of the Arrow reader on a damaged batch ends the readers and not the engine. The entry said "No normative text changes", which overlooked these two lists: an error found while coding step 11 of release 0.12.0. Both now read "Parquet, Arrow, and Excel and OpenDocument workbooks". The behaviour of the native engine is unchanged, and so is every other sentence.

## 1 January 2027 — Language Reference, section 4.1, the row Import, and section 11, "Checking before running"

Decision #458 (option A, taken as recommended at the opening of release 0.12.0) is built at step 12a, and the row is amended as the decision says. It read "a column guessed as Int from its first 1,000 rows is read as Float when a later row holds a decimal". It now says first how a type is guessed: from the first 1,000 rows, and for a column with no value in them from its first 1,000 values further down, with a note naming the column and the row of its first value; and that a column with no value in any row is `Str`, with a note. The sentence on a decimal in a column guessed as Int stands, without the count of rows, since for such a column the guess is of values. The rows of Z0606 (section 11) and of delimited text (section 6.1) speak of the type "guessed from the first 1,000 rows" in passing and are left as they are. Section 11, "Checking before running", said that the check of a script reads "the first 1,000 rows of a CSV": it now adds "and for a column with no value in them the rows down to its first 1,000 values", since the check must give the types the run gives. The names and types stay cached in `.zeff/schemas/`, so a file is walked so once for each change of it.

## 1 January 2027 — Language Reference, section 3.8, the rows `DateTime` and CSV reading, and section 4.1, the row Import

Decisions #459 and #466 (option A of each, taken as recommended at the opening of release 0.12.0) are built at step 12b, and the rows are amended as the decisions say. The row `DateTime` read "ISO 8601 text with an offset is converted to UTC and noted (W0702)". It now says that an offset other than zero is converted with the warning, which counts the values converted and those alone, and that text ending in `Z` or in an offset of zero is UTC already and is read as it stands, `import` counting such values in a note with no warning. The row Import gains the list of `names:` for delimited text: it replaces the names of the header, or with `header: false` names the columns of a file without one, and a list of another length than the file has columns is an error (Z0401) with both counts. The row CSV reading said "a repeated header name is an error (Z0605)", which stands, and now points to that list, as the help of Z0605 does. The catalogue's usage of `import` has had `names: keep | snake | List<Str>` since fixed-width text (#414) and does not change. The pages of W0702 and Z0605 follow; the page of W0702 had also said that the `time` package of release 0.3.0 brings `to_timezone`, an error found while coding: the function is on the roadmap after 1.0 (Engine and Project Specification, section 5), and the sentence now says that a `DateTime` carries no zone in 1.0.

## 1 January 2027 — zeff_open_decisions.md, #491: `names:` with a list for a workbook

New entry, raised by step 12b of release 0.12.0 and decided by the recommended option under the owner's standing rule: the list of `names:`, which #466 gave to delimited text, names the columns of an Excel or OpenDocument sheet too, since the reader of workbooks refuses a repeated name with the advice #466 found wrong for text, and R's `readxl` takes the names in the call. It is built at step 12c, or a part split from it, and the row Import of section 4.1 of the Language Reference is amended then. No normative text changes now.

## 1 January 2027 — zeff_open_decisions.md, #492: a text file that ends with the Ctrl-Z characters of DOS

New entry, raised by step 12c of release 0.12.0 and decided by the recommended option under the owner's standing rule: every Ctrl-Z that ends a file of delimited or fixed-width text is passed over with a note of their count, as `data.table::fread` passes over them (run in R on seven made files). The rule of #464, built at the same step, calls a control character in a file's first 64 KB a sign that the file is not text, and this is the one such character that ends a true text file. Built at step 12c.

## 1 January 2027 — Language Reference, section 3.8, the rows Encoding and CSV reading; section 6.1, "Readers"; section 12, the row Z0612

Decision #464 (option A, taken as recommended at the opening of release 0.12.0) is built at step 12c, with #492. The decision's own note said that no normative text changes and that the pages of Z0608 and Z0612 change at the step. Three places of the Language Reference would then have said what the engine no longer does, so they are amended to the decision's words. The paragraph "Readers" said that a file whose first bytes say nothing is read as delimited text. It now adds that a file to be read as text, with no `format:` to say so, whose first 64 KB hold a NUL byte or a control character other than tab, line feed, carriage return and form feed is not text and is refused (Z0612) with the byte named, that a file in UTF-16 is not so judged, and that `format:` naming text reads the file with a note; and it names a program, a dBase table, a shapefile, a netCDF and an HDF5 file among the files refused by what they are. The row Z0612 of section 12 names the same two cases. The row Encoding of section 3.8 says that Z0608 suggests `encoding:` only for a file that may be text. The row CSV reading says that the Ctrl-Z characters that end a text file of DOS are passed over with a note (#492).

## 1 January 2027 — zeff_open_decisions.md: decision #493

The editing of plots by hand was planned by the owner, for after 1.0 and for Zemp Desktop only. A plot's look, or that of one mark in it, is changed by pointing and written as Zeff through one new method, `style`; its values, bins and positions cannot be changed. Zeff's part is placed at 1.7, the release of graphics, and the editor in the Zemp Desktop release that carries it. No release before 1.0 gains a step. The index rows and sections of #122, #350, #357, #443 and #490 say so. No normative text changes; the catalogue, the Language Reference and the Zemp Specification follow when 1.7 is planned.

## 2 January 2027 — zeff_open_decisions.md: decision #494

The matrix functions were listed in full, and the owner took the plan: twenty-seven functions, five of them named before and twenty-two new, in a package of their own, `algebra`, with one `decompose` for the five decompositions. They are built at 0.13.0, where `outer` and `apply` also move from 1.15, and the eigenvalues of a matrix that is not symmetric at 0.15.0. 0.13.0 gains two steps (57) and 0.15.0 one (44). The index rows and sections of #233, #272, #294, #357, #479 and #480 say so. No normative text changes now; point 5 of section 4.3 of the Language Reference, which places the two types at 1.15, and the catalogue follow at the opening of 0.13.0.

## 2 January 2027 — Language Reference, section 4.1, the row Import; section 6.1, the row Excel

Decision #491 (decided by the recommended option on 1 January 2027) is built at step 12d of release 0.12.0, and its own note said that the row Import is amended to name workbooks when the option is built. The sentence on `names:` with a list, which gave the list to delimited text, now gives it to an Excel or OpenDocument sheet too, whose first row it replaces, and says that the count is that of the sheet or of its `range:`. Decision #471 (option A, taken as recommended at the opening of release 0.12.0) is built at the same step. Its note said that no normative text changes; the row Excel of section 6.1 says what is kept of a workbook, and now adds that a row whose number is not written in digits is read by its place among the rows, with a note, so that the row does not promise less than the reader gives. The page of Z0612 says what an XML spreadsheet of Excel 2003 is told, and the help of `import` carries both.

## 2 January 2027 — Run record, sections 2, 8 and 15: the member `changes`

Decision #393 (14 December 2026) has each change a script makes to a file or a folder kept in the run's record, and step 13b of release 0.12.0 builds it. The record gains one member, `changes`, with a line for each file or folder moved, copied, removed or made: what was done, the path, where it went, the hash of the file taken away and of the file put there, and whether what was taken away was there before the run began. Section 1 allows a member to be added to version 1, and a record made before has none and reads as one with no change. Section 8 also says how two runs are compared by their changes, as a run from nothing would make them, so that a script which clears away what its last run left is not said to differ from its own first run. Section 15 names the member among those a reader may rely on.

## 2 January 2027 — Language Reference, section 6.1, the row Import; section 8, the row of Z0704; section 12, the rows of Z0712 to Z0715 and of Z0609; zeff_functions.csv, the row of `import`; zeff_open_decisions.md, #421

Decision #421 (19 December 2026) said that section 6.1 and the catalogue row of `import` gain the pattern, the list, `max_files:` and the `file` variable, and that the rows of Z0715, Z0609 and Z0704 are amended, at the step that builds it. Step 14a of release 0.12.0 builds points 1 to 6 and 9, and the text is amended to the decision's words. The row Import gains the pattern and the list, the order in which the files are read, the rule for options, the variable `file`, the matching of variables, the types, the labels, the note and the limit, with what the step settled where the decision was silent (a name that begins with a dot, the lock file of an open workbook, a variable with no value in one file, a panel declared alike in every file). The row of Z0704 gains the refusal of a call that names more files than its limit. The row of Z0715 gains a pattern that fits no file. The row of Z0609 gains the files of one `import`, and says how `append`'s message now tells its two frames apart. The catalogue row of `import` gains `max_files: Int` in its usage and the stack in its description. Its description also said that SPSS and SAS files are read "from 1.1", which steps 8 and 9 of this release made untrue, and the two are moved to the formats read. Decision #421 gains a paragraph, *Built*, that says which points step 14a builds and which wait for step 14b.

## 2 January 2027 — Language Reference, section 6.1, the row Import and the paragraph on packed files; section 8, the row of Z0704; section 12, the rows of Z0712 to Z0715 and of W0707; zeff_functions.csv, the row of `import`; zeff_open_decisions.md, #421

Step 14b of release 0.12.0 builds points 6, 7 and 8 of decision #421, and the text is amended to the decision's words. The row Import gains the files of a zip archive named by a pattern in `file:`, how such a pattern is matched, and what the variable `file` holds for them; the memory budget over files read together (nine times their size before the call, a ninth of the budget for what the files of an archive unpack to, and the stack beside its frames once the files are read); and what a run keeps of a pattern's files. The paragraph on packed files names the pattern. The row of Z0704 gains the three counts. The row of Z0715 gains a pattern in `file:` that fits no file of an archive. The row of W0707 gains one case that the decision does not name: a run gives the warning for a file that a pattern matched when the script last ran and that is gone. Without it the run would read fewer rows than before and say nothing, which point 8 exists to prevent. The catalogue row of `import` names the pattern in `file:`. Decision #421 gains a second *Built* paragraph.

## 2 January 2027 — Engine and Project Specification, section 2 (the project file, the rows Scripts and Recorded runs), section 2.1 (the rows of `zeff run` and `zeff check`, Verifying and replicating) and section 8.3, point 5; Language Reference, section 12, the row of W0710; Run record, sections 2, 10 and 15; zeff_open_decisions.md, #395 and #475

Decision #395 (14 December 2026) said that section 2.1 gains the key at the step that builds it, and step 15 of release 0.12.0 builds it. The project file gains `run`, a list of the project's scripts in the order they run. The row Scripts says what may be listed and what follows the list. The row of `zeff run` says what the command does with no script named where a list is there: each script a whole run, named as it begins, the first failure ending the command, a missing script refused before any runs, and one object a line under `--format json`. The row of `zeff check` says that every listed script is checked, and that two scripts listed with the writer first are not named by W0710, which its row in section 12 of the Language Reference says too. Verifying and replicating says which script runs first among those free to run, and that a list which runs a reader before its writer is refused at the export. The run record's page gains the member `order`, present only in the record of a project that lists its scripts, in the table of section 2 and among what a reader may rely on in section 15. Section 1 of that page allows a member to be added to version 1.

Decision #475 (taken as recommended at the opening of 0.12.0) is built at the same step, and its cause was read first, as the entry asked. Section 8.3, point 5, gains the sentences that say it: a file `save` writes as Arrow or Parquet names its engine, so its bytes change with the engine, and the frame read from it is known in `source` by the file's path alone, so that a result's hash names no engine for a script that reads back what it saved. Section 10 of the run record's page, which promises that a result's hash names no engine, gains the same sentence. Both register entries record what was built.
