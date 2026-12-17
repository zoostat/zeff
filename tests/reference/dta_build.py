"""Stata files built byte by byte, for `import` to read (release 0.11.0, step 22b).

`import` reads `.dta` files of the versions 102 to 119 (Language Reference, section 6.1). R
writes six of those versions and no program on a developer's machine writes the oldest, so this
script lays out a small file in each of the thirteen versions from the published descriptions
of the format: Stata's own for the versions from 113, and for the older ones the sizes that
the readers of pandas and of R's `foreign` use, which were made from files of those versions.
Nothing here uses the engine, and no Stata wrote or read a file.

Beside the files, in `dta/`, the script writes `built.json`: for each file, what a reader must
find in it. Every expected value is written out below next to the stored one, and none is
computed by the rule the reader follows. The Rust test
`packages/tier1/data/tests/stata_read.rs` holds `import` to that description, and
`tests/reference/r/dta_read.R` says what R's `haven` and `foreign` read from the same files.

A number is described with 17 significant digits, a date as whole days since 1970, a time as
whole milliseconds since 1970, and a period as its count from 1970. A missing value is `null`.

Continuous integration runs the script and compares what it writes with the committed copies.
Run with `python3 -I tests/reference/dta_build.py`.
"""

import json
import os
import platform
import struct

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(here, "dta")

FIXED = [102, 103, 104, 105, 108, 110, 111, 113, 114, 115]
TAGGED = [117, 118, 119]


class Missing:
    """Stata's `.`: a missing value without a letter."""


class Letter:
    """A missing value with a letter, from version 113. Before it the file holds `plain`."""

    def __init__(self, letter, plain, expect):
        self.letter = letter
        self.plain = plain
        self.expect = expect


MISSING = Missing()

# The largest number of each type is its one missing value before version 113. From 113 the 27
# numbers above the largest value are `.` and `.a` to `.z`.
OLD_MISSING = {"byte": 127, "int": 32767, "long": 2147483647}
DOT = {"byte": 101, "int": 32741, "long": 2147483621}
FLOAT_DOT = 0x7F000000
DOUBLE_DOT = 0x7FE0000000000000


class Variable:
    def __init__(self, name, storage, fmt, stored, expect, kind, label="", label_set="",
                 since=102, until=119, old_format=None):
        self.name = name
        self.storage = storage
        self.fmt = fmt
        self.stored = stored
        self.expect = expect
        self.kind = kind
        self.label = label
        self.label_set = label_set
        self.since = since
        self.until = until
        # The display format in the versions whose field holds seven bytes.
        self.old_format = old_format


# Six rows. Each variable has its stored values and, beside them, what a reader must give.
VARIABLES = [
    Variable("b", "byte", "%8.0g", [1, -100, 100, MISSING, Letter("a", 5, "5"), 0],
             ["1", "-100", "100", None, None, "0"], "Int", label="a byte"),
    Variable("i", "int", "%8.0g", [300, -32767, 32740, MISSING, Letter("z", 6, "6"), 7],
             ["300", "-32767", "32740", None, None, "7"], "Int", label="an int"),
    Variable("l", "long", "%12.0g", [70000, -2147483647, 2147483620, MISSING, Letter("b", 8, "8"), 0],
             ["70000", "-2147483647", "2147483620", None, None, "0"], "Int"),
    Variable("f", "float", "%9.0g", [1.5, -0.1, 16777216.0, MISSING, Letter("a", 2.5, "2.5"), 0.0],
             ["1.5", "-0.10000000149011612", "16777216", None, None, "0"], "Float",
             label="a float, naïve"),
    Variable("d", "double", "%10.0g", [1.5, -0.0, 1e300, MISSING, Letter("c", 0.1, "0.10000000000000001"), 0.1],
             ["1.5", "-0", "1.0000000000000001e+300", None, None, "0.10000000000000001"], "Float"),
    Variable("s", "str8", "%8s", ["a", "", "naïve", "padded ", "12345678", "x y"],
             ["a", "", "naïve", "padded ", "12345678", "x y"], "Str", label="a text"),
    # 21000 days from 1960 is 30 June 2017, and 17347 days from 1970.
    Variable("day", "long", "%td", [0, 21000, -3653, MISSING, 1, 3653],
             ["-3653", "17347", "-7306", None, "-3652", "0"], "Date", label="a day",
             old_format="%d"),
    Variable("g", "byte", "%8.0g", [1, 2, 1, MISSING, Letter("a", 2, "2"), 3],
             ["1", "2", "1", None, None, "3"], "Int", label_set="glab"),
    # A set of value labels that the file does not hold.
    Variable("h", "byte", "%8.0g", [1, 2, 3, 4, 5, 6], ["1", "2", "3", "4", "5", "6"], "Int",
             label_set="absent"),
    # Milliseconds from 1960. 315619200000 of them is 1 January 1970.
    Variable("at", "double", "%tc", [0.0, 315619200000.0, 315619200001.5, MISSING, -1.0, 1893456000000.0],
             ["-315619200000", "0", "1", None, "-315619200001", "1577836800000"], "DateTime",
             since=114),
    # 1960 quarters and months count from the first of 1960, and a year is the year.
    Variable("yr", "int", "%ty", [1960, 1970, 2019, MISSING, 100, 9999],
             ["-10", "0", "49", None, "-1870", "8029"], "Period:year", since=114),
    Variable("qtr", "int", "%tq", [0, 40, 239, MISSING, -1, 41],
             ["-40", "0", "199", None, "-41", "1"], "Period:quarter", since=114),
    Variable("mon", "int", "%tm", [0, 120, 710, MISSING, -1, 121],
             ["-120", "0", "590", None, "-121", "1"], "Period:month", since=114),
    # Stata's weeks and half-years are counts no type of Zeff holds: the numbers are kept.
    Variable("wk", "int", "%tw", [0, 52, 3000, MISSING, -1, 1],
             ["0", "52", "3000", None, "-1", "1"], "Int", since=114),
    Variable("half", "int", "%th", [0, 2, 119, MISSING, -1, 1],
             ["0", "2", "119", None, "-1", "1"], "Int", since=114),
]

# The value labels of `g`. The label of `.a` is held from version 113, where the letters begin,
# and a label is eight bytes at most before version 108.
LABELS = [(1, "low"), (2, "high"), (3, "eightchr")]
LABEL_OF_A = (2147483622, "refused")

# The long texts of the files of named sections, in rows 1 to 6 of the variable `ltext`: a text
# of 3,000 bytes, no text, the first text again by a reference to it, two short texts, and a
# text with accents. One file marks the two short ones as binary data: the first of them,
# `BINARY`, holds a zero byte and is not text, and the second is.
LONG = "long text, é, " + "y" * 2984
BINARY = b"ab\x00cd"


def u(width, value, big):
    return int(value).to_bytes(width, "big" if big else "little", signed=value < 0)


def pad(text, size, encoding):
    raw = text.encode(encoding)
    assert len(raw) <= size, (text, size)
    return raw + b"\0" * (size - len(raw))


def field_sizes(version):
    """The bytes of a name, a display format and a variable's label."""
    name = 9 if version < 110 else 33 if version < 118 else 129
    fmt = 7 if version < 105 else 12 if version < 114 else 49 if version < 118 else 57
    label = 32 if version < 108 else 81 if version < 118 else 321
    return name, fmt, label


def type_code(storage, version):
    numeric = ["byte", "int", "long", "float", "double"]
    if storage in numeric:
        at = numeric.index(storage)
        if version >= 117:
            return 65530 - at
        if version >= 111:
            return 251 + at
        return ord("bilfd"[at])
    width = int(storage[3:])
    return width if version >= 111 else 127 + width


def stored_bytes(variable, value, version, big):
    """One value as the version stores it."""
    storage = variable.storage
    order = ">" if big else "<"
    if storage.startswith("str"):
        return pad(value, int(storage[3:]), "utf-8" if version >= 118 else "cp1252")
    if isinstance(value, Letter) and version < 113:
        value = value.plain
    if storage in ("byte", "int", "long"):
        width = {"byte": 1, "int": 2, "long": 4}[storage]
        if isinstance(value, Missing):
            value = OLD_MISSING[storage] if version < 113 else DOT[storage]
        elif isinstance(value, Letter):
            value = DOT[storage] + 1 + ord(value.letter) - ord("a")
        return u(width, value, big)
    if storage == "float":
        if isinstance(value, Missing):
            return u(4, FLOAT_DOT, big)
        if isinstance(value, Letter):
            return u(4, FLOAT_DOT + 0x800 * (1 + ord(value.letter) - ord("a")), big)
        return struct.pack(order + "f", value)
    if isinstance(value, Missing):
        return u(8, DOUBLE_DOT, big)
    if isinstance(value, Letter):
        return u(8, DOUBLE_DOT + (1 + ord(value.letter) - ord("a")) * (1 << 40), big)
    return struct.pack(order + "d", value)


def expected(variable, version):
    """What a reader gives for each row, and the letters of the missing values met."""
    values = []
    letters = []
    for stored, expect in zip(variable.stored, variable.expect):
        if isinstance(stored, Letter) and version < 113:
            values.append(stored.expect)
        else:
            values.append(expect)
            if isinstance(stored, Letter):
                letters.append("." + stored.letter)
    return values, sorted(set(letters))


def labels_of(version):
    """The value labels of `g` as the version holds them, by code."""
    return LABELS + ([LABEL_OF_A] if version >= 113 else [])


def label_table(labels, encoding, big):
    """A set of value labels as the versions from 108 write it, after its name."""
    texts = b""
    offsets = []
    for _, label in labels:
        offsets.append(len(texts))
        texts += label.encode(encoding) + b"\0"
    table = u(4, len(labels), big) + u(4, len(texts), big)
    table += b"".join(u(4, offset, big) for offset in offsets)
    table += b"".join(u(4, code, big) for code, _ in labels)
    return table + texts


def variables_of(version):
    return [v for v in VARIABLES if v.since <= version <= v.until]


def format_of(variable, version):
    if version < 105 and variable.old_format:
        return variable.old_format
    return variable.fmt


def fixed(version, big):
    """A file of the layout of fixed fields."""
    variables = variables_of(version)
    name_size, format_size, label_size = field_sizes(version)
    encoding = "cp1252"
    rows = 6
    out = bytes([version, 1 if big else 2, 1, 0])
    out += u(2, len(variables), big)
    out += u(2 if version == 102 else 4, rows, big)
    out += pad("Built by hand", 32 if version < 108 else 81, encoding)
    if version >= 105:
        out += pad("18 Dec 2026 12:00", 18, encoding)
    out += bytes(type_code(v.storage, version) for v in variables)
    out += b"".join(pad(v.name, name_size, encoding) for v in variables)
    out += u(2, 0, big) * (len(variables) + 1)
    out += b"".join(pad(format_of(v, version), format_size, encoding) for v in variables)
    out += b"".join(pad(v.label_set, name_size, encoding) for v in variables)
    out += b"".join(pad(v.label, label_size, encoding) for v in variables)
    characteristics = 0
    if version >= 105:
        # One characteristic, a note on the data, and the entry of kind 0 that ends the list.
        length = 2 if version < 110 else 4
        content = pad("_dta", name_size, encoding) + pad("note1", name_size, encoding) + b"a note\0"
        out += bytes([1]) + u(length, len(content), big) + content
        out += bytes([0]) + u(length, 0, big)
        characteristics = 1
    for row in range(rows):
        for v in variables:
            out += stored_bytes(v, v.stored[row], version, big)
    labels = labels_of(version)
    if version < 108:
        # The number of labels, the name, a byte of nothing, the codes, and each text in
        # eight bytes.
        out += u(2, len(labels), big) + pad("glab", 9, encoding) + b"\0"
        out += b"".join(u(2, code, big) for code, _ in labels)
        out += b"".join(pad(label, 8, encoding) for _, label in labels)
    else:
        table = label_table(labels, encoding, big)
        out += u(4, len(table), big) + pad("glab", name_size, encoding) + b"\0\0\0" + table
    return out, variables, characteristics


def tagged(version, big, long_as_118=False, with_long=True, binary=False):
    """A file of the layout of named sections."""
    variables = variables_of(version)
    name_size, format_size, label_size = field_sizes(version)
    encoding = "utf-8" if version >= 118 else "cp1252"
    rows = 6
    count = len(variables) + (1 if with_long else 0) + 1
    names = [v.name for v in variables] + (["ltext"] if with_long else []) + ["leap"]
    types = [type_code(v.storage, version) for v in variables] + ([32768] if with_long else []) + [65526]
    formats = [v.fmt for v in variables] + (["%9s"] if with_long else []) + ["%tC"]
    label_sets = [v.label_set for v in variables] + ([""] if with_long else []) + [""]
    var_labels = [v.label for v in variables] + (["a long text"] if with_long else []) + [""]

    # The data. A reference to a long text is the variable, from 1, and the row, from 1, in
    # which the text was first written: four bytes each in version 117, two and six in 118,
    # three and five in 119.
    long_at = len(variables) + 1
    split = {117: (4, 4), 118: (2, 6), 119: (3, 5)}[version]
    if long_as_118:
        split = (2, 6)
    refer = lambda v, o: u(split[0], v, big) + u(split[1], o, big)
    references = [refer(long_at, 1), refer(0, 0), refer(long_at, 1), refer(long_at, 4),
                  refer(long_at, 5), refer(long_at, 6)]
    # 1 January 2017 is 20,820 days from 1960, which is 1798848000000 milliseconds without
    # leap seconds, and 27 leap seconds lie before it.
    leap = [0.0, 1798848000000.0 + 27000.0, 1798848000000.0 + 26999.0, MISSING, -1000.0,
            1798848000000.0 + 27000.0 + 86400000.0]
    leap_variable = Variable("leap", "double", "%tC", leap, None, "DateTime")
    data = b""
    for row in range(rows):
        for v in variables:
            data += stored_bytes(v, v.stored[row], version, big)
        if with_long:
            data += references[row]
        data += stored_bytes(leap_variable, leap[row], version, big)

    # The long texts, each once, in the order of the rows.
    def gso(row, kind, content):
        return (b"GSO" + u(4, long_at, big) + u(4 if version == 117 else 8, row, big)
                + bytes([kind]) + u(4, len(content), big) + content)

    strls = b""
    if with_long:
        strls += gso(1, 130, LONG.encode(encoding) + b"\0")
        if binary:
            strls += gso(4, 129, BINARY)
            strls += gso(5, 129, b"plain")
        else:
            strls += gso(4, 130, b"abcd\0")
            strls += gso(5, 130, b"plain\0")
        strls += gso(6, 130, "été".encode(encoding) + b"\0")

    labels = labels_of(version)
    table = label_table(labels, encoding, big)
    value_labels = (b"<lbl>" + u(4, len(table), big) + pad("glab", name_size, encoding)
                    + b"\0\0\0" + table + b"</lbl>")
    note = pad("_dta", name_size, encoding) + pad("note1", name_size, encoding) + b"a note\0"
    characteristics = b"<ch>" + u(4, len(note), big) + note + b"</ch>"

    label = "Built by hand".encode(encoding)
    stamp = b"18 Dec 2026 12:00"
    header = (b"<header><release>" + str(version).encode() + b"</release><byteorder>"
              + (b"MSF" if big else b"LSF") + b"</byteorder><K>"
              + u(4 if version == 119 else 2, count, big) + b"</K><N>"
              + u(4 if version == 117 else 8, rows, big) + b"</N><label>"
              + u(1 if version == 117 else 2, len(label), big) + label + b"</label><timestamp>"
              + bytes([len(stamp)]) + stamp + b"</timestamp></header>")
    sections = [
        b"<variable_types>" + b"".join(u(2, code, big) for code in types) + b"</variable_types>",
        b"<varnames>" + b"".join(pad(n, name_size, encoding) for n in names) + b"</varnames>",
        b"<sortlist>" + u(4 if version == 119 else 2, 0, big) * (count + 1) + b"</sortlist>",
        b"<formats>" + b"".join(pad(f, format_size, encoding) for f in formats) + b"</formats>",
        b"<value_label_names>" + b"".join(pad(s, name_size, encoding) for s in label_sets)
        + b"</value_label_names>",
        b"<variable_labels>" + b"".join(pad(text, label_size, encoding) for text in var_labels)
        + b"</variable_labels>",
        b"<characteristics>" + characteristics + b"</characteristics>",
        b"<data>" + data + b"</data>",
        b"<strls>" + strls + b"</strls>",
        b"<value_labels>" + value_labels + b"</value_labels>",
    ]
    # The map: where the file, the map and each section begin, where the file's last tag
    # begins, and where the file ends.
    start = len(b"<stata_dta>") + len(header)
    map_size = len(b"<map>") + 14 * 8 + len(b"</map>")
    offsets = [0, start]
    at = start + map_size
    for section in sections:
        offsets.append(at)
        at += len(section)
    offsets.append(at)
    offsets.append(at + len(b"</stata_dta>"))
    assert len(offsets) == 14
    out = (b"<stata_dta>" + header + b"<map>" + b"".join(u(8, offset, big) for offset in offsets)
           + b"</map>" + b"".join(sections) + b"</stata_dta>")
    assert len(out) == offsets[-1]

    extra = []
    if with_long:
        extra.append(("ltext", {
            "type": "Str", "format": "%9s", "label": "a long text", "labels": [],
            "missing_codes": [],
            "values": [LONG, "", LONG, None if binary else "abcd", "plain", "été"],
        }))
    # The leap seconds are taken out: 1 January 2017 is 1483228800000 milliseconds from 1970,
    # and the time one millisecond into the leap second before it is read as that midnight.
    extra.append(("leap", {
        "type": "DateTime", "format": "%tC", "label": "", "labels": [], "missing_codes": [],
        "values": ["-315619200000", "1483228800000", "1483228800000", None, "-315619201000",
                   "1483315200000"],
    }))
    return out, variables, extra


def describe(version, variables, extra, big, characteristics):
    described = {}
    names = []
    for v in variables:
        values, letters = expected(v, version)
        labels = []
        if v.label_set == "glab":
            for code, label in labels_of(version):
                labels.append({"code": ".a" if code == LABEL_OF_A[0] else str(code), "label": label})
        described[v.name] = {
            "type": v.kind,
            "format": format_of(v, version),
            "label": v.label,
            "labels": labels,
            "missing_codes": letters,
            "values": values,
        }
        names.append(v.name)
    for name, entry in extra:
        described[name] = entry
        names.append(name)
    return {
        "version": version,
        "most_significant_byte_first": big,
        "label": "Built by hand",
        "rows": 6,
        "characteristics": characteristics,
        "names": names,
        "variables": described,
    }


def main():
    os.makedirs(folder, exist_ok=True)
    files = {}

    def keep(name, content, description):
        with open(os.path.join(folder, name), "wb") as out:
            out.write(content)
        files[name] = description

    for version in FIXED:
        content, variables, characteristics = fixed(version, False)
        keep(f"built_{version}.dta", content,
             describe(version, variables, [], False, characteristics))
    for version in (105, 113):
        content, variables, characteristics = fixed(version, True)
        keep(f"built_{version}_msf.dta", content,
             describe(version, variables, [], True, characteristics))
    for version in TAGGED:
        content, variables, extra = tagged(version, False)
        keep(f"built_{version}.dta", content, describe(version, variables, extra, False, 1))
    content, variables, extra = tagged(119, False, long_as_118=True)
    described = describe(119, variables, extra, False, 1)
    described["long_text_as_118"] = True
    keep("built_119_as_118.dta", content, described)
    # Long texts marked as binary data, which R's `haven` does not open.
    content, variables, extra = tagged(118, False, binary=True)
    keep("built_118_binary.dta", content, describe(118, variables, extra, False, 1))
    # A file of named sections with the most significant byte first, without long texts.
    content, variables, extra = tagged(118, True, with_long=False)
    keep("built_118_msf.dta", content, describe(118, variables, extra, True, 1))

    reference = {
        "software": "Python struct module (standard library), each Stata file built byte by "
                    "byte from the published layouts of the format",
        "python": platform.python_version(),
        "note": "numbers with 17 significant digits; dates in days, times in milliseconds "
                "and periods in counts since 1970; no Stata wrote or read a file",
    }
    with open(os.path.join(folder, "built.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": reference, "files": files}, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print(f"{len(files)} Stata files built in {folder}")


if __name__ == "__main__":
    main()
