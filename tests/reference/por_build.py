"""SPSS portable files built character by character, for `import` to read (release 0.12.0,
step 8c).

`import` reads `.por` files (Language Reference, sections 4.3 and 6.1). No program at hand
writes one: R's `haven` and `foreign` only read them. This script lays out small files from
the published descriptions of the format: one table of 26 variables and 6 rows, written four
ways (lines ended by a carriage return and a line feed; by a line feed alone with the blanks
at the end of each line cut off, as a program that passes text on may leave them; every
character as EBCDIC has it, through the table of characters a portable file carries; and
with labels and values that hold accented letters as Windows-1252 has them), a file of the
two print formats SPSS added last, which `foreign` does not know, a file of what `import`
has a note for, and a file whose value labels name a variable twice. Only the files `haven`
alone is asked to read carry documents, which `foreign` does not read past. Nothing here
uses the engine, and no SPSS wrote or read a file.

Beside the files, in `por/`, the script writes `built.json`: for each file, what a reader
must find in it. Every expected value is written out below next to the stored one. A
portable file writes its numbers in base 30, and the script checks each expected value
against the stored text by exact arithmetic on fractions, which is not the rule the reader
follows. The Rust tests hold `import` to that description, and
`tests/reference/r/por_read.R` says what R's `haven` and `foreign` read from the same files.

It also writes `numbers.json`: numbers as a portable file writes them, each with the double
nearest to it, a tie to the even one, found by exact arithmetic on fractions. The kernel's
test holds the reader's own arithmetic to every one. `numbers.por` is a file of one variable
that holds, in their order, the numbers of that list a double can hold, so that `import` is
held to them too, on every kind of machine the engine is built for.

A number is described with 17 significant digits, a date as whole days since 1970, a time as
whole milliseconds since 1970, a span of time in seconds, and a period as its count from
1970. A missing value is `null`.

Continuous integration runs the script and compares what it writes with the committed
copies. Run with `python3 -I tests/reference/por_build.py`.
"""

import json
import os
import platform
import struct
from fractions import Fraction

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(here, "por")

# The numbers SPSS gives its print formats, which a portable file shares with a system file.
A, F = 1, 5
DATE, TIME, DATETIME, ADATE, JDATE, DTIME = 20, 21, 22, 23, 24, 25
MOYR, QYR, WKYR, EDATE, SDATE, MTIME, YMDHMS = 28, 29, 30, 38, 39, 40, 41
FORMAT_NAMES = {
    A: "A", F: "F", DATE: "DATE", TIME: "TIME", DATETIME: "DATETIME", ADATE: "ADATE",
    JDATE: "JDATE", DTIME: "DTIME", MOYR: "MOYR", QYR: "QYR", WKYR: "WKYR", EDATE: "EDATE",
    SDATE: "SDATE", MTIME: "MTIME", YMDHMS: "YMDHMS",
}

# SPSS counts time in seconds from the midnight that began 14 October 1582.
DAY = 86400

# The system-missing value, which a portable file writes as an asterisk and a point.
SYSMIS = None

DIGITS = "0123456789ABCDEFGHIJKLMNOPQRST"

# The characters of the portable character set from its number 64 to its number 186, as
# ASCII has them; a blank where the set has a character ASCII has not, or none.
SET = ("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz .<(+ &[]!$*);^-/|,%_>?`:#@'=\""
       + " " * 6 + "~" + " " * 21 + "{}\\")
assert len(SET) == 123


def whole(n):
    """A whole number that is not negative, in base 30."""
    assert n >= 0
    text = ""
    while True:
        text = DIGITS[n % 30] + text
        n //= 30
        if n == 0:
            return text


def written(value):
    """A number as a portable file writes it, exactly, without the stroke that ends it."""
    f = Fraction(value)
    sign = "-" if f < 0 else ""
    f = abs(f)
    n = f.numerator // f.denominator
    rest = f - n
    text = whole(n) if n or not rest else ""
    if rest:
        text += "."
        while rest:
            rest *= 30
            digit = rest.numerator // rest.denominator
            text += DIGITS[digit]
            rest -= digit
            assert len(text) < 100, value
    return sign + text


def fraction_of(text):
    """The number a text in base 30 writes, as a fraction."""
    sign = 1
    if text.startswith("-"):
        sign, text = -1, text[1:]
    power = 0
    for mark in "+-":
        if mark in text:
            text, exponent = text.split(mark)
            power = int(exponent, 30) * (1 if mark == "+" else -1)
    digits, _, after = text.partition(".")
    value = Fraction(int(digits + after, 30)) * Fraction(30) ** (power - len(after))
    return sign * value


def nearest(fraction):
    """The double nearest to a fraction, a tie to the even one; `None` where it is beyond
    what a double holds. Python divides two whole numbers so."""
    try:
        return fraction.numerator / fraction.denominator
    except OverflowError:
        return None


def around(n):
    """A whole number of more than a hundred digits as two numbers of a hundred digits and
    a power of thirty: the next below it and the next above."""
    digits = whole(n)
    power = len(digits) - 100
    assert power > 0
    below = n // 30 ** power
    return [f"{whole(below)}+{whole(power)}", f"{whole(below + 1)}+{whole(power)}"]


def field(text):
    """A text: its length and then its characters."""
    return whole(len(text)) + "/" + text


class Variable:
    """A variable as it is stored, and beside it what a reader must find.

    `stored` holds for each row a number, a text in base 30 between quotes (`"n:.A"`),
    `SYSMIS`, or the text of a text variable. `expect` is the description: each value as text
    or `None`.
    """

    def __init__(self, name, fmt, stored, kind, expect, label="", width=0, labels=(),
                 missing=(), below=None, above=None, between=None, expect_labels=(),
                 missing_codes=()):
        self.name = name
        self.fmt = fmt
        self.stored = stored
        self.kind = kind
        self.expect = expect
        self.label = label
        self.width = width
        self.labels = list(labels)
        self.missing = list(missing)
        self.below = below
        self.above = above
        self.between = between
        self.expect_labels = list(expect_labels)
        self.missing_codes = list(missing_codes)

    def format_name(self):
        kind, width, decimals = self.fmt
        return f"{FORMAT_NAMES[kind]}{width}" + (f".{decimals}" if decimals else "")

    def value(self, stored):
        """A value of the variable as the file writes it."""
        if self.width:
            return field(stored)
        if stored is SYSMIS:
            return "*."
        if isinstance(stored, str):
            assert stored.startswith("n:")
            return stored[2:] + "/"
        return written(stored) + "/"


def numbers_agree(v):
    """Each expected number is the double nearest to what the file writes."""
    if v.width or v.kind not in ("Int", "Float"):
        return
    for stored, expect in zip(v.stored, v.expect):
        if stored is SYSMIS or expect is None:
            continue
        text = v.value(stored)[:-1]
        assert nearest(fraction_of(text)) == float(expect), (v.name, text, expect)


def table(accented):
    """The table of the four larger files: six rows."""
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
    if accented:
        names = ["Ann", "Bé", "", "a rather longer name here", "x", "Zoë"]
        name_label, town, town_label = "Name, as given: prénom", "Orléans", "Une ville"
    else:
        names = ["Ann", "Bea", "", "a rather longer name here", "x", "Zoe"]
        name_label, town, town_label = "Name, as given", "York", "A city"

    variables = [
        Variable("ID", (F, 8, 0), [1, 2, 3, 4, 5, 6], "Int", ["1", "2", "3", "4", "5", "6"],
                 label="Identifier"),
        Variable("X", (F, 8, 2), [1.5, -2.25, SYSMIS, 1e10, 0, 3], "Float",
                 ["1.5", "-2.25", None, "10000000000", "0", "3"]),
        # A portable file gives no measurement level, so a variable with a label for every
        # value keeps its codes, with the labels beside them.
        Variable("SEX", (F, 1, 0), [1, 2, 2, 1, SYSMIS, 2], "Int",
                 ["1", "2", "2", "1", None, "2"], label="Sex of the respondent",
                 labels=[(1, "Male"), (2, "Female")],
                 expect_labels=[("1", "Male"), ("2", "Female")]),
        # A code declared missing. The labels are in the file in another order than that of
        # their codes.
        Variable("AGREE", (F, 1, 0), [1, 2, 3, 9, 5, 4], "Int",
                 ["1", "2", "3", None, "5", "4"], label="Agreement", missing=[9],
                 labels=[(9, "Refused"), (5, "Strongly agree"), (4, "Agree"), (3, "Neither"),
                         (2, "Disagree"), (1, "Strongly disagree")],
                 expect_labels=[("1", "Strongly disagree"), ("2", "Disagree"), ("3", "Neither"),
                                ("4", "Agree"), ("5", "Strongly agree"), ("9", "Refused")],
                 missing_codes=["9"]),
        # A range declared missing, and one value more.
        Variable("INCOME", (F, 8, 2), [100, 200, -1, 400, 998, 999], "Float",
                 ["100", "200", None, "400", None, None],
                 labels=[(998, "DK"), (999, "No answer")], missing=[-1], between=(998, 999),
                 expect_labels=[("998", "DK"), ("999", "No answer")],
                 missing_codes=["998..999", "-1"]),
        # The labels of REGION are given in one set with those of AREA.
        Variable("REGION", (F, 2, 0), [1, 2, 3, 1, 2, 3], "Int", ["1", "2", "3", "1", "2", "3"],
                 expect_labels=[("1", "North"), ("2", "South")]),
        Variable("AREA", (F, 2, 0), [2, 2, 1, 1, SYSMIS, 2], "Int",
                 ["2", "2", "1", "1", None, "2"],
                 expect_labels=[("1", "North"), ("2", "South")]),
        # A range declared missing that is open below, and one that is open above.
        Variable("DEPTH", (F, 8, 0), [10, -1, -500, 0, 25, SYSMIS], "Int",
                 ["10", None, None, "0", "25", None], below=-1, missing_codes=["lowest..-1"]),
        Variable("HEIGHT", (F, 8, 1), [150.5, 900, 171, 1e6, 0, 899.5], "Float",
                 ["150.5", None, "171", None, "0", "899.5"], above=900,
                 missing_codes=["900..highest"]),
        Variable("NAME", (A, 25, 0), names, "Str", names, label=name_label, width=25),
        # A text with labels, and a text with a value declared missing.
        Variable("CODE", (A, 1, 0), ["M", "F", "F", "M", "F", "M"], "Str",
                 ["M", "F", "F", "M", "F", "M"], width=1,
                 labels=[("M", "Male"), ("F", "Female")],
                 expect_labels=[("F", "Female"), ("M", "Male")]),
        Variable("TOWN", (A, 12, 0),
                 [town, "Northampton", "unknown", town, town, "Northampton"], "Str",
                 [town, "Northampton", None, town, town, "Northampton"], width=12,
                 labels=[("Northampton", "A town of the Midlands"), (town, town_label)],
                 missing=["unknown"],
                 expect_labels=sorted([("Northampton", "A town of the Midlands"),
                                       (town, town_label)]),
                 missing_codes=["unknown"]),
        Variable("DAY", (DATE, 11, 0), days, "Date", since_1970, label="A day"),
        Variable("USDAY", (ADATE, 10, 0), days, "Date", since_1970),
        Variable("EUDAY", (EDATE, 10, 0), days, "Date", since_1970),
        Variable("JULIAN", (JDATE, 7, 0), days, "Date", since_1970),
        Variable("SORTED", (SDATE, 10, 0), days, "Date", since_1970),
        Variable("WHEN", (DATETIME, 20, 0), moments, "DateTime", millis),
        Variable("SPAN", (TIME, 8, 0), spans, "Duration", seconds),
        Variable("DSPAN", (DTIME, 12, 0), spans, "Duration", seconds),
        Variable("MONTH", (MOYR, 8, 0), months, "Period:month", month_counts),
        Variable("QUARTER", (QYR, 8, 0), quarters, "Period:quarter", quarter_counts),
        # A week of a year is read as the day it holds.
        Variable("WEEK", (WKYR, 10, 0), days, "Date", since_1970),
        # Shown without decimals, and one value is not whole.
        Variable("HALF", (F, 8, 0), [1, 2, 2.5, 4, 5, 6], "Float",
                 ["1", "2", "2.5", "4", "5", "6"]),
        # Numbers as the file may write them and a double does not hold exactly: a third, a
        # tenth, a power of thirty, a negative fraction, ten digits after the point (28.38
        # less 30 to the power -10, whose nearest double is that of 28.38), and blanks before
        # the number.
        Variable("WRITTEN", (F, 8, 4),
                 ["n:.A", "n:.3", "n:1+5", "n:-1F.O", "n:S.BBTTTTTTTT", "n:  2.F-1"], "Float",
                 ["0.33333333333333331", "0.10000000000000001", "24300000",
                  "-45.799999999999997", "28.379999999999999", "0.083333333333333329"]),
        Variable("WT", (F, 8, 3), [1, 1, 2, 0.5, 1.25, SYSMIS], "Float",
                 ["1", "1", "2", "0.5", "1.25", None], label="The weight"),
    ]
    shared = [(["REGION", "AREA"], [(1, "North"), (2, "South")])]
    return variables, shared


def newer():
    """A table of six rows with the two print formats SPSS added last."""
    moments = [159690 * DAY + 45296, 141427 * DAY + 86399, SYSMIS, 141428 * DAY + 1000000000,
               141428 * DAY + 2147483648, 141428 * DAY + 0.5]
    millis = ["1577882096000", "-1000", None, "1000000000000", "2147483648000", "500"]
    spans = [0, 3600, SYSMIS, 86399, 90000, 1.5]
    seconds = ["0", "3600", None, "86399", "90000", "1.5"]
    variables = [
        Variable("ID", (F, 8, 0), [1, 2, 3, 4, 5, 6], "Int", ["1", "2", "3", "4", "5", "6"]),
        Variable("STAMP", (YMDHMS, 19, 0), moments, "DateTime", millis),
        Variable("MINUTES", (MTIME, 5, 0), spans, "Duration", seconds),
    ]
    return variables, []


def noted():
    """The table of the file of notes: three rows."""
    variables = [
        Variable("ID", (F, 8, 0), [1, 2, 3], "Int", ["1", "2", "3"]),
        # A day with an hour into it, a number of seconds no Date holds, and a day. The label
        # of a value is not kept, as a Date holds none.
        Variable("D1", (DATE, 11, 0), [159690 * DAY + 3600, 10 ** 17, 152444 * DAY], "Date",
                 ["18262", None, "11016"], labels=[(0, "The start")]),
    ]
    # Seven variables that declare a code missing and hold it.
    for at in range(1, 8):
        variables.append(
            Variable(f"M{at}", (F, 1, 0), [1, 9, 2], "Int", ["1", None, "2"], missing=[9],
                     missing_codes=["9"]))
    variables.append(
        Variable("CASEWT", (F, 8, 2), [1, 2.5, 1], "Float", ["1", "2.5", "1"]))
    return variables, []


def odd():
    """A table of three rows whose one set of value labels names a variable twice, and a
    name that is no variable's: the labels are given once to each variable there is."""
    variables = [
        Variable("ID", (F, 8, 0), [1, 2, 3], "Int", ["1", "2", "3"]),
        Variable("R1", (F, 1, 0), [1, 2, 1], "Int", ["1", "2", "1"],
                 expect_labels=[("1", "Yes"), ("2", "No")]),
        Variable("R2", (F, 1, 0), [2, 2, 1], "Int", ["2", "2", "1"],
                 expect_labels=[("1", "Yes"), ("2", "No")]),
    ]
    return variables, [(["R1", "R2", "R1", "NOSUCH"], [(1, "Yes"), (2, "No")])]


def build(variables, shared, line_end, cut, ebcdic, weight, documents):
    """The bytes of a file."""
    body = ["A", field("20270101"), field("120000"),
            "1", field("Built by hand, character by character"),
            "4", whole(len(variables)) + "/",
            "5", whole(11) + "/"]
    if weight:
        body += ["6", field(weight)]
    for v in variables:
        kind, width, decimals = v.fmt
        fmt = "".join(whole(part) + "/" for part in (kind, width, decimals))
        body += ["7", whole(v.width) + "/", field(v.name), fmt, fmt]
        # A range stands before a single value, as in a system file.
        if v.below is not None:
            body += ["9", v.value(v.below)]
        if v.above is not None:
            body += ["A", v.value(v.above)]
        if v.between is not None:
            body += ["B", v.value(v.between[0]), v.value(v.between[1])]
        for value in v.missing:
            body += ["8", v.value(value)]
        if v.label:
            body += ["C", field(v.label)]
    by_name = {v.name: v for v in variables}
    sets = [([v.name], v.labels) for v in variables if v.labels] + shared
    for names, labels in sets:
        first = by_name[names[0]]
        body += ["D", whole(len(names)) + "/"] + [field(name) for name in names]
        body += [whole(len(labels)) + "/"]
        for value, label in labels:
            body += [first.value(value), field(label)]
    if documents:
        body += ["E", whole(len(documents)) + "/"] + [field(line) for line in documents]
    body += ["F"]
    for row in range(len(variables[0].stored)):
        body += [v.value(v.stored[row]) for v in variables]
    text = "SPSSPORT" + "".join(body)
    # The data end with `Z`, which fills the last line.
    text += "Z" * (80 - (200 + 256 + len(text)) % 80)

    if ebcdic:
        def encoded(chars):
            return chars.encode("cp037")
    else:
        def encoded(chars):
            return chars.encode("windows-1252")
    # What the file is, five times, and the byte it writes each character of the portable
    # set with. A character it does not write has the byte of the digit nought.
    splash = b"".join(encoded("ASCII SPSS PORT FILE").ljust(40, encoded(" ")) for _ in range(5))
    nought = encoded("0")
    characters = bytearray(nought * 256)
    for at, char in enumerate(SET):
        if char != " " or at == 62:
            characters[64 + at:65 + at] = encoded(char)
    content = splash + bytes(characters) + encoded(text)
    assert len(content) % 80 == 0
    # With its blanks cut, a line that is all blanks is an empty one.
    blank = encoded(" ")
    lines = []
    for start in range(0, len(content), 80):
        line = content[start:start + 80]
        if cut:
            line = line.rstrip(blank)
        lines.append(line + line_end)
    return b"".join(lines)


def describe(variables, line_end, cut, ebcdic, weight, documents):
    described = {}
    for v in variables:
        assert len(v.expect) == len(v.stored), v.name
        numbers_agree(v)
        described[v.name] = {
            "type": v.kind,
            "format": f"A{v.width}" if v.width else v.format_name(),
            "label": v.label,
            "labels": [{"code": code, "label": text} for code, text in v.expect_labels],
            "missing_codes": v.missing_codes,
            "values": v.expect,
        }
    return {
        "line_ends": "CR LF" if line_end == b"\r\n" else "LF",
        "lines": "cut" if cut else "whole",
        "characters": "EBCDIC" if ebcdic else "ASCII",
        "rows": len(variables[0].stored),
        "weight": weight if weight else "",
        "documents": len(documents),
        "names": [v.name for v in variables],
        "variables": described,
    }


class Draws:
    """Numbers drawn in an order that is the same on every machine and with every Python."""

    def __init__(self, seed):
        self.state = seed

    def below(self, n):
        self.state = (self.state * 6364136223846793005 + 1442695040888963407) % 2 ** 64
        return (self.state >> 16) % n


def numbers():
    """Numbers as a portable file writes them, each with the double nearest to it."""
    texts = [
        "0", "-0", "1", "T", "10", "-9", ".F", "-.F", "1.F", "2B.5", ".A", ".3", "1+5", "5+2",
        "1-1", "3-1", "1F.O", "S.BBTTTTTTTT", "A09.NTTTTTTT", "1Q.DBK3", "4H.SF", "0.0",
        "00012.300", "1+0", "1-0", "0+T", "0-TTT",
        # Whole numbers a double holds, and the first it does not: a tie goes to the even one.
        whole(2 ** 53 - 1), whole(2 ** 53), whole(2 ** 53 + 1), whole(2 ** 53 + 2),
        whole(2 ** 53 + 3), whole(2 ** 54 + 2), whole(2 ** 54 + 6), whole(2 ** 64 - 1),
        whole(2 ** 64), whole(2 ** 64 + 2 ** 11), whole(2 ** 64 + 2 ** 11 + 1),
        whole(3 * 2 ** 63 + 2 ** 10), whole(2 ** 100 + 2 ** 47), whole(2 ** 100 + 2 ** 47 + 1),
        # A tie in a fraction: one and half a unit in the last place, and a little more.
        written(Fraction(2 ** 53 + 1, 2 ** 53)), written(Fraction(2 ** 53 + 3, 2 ** 53)),
        # About the largest double, and the number half way from it to the power of two it
        # stops short of, from which every number is beyond: each written with a hundred
        # digits, the next below and the next above.
        *around(int(1.7976931348623157e308)), *around(2 ** 1024 - 2 ** 970),
        *around(2 ** 1024), "1+6T", "1+6S", "T+6S", "1+70", "1+TT",
        # The smallest doubles, and what is below them.
        "1-7B", "1-79", "1-7A", "8-7A", "1-70", "1-6T", "1-TT",
        "T" * 100, "T" * 100 + "-B0", "." + "T" * 100, "1" + "0" * 99,
        # Numbers as SPSS 10 wrote them in a file of medical measurements, where one or the
        # other of R's two readers gives a double one unit in the last place away.
        "15.2JE3", "1A.62A6", "1A.R0LI", "1G.BL2L", "1H.5D7O", "1I.PBC", "1J.ONEL", "1M.L",
        "1M.LMSF", "1Q.98DO", "2.FR", "2.KC", "2.OI", "2.T3", "22.017O", "22.HB5L", "22.JA9I",
        "27.R669", "2B.QNQC", "3.FR", "3.KC", "3.L", "3.LI", "3.NC", "3.OI", "3.T3", "3F.C",
        "40.R", "5F.PETTTTTTT", "70.O", "A09.NTTTTTTT", "AS.I00000001", "BGG.NTTTTTTT",
        "C86.I0000001", "D.9", "D.O", "H.3000000001", "L.I000000001", "Q.AF00000001",
    ]
    draws = Draws(20270101)
    for case in range(1500):
        length = [1, 2, 3, 5, 8, 11, 12, 13, 14, 20, 40, 100][draws.below(12)]
        digits = "".join(DIGITS[draws.below(30)] for _ in range(length))
        point = draws.below(length + 2)
        if point <= length:
            digits = digits[:point] + "." + digits[point:]
        text = ("-" if draws.below(4) == 0 else "") + digits
        style = draws.below(6)
        if style == 0:
            text += "+" + whole(draws.below(215))
        elif style == 1:
            text += "-" + whole(draws.below(340))
        elif style == 2:
            text += "+-"[draws.below(2)] + whole(draws.below(12))
        texts.append(text)
    cases = []
    for text in texts:
        value = nearest(fraction_of(text))
        if value is None:
            cases.append({"text": text, "double": "beyond"})
            continue
        if text.startswith("-"):
            value = -abs(value) if value else -0.0
        cases.append({"text": text, "double": "%016x" % struct.unpack("<Q", struct.pack("<d", value))[0]})
    return cases


def main():
    os.makedirs(folder, exist_ok=True)
    files = {}

    def keep(name, tabled, line_end=b"\r\n", cut=False, ebcdic=False, weight=None,
             documents=()):
        variables, shared = tabled
        content = build(variables, shared, line_end, cut, ebcdic, weight, documents)
        with open(os.path.join(folder, name), "wb") as out:
            out.write(content)
        files[name] = describe(variables, line_end, cut, ebcdic, weight, documents)

    documents = ["The first line of the documents.", "The second."]
    keep("built.por", table(False), weight="WT")
    keep("built_cut.por", table(False), line_end=b"\n", cut=True, weight="WT",
         documents=documents)
    keep("built_ebcdic.por", table(False), ebcdic=True, weight="WT")
    keep("built_1252.por", table(True), weight="WT")
    keep("built_newer.por", newer(), documents=documents)
    keep("built_notes.por", noted(), weight="CASEWT", documents=["One line."])
    keep("built_odd.por", odd())

    reference = {
        "software": "Python fractions module (standard library), each SPSS portable file "
                    "built character by character from the published layout of the format",
        "python": platform.python_version(),
        "note": "numbers with 17 significant digits; dates in days, times in milliseconds "
                "and periods in counts since 1970; spans of time in seconds; no SPSS wrote "
                "or read a file",
    }
    with open(os.path.join(folder, "built.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": reference, "files": files}, out, ensure_ascii=False, indent=1)
        out.write("\n")
    listed = numbers()
    held = [case["text"] for case in listed if case["double"] != "beyond"]
    column = Variable("N", (F, 8, 2), ["n:" + text for text in held], "Float", held)
    with open(os.path.join(folder, "numbers.por"), "wb") as out:
        out.write(build([column], [], b"\r\n", False, False, None, []))
    with open(os.path.join(folder, "numbers.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": {
            "software": "Python fractions module (standard library): the double nearest to "
                        "each number written in base 30, a tie to the even one, by exact "
                        "arithmetic",
            "python": platform.python_version(),
            "note": "each double as its 64 bits in hexadecimal; `beyond` where the number "
                    "is beyond what a double holds",
        }, "numbers": listed}, out, indent=0)
        out.write("\n")
    print(f"{len(files) + 1} SPSS portable files built in {folder}")


if __name__ == "__main__":
    main()
