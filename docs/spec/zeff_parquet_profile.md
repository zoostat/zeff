# The Zeff Parquet profile, version 1

This page says what a Parquet or an Arrow file written by Zeff holds beyond what the two formats themselves fix. It is for anyone who reads such a file in another tool and wants the labels, the levels of a category in their order, or the panel declaration.

The page is published with Zeff 0.11.0, the first release whose `save` writes both formats. It belongs to the Engine and Project Specification, section 8.7, which names it, and to the Language Reference, sections 4.3 and 6.1.

## 1. The rule of the profile

A file of the profile is an ordinary Parquet or Arrow file. Every tool that reads those formats reads its rows and columns without knowing anything on this page. The profile adds keys, all of whose names begin with `zeff.`, and one name of the GeoArrow project.

- A file follows the profile when its own metadata has `zeff.profile`. The value is the version, `1`.
- A reader that does not know a key passes it by. A key may be added to version 1, and no key of it is removed or changes its meaning.
- The version changes only with an edition of the language.
- A file without `zeff.profile` is read by Zeff as a file of any other tool.

## 2. The file's own keys

They are in the custom metadata of an Arrow file's schema. A Parquet file has them twice: in the key-value metadata of its footer, and on the Arrow schema it keeps under `ARROW:schema`. The Arrow libraries take them from the one place or the other by the way a file is opened, and other tools read the footer. R's `arrow` shows them as `schema$metadata`, `pyarrow` as `schema.metadata`.

| Key | Value | When it is there |
|---|---|---|
| `zeff.profile` | The version of the profile, the text `1` | Always |
| `zeff.engine` | The version of the engine that wrote the file, as `0.11.0` | In every file `save` writes |
| `zeff.panel` | A JSON object of the panel's two variables: `{"unit": "firm", "time": "year"}` | When the frame is declared a panel |
| `zeff.source` | Where the frame came from, as plain text | When the frame says so |
| `zeff.columns` | Every column's keys once more, as one JSON object (section 5) | In every file `save` writes |

## 3. A column's keys

They are in the metadata of the column's field in the Arrow schema. A Parquet file keeps that schema under the key `ARROW:schema`, as the Arrow libraries write it, and those libraries give each field back with its keys. `pyarrow` shows them as `schema.field("wage").metadata`.

Each entry of a column's metadata store (Language Reference, section 4.3) is one key, and its value is JSON.

| Key | Value | Example |
|---|---|---|
| `zeff.label` | The variable's label, a JSON string | `"Hourly wage"` |
| `zeff.value_labels` | The labels of its codes, a JSON object of code to label, each a string, in the order given | `{"0": "male", "1": "female"}` |
| `zeff.missing_codes` | The values that were read as missing, kept for a round trip, as a JSON array or object. The reader of Stata files fixes its form | |
| `zeff.measure` | `"nominal"`, `"ordinal"` or `"scale"` | `"ordinal"` |
| `zeff.unit` | The unit of measurement, a JSON string | `"EUR per hour"` |
| `zeff.question` | The text of the survey question, a JSON string | `"What is your wage?"` |
| `zeff.source` | The file, sheet or table the column came from, a JSON string | `"data/wages.csv"` |
| `zeff.format` | A display format kept from Stata or SPSS, a JSON string | `"%9.2f"` |
| `zeff.crs` | The coordinate reference system of a geometry column, a JSON string | `"EPSG:4326"` |

A value that is not a JSON object or array is always written as one JSON string, so every value parses as JSON.

## 4. Types

Each field names its Zeff type as an Arrow extension type, in `ARROW:extension:name`. For a name of Zeff's own, `ARROW:extension:metadata` is `version=1`.

| Zeff type | Extension name | Stored as |
|---|---|---|
| Bool | `zeff.bool` | Boolean |
| Int | `zeff.int` | 64-bit whole number |
| Float | `zeff.float` | 64-bit floating point. A missing value is marked as missing, and no value is `NaN` |
| Str | `zeff.str` | Text in UTF-8 (large string) |
| Date | `zeff.date` | Days since 1 January 1970 (date32) |
| DateTime | `zeff.datetime` | Microseconds since 1970, in UTC |
| Category | `zeff.category` | A dictionary of text with 32-bit codes (below) |
| List | `zeff.list` | A list (large list) |
| Record | `zeff.record` | A struct |
| Bytes | `zeff.bytes` | Binary data (large binary) |
| FileRef | `zeff.fileref` | A struct of `path`, a text, and `hash`, 32 bytes or missing |
| Geometry | `geoarrow.wkb` | Well-known binary, as the GeoArrow project defines it. `ARROW:extension:metadata` is GeoArrow's JSON object, `{}` or `{"crs": "EPSG:4326"}` |
| Duration | `zeff.duration` | A duration in microseconds |
| Period | `zeff.period` | A 64-bit whole number, with the key `zeff.frequency`: `year`, `quarter`, `month`, `week`, `day`, or `fiscal-year-from-4` for a fiscal year that begins in April |

**A category** has three more keys in its field.

| Key | Value |
|---|---|
| `zeff.ordered` | `true` or `false`: whether the levels are in an order that means something |
| `zeff.contrast` | The coding a model gives it: `treatment`, `sum`, `helmert` or `poly` |
| `zeff.levels` | In a Parquet file, the levels in their order, as a JSON array of strings, a level no row has among them |

An Arrow file keeps the levels themselves, as the column's dictionary, in their order, and marks an ordered category as ordered in the Arrow type. `zeff.levels` is therefore left out of it.

A Parquet file cannot do the same. Its dictionary has only the levels that rows hold, in the order the rows meet them. A reader that knows nothing of the profile sees a factor with those levels in that order. So that it never takes that order for the category's, a Parquet file does not mark the Arrow type as ordered. The levels and their order are under `zeff.levels` and `zeff.ordered`, and in `zeff.columns`.

## 5. `zeff.columns`

Some tools show the keys of a file and not those of a field. R's `arrow` is one. For them the file's key `zeff.columns` repeats what the fields say, as one JSON object with an entry for every column, by its name and in the file's order:

```json
{"wage": {"type": "zeff.float", "label": "Hourly wage", "unit": "EUR per hour"},
 "sex": {"type": "zeff.int", "value_labels": {"0": "male", "1": "female"}},
 "grade": {"type": "zeff.category", "levels": ["low", "mid", "high"], "ordered": true,
           "contrast": "treatment", "measure": "ordinal"},
 "quarter": {"type": "zeff.period", "frequency": "quarter"}}
```

`type` is the extension name of section 4 and is always there. `frequency` is there for a period, and `levels`, `ordered` and `contrast` for a category, in an Arrow file as in a Parquet file. The entries of the store follow under their names without `zeff.`, each as the JSON of section 3 and not as a string that holds JSON.

Zeff reads the fields' keys and does not read `zeff.columns`. A tool that changes a column and writes the file again should write `zeff.columns` again too, or leave it out.

## 6. How a Parquet file is written

The settings are fixed, so the same frame gives the same bytes on every machine.

- Each column is packed with gzip at level 6.
- A row group has at most 1,048,576 rows, and a page of values at most 20,000.
- Text and categories are written with a dictionary. Other columns are written plainly.
- Every column has its least and greatest value and its count of missing values for each row group, and an index of its pages with the same for each page.
- The format's version is 1.0, with pages of the first kind, which every reader takes.
- A frame declared a panel is written with its rows by unit and then by time, a missing value of either last. Any other frame is written in the order it has.

An Arrow file is one batch of rows, not packed, in the frame's order.

## 7. Reading a file in R and in Python

In R, with `arrow` and `jsonlite`:

```r
table <- arrow::read_parquet("wages.parquet", as_data_frame = FALSE)
keys <- table$schema$metadata
columns <- jsonlite::fromJSON(keys[["zeff.columns"]], simplifyVector = FALSE)
d <- as.data.frame(table)
for (name in names(d)) {
  about <- columns[[name]]
  if (!is.null(about$levels)) {
    d[[name]] <- factor(as.character(d[[name]]), levels = unlist(about$levels),
                        ordered = isTRUE(about$ordered))
  }
  if (!is.null(about$label)) attr(d[[name]], "label") <- about$label
}
panel <- if (!is.null(keys[["zeff.panel"]])) jsonlite::fromJSON(keys[["zeff.panel"]])
```

In Python, with `pyarrow`:

```python
import json
import pyarrow.parquet as pq

table = pq.read_table("wages.parquet")
columns = json.loads(table.schema.metadata[b"zeff.columns"])
label = json.loads(table.schema.field("wage").metadata[b"zeff.label"])
```

Small packages that do this in one call, giving `haven` labels and factors in R and categoricals in pandas, are planned outside the engine (Engine and Project Specification, section 14.1).

## 8. What is tested

The engine's tests hold every line of this page. The bytes of the files the test suite writes are compared across the four targets in the conformance report. A frame of every type is saved and read back unchanged in both formats. R's `arrow` and `pyarrow` read the kept files, and the values, the file's keys and, in `pyarrow`, the fields' keys are held to the frame that was saved.

## 9. History

- Version 1, Zeff 0.11.0 (December 2026): the first.
