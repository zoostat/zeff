"""Parquet files as `pyarrow` writes them (release 0.11.0, step 19; testing handbook, section
1.1, "Storage round trips").

The script writes one frame of every type a Python user is likely to hold, in each packing
`pyarrow` has (Snappy, gzip, Brotli, zstd, LZ4 and none), with pages of the second version,
without dictionaries, in several row groups, with the old 96-bit timestamps, with the delta
and byte-stream-split encodings, without the Arrow schema, and in the first version of the
format. It writes the edge cases beside them (no rows, every value missing, nested columns).
Then it reads each file back with `pyarrow` itself and describes what it reads in
`described.json`, a column at a time, as `tests/reference/r/arrow_describe.R` describes a
column for R: the Zeff type it should be, and its values as text.

The Rust test `packages/tier1/data/tests/parquet_pyarrow.rs` reads each file as `import`
does and holds it to the description. The files are written in the test job of the continuous
integration and are not kept in the repository, since `pyarrow` is not among the tools of the
machine the other references are made on.

From step 20 the script also reads the four files Zeff itself wrote and the repository keeps
(the sample of every type and the opaque edge-case dataset, each as an Arrow and as a Parquet
file) and describes what `pyarrow` reads from them in `from_zeff.json`: the columns as above,
the file's own keys, and each field's keys, which are those of the Zeff Parquet profile
(Engine and Project Specification, section 8.7). The same Rust test file holds Zeff's frames
and the profile's page to that.

Run with `python3 -I tests/reference/pyarrow_files.py <folder>`, with `pyarrow` installed at
the version the workflow names.
"""

import datetime
import decimal
import json
import math
import os
import sys


def num(x):
    """A number with 15 significant digits, as the R references write one."""
    if x == math.inf:
        return "Inf"
    if x == -math.inf:
        return "-Inf"
    return "%.15g" % x


def texts(values, text):
    """Each value as text, `None` where it is missing."""
    return [None if v is None else text(v) for v in values]


def describe(pa, pc, name, column):
    """One column: the Zeff type it is, and its values."""
    t = column.type
    types = pa.types
    extra = {}
    if types.is_dictionary(t):
        value_type = t.value_type
        if not (types.is_string(value_type) or types.is_large_string(value_type)):
            # A dictionary of numbers is a way of packing them: the numbers.
            described = describe(pa, pc, name, column.cast(value_type))
            described["arrow"] = str(t)
            return described
        kind = "Category"
        unified = column.unify_dictionaries()
        levels = unified.chunk(0).dictionary.to_pylist() if unified.num_chunks > 0 else []
        values = column.cast(pa.string()).to_pylist()
        extra = {"levels": levels, "ordered": bool(t.ordered)}
    elif types.is_null(t):
        kind = "Str"
        values = [None] * len(column)
    elif types.is_boolean(t):
        kind = "Bool"
        values = texts(column.to_pylist(), lambda v: "true" if v else "false")
    elif types.is_integer(t):
        kind = "Int"
        values = texts(column.to_pylist(), str)
    elif types.is_floating(t) or types.is_decimal(t):
        kind = "Float"
        numbers = [None if v is None else float(v) for v in column.to_pylist()]
        values = [None if v is None or math.isnan(v) else num(v) for v in numbers]
        extra = {"nan": sum(1 for v in numbers if v is not None and math.isnan(v))}
    elif types.is_string(t) or types.is_large_string(t):
        kind = "Str"
        values = column.to_pylist()
    elif types.is_date(t):
        kind = "Date"
        values = texts(column.to_pylist(), lambda v: v.isoformat())
    elif types.is_timestamp(t):
        kind = "DateTime"
        micros = pc.cast(column, pa.timestamp("us", tz=t.tz), safe=False).cast(pa.int64())
        values = texts(micros.to_pylist(), str)
        if t.tz is not None:
            extra = {"zone": t.tz}
    elif types.is_duration(t):
        kind = "Duration"
        micros = pc.cast(column, pa.duration("us"), safe=False).cast(pa.int64())
        values = texts(micros.to_pylist(), str)
    elif types.is_time(t):
        kind = "Str"
        values = texts(column.to_pylist(), lambda v: v.isoformat())
    elif types.is_binary(t) or types.is_large_binary(t) or types.is_fixed_size_binary(t):
        kind = "Bytes"
        values = texts(column.to_pylist(), lambda v: str(len(v)))
    elif types.is_list(t) or types.is_large_list(t) or types.is_fixed_size_list(t):
        kind = "List"
        values = texts(column.to_pylist(), lambda v: str(len(v)))
    elif types.is_struct(t):
        kind = "Record"
        fields = [t.field(i).name for i in range(t.num_fields)]
        values = texts(column.to_pylist(), lambda v: str(len(fields)))
        extra = {"fields": fields}
    else:
        raise SystemExit("no description for column %s of type %s" % (name, t))
    described = {"name": name, "kind": kind, "arrow": str(t), "values": values}
    described.update(extra)
    return described


def read_described(pa, pc, pq, path):
    """A file as `pyarrow` reads it: its rows, and its columns described."""
    table = pq.read_table(path)
    return {
        "rows": table.num_rows,
        "columns": [
            describe(pa, pc, name, table.column(i)) for i, name in enumerate(table.column_names)
        ],
        "row_groups": pq.ParquetFile(path).metadata.num_row_groups,
    }


def keys_of(metadata):
    """The keys of the profile and of Arrow's extension types in a schema's or a field's
    metadata, as text. `pyarrow` gives both as bytes, and nothing where there are none."""
    kept = {}
    for key, value in (metadata or {}).items():
        key = key.decode("utf-8")
        if key.startswith("zeff.") or key.startswith("ARROW:extension:"):
            kept[key] = value.decode("utf-8")
    return kept


def from_zeff(pa, pc, pq):
    """The files Zeff wrote, as `pyarrow` reads them: the columns, the file's keys and each
    field's keys."""
    here = os.path.dirname(os.path.abspath(__file__))
    kept = {
        "sample.arrow": os.path.join(here, "exports", "sample.arrow"),
        "opaque.arrow": os.path.join(here, "..", "datasets", "opaque.arrow"),
        "sample.parquet": os.path.join(here, "exports", "sample.parquet"),
        "opaque.parquet": os.path.join(here, "..", "datasets", "opaque.parquet"),
    }
    files = {}
    for name, path in kept.items():
        if name.endswith(".parquet"):
            table = pq.read_table(path)
        else:
            with open(path, "rb") as source:
                table = pa.ipc.open_file(pa.BufferReader(source.read())).read_all()
        files[name] = {
            "rows": table.num_rows,
            "columns": [
                describe(pa, pc, column, table.column(i))
                for i, column in enumerate(table.column_names)
            ],
            "keys": keys_of(table.schema.metadata),
            "fields": {field.name: keys_of(field.metadata) for field in table.schema},
        }
    return files


def frame(pa):
    """Six rows of every type a Python user is likely to hold."""
    moments = [
        datetime.datetime(2024, 1, 31, 9, 30, 0),
        None,
        datetime.datetime(1969, 12, 31, 23, 59, 59, 500000),
        datetime.datetime(1970, 1, 1),
        datetime.datetime(2000, 2, 29, 12),
        datetime.datetime(2024, 7, 1, 0, 0, 1),
    ]
    levels = pa.array(["lo", "mid", "hi"])
    record = pa.struct([("a", pa.int64()), ("z", pa.string())])
    D = decimal.Decimal
    return pa.table(
        {
            "i": pa.array([1, None, 3, -9223372036854775807, 0, 7], pa.int64()),
            "small": pa.array([-128, None, 127, 0, 1, 2], pa.int8()),
            "u": pa.array([0, None, 255, 1, 2, 3], pa.uint8()),
            "x": pa.array([1.5, float("nan"), None, float("-inf"), 0.1, 1e300], pa.float64()),
            "f32": pa.array([0.5, None, -2.25, 0.1, 1.0, 2.0], pa.float32()),
            "dec": pa.array(
                [D("123.45"), None, D("-0.05"), D("0.00"), D("1.10"), D("99999999.99")],
                pa.decimal128(10, 2),
            ),
            "s": pa.array(["a", None, "ç", "", "two\nlines", " padded "], pa.string()),
            "big": pa.array(["a", None, "ç", "", "long", "NA"], pa.large_string()),
            "b": pa.array([True, None, False, True, True, False]),
            "cat": pa.DictionaryArray.from_arrays(
                pa.array([0, 2, None, 0, 2, 2], pa.int8()), levels
            ),
            "ord": pa.DictionaryArray.from_arrays(
                pa.array([0, 2, 1, None, 0, 1], pa.int8()), levels, ordered=True
            ),
            "d": pa.array(
                [
                    datetime.date(2024, 1, 31),
                    None,
                    datetime.date(1969, 12, 31),
                    datetime.date(1970, 1, 1),
                    datetime.date(2000, 2, 29),
                    datetime.date(9999, 12, 31),
                ],
                pa.date32(),
            ),
            "t": pa.array(moments, pa.timestamp("us", tz="UTC")),
            "naive": pa.array(moments, pa.timestamp("ns")),
            "paris": pa.array(moments, pa.timestamp("us", tz="Europe/Paris")),
            "dur": pa.array(
                [90000000, None, 3600000000, 0, -5000000, 500000], pa.duration("us")
            ),
            "tod": pa.array(
                [
                    datetime.time(9, 30),
                    None,
                    datetime.time(23, 59, 59),
                    datetime.time(0, 0),
                    datetime.time(12, 0, 1),
                    datetime.time(6, 7, 8),
                ],
                pa.time64("us"),
            ),
            "l": pa.array([[1, 2, 3], None, [2, None], [], [4], [1, 1]], pa.list_(pa.int64())),
            "r": pa.array(
                [
                    {"a": 1, "z": "u"},
                    {"a": 2, "z": None},
                    {"a": None, "z": "w"},
                    {"a": 4, "z": ""},
                    {"a": 5, "z": "y"},
                    {"a": 6, "z": "z"},
                ],
                record,
            ),
            "raw": pa.array([b"\x01\x02\x03", None, b"", b"\xff", b"\x00\x00", b"\x09"], pa.binary()),
        }
    )


# Each file of the frame, with what `write_table` is asked beyond its defaults.
VARIANTS = {
    "py_snappy.parquet": {},
    "py_gzip.parquet": {"compression": "gzip"},
    "py_brotli.parquet": {"compression": "brotli"},
    "py_zstd.parquet": {"compression": "zstd"},
    "py_lz4.parquet": {"compression": "lz4"},
    "py_plain.parquet": {"compression": "none"},
    "py_pages_v2.parquet": {"data_page_version": "2.0"},
    "py_no_dictionary.parquet": {"use_dictionary": False},
    "py_row_groups.parquet": {"row_group_size": 2},
    "py_int96.parquet": {"use_deprecated_int96_timestamps": True},
    "py_split.parquet": {"use_dictionary": False, "use_byte_stream_split": ["x", "f32"]},
    "py_delta.parquet": {
        "use_dictionary": False,
        "column_encoding": {
            "i": "DELTA_BINARY_PACKED",
            "s": "DELTA_BYTE_ARRAY",
            "big": "DELTA_LENGTH_BYTE_ARRAY",
        },
    },
    "py_no_schema.parquet": {"store_schema": False},
    "py_v1.parquet": {"version": "1.0"},
}


def main(folder):
    import pyarrow as pa
    import pyarrow.compute as pc
    import pyarrow.parquet as pq

    os.makedirs(folder, exist_ok=True)
    path = lambda name: os.path.join(folder, name)
    table = frame(pa)
    files = {}
    for name, asked in VARIANTS.items():
        pq.write_table(table, path(name), **asked)
        files[name] = read_described(pa, pc, pq, path(name))

    # No rows, with every column's type kept.
    pq.write_table(table.slice(0, 0), path("py_no_rows.parquet"))
    # Every value missing, in a column of each type, and a column of the type of nothing.
    missing = pa.table(
        {
            "i": pa.nulls(4, pa.int64()),
            "x": pa.nulls(4, pa.float64()),
            "s": pa.nulls(4, pa.string()),
            "b": pa.nulls(4, pa.bool_()),
            "cat": pa.DictionaryArray.from_arrays(
                pa.array([None, None, None, None], pa.int8()), pa.array(["u", "v"])
            ),
            "d": pa.nulls(4, pa.date32()),
            "t": pa.nulls(4, pa.timestamp("us", tz="UTC")),
            "l": pa.nulls(4, pa.list_(pa.int64())),
            "none": pa.nulls(4, pa.null()),
        }
    )
    pq.write_table(missing, path("py_all_missing.parquet"))
    # Nested columns: lists inside lists, records inside a list, a record with a list in it.
    inner = pa.struct([("k", pa.int64()), ("v", pa.string())])
    nested = pa.table(
        {
            "id": pa.array([1, 2, 3], pa.int64()),
            "deep": pa.array([[[1, 2], [3]], None, [[]]], pa.list_(pa.list_(pa.int64()))),
            "rows": pa.array(
                [[{"k": 1, "v": "a"}, {"k": 2, "v": "b"}], [], None], pa.list_(inner)
            ),
            "rec": pa.array(
                [
                    {"n": 1.5, "tags": ["p", "q"]},
                    {"n": None, "tags": []},
                    {"n": 3.0, "tags": None},
                ],
                pa.struct([("n", pa.float64()), ("tags", pa.list_(pa.string()))]),
            ),
        }
    )
    pq.write_table(nested, path("py_nested.parquet"))
    for name in ["py_no_rows.parquet", "py_all_missing.parquet", "py_nested.parquet"]:
        files[name] = read_described(pa, pc, pq, path(name))

    described = {
        "reference": {
            "software": "Python " + sys.version.split()[0],
            "pyarrow": pa.__version__,
            "note": "numbers written with 15 significant digits; timestamps and durations in microseconds",
        },
        "files": files,
    }
    with open(path("described.json"), "w", encoding="utf-8") as out:
        json.dump(described, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print("wrote %d files and described.json to %s with pyarrow %s" % (len(files), folder, pa.__version__))

    written = {"reference": described["reference"], "files": from_zeff(pa, pc, pq)}
    with open(path("from_zeff.json"), "w", encoding="utf-8") as out:
        json.dump(written, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print("described %d files Zeff wrote in from_zeff.json" % len(written["files"]))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 -I tests/reference/pyarrow_files.py <folder>")
    main(sys.argv[1])
