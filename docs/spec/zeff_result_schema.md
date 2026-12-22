# The Zeff result schema, version 1

This page says how Zeff writes a result: the value a statement gives, whether a number, a frame, a printed table or a list. It is for anyone who reads a result in another tool, and for Zemp, which reads results in this form and never the engine's own structures.

The page is published with Zeff 0.11.0. It belongs to the Engine and Project Specification, section 8.3, point 5: "results as Arrow tables plus a JSON description of their type". The run record's result hashes and the result cache are built on it.

## 1. The rule of the schema

A result is one description and any number of tables, none included.

- The description is a JSON object in UTF-8. It says what type the value is and holds everything of the value that is not a column of data.
- A table is an Arrow file of the Zeff Parquet profile, version 1 (`zeff_parquet_profile.md`): every column under its type's extension name, with its labels, levels and metadata. The description names a table by its number, counted from 0.
- As files, the description is `result.json` and table `k` is `table-<k>.arrow`. These are the public files of a result.
- The hash of a result is taken of its public files and of nothing else. Each file is hashed by itself with BLAKE3: `result.json`, then `table-0.arrow`, `table-1.arrow` and so on. The 64 hexadecimal digits of each hash are written as a line, in that order, each ended by a line break, and the hash of the result is the BLAKE3 hash of those lines. A tool that holds the files takes the hash with any BLAKE3 program. A frame whose Arrow file has been hashed once need not be read again for the hash of a result it is the table of.
- A fitted model, a plot, a formula, and a test that leaves something for a call that follows it, has a state beside them: `state.json` and `state-<k>.arrow` (section 13). The state is the engine's own and no part of the schema.

A value that is written is read back as the same value: every number to the last bit, every text, every frame with its columns' types, levels, labels and declarations. The files of one value are the same bytes on every machine and from every engine of one version of the schema, so the hash of the files is a hash of the value.

The version is the member `zeff_result`. A member may be added to a type of version 1, and a reader passes by a member it does not know. No member of version 1 is removed or changes its meaning. A type may be added, and a reader that does not know a type refuses the value. The version changes only with an edition of the language.

Until Zeff 1.0 the language is in its preview edition, and so is this schema: a release may change it, and its notes then say what changed.

## 2. The description

```json
{
  "zeff_result": 1,
  "tables": 1,
  "value": {
    "type": "Frame",
    "name": "wages",
    "rows": 18412,
    "variables": 11,
    "table": 0
  }
}
```

| Member | Value |
|---|---|
| `zeff_result` | The version of the schema, the number `1` |
| `tables` | How many tables the result has |
| `value` | The value: an object whose `type` names its type (section 3) |

Every table belongs to one part of the value, and no table is named twice.

The engine writes the members in the order this page gives them, two spaces to a level, a list of plain values on one line, and a line break at the end. A reader takes the members in any order and any spacing.

**Numbers.** A whole number is written in full, and an Int is any whole number of 64 bits, so a reader must not pass it through a floating-point number: `-9223372036854775808` is an Int. A Float is written as the shortest decimal that reads back as the same 64-bit number, always with a point or an exponent: `0.1`, `4.0`, `1e300`, `-0.0`. The three values JSON has no number for are written as the texts `"NaN"`, `"inf"` and `"-inf"`. A value that is not a number has no sign and no payload in the schema.

## 3. The types

Each value is an object with the member `type` and the members of its row.

| `type` | Members | Notes |
|---|---|---|
| `Nothing` | none | What a statement gives that gives no value |
| `NA` | none | A missing value |
| `Bool` | `value` | `true` or `false` |
| `Int` | `value` | A whole number of 64 bits |
| `Float` | `value` | A number, or one of the three texts of section 2 |
| `Str` | `value` | Text |
| `Date` | `value`, `text` | `value` is the days since 1 January 1970. `text` is the date as Zeff prints it, `1969-12-31`, for a reader's eye, and a reader of the schema goes by `value` |
| `DateTime` | `value`, `text` | `value` is the microseconds since the first moment of 1 January 1970, in UTC. `text` is as for a Date |
| `Frame` | `name`, `rows`, `variables`, `table` | `name` is the name the frame was bound to, or `null`. `table` is the frame itself (section 4) |
| `Column` | `of`, `length`, `table` | `of` is the column's type as the language names it, `Float` or `Category`. The table has the one column `value` |
| `Table` | `title`, `before`, `columns`, `rows`, `cells`, `rules`, `after`, `more`, `behind` | A printed table (section 5) |
| `List` | `length`, and either `items` or `of` with `table` | `items` are the values in order. A list of more than 64 items, all of one of the types Bool, Int, Float, Str, Date and DateTime or missing, is written as a table of the one column `value`, and `of` names the type. A list with a Float that is not a number is always written as `items`, since a Float column holds none |
| `Range` | `from`, `to` | A range of whole numbers, `2..5`, as its two ends, both included. It has no item when `to` is before `from`. Its items are never written, however many |
| `Record` | `fields` | A list of objects, each a `name` and a `value`, in the record's order |
| `Mapping` | `entries` | A list of objects, each a `key` and a `value`, both values, in the mapping's order |
| `Var` | `name` | The name of a variable, as `vars(wage)` gives one |
| `Vars` | `names` | A list of variable names |
| `Word` | `word` | A word of an option, such as `robust` |
| `Term` | `name`, and `state` where it has one | A term of a model as it is written, such as `educ:female` or `log(wage)`. A term that is an expression has a state (section 13), and a term by its name has none |
| `Type` | `name`, `format` | A type's name as the language writes it. `format` is the format of a Date or DateTime type, or `null` |
| `Distribution` | `family`, and the members of its kind | Section 6 |
| `Fit` | `kind`, `coefficients`, `summary` and the members of section 7 | A fitted model |
| `TestResult` | `method`, `statistic`, `p_value` and the members of section 8 | The result of a test |
| `Plot` | `scene`, `summary`, `state` | A plot (section 9) |
| `Formula` | `text`, `outcome`, `terms`, `intercept`, `state` | A model formula (section 10) |
| `Terms` | `terms`, `state` | Terms as `fe:` takes them: each as it is written, in order |
| `Instruments` | `endogenous`, `excluded`, `included`, `state` | What `instruments:` takes: three lists of terms, each term as it is written |
| `Expr` | `text`, `state` | An expression over the variables of a frame, as it is written, such as `educ / exper` |
| `Dag` | `nodes`, `edges`, `latent`, `selected` | A causal graph (section 11) |
| `Fn` | `package`, `name`, `signature`, `arity`, `rest`, `script`, `captured` | A function as a value (section 12) |
| `Failed` | `code`, `message`, `line`, `file` | What `attempt` keeps of a failure: the diagnostic's code and message, the line, and the file when the line is in a module of `functions/`, which is `null` when it is in the script that ran |

These are all the types of a value of the language. The engine writes every value a script can give.

A value may nest 100 deep: a value in a list is 2 deep. The engine writes none deeper and reads none deeper.

## 4. The tables

A frame's table is the frame, as `save` writes one to an Arrow file. The file says nothing of what lies under a missing value: it has zeros under a missing number, date, time or true-or-false value, no bytes under a missing text, the first code under a missing category, no items under a missing list, and missing fields under a missing record. Equal frames are then one file, with one hash, however they were made. Its columns carry their types, the levels of a category in their order, the labels, the units and the declarations. A panel declaration and the frame's source are in the file's own keys. `rows` and `variables` in the description repeat what the table has, so a reader can say how large a frame is without opening the table.

A table holds the rows of its frame and nothing of any other: a frame that is a part of a longer one is written as its own rows alone.

The table of a column and of a long list has the one column `value`, of the type `of` names.

## 5. A printed table

A value of type `Table` is what a function such as `describe` or `tabulate` prints: a title, lines, headed columns of text, and sometimes further tables under it.

| Member | Value |
|---|---|
| `title` | The title, which may be empty |
| `before` | The lines printed above the columns |
| `columns` | A list of objects, one for each column: its `name`, the heading, and its `align`, `"left"` or `"right"` |
| `rows` | How many rows the table has |
| `cells` | The number of the table that holds the cells, or `null` when no row has a cell |
| `rules` | The rows before which a rule is drawn, counted from 0 |
| `after` | The lines printed below the columns |
| `more` | The tables printed under this one, each a value of type `Table` |
| `behind` | The table as data, a value of type `Frame`, or `null` for a table that is only printed |

The cells are text, as they are printed. Their table has the text columns `c1`, `c2` and so on, as many as the longest row has cells, and one row for each row of the printed table. A row with fewer cells ends in missing cells: the first missing cell of a row ends it, and an empty cell is the empty text.

Where a function keeps the table as data as well, `behind` is that frame, with each variable in its own type. A reader that wants the values takes them from there and not from the cells. `to(table, Frame)` gives the same frame in a script.

## 6. A distribution

A distribution of a family has `family`, the family's name as `dist.` writes it, and `parameters`, a list of objects, each a `name` and a `value`, in the family's order.

```json
{
  "type": "Distribution",
  "family": "normal",
  "parameters": [
    {
      "name": "mean",
      "value": 0.0
    },
    {
      "name": "sd",
      "value": 1.0
    }
  ]
}
```

| `family` | Members |
|---|---|
| A family's name: `normal`, `lognormal`, `uniform`, `exponential`, `t`, `chi2`, `tukey`, `f`, `gamma`, `beta`, `weibull`, `logistic`, `binomial`, `hypergeometric`, `poisson`, `negbinomial` | `parameters` |
| `truncated` | `of`, the distribution that is truncated, and `lower` and `upper`, each a Float |
| `mixture` | `parts`, a list of objects, each a `weight` and the distribution `of` that part |

## 7. A fitted model

A value of type `Fit` is what `reg`, `ivreg` or `glm` gives. Its public members are what the result interface of the language gives: the coefficient table, the measures of fit and the printed summary.

| Member | Value |
|---|---|
| `kind` | The type of the fit as the language names it: `RegFit`, `IvFit` or `GlmFit` |
| `name` | The name the fit was bound to, or `null` |
| `method` | The function that fitted it, as `reg` |
| `formula` | The model as it is written, `wage ~ educ + exper` |
| `coefficients` | The number of the coefficient table (below) |
| `omitted` | The terms left out as collinear |
| `se_kind` | The standard errors in words, as the summary prints them |
| `level` | The level of the confidence intervals, `0.95` |
| `n` | The rows used, which `n_obs` gives |
| `dropped` | The rows left out for a missing value |
| `dropped_in` | A list of objects, each a `variable` and the `rows` left out for it |
| `df_residual` | The residual degrees of freedom |
| `frame_rows` | The rows of the frame the fit was made on |
| `r_squared`, `adjusted_r_squared` | Each a Float, or `null` where the fit has none |
| `r_squared_within`, `adjusted_r_squared_within` | The same within the fixed effects, or `null` |
| `log_likelihood`, `residual_sum_of_squares`, `sigma`, `condition_number` | Each a Float |
| `singletons` | The rows left out as the only row of a level of a fixed effect |
| `absorbed_parameters` | The parameters the fixed effects take |
| `levels` | A list of objects, each a `variable` of the model that is a category and its `levels` in order |
| `notes`, `warnings` | The lines the fit printed with its summary |
| `summary` | The printed summary, a value of type `Table` |
| `state` | The number of the fit's state (section 13) |

The coefficient table has a row for each term with an estimate, in the model's order, and seven columns: `term`, the term's name, and `estimate`, `std_error`, `statistic`, `p_value`, `ci_lower` and `ci_upper`, each a Float at full precision. A figure that could not be computed is a missing value.

The covariance matrix, the residuals, the fitted values and the leverages are in the state at this version. A tool that needs them asks the engine: `fit.vcov()`, `fit.residuals()`, `fit.fitted()` and `fit.influence()` give each as a value of this schema.

## 8. A test result

A value of type `TestResult` is what a test such as `t_test`, `anova` or `chi2_test` gives: every figure it holds and every line it prints.

| Member | Value |
|---|---|
| `method` | The function, as `t_test` |
| `title` | The title line |
| `hypotheses` | An object of `h0` and `h1` in words and `symbols`, a list of the two in symbols or `null`. `null` for a test that states none |
| `alternative` | `"two_sided"`, `"less"` or `"greater"` |
| `header` | The lines printed under the title |
| `table` | The table the test prints, a value of type `Table`, or `null` |
| `estimate` | The estimate, an object (below), or `null` |
| `statistic` | An object of `name`, as `t`, `value`, and `df`, a list of its degrees of freedom, which may be empty |
| `p_value` | A Float |
| `terms` | For a test of several terms, a list of objects, each a `term`, its `statistic`, its `p_value`, and its `effect`, `estimate` and `std_error`, each of which may be `null` |
| `effect` | The effect size, an object as `estimate` is, or `null` |
| `level` | The level of the confidence intervals |
| `alpha` | The level of significance of the decision line, or `null` for a test that prints none |
| `after`, `notes` | The lines printed under the figures |
| `n` | The rows used |
| `dropped` | The rows left out for a missing value |
| `state` | The number of the test's state (section 13), or `null` for a test that leaves nothing for a later call |

An estimate is an object of `label`, what is estimated in words, `value`, `ci`, a list of the lower and the upper limit or `null`, `decimals`, the places it is printed to, `std_error` or `null`, and `reached`, the level its interval reached where that is not the level asked, or `null`.

## 9. A plot

A value of type `Plot` is written as its scene. The scene is the plot as it is drawn: the marks in data coordinates with their scales, guides and layout (Language Reference, section 7.6). It is a format of its own with a version of its own, the member `zeff_scene`, and it is the form every writer of figures and every viewer reads.

| Member | Value |
|---|---|
| `scene` | The scene, an object whose first member is `zeff_scene` |
| `summary` | The printed form of the plot, a value of type `Table` |
| `state` | The number of the plot's state (section 13) |

A tool that draws the plot or reads its marks needs the scene and nothing else. The state holds what the script asked for, from which the engine derives the scene: the frame, the mappings and the layers. The same plot always gives the same scene.

## 10. A formula

A value of type `Formula` is a model as it is written.

| Member | Value |
|---|---|
| `text` | The formula, `log(wage) ~ educ + exper^2` |
| `outcome` | The left side as it is written, or `null` for a formula with none |
| `terms` | The terms of the right side, each as it is written, in order |
| `intercept` | `false` for a formula that takes the intercept out with `- 1` |
| `state` | The number of the formula's state (section 13) |

The state holds each term as the engine reads it: which function a call is, and what an expression is made of. `Terms`, `Instruments`, `Expr` and a `Term` that is an expression are written in the same way, as texts with a state.

## 11. A causal graph

A value of type `Dag` is public whole and has no state.

| Member | Value |
|---|---|
| `nodes` | The names of the nodes, in the order the graph first names them |
| `edges` | A list of objects, each `from` and `to`, two names of nodes, and `link`: `"->"` for an arrow from the first to the second, `"<->"` for an arrow at both ends, `"--"` for a line with none |
| `latent` | The names of the nodes that are not observed |
| `selected` | The names of the nodes the data are selected on |

## 12. A function

A value of type `Fn` is a function handed to another function, such as the `fn(i) i / n` of a `map`. A script cannot print one.

| Member | Value |
|---|---|
| `package` | The package of a function of Zeff, or `null` for a function of the script |
| `name` | Its name |
| `signature` | How it is printed, `mean(x)` |
| `arity` | The number of its parameters |
| `rest` | `true` for a function that takes further values after them |
| `script` | For a function of the script, its place among the script's functions, counted from 0, and otherwise `null` |
| `captured` | For a function written in place, a list of objects, each a `binding`, the number of a binding of the script, and its `value` when the function was made. Empty for any other function |

A function of the script is read back as it stood in the run of that script and means nothing outside it.

## 13. The state

The engine can read a result back as the value it was, to answer `fit.predict()` or `fit.margins()` from a fit kept in its cache. For that a fit needs more than its public members: its covariance matrix, the vectors over its rows, its model, and the frame it was fitted on. A test needs what it left for `posthoc` or a plot. A plot needs what the script asked for, and a formula its terms as the engine reads them. That is the state.

- The state is `state.json`, with tables `state-<k>.arrow`, beside the public files. It has the same form as they do, JSON and Arrow tables.
- Its member `zeff_state` is the version of the engine that wrote it. Only that version reads it. Another version computes the value again.
- It is no part of the schema. Its members may change with any release, and no other tool should read it.
- The public files do not depend on it: they are the same bytes whether the state is beside them or not, and the hash of a result is the hash of its public files.

The member `state` of a value is the number of its state in the state's list `values`, counted from 0.

## 14. What a reader may rely on

- The description alone says the type of every part of the value and how large each frame, column, list and table is.
- A reader that knows only Arrow reads every table.
- A result that is not of the schema is refused with what is wrong: a description that is not JSON, a version or a type the reader does not know, a member that is missing or of the wrong kind, a table that is missing, named twice or not named, and a table that is not what its part of the description says.
