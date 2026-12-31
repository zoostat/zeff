"""SPSS system files built byte by byte, for `import` to read (release 0.12.0, step 8b).

`import` reads `.sav` and `.zsav` files (Language Reference, sections 4.3 and 6.1). R's `haven`
writes such a file in one order of bytes, with a handful of the print formats, and without a
measurement level, a weight, documents or labels for a longer text. This script lays out small
files that hold each of those, from the published descriptions of the format: a table of 27
variables with either order of bytes and in each of the three ways the data are packed, and
three files whose text is in another encoding: two that name it, of which one has a variable
whose name is not ASCII, and one that gives the number of a code page. A last file holds what
`import` has a note for and the others do not. Nothing here uses the engine, and no SPSS wrote or read a file.

Beside the files, in `sav/`, the script writes `built.json`: for each file, what a reader must
find in it. Every expected value is written out below next to the stored one, and none is
computed by the rule the reader follows. The Rust test
`packages/tier1/data/tests/spss_read.rs` holds `import` to that description, and
`tests/reference/r/sav_read.R` says what R's `haven` reads from the same files.

A number is described with 17 significant digits, a date as whole days since 1970, a time as
whole milliseconds since 1970, a span of time in seconds, and a period as its count from 1970.
A missing value is `null`.

The data of a `.zsav` are packed by zlib in blocks. The blocks are written here as zlib's
stored blocks, which hold their bytes as they are, so that the file is the same bytes whatever
zlib a machine has. Files that zlib packed are among those `haven` wrote, in `r/sav_files/`.

Continuous integration runs the script and compares what it writes with the committed copies.
Run with `python3 -I tests/reference/sav_build.py`.
"""

import json
import os
import platform
import struct
import zlib

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(here, "sav")

# The numbers SPSS gives its print formats.
A, F = 1, 5
DATE, TIME, DATETIME, ADATE, JDATE, DTIME = 20, 21, 22, 23, 24, 25
MOYR, QYR, WKYR, EDATE, SDATE, MTIME, YMDHMS = 28, 29, 30, 38, 39, 40, 41
FORMAT_NAMES = {
    A: "A", F: "F", DATE: "DATE", TIME: "TIME", DATETIME: "DATETIME", ADATE: "ADATE",
    JDATE: "JDATE", DTIME: "DTIME", MOYR: "MOYR", QYR: "QYR", WKYR: "WKYR", EDATE: "EDATE",
    SDATE: "SDATE", MTIME: "MTIME", YMDHMS: "YMDHMS",
}

# The system-missing value is the lowest double, and the ends of an open range of missing
# values are the highest double and the one next above the lowest.
SYSMIS = -1.7976931348623157e308
HIGHEST = 1.7976931348623157e308
LOWEST = struct.unpack("<d", struct.pack("<Q", struct.unpack("<Q", struct.pack("<d", SYSMIS))[0] - 1))[0]

NOMINAL, ORDINAL, SCALE = 1, 2, 3
LEVELS = {NOMINAL: "nominal", ORDINAL: "ordinal", SCALE: "scale"}

# SPSS counts time in seconds from the midnight that began 14 October 1582.
DAY = 86400


class Variable:
    """A variable as it is stored, and beside it what a reader must find.

    `stored` holds a number, `SYSMIS` or the bytes of a text for each row. `expect` is the
    description: the type, and each value as text or `None`.
    """

    def __init__(self, short, name, fmt, stored, kind, expect, label="", width=0,
                 measure=SCALE, labels=(), missing=(), missing_range=None, expect_labels=None,
                 missing_codes=(), levels=None, long_labels=False, long_missing=()):
        self.short = short
        self.name = name
        self.fmt = fmt
        self.stored = stored
        self.kind = kind
        self.expect = expect
        self.label = label
        self.width = width
        self.measure = measure
        self.labels = list(labels)
        self.missing = list(missing)
        self.missing_range = missing_range
        self.expect_labels = expect_labels if expect_labels is not None else []
        self.missing_codes = list(missing_codes)
        self.levels = levels
        self.long_labels = long_labels
        self.long_missing = list(long_missing)

    def pieces(self):
        """The widths of the records a text is stored in: one, or for a text wider than 255
        bytes one for each 252 bytes of its width, each of 255 bytes but the last."""
        if self.width == 0:
            return [0]
        if self.width <= 255:
            return [self.width]
        records = -(-self.width // 252)
        return [255] * (records - 1) + [self.width - 252 * (records - 1)]

    def eights(self):
        """The eights of a case the variable takes."""
        return sum(max(1, -(-width // 8)) for width in self.pieces())

    def format_name(self):
        kind, width, decimals = self.fmt
        return f"{FORMAT_NAMES[kind]}{width}" + (f".{decimals}" if decimals else "")


def table():
    """The table of the three larger files: six rows."""
    since_1582 = [159690, 141427, None, 0, 188968, 152444]
    # 2020-01-01, 1969-12-31, missing, 1582-10-14, 2100-02-28 and 2000-02-29, in days since 1970.
    since_1970 = ["18262", "-1", None, "-141428", "47540", "11016"]
    days = [SYSMIS if d is None else d * DAY for d in since_1582]
    # 2020-01-01 12:34:56, 1969-12-31 23:59:59, missing, 2001-09-09 01:46:40,
    # 2038-01-19 03:14:08, and half a second into 1970.
    moments = [159690 * DAY + 45296, 141427 * DAY + 86399, SYSMIS, 141428 * DAY + 1000000000,
               141428 * DAY + 2147483648, 141428 * DAY + 0.5]
    millis = ["1577882096000", "-1000", None, "1000000000000", "2147483648000", "500"]
    spans = [0, 3600, SYSMIS, 86399, 90000, 1.5]
    seconds = ["0", "3600", None, "86399", "90000", "1.5"]
    # The first days of January 2020, December 1969, February 2000 and February 2100, and
    # 14 October 1582, which lies in its month.
    months = [159690 * DAY, 141397 * DAY, SYSMIS, 152416 * DAY, 0, 188941 * DAY]
    month_counts = ["600", "-1", None, "361", "-4647", "1561"]
    # The first days of the first quarter of 2020, the last of 1969, the first of 2000 and of
    # 2100, and 14 October 1582, which lies in its quarter.
    quarters = [159690 * DAY, 141336 * DAY, SYSMIS, 152385 * DAY, 0, 188910 * DAY]
    quarter_counts = ["200", "-1", None, "120", "-1549", "520"]

    variables = [
        Variable("ID", "id", (F, 8, 0), [1, 2, 3, 4, 5, 6], "Int",
                 ["1", "2", "3", "4", "5", "6"], label="Identifier"),
        Variable("X", "x", (F, 8, 2), [1.5, -2.25, SYSMIS, 1e10, 0, 3], "Float",
                 ["1.5", "-2.25", None, "10000000000", "0", "3"]),
        # Nominal, and every value has a label: a category.
        Variable("SEX", "sex", (F, 1, 0), [1, 2, 2, 1, SYSMIS, 2], "Category",
                 ["Male", "Female", "Female", "Male", None, "Female"],
                 label="Sex of the respondent", measure=NOMINAL,
                 labels=[(1, "Male"), (2, "Female")],
                 expect_labels=[("1", "Male"), ("2", "Female")], levels=["Male", "Female"]),
        # Ordinal, with a code declared missing, whose label is no level. The labels are in
        # the file in another order than that of their codes.
        Variable("AGREE", "agree", (F, 1, 0), [1, 2, 3, 9, 5, 4], "Category:ordered",
                 ["Strongly disagree", "Disagree", "Neither", None, "Strongly agree", "Agree"],
                 label="Agreement", measure=ORDINAL, missing=[9],
                 labels=[(9, "Refused"), (5, "Strongly agree"), (4, "Agree"), (3, "Neither"),
                         (2, "Disagree"), (1, "Strongly disagree")],
                 expect_labels=[("1", "Strongly disagree"), ("2", "Disagree"), ("3", "Neither"),
                                ("4", "Agree"), ("5", "Strongly agree"), ("9", "Refused")],
                 missing_codes=["9"],
                 levels=["Strongly disagree", "Disagree", "Neither", "Agree", "Strongly agree"]),
        # A range declared missing, and one value more.
        Variable("INCOME", "income", (F, 8, 2), [100, 200, -1, 400, 998, 999], "Float",
                 ["100", "200", None, "400", None, None],
                 labels=[(998, "DK"), (999, "No answer")], missing=[-1], missing_range=(998, 999),
                 expect_labels=[("998", "DK"), ("999", "No answer")],
                 missing_codes=["998..999", "-1"]),
        # Nominal, and one value has no label: the codes stay.
        Variable("REGION", "region", (F, 2, 0), [1, 2, 3, 1, 2, 3], "Int",
                 ["1", "2", "3", "1", "2", "3"], measure=NOMINAL,
                 labels=[(1, "North"), (2, "South")],
                 expect_labels=[("1", "North"), ("2", "South")]),
        # A range declared missing that is open below.
        Variable("DEPTH", "depth", (F, 8, 0), [10, -1, -500, 0, 25, SYSMIS], "Int",
                 ["10", None, None, "0", "25", None], missing_range=(LOWEST, -1),
                 missing_codes=["lowest..-1"]),
        Variable("NAME", "name", (A, 25, 0),
                 ["Ann", "Bé", "", "a rather longer name here", "x", "Zoë"], "Str",
                 ["Ann", "Bé", "", "a rather longer name here", "x", "Zoë"],
                 label="Name, as given", width=25, measure=NOMINAL),
        # A text with labels for every value: a category, its levels in the order of the codes.
        Variable("CODE", "code", (A, 1, 0), ["M", "F", "F", "M", "F", "M"], "Category",
                 ["Male", "Female", "Female", "Male", "Female", "Male"], width=1,
                 measure=NOMINAL, labels=[("M", "Male"), ("F", "Female")],
                 expect_labels=[("F", "Female"), ("M", "Male")], levels=["Female", "Male"]),
        # A text wider than eight bytes, whose labels and missing value stand in records of
        # their own.
        Variable("TOWN", "town", (A, 12, 0),
                 ["York", "Northampton", "unknown", "York", "York", "Northampton"], "Category",
                 ["A city", "A town of the Midlands", None, "A city", "A city",
                  "A town of the Midlands"], width=12, measure=NOMINAL, long_labels=True,
                 labels=[("Northampton", "A town of the Midlands"), ("York", "A city")],
                 long_missing=["unknown"],
                 expect_labels=[("Northampton", "A town of the Midlands"), ("York", "A city")],
                 missing_codes=["unknown"], levels=["A town of the Midlands", "A city"]),
        # A text wider than 255 bytes, which the format cuts into records.
        Variable("LONG", "long_text", (A, 255, 0),
                 ["a" * 300, "b" * 255, "", "c" * 256, "d" * 252, "e"], "Str",
                 ["a" * 300, "b" * 255, "", "c" * 256, "d" * 252, "e"], width=300,
                 measure=NOMINAL),
        Variable("DAY", "day", (DATE, 11, 0), days, "Date", since_1970, label="A day"),
        Variable("USDAY", "us_day", (ADATE, 10, 0), days, "Date", since_1970),
        Variable("EUDAY", "eu_day", (EDATE, 10, 0), days, "Date", since_1970),
        Variable("JULIAN", "julian", (JDATE, 7, 0), days, "Date", since_1970),
        Variable("SORTED", "sorted_day", (SDATE, 10, 0), days, "Date", since_1970),
        Variable("WHEN", "when", (DATETIME, 20, 0), moments, "DateTime", millis),
        Variable("STAMP", "stamp", (YMDHMS, 19, 0), moments, "DateTime", millis),
        Variable("SPAN", "span", (TIME, 8, 0), spans, "Duration", seconds),
        Variable("DSPAN", "day_span", (DTIME, 12, 0), spans, "Duration", seconds),
        Variable("MINUTES", "minutes", (MTIME, 5, 0), spans, "Duration", seconds),
        Variable("MONTH", "month", (MOYR, 8, 0), months, "Period:month", month_counts),
        Variable("QUARTER", "quarter", (QYR, 8, 0), quarters, "Period:quarter", quarter_counts),
        # A week of a year is read as the day it holds.
        Variable("WEEK", "week", (WKYR, 10, 0), days, "Date", since_1970),
        Variable("V25", "a_long_variable_name_of_more_than_eight", (F, 8, 0),
                 [1, 0, 1, 0, 1, 0], "Int", ["1", "0", "1", "0", "1", "0"]),
        # Shown without decimals, and one value is not whole.
        Variable("HALF", "half", (F, 8, 0), [1, 2, 2.5, 4, 5, 6], "Float",
                 ["1", "2", "2.5", "4", "5", "6"]),
        Variable("WT", "wt", (F, 8, 3), [1, 1, 2, 0.5, 1.25, SYSMIS], "Float",
                 ["1", "1", "2", "0.5", "1.25", None], label="The weight"),
    ]
    return variables


def other_encoding(texts):
    """The table of the two files in another encoding: three rows, a text and a category."""
    name, label, values, kinds = texts
    return [
        Variable("ID", "id", (F, 8, 0), [1, 2, 3], "Int", ["1", "2", "3"]),
        Variable("NAME", name, (A, 24, 0), values, "Str", values, label=label, width=24,
                 measure=NOMINAL),
        Variable("KIND", "kind", (F, 1, 0), [1, 2, 1], "Category",
                 [kinds[0], kinds[1], kinds[0]], measure=NOMINAL,
                 labels=[(1, kinds[0]), (2, kinds[1])],
                 expect_labels=[("1", kinds[0]), ("2", kinds[1])], levels=list(kinds)),
    ]


def noted():
    """The table of the file of notes: three rows."""
    variables = [
        Variable("ID", "id", (F, 8, 0), [1, 2, 3], "Int", ["1", "2", "3"]),
        # A day with an hour into it, a number of seconds no Date holds, and a day. The label
        # of a value is not kept, as a Date holds none.
        Variable("D1", "d1", (DATE, 11, 0), [159690 * DAY + 3600, 1e17, 152444 * DAY], "Date",
                 ["18262", None, "11016"], labels=[(0, "The start")]),
        # Nominal, and two codes have one label: the codes stay.
        Variable("R1", "r1", (F, 1, 0), [1, 2, 1], "Int", ["1", "2", "1"], measure=NOMINAL,
                 labels=[(1, "Yes"), (2, "Yes")], expect_labels=[("1", "Yes"), ("2", "Yes")]),
    ]
    # Two ordinal variables with a value that has no label, named with a capital, which
    # `names: snake` changes.
    for at in (1, 2):
        variables.append(
            Variable(f"RANK{at}", f"Rank{at}", (F, 1, 0), [1, 2, 1], "Int", ["1", "2", "1"],
                     measure=ORDINAL, labels=[(1, "One")], expect_labels=[("1", "One")]))
    # Seven variables that declare a code missing and hold it.
    for at in range(1, 8):
        variables.append(
            Variable(f"M{at}", f"m{at}", (F, 1, 0), [1, 9, 2], "Int", ["1", None, "2"],
                     missing=[9], missing_codes=["9"]))
    variables.append(
        Variable("CASEWT", "CaseWeight", (F, 8, 2), [1, 2.5, 1], "Float", ["1", "2.5", "1"]))
    return variables


class File:
    def __init__(self, big, encoding):
        self.big = big
        self.encoding = encoding
        self.out = bytearray()

    def i32(self, value):
        self.out += struct.pack(">i" if self.big else "<i", value)

    def i64(self, value):
        self.out += struct.pack(">q" if self.big else "<q", value)

    def number(self, value):
        return struct.pack(">d" if self.big else "<d", value)

    def encoded(self, text):
        return text.encode(self.encoding)

    def text(self, content, width):
        assert len(content) <= width, (content, width)
        self.out += content + b" " * (width - len(content))

    def header(self, packing, weight, rows, label):
        self.out += b"$FL3" if packing == 2 else b"$FL2"
        self.text(b"@(#) SPSS DATA FILE laid out by hand", 60)
        self.i32(3 if packing == 2 else 2)
        self.i32(-1)
        self.i32(packing)
        self.i32(weight)
        self.i32(rows)
        self.out += self.number(100.0)
        self.text(b"01 Jan 26", 9)
        self.text(b"00:00:00", 8)
        self.text(self.encoded(label), 64)
        self.out += b"\0\0\0"

    def record(self, width, name, label, fmt, missing):
        """A variable record. `missing` is the count the record gives and the eights after it."""
        count, eights = missing
        self.i32(2)
        self.i32(width)
        self.i32(1 if label else 0)
        self.i32(count)
        packed = fmt[0] << 16 | fmt[1] << 8 | fmt[2]
        self.i32(packed)
        self.i32(packed)
        self.text(name.encode("ascii"), 8)
        if label:
            content = self.encoded(label)
            self.i32(len(content))
            self.text(content, -(-len(content) // 4) * 4)
        for eight in eights:
            self.out += eight

    def variable(self, v):
        if v.width == 0:
            eights = [self.number(x) for x in v.missing]
            count = len(eights)
            if v.missing_range:
                eights = [self.number(v.missing_range[0]), self.number(v.missing_range[1])] + eights
                count = -len(eights)
            self.record(0, v.short, v.label, v.fmt, (count, eights))
            return
        for at, width in enumerate(v.pieces()):
            name = v.short if at == 0 else f"{v.short}{at}"
            fmt = (A, width, 0)
            self.record(width, name, v.label if at == 0 else "", fmt, (0, []))
            for _ in range(1, -(-width // 8)):
                self.record(-1, "", "", (0, 0, 0), (0, []))

    def labels(self, v, slot):
        """The labels of the values of a number or of a text of at most eight bytes."""
        self.i32(3)
        self.i32(len(v.labels))
        for value, label in v.labels:
            if v.width == 0:
                self.out += self.number(value)
            else:
                self.text(self.encoded(value), 8)
            content = self.encoded(label)
            self.out.append(len(content))
            self.text(content, -(-(len(content) + 1) // 8) * 8 - 1)
        self.i32(4)
        self.i32(1)
        self.i32(slot)

    def extension(self, kind, size, content):
        assert len(content) % size == 0
        self.i32(7)
        self.i32(kind)
        self.i32(size)
        self.i32(len(content) // size)
        self.out += content

    def packed(self, fmt, *values):
        return struct.pack((">" if self.big else "<") + fmt, *values)


def eights_of(file, v, row):
    """The eights of one value: `("code", n)` for what the packing by codes writes as one
    byte, and `("raw", bytes)` for eight bytes written out."""
    out = []
    value = v.stored[row]
    if v.width == 0:
        if value == SYSMIS:
            return [("code", 255)]
        if value == int(value) and -99 <= value <= 151:
            return [("code", int(value) + 100)]
        return [("raw", file.number(value))]
    left = file.encoded(value)
    for width in v.pieces():
        held = left[:width]
        left = left[width:]
        held += b" " * (max(1, -(-width // 8)) * 8 - len(held))
        for at in range(0, len(held), 8):
            piece = held[at:at + 8]
            out.append(("code", 254) if piece == b" " * 8 else ("raw", piece))
    assert not left
    return out


def plain(file, elements):
    out = bytearray()
    for kind, value in elements:
        if kind == "raw":
            out += value
        elif value == 254:
            out += b" " * 8
        elif value == 255:
            out += file.number(SYSMIS)
        else:
            out += file.number(float(value - 100))
    return bytes(out)


def coded(elements):
    out = bytearray()
    for at in range(0, len(elements), 8):
        group = elements[at:at + 8]
        codes = [value if kind == "code" else 253 for kind, value in group]
        out += bytes(codes + [0] * (8 - len(codes)))
        for kind, value in group:
            if kind == "raw":
                out += value
    return bytes(out)


def stored_block(content):
    """A zlib stream that holds its bytes as they are, in one stored block."""
    assert len(content) < 65536
    return (b"\x78\x01\x01" + struct.pack("<HH", len(content), len(content) ^ 0xFFFF) + content
            + struct.pack(">I", zlib.adler32(content)))


def build(variables, big, packing, encoding, named, code_page, label, weight, documents):
    """One file. `packing` is 0 for plain data, 1 for the codes and 2 for the codes packed by
    zlib. `named` is the name of the encoding the file gives, or `None` where it gives only
    the number of its code page."""
    file = File(big, encoding)
    rows = len(variables[0].stored)
    slots = {}
    slot = 1
    for v in variables:
        slots[v.short] = slot
        slot += v.eights()
    file.header(packing, slots[weight] if weight else 0, rows, label)
    for v in variables:
        file.variable(v)
    for v in variables:
        if v.labels and not v.long_labels:
            file.labels(v, slots[v.short])
    if documents:
        file.i32(6)
        file.i32(len(documents))
        for line in documents:
            file.text(file.encoded(line), 80)
    file.extension(3, 4, file.packed("8i", 23, 0, 0, 720, 1, 1, 1 if big else 2, code_page))
    file.extension(4, 8, file.number(SYSMIS) + file.number(HIGHEST) + file.number(LOWEST))
    # The level, the width of the column and the alignment of each record that has a name.
    display = b""
    for v in variables:
        for _ in v.pieces():
            display += file.packed("3i", v.measure, 8, 0 if v.width else 1)
    file.extension(11, 4, display)
    file.extension(13, 1, file.encoded("\t".join(f"{v.short}={v.name}" for v in variables)))
    wide = [v for v in variables if v.width > 255]
    if wide:
        file.extension(14, 1, b"".join(f"{v.short}={v.width:05}".encode("ascii") + b"\0\t"
                                       for v in wide))
    file.extension(16, 8, file.packed("2q", 1, rows))
    if named:
        file.extension(20, 1, named.encode("ascii"))
    for v in variables:
        if v.long_labels:
            content = file.packed("i", len(v.name)) + v.name.encode("ascii")
            content += file.packed("2i", v.width, len(v.labels))
            for value, text in v.labels:
                held = file.encoded(value).ljust(v.width)
                content += file.packed("i", len(held)) + held
                content += file.packed("i", len(file.encoded(text))) + file.encoded(text)
            file.extension(21, 1, content)
        if v.long_missing:
            content = file.packed("i", len(v.name)) + v.name.encode("ascii")
            content += bytes([len(v.long_missing)])
            for value in v.long_missing:
                content += file.packed("i", 8) + file.encoded(value).ljust(8)
            file.extension(22, 1, content)
    file.i32(999)
    file.i32(0)

    elements = []
    for row in range(rows):
        for v in variables:
            elements += eights_of(file, v, row)
    if packing == 0:
        file.out += plain(file, elements)
    elif packing == 1:
        file.out += coded(elements)
    else:
        data = coded(elements)
        head = len(file.out)
        blocks = [data[at:at + 1000] for at in range(0, len(data), 1000)]
        packed = [stored_block(block) for block in blocks]
        trailer = head + 24 + sum(len(p) for p in packed)
        file.i64(head)
        file.i64(trailer)
        file.i64(24 + 24 * len(blocks))
        for p in packed:
            file.out += p
        file.i64(-100)
        file.i64(0)
        file.i32(0x3FF000)
        file.i32(len(blocks))
        unpacked_at, at = head, head + 24
        for block, p in zip(blocks, packed):
            file.i64(unpacked_at)
            file.i64(at)
            file.i32(len(block))
            file.i32(len(p))
            unpacked_at += len(block)
            at += len(p)
    return bytes(file.out)


def describe(variables, big, packing, named, label, weight, documents):
    described = {}
    for v in variables:
        assert len(v.expect) == len(v.stored), v.name
        described[v.name] = {
            "type": v.kind,
            "format": f"A{v.width}" if v.width else v.format_name(),
            "label": v.label,
            "measure": LEVELS[v.measure],
            "labels": [{"code": code, "label": text} for code, text in v.expect_labels],
            "missing_codes": v.missing_codes,
            "levels": v.levels if v.levels is not None else [],
            "values": v.expect,
        }
    return {
        "most_significant_byte_first": big,
        "packing": ["plain", "codes", "zlib"][packing],
        "encoding": named if named else "",
        "label": label,
        "rows": len(variables[0].stored),
        "weight": weight if weight else "",
        "documents": len(documents),
        "names": [v.name for v in variables],
        "variables": described,
    }


def main():
    os.makedirs(folder, exist_ok=True)
    files = {}

    def keep(name, variables, big, packing, encoding, named, code_page, label="", weight=None,
             documents=()):
        content = build(variables, big, packing, encoding, named, code_page, label, weight,
                        documents)
        with open(os.path.join(folder, name), "wb") as out:
            out.write(content)
        weight_name = next((v.name for v in variables if v.short == weight), None)
        files[name] = describe(variables, big, packing, named, label, weight_name, documents)

    documents = ["The first line of the documents.", "The second."]
    for name, big, packing in [
        ("built_codes.sav", False, 1),
        ("built_codes_msf.sav", True, 1),
        ("built_plain.sav", False, 0),
        ("built_plain_msf.sav", True, 0),
        ("built_zlib.zsav", False, 2),
        ("built_zlib_msf.zsav", True, 2),
    ]:
        keep(name, table(), big, packing, "utf-8", "UTF-8", 65001, label="Built by hand",
             weight="WT", documents=documents)
    # Text in Windows-1251, which the file names.
    keep("built_1251.sav",
         other_encoding(("name", "Имя и отчество", ["Анна", "Борис Петрович", "Ёж"],
                         ("город", "село"))),
         False, 1, "windows-1251", "windows-1251", 1251, label="Файл")
    # The same, with a variable whose name is in the encoding too. R's `haven` 2.5.5 does not
    # open this one.
    keep("built_1251_name.sav",
         other_encoding(("имя", "Имя и отчество", ["Анна", "Борис Петрович", "Ёж"],
                         ("город", "село"))),
         False, 1, "windows-1251", "windows-1251", 1251, label="Файл")
    # Text in Windows-1250, by the number of its code page alone.
    keep("built_cp1250.sav",
         other_encoding(("name", "Jméno a příjmení", ["Łódź", "žluťoučký kůň", "Ősz"],
                         ("město", "vesnice"))),
         True, 0, "windows-1250", None, 1250)
    keep("built_notes.sav", noted(), False, 1, "utf-8", "UTF-8", 65001, weight="CASEWT",
         documents=["One line."])
    # One row of two numbers, and nothing beside them.
    keep("built_one.sav",
         [Variable("ID", "id", (F, 8, 0), [7], "Int", ["7"]),
          Variable("X", "x", (F, 8, 2), [2.5], "Float", ["2.5"])],
         False, 1, "utf-8", "UTF-8", 65001)

    reference = {
        "software": "Python struct module (standard library), each SPSS system file built "
                    "byte by byte from the published layout of the format",
        "python": platform.python_version(),
        "note": "numbers with 17 significant digits; dates in days, times in milliseconds "
                "and periods in counts since 1970; spans of time in seconds; no SPSS wrote "
                "or read a file",
    }
    with open(os.path.join(folder, "built.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": reference, "files": files}, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print(f"{len(files)} SPSS files built in {folder}")


if __name__ == "__main__":
    main()
