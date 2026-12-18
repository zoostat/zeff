# The Zeff result schema, version 1

This page says how Zeff writes a result: the value a statement gives, whether a number, a frame, a printed table or a list. It is for anyone who reads a result in another tool, and for Zemp, which reads results in this form and never the engine's own structures.

The page is published with Zeff 0.11.0. It belongs to the Engine and Project Specification, section 8.3, point 5: "results as Arrow tables plus a JSON description of their type". The run record's result hashes and the result cache are built on it.

## 1. The rule of the schema

A result is one description and any number of tables, none included.

- The description is a JSON object in UTF-8. It says what type the value is and holds everything of the value that is not a column of data.
- A table is an Arrow file of the Zeff Parquet profile, version 1 (`zeff_parquet_profile.md`): every column under its type's extension name, with its labels, levels and metadata. The description names a table by its number, counted from 0.
- As files, the description is `result.json` and table `k` is `table-<k>.arrow`. A result has no other file.

A value that is written is read back as the same value: every number to the last bit, every text, every frame with its columns' types, levels, labels and declarations. The files of one value are the same bytes on every machine and from every engine of one version of the schema, so the hash of the files is a hash of the value.

The version is the member `zeff_result`. A member may be added to a type of version 1, and a reader passes by a member it does not know. No member of version 1 is removed or changes its meaning. A type may be added, and a reader that does not know a type refuses the value. The version changes only with an edition of the language.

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
| `Record` | `fields` | A list of objects, each a `name` and a `value`, in the record's order |
| `Mapping` | `entries` | A list of objects, each a `key` and a `value`, both values, in the mapping's order |
| `Var` | `name` | The name of a variable, as `vars(wage)` gives one |
| `Vars` | `names` | A list of variable names |
| `Word` | `word` | A word of an option, such as `robust` |
| `Term` | `name` | A term of a model by its name, such as `educ:female` |
| `Type` | `name`, `format` | A type's name as the language writes it. `format` is the format of a Date or DateTime type, or `null` |
| `Distribution` | `family`, and the members of its kind | Section 6 |
| `Failed` | `code`, `message`, `line`, `file` | What `attempt` keeps of a failure: the diagnostic's code and message, the line, and the file when the line is in a module of `functions/`, which is `null` when it is in the script that ran |

Fitted models, test results, plots, formulas, causal graphs and functions are added to version 1 before Zeff 0.11.0 is released, each with its row here. Until then the engine does not write such a value.

A value may nest 100 deep: a value in a list is 2 deep. The engine writes none deeper and reads none deeper.

## 4. The tables

A frame's table is the frame, as `save` writes one to an Arrow file. Its columns carry their types, the levels of a category in their order, the labels, the units and the declarations. A panel declaration and the frame's source are in the file's own keys. `rows` and `variables` in the description repeat what the table has, so a reader can say how large a frame is without opening the table.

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

## 7. What a reader may rely on

- The description alone says the type of every part of the value and how large each frame, column, list and table is.
- A reader that knows only Arrow reads every table.
- A result that is not of the schema is refused with what is wrong: a description that is not JSON, a version or a type the reader does not know, a member that is missing or of the wrong kind, a table that is missing, named twice or not named, and a table that is not what its part of the description says.
