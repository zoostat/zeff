"""Lays out SAS transport files, `.xpt`, byte by byte, with a description of what each holds.

    python3 -I tests/reference/xpt_build.py

writes `tests/reference/xpt/built*.xpt` and `tests/reference/xpt/built.json`. The files are
this project's own: no program of SAS wrote them. The tests read each file and hold what is
read to the description (`packages/tier1/data/tests/xpt_files.rs`), and `haven` reads the
same files in `tests/reference/r/xpt_read.R`.

One more file is written among the datasets Zeff ships,
`packages/tier1/datasets/data/sleep.xpt`: the `sleep` dataset, from its CSV file there, as
the table SLEEP, and beside it a table DRUGS that names the two drugs. The help page of
`import` reads it in its example of `table:`. Zeff writes no SAS file, so it is laid out
here.

A transport file is written in records of 80 characters. Its numbers are in the form of the
IBM mainframes: a sign, a power of sixteen and 56 bits of fraction, the most significant byte
first. The script writes such a number from an exact fraction and says in the description
which double is nearest to it, a tie going to the even one, so the reader's rounding is held
to arithmetic that does not round.
"""

import datetime
import json
import math
import os
import platform
import struct
from fractions import Fraction

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "xpt")
TO_1970 = 3653
# The day and the time every file says it was written.
STAMP = b"01JAN27:00:00:00"


class Column:
    def __init__(self, name, values, text=False, width=8, format="", format_width=0,
                 format_decimals=0, label="", reads=None):
        self.name, self.values, self.text, self.width = name, values, text, width
        self.format, self.format_width, self.format_decimals = format, format_width, format_decimals
        self.label = label
        self.reads = reads or ("Str" if text else "Float")


# ----- the numbers -----

def ibm(value):
    """The eight bytes of the IBM number that is `value`, which it must be exactly."""
    value = Fraction(value)
    if value == 0:
        return bytes(8)
    part, power = abs(value), 0
    while part >= 1:
        part /= 16
        power += 1
    while part < Fraction(1, 16):
        part *= 16
        power -= 1
    fraction = part * 2 ** 56
    assert fraction.denominator == 1 and -64 <= power <= 63, value
    return bytes([(0x80 if value < 0 else 0) | (power + 64)]) + int(fraction).to_bytes(7, "big")


def ibm_exact(data):
    """The number the bytes name, as an exact fraction. A number kept in fewer than eight
    bytes has nothing in the bytes it leaves out."""
    eight = bytes(data).ljust(8, b"\0")
    fraction = int.from_bytes(eight[1:], "big")
    value = Fraction(fraction, 2 ** 56) * Fraction(16) ** ((eight[0] & 0x7F) - 64)
    return -value if eight[0] & 0x80 else value


def missing(tag):
    """A missing value: `.`, `._` or `.A` to `.Z`, by its first byte."""
    return {".": b"."}.get(tag, tag[1:].encode("ascii")) + bytes(7)


def stored(column, value, encoding):
    if column.text:
        data = value if isinstance(value, bytes) else value.encode(encoding)
        assert len(data) <= column.width, (column.name, value)
        return data.ljust(column.width, b" ")
    if value is None:
        return missing(".")[:column.width]
    if isinstance(value, str):
        return missing(value)[:column.width]
    if isinstance(value, bytes):
        assert len(value) == column.width, (column.name, value)
        return value
    return ibm(value)[:column.width]


def number_held(column, value, encoding="ascii"):
    """The double nearest to what the file holds, a tie to the even one."""
    return float(ibm_exact(stored(column, value, encoding)))


def months_since_1970(days_from_1960):
    date = datetime.date(1960, 1, 1) + datetime.timedelta(days=days_from_1960)
    return (date.year - 1970) * 12 + date.month - 1


def described(column, value, encoding):
    """A value as the description gives it."""
    if column.text:
        data = value if isinstance(value, bytes) else value.encode(encoding)
        return data.decode(encoding).rstrip(" \0")
    if value is None or isinstance(value, str):
        return None
    held = number_held(column, value)
    if column.reads == "Int":
        assert held == int(held), (column.name, value)
        return str(int(held))
    if column.reads == "Float":
        return "%.17g" % held
    if column.reads == "Date":
        days = math.floor(held) - TO_1970
        return str(days) if -2 ** 31 <= days < 2 ** 31 else None
    if column.reads == "DateTime":
        if abs(held) >= 9.2e12:
            return None
        whole = math.floor(held)
        micros = round((held - whole) * 1e6)
        thousandths, rest = divmod(micros, 1000)
        assert rest == 0, (column.name, value)
        return str((whole - TO_1970 * 86400) * 1000 + thousandths)
    if column.reads == "Duration":
        return "%.17g" % held if abs(held) < 9.2e12 else None
    if not -2 ** 31 <= math.floor(held) - TO_1970 < 2 ** 31:
        return None
    months = months_since_1970(math.floor(held))
    return str(months // 3 if column.reads == "Period:quarter" else months)


def format_text(column):
    """The format as SAS writes it: `DATE9.`, `F8.2`, `$12.`."""
    if not column.format and not column.format_width:
        return ""
    width = str(column.format_width) if column.format_width else ""
    decimals = str(column.format_decimals) if column.format_decimals else ""
    return f"{column.format}{width}.{decimals}"


# ----- a file -----

def header(kind, numbers="0" * 30):
    record = (b"HEADER RECORD*******" + kind.encode("ascii").ljust(8)
              + b"HEADER RECORD!!!!!!!" + numbers.encode("ascii") + b"  ")
    assert len(record) == 80, kind
    return record


def padded(data):
    return data + b" " * (-len(data) % 80)


def member(columns, version=5, name="BUILT", label="", encoding="cp1252", size=140,
           count_digits=4, rows_said=None, kind="", positions=True, release="9.4",
           system="X64_10PR", labels_of=9):
    """One table of a file: its description and its rows."""
    eight = version == 8
    text = lambda string, width: string.encode(encoding).ljust(width)  # noqa: E731
    out = header("MEMBV8" if eight else "MEMBER", "0" * 17 + "160" + "0" * 6 + "0%d" % size)
    out += header("DSCPTV8" if eight else "DSCRPTR")
    if eight:
        first = (b"SAS     " + text(name, 32) + b"SASDATA " + text(release, 8) + text(system, 8)
                 + STAMP)
    else:
        first = (b"SAS     " + text(name, 8) + b"SASDATA " + text(release, 8) + text(system, 8)
                 + b" " * 24 + STAMP)
    assert len(first) == 80, name
    out += first
    second = STAMP + b" " * 16 + text(label, 40) + text(kind, 8)
    assert len(second) == 80, label
    out += second
    if count_digits == 4:
        numbers = "0" * 6 + "%04d" % len(columns) + "0" * 20
    else:
        numbers = "0" * 6 + "%06d" % len(columns) + "0" * 18
    out += header("NAMSTV8" if eight else "NAMESTR", numbers)
    names = b""
    long = []
    at = 0
    for number, column in enumerate(columns, 1):
        name_bytes, label_bytes = column.name.encode(encoding), column.label.encode(encoding)
        shown = column.format.encode(encoding)
        if not eight:
            assert len(name_bytes) <= 8 and len(label_bytes) <= 40 and len(shown) <= 8, column.name
        one = struct.pack(">hhhh8s40s8shhh2s8shhl",
                          2 if column.text else 1, 0, column.width, number,
                          name_bytes[:8].ljust(8), label_bytes[:40].ljust(40),
                          shown[:8].ljust(8), column.format_width, column.format_decimals,
                          0, b"\0\0", b" " * 8, 0, 0, at if positions else 0)
        if eight:
            one += name_bytes.ljust(32) + struct.pack(">h", len(label_bytes))
            if len(shown) > 8:
                long.append((number, name_bytes, label_bytes, shown))
            elif len(label_bytes) > 40:
                long.append((number, name_bytes, label_bytes, None))
        one = one.ljust(size, b"\0")
        assert len(one) == size, column.name
        names += one
        at += column.width
    out += padded(names)
    if long:
        # The names, labels and formats too long for the description of a column: all in
        # the fuller form where one format is too long, as the form allows only one kind.
        fuller = any(shown is not None for _, _, _, shown in long) and labels_of == 9
        entries = b""
        for number, name_bytes, label_bytes, shown in long:
            if fuller:
                shown = shown or columns[number - 1].format.encode(encoding)
                entries += (struct.pack(">hhhhh", number, len(name_bytes), len(label_bytes),
                                        len(shown), 0)
                            + name_bytes + label_bytes + shown)
            else:
                entries += (struct.pack(">hhh", number, len(name_bytes), len(label_bytes))
                            + name_bytes + label_bytes)
        out += header("LABELV9" if fuller else "LABELV8", "%15d%15d" % (len(long), 0))
        out += padded(entries)
    count = len(columns[0].values) if columns else 0
    if eight and rows_said is not None:
        out += header("OBSV8", "%15d%15d" % (rows_said, 0))
    else:
        out += header("OBSV8" if eight else "OBS")
    rows = b""
    for k in range(count):
        for column in columns:
            rows += stored(column, column.values[k], encoding)
    return out + padded(rows)


def library(members, version=5, release="9.4", system="X64_10PR"):
    out = header("LIBV8" if version == 8 else "LIBRARY")
    first = (b"SAS     SAS     SASLIB  " + release.encode("ascii").ljust(8)
             + system.encode("ascii").ljust(8) + b" " * 24 + STAMP)
    assert len(first) == 80
    return out + first + STAMP + b" " * 64 + b"".join(members)


def describe(columns, version, encoding_name, encoding, name, label, tables, drop=0):
    variables = {}
    rows = (len(columns[0].values) if columns else 0) - drop
    for column in columns:
        values = column.values[:rows]
        # `._` first and then the letters, which is the order SAS sorts them in.
        tags = sorted({v for v in values if isinstance(v, str) and v != "."},
                      key=lambda tag: (tag != "._", tag)) if not column.text else []
        # Without a row to say otherwise, a number shown without decimals is whole.
        reads = column.reads
        if reads == "Float" and not values and not column.format_decimals:
            reads = "Int"
        variables[column.name] = {
            "type": reads,
            "format": format_text(column),
            "label": column.label,
            "labels": [],
            "missing_codes": tags,
            "values": [described(column, v, encoding) for v in values],
        }
    return {
        "version": version,
        "encoding": encoding_name,
        "table": name,
        "label": label,
        "tables": tables,
        "rows": rows,
        "names": [column.name for column in columns],
        "variables": variables,
    }


# ----- the tables -----

def day(year, month, of_month):
    return (datetime.date(year, month, of_month) - datetime.date(1960, 1, 1)).days


def table(text="café"):
    """Twelve rows of every kind of column the format has."""
    n = 12
    whole = [0, 1, -1, 2, 255, 256, -65536, 2 ** 31, -2 ** 31, 2 ** 53, -2 ** 53, 16 ** 13]
    halves = [Fraction(k, 2) for k in (0, 1, -1, 3, 5, -7, 255, 4097, -65535, 2 ** 40 + 1, 9, 11)]
    days = [0, 1, -1, 365, 366, day(1970, 1, 1), day(2000, 2, 29), day(2027, 1, 1),
            day(1900, 3, 1), day(1582, 10, 15), day(9999, 12, 31), day(1960, 12, 31)]
    firsts = [day(1960, 1, 1), day(1960, 2, 1), day(1959, 12, 1), day(1970, 1, 1),
              day(2000, 4, 1), day(2026, 10, 1), day(1969, 7, 1), day(1900, 1, 1),
              day(2027, 1, 1), day(1960, 4, 1), day(1961, 1, 1), day(1959, 10, 1)]
    seconds = [0, 1, -1, 86400, 86399, 3653 * 86400, Fraction(3, 2), Fraction(-1, 2),
               2 ** 31, 2 ** 33 + Fraction(1, 8), 59, 3600]
    tags = [1, ".", "._", ".A", ".B", ".Z", 2, ".M", ".", ".A", 3, 4]
    columns = [
        Column("N", whole, reads="Int", label="A whole number"),
        Column("X", halves, format="F", format_width=8, format_decimals=2, label="A number"),
        Column("BEST", [Fraction(k, 1024) for k in range(n)], format="BEST", format_width=12),
        Column("TAG", tags, reads="Int", label="Each kind of missing value"),
        Column("W2", [0, 1, 16, 255, -1, ".", ".Z", 4096, 3, 2, 240, -16], width=2, reads="Int"),
        Column("W3", [0, 1, 4095, -4095, 256, ".", "._", 65535, 3, Fraction(1, 2), 7, 8],
               width=3),
        Column("W4", [k * 4097 for k in range(n)], width=4, reads="Int"),
        Column("W5", [k * 65537 - 5 for k in range(n)], width=5, reads="Int"),
        Column("W6", [Fraction(k, 16) for k in range(n)], width=6),
        Column("W7", [k * 2 ** 40 + 1 for k in range(n)], width=7, reads="Int"),
        Column("DAY", days, format="DATE", format_width=9, reads="Date", label="A day"),
        Column("ISO", days, format="E8601DA", format_width=10, reads="Date"),
        Column("MDY", days, format="MMDDYY", format_width=10, reads="Date"),
        Column("YMD", days, format="YYMMDDN", format_width=8, reads="Date"),
        Column("DAYN", [None if k % 5 == 4 else d for k, d in enumerate(days)], format="DATE",
               format_width=9, reads="Date"),
        Column("MONTH", firsts, format="MONYY", format_width=7, reads="Period:month"),
        Column("YM", firsts, format="YYMMD", format_width=7, reads="Period:month"),
        Column("QUARTER", [day(1960 + k, 1 + 3 * (k % 4), 1) for k in range(n)], format="YYQ",
               format_width=6, reads="Period:quarter"),
        Column("WHEN", seconds, format="DATETIME", format_width=20, reads="DateTime",
               label="A moment"),
        Column("ISOT", seconds, format="E8601DT", format_width=19, reads="DateTime"),
        Column("SPAN", seconds, format="TIME", format_width=8, reads="Duration"),
        Column("HM", seconds, format="HHMM", format_width=5, reads="Duration"),
        Column("S", ["alpha", "b", "", " lead", "trail  ", text, "x" * 12, "A", "a", "Z z",
                     "0", "."], text=True, width=12, format="$", format_width=12,
               label="A text"),
        Column("C1", list("abcdefghijkl"), text=True, width=1),
        Column("LONG", ["y" * k * 20 for k in range(n)], text=True, width=220,
               label="A long text"),
    ]
    assert all(len(c.values) == n for c in columns)
    return columns


def hard():
    """Numbers that no double holds, each to be read as the double nearest to it, and the
    least and the greatest the form can write."""
    values = []
    # 56 bits of fraction: the three bits a double has no room for, in every pattern, after
    # an even and after an odd last bit.
    for last in (0, 1):
        for beyond in range(8):
            fraction = (0x80000000000000 | last << 3 | beyond)
            values.append(bytes([0x41]) + fraction.to_bytes(7, "big"))
            values.append(bytes([0xC1]) + fraction.to_bytes(7, "big"))
    # The first digit of sixteen may hold one, two, three or four bits.
    for first in (0x1, 0x2, 0x5, 0xF):
        values.append(bytes([0x40]) + ((first << 52) | 0xFFFFFFFFFFFFF).to_bytes(7, "big"))
        values.append(bytes([0x40]) + ((first << 52) | 0x8000000000001).to_bytes(7, "big"))
    # All 56 bits set: rounds up to a power of two.
    values.append(bytes([0x40]) + (2 ** 56 - 1).to_bytes(7, "big"))
    values.append(bytes([0x7F]) + (2 ** 56 - 1).to_bytes(7, "big"))
    values.append(bytes([0xFF]) + (2 ** 56 - 1).to_bytes(7, "big"))
    # The least: one in the last place at the least power, and a first digit of one.
    values.append(bytes([0x00]) + (1).to_bytes(7, "big"))
    values.append(bytes([0x00]) + (1 << 52).to_bytes(7, "big"))
    values.append(bytes([0x80]) + (1 << 52).to_bytes(7, "big"))
    # Numbers whose first digit is nought, which the form allows and SAS does not write.
    values.append(bytes([0x42]) + (0x00100000000000).to_bytes(7, "big"))
    values.append(bytes([0x48]) + (1).to_bytes(7, "big"))
    values.append(bytes([0x47]) + (0x000000000000FF).to_bytes(7, "big"))
    # Nought with a power: nought, where its first byte is no letter.
    values.append(bytes([0x40]) + bytes(7))
    values.append(bytes([0x80]) + bytes(7))
    values.append(bytes([0x7F]) + bytes(7))
    values.append(bytes([0x30]) + bytes(7))
    # A first byte that is a letter with a fraction is a number, not a missing value.
    values.append(b"A" + (1 << 52).to_bytes(7, "big"))
    values.append(b"." + (1 << 55).to_bytes(7, "big"))
    values.append(b"_" + (1).to_bytes(7, "big"))
    return [
        Column("H", values),
        Column("K", list(range(len(values))), reads="Int"),
    ]


def blanks():
    """A table of two short texts, with empty rows among the others and at its end. The
    rows at the end cannot be told from the blanks that fill the last record."""
    a = ["one", "", "three", "", "five", "", ""]
    b = ["x", "", "", "", "y", "", ""]
    return [Column("A", a, text=True, width=5), Column("B", b, text=True, width=3)]


def noted():
    """What a reading counts and says: special missing values, a day with a part of a day,
    a month that is not its first day, values beyond their type, a week."""
    n = 6
    return [
        Column("DAY", [0, Fraction(3, 2), Fraction(-1, 2), 2 ** 40, -2 ** 40, 7], format="DATE",
               format_width=9, reads="Date"),
        Column("STAMP", [0, 16 ** 12, -16 ** 12, 60, Fraction(1, 2), 1], format="DATETIME",
               format_width=20, reads="DateTime"),
        Column("SPAN", [0, 16 ** 11, 1, 2, 3, 4], format="TIME", format_width=8,
               reads="Duration"),
        Column("MONTH", [0, 14, Fraction(63, 2), 2 ** 40, 31, 60], format="MONYY",
               format_width=7, reads="Period:month"),
        Column("WEEK", [0, 1, 2, 3, 4, 5], format="WEEKU", format_width=7, reads="Date"),
        Column("MISS", [".A", "._", ".Z", 1, ".", 2], reads="Int"),
        Column("NONE", list(range(n)), reads="Int"),
    ]


def keep(files, name, data, description):
    assert len(data) % 80 == 0, name
    with open(os.path.join(OUT, name), "wb") as out:
        out.write(data)
    files[name] = description


def main():
    os.makedirs(OUT, exist_ok=True)
    files = {}

    columns = table()
    keep(files, "built.xpt",
         library([member(columns, label="A table laid out by hand")]),
         describe(columns, 5, "windows-1252", "cp1252", "BUILT", "A table laid out by hand",
                  ["BUILT"]))

    # Version 8: names of up to 32 characters, labels of any length, and the number of rows
    # said, as `haven` writes it.
    columns = table()
    columns[0].name = "A_WHOLE_NUMBER_WITH_A_LONG_NAME"
    columns[1].label = "A label of more than forty characters, which a file of version 8 holds"
    columns[22].label = "Another label of more than forty characters, é among them, to be kept"
    columns[10].name = "day_in_small_letters"
    keep(files, "built_8.xpt",
         library([member(columns, version=8, name="A_TABLE_WITH_A_LONGER_NAME",
                         label="A table of version 8", encoding="utf-8", rows_said=12)],
                 version=8),
         describe(columns, 8, "utf-8", "utf-8", "A_TABLE_WITH_A_LONGER_NAME",
                  "A table of version 8", ["A_TABLE_WITH_A_LONGER_NAME"]))

    # Version 8 as its description lays it out: the number of columns in six digits, the
    # number of rows not said, and the name of a format longer than eight characters.
    columns = table(text="cafe")
    columns[1].format = "A_FORMAT_OF_THE_USER"
    columns[1].label = "A label of more than forty characters beside a long format, all told"
    columns[22].format = "$A_FORMAT_OF_TEXT"
    columns[3].label = "A third label of more than forty characters, with no long format"
    keep(files, "built_8_six.xpt",
         library([member(columns, version=8, name="SIX", encoding="ascii", count_digits=6)],
                 version=8),
         describe(columns, 8, "utf-8", "ascii", "SIX", "", ["SIX"]))

    # Three tables in one file, the second with no columns. The first is read.
    first = table()[:4]
    second = [Column("OTHER", [1, 2, 3], reads="Int")]
    keep(files, "built_three.xpt",
         library([member(first, name="FIRST", label="The first of three"),
                  member([], name="EMPTY"),
                  member(second, name="THIRD")]),
         describe(first, 5, "utf-8", "ascii", "FIRST", "The first of three",
                  ["FIRST", "EMPTY", "THIRD"]))

    # No rows.
    columns = [Column(c.name, [], c.text, c.width, c.format, c.format_width, c.format_decimals,
                      c.label, c.reads) for c in table()]
    keep(files, "built_none.xpt",
         library([member(columns, name="NONE")]),
         describe(columns, 5, "utf-8", "ascii", "NONE", "", ["NONE"]))

    # The description of a column in 136 bytes, as a VAX wrote it.
    columns = table(text="cafe")
    keep(files, "built_136.xpt",
         library([member(columns, name="VAX", size=136, system="VAX_VMS")], system="VAX_VMS"),
         describe(columns, 5, "utf-8", "ascii", "VAX", "", ["VAX"]))

    columns = hard()
    keep(files, "built_hard.xpt",
         library([member(columns, name="HARD")]),
         describe(columns, 5, "utf-8", "ascii", "HARD", "", ["HARD"]))

    # Empty rows: the two at the end are taken for the blanks that fill the last record.
    columns = blanks()
    keep(files, "built_blank.xpt",
         library([member(columns, name="BLANK")]),
         describe(columns, 5, "utf-8", "ascii", "BLANK", "", ["BLANK"], drop=2))
    # In version 8, where the file says how many rows it has, they are rows.
    keep(files, "built_blank_8.xpt",
         library([member(columns, version=8, name="BLANK", rows_said=7)], version=8),
         describe(columns, 8, "utf-8", "ascii", "BLANK", "", ["BLANK"]))

    columns = noted()
    keep(files, "built_notes.xpt",
         library([member(columns, name="NOTES")]),
         describe(columns, 5, "utf-8", "ascii", "NOTES", "", ["NOTES"]))

    with open(os.path.join(OUT, "built.json"), "w", encoding="utf-8", newline="\n") as out:
        json.dump({
            "reference": {
                "software": "Python struct and fractions modules (standard library), each SAS "
                            "transport file built record by record from the published layout "
                            "of the format",
                "python": platform.python_version(),
                "note": "numbers with 17 significant digits; dates in days, times in "
                        "milliseconds and periods in counts since 1970; spans of time in "
                        "seconds; no SAS wrote or read a file",
            },
            "files": files,
        }, out, ensure_ascii=False, indent=1, sort_keys=True)
        out.write("\n")
    print(f"{len(files)} SAS transport files built")


def build_shipped():
    """The `sleep` dataset as a transport file of two tables, among the datasets Zeff
    ships: SLEEP, its twenty rows, and DRUGS, the name of the drug each group was given."""
    import csv
    data = os.path.join(HERE, "..", "..", "packages", "tier1", "datasets", "data")
    with open(os.path.join(data, "sleep.csv"), encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    assert len(rows) == 20 and list(rows[0]) == ["extra", "group", "id"], rows[:1]
    sleep = [
        Column("extra", [float(row["extra"]) for row in rows],
               label="Extra hours of sleep, against control"),
        Column("group", [int(row["group"]) for row in rows], label="Drug given"),
        Column("id", [int(row["id"]) for row in rows], label="Patient"),
    ]
    drugs = [
        Column("group", [1, 2], label="Drug given"),
        Column("drug", ["dextro-hyoscyamine", "laevo-hyoscyamine"], text=True, width=18,
               label="Name of the drug"),
    ]
    content = library([member(sleep, name="SLEEP", label="Student's sleep data",
                              encoding="ascii"),
                       member(drugs, name="DRUGS", label="The two drugs", encoding="ascii")])
    assert len(content) % 80 == 0
    with open(os.path.join(data, "sleep.xpt"), "wb") as out:
        out.write(content)
    print("the sleep dataset built as a SAS transport file of two tables")


if __name__ == "__main__":
    main()
    build_shipped()
