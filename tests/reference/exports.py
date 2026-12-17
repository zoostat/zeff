"""Checks of the exported sample files (release 0.4.0, step 13).

`cargo run -p xtask -- export-samples` writes `tests/reference/exports/sample.docx` and
`sample.tex` from the engine's own writers. This script opens the Word file with the standard
library's `zipfile`, which verifies every entry's CRC, and checks what the writer promises: three
parts in their order, stored without compression, no extra fields, the fixed timestamp of
1 January 1980, every part well-formed XML, and the document holding the sample table's title,
headings, rows and notes. The LaTeX file is checked for its rules and its escaped characters.
Continuous integration runs it after rebuilding the files and then compares both with the
committed copies. Run with `python3 -I tests/reference/exports.py`.
"""

import os
import zipfile
import xml.etree.ElementTree as ET

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(here, "exports")

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
TITLE = "reg: log(wage) ~ educ + exper + exper^2 + female"
HEADINGS = ["term", "estimate", "std.error", "t value", "p value", "95% CI"]
NOTES = [
    "N = 18,179 (233 rows dropped for NA in model variables)",
    "standard errors: classical",
    "R² 0.210, adjusted R² 0.210",
]


def check_docx():
    path = os.path.join(folder, "sample.docx")
    with zipfile.ZipFile(path) as archive:
        assert archive.testzip() is None, "a CRC does not match"
        names = archive.namelist()
        assert names == ["[Content_Types].xml", "_rels/.rels", "word/document.xml"], names
        for info in archive.infolist():
            assert info.compress_type == zipfile.ZIP_STORED, info.filename
            assert info.date_time == (1980, 1, 1, 0, 0, 0), (info.filename, info.date_time)
            assert info.flag_bits == 0, info.filename
            assert info.extra == b"", info.filename
            assert info.comment == b"", info.filename
            assert info.file_size == info.compress_size, info.filename
            ET.fromstring(archive.read(info.filename))  # well-formed, or it raises
        document = ET.fromstring(archive.read("word/document.xml"))
    texts = [t.text for t in document.iter(f"{{{W}}}t")]
    assert texts[0] == TITLE, texts[0]
    for note in NOTES:
        assert note in texts, note
    rows = document.findall(f".//{{{W}}}tr")
    assert len(rows) == 6, len(rows)
    first = [t.text for t in rows[0].iter(f"{{{W}}}t")]
    assert first == HEADINGS, first
    last = [t.text for t in rows[-1].iter(f"{{{W}}}t")]
    assert last == ["female", "-0.1319", "0.0064", "-20.63", "<0.001", "[-0.1445, -0.1194]"], last
    # Numbers to the right: the estimate column's cells carry the right alignment.
    cells = rows[1].findall(f"{{{W}}}tc")
    jc = cells[1].find(f".//{{{W}}}jc")
    assert jc is not None and jc.get(f"{{{W}}}val") == "right"
    assert cells[0].find(f".//{{{W}}}jc") is None
    with open(path, "rb") as f:
        assert f.read(4) == b"PK\x03\x04"


def check_tex():
    path = os.path.join(folder, "sample.tex")
    with open(path, encoding="utf-8") as f:
        text = f.read()
    assert text.startswith("% requires \\usepackage{booktabs}\n")
    for rule in ["\\toprule", "\\midrule", "\\bottomrule"]:
        assert text.count(rule) == 1, rule
    assert "\\begin{tabular}{lrrrrl}" in text
    assert "95\\% CI" in text, "the percent sign is escaped"
    assert "exper\\textasciicircum{}2" in text, "the caret is escaped"
    assert "$<$0.001" in text, "the comparison sign is in maths mode"
    assert "R\\textsuperscript{2} 0.210, adjusted R\\textsuperscript{2} 0.210" in text
    assert text.count("\\multicolumn{6}{@{}l@{}}") == 3, "three notes under the rules"
    assert text.endswith("\\end{tabular}\n")
    assert text.count(" \\\\\n") == 1 + 5 + 3, "one heading row, five rows, three notes"


check_docx()
check_tex()
print("exports ok: sample.docx and sample.tex are what the writer promises")


def check_csv():
    """The sample frame saved as CSV, TSV and CSV with a byte-order mark and category codes
    (release 0.6.0, step 15): every field read back by the standard library's csv module, under
    the writing rules of section 3.8 of the Language Reference."""
    import csv

    expected = [
        ["1", "1.5", "true", "plain", "1970-01-01", "1970-01-01T00:00:00", "low"],
        ["2", "0.0", "false", "with, comma", "2024-01-01", "2024-01-01T00:00:00", "high"],
        ["3", "0.1", "", 'with "quotes"', "", "", "mid"],
        ["4", "Inf", "true", "two\nlines", "1900-01-01", "2024-01-01T00:00:00.123456", ""],
        ["5", "123456789.12345679", "false", "", "9999-12-31", "1969-12-31T23:59:59", "high"],
        ["6", "", "true", "", "1970-01-02", "1970-01-02T00:00:00", "low"],
        ["7", "1e300", "", " padded ", "1969-12-31", "1970-01-01T00:00:00.000001", "mid"],
        ["8", "120.0", "false", "naïve café", "2019-04-14", "1970-01-01T00:00:00.999999", "high"],
    ]
    header = ["id", "x", "flag", "note", "day", "at", "level"]
    for name, delimiter, bom, codes in (("sample.csv", ",", False, False), ("sample.tsv", "\t", False, False), ("sample_bom_codes.csv", ",", True, True)):
        path = os.path.join(folder, name)
        with open(path, "rb") as f:
            raw = f.read()
        assert b"\r" not in raw, name + ": a carriage return"
        assert raw.startswith("﻿".encode("utf-8")) == bom, name + ": the byte-order mark"
        with open(path, encoding="utf-8-sig", newline="") as f:
            rows = list(csv.reader(f, delimiter=delimiter))
        assert rows[0] == header, (name, rows[0])
        want = [list(r) for r in expected]
        if codes:
            positions = {"low": "1", "mid": "2", "high": "3", "": ""}
            want = [r[:-1] + [positions[r[-1]]] for r in want]
        assert rows[1:] == want, (name, rows[1:])
    print("the sample CSV, TSV and byte-order-mark files read back field for field")


check_csv()


def check_xlsx():
    """The workbooks of `save` (release 0.11.0, step 21): every entry's CRC verified, the parts
    in their fixed order, packed with deflate, with the fixed timestamp and nothing else, every
    part well-formed XML, and the sample frame's sheet holding its names and values in the
    cells Excel reads them from."""
    S = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
    parts = [
        "[Content_Types].xml",
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
        "xl/styles.xml",
        "xl/sharedStrings.xml",
        "xl/worksheets/sheet1.xml",
    ]
    for name in ("sample.xlsx", "sample_codes.xlsx", "edges.xlsx", "empty.xlsx", "described.xlsx"):
        path = os.path.join(folder, name)
        with zipfile.ZipFile(path) as archive:
            assert archive.testzip() is None, name + ": a CRC does not match"
            assert archive.namelist() == parts, (name, archive.namelist())
            for info in archive.infolist():
                assert info.compress_type == zipfile.ZIP_DEFLATED, (name, info.filename)
                assert info.date_time == (1980, 1, 1, 0, 0, 0), (name, info.filename)
                assert info.flag_bits == 0 and info.extra == b"" and info.comment == b"", (name, info.filename)
                ET.fromstring(archive.read(info.filename))  # well-formed, or it raises
            if name != "sample.xlsx":
                continue
            strings = [
                "".join(t.text or "" for t in si.iter(S + "t"))
                for si in ET.fromstring(archive.read("xl/sharedStrings.xml")).iter(S + "si")
            ]
            sheet = ET.fromstring(archive.read("xl/worksheets/sheet1.xml"))
        cells = {}
        for c in sheet.iter(S + "c"):
            v = c.find(S + "v")
            kind = c.get("t")
            cells[c.get("r")] = strings[int(v.text)] if kind == "s" else (kind, c.get("s"), v.text)
        assert [cells[f"{col}1"] for col in "ABCDEFG"] == ["id", "x", "flag", "note", "day", "at", "level"]
        assert cells["A2"] == (None, None, "1") and cells["B2"] == (None, None, "1.5")
        assert cells["C2"] == ("b", None, "1") and cells["C3"] == ("b", None, "0")
        assert "C4" not in cells, "a missing value is no cell"
        assert cells["B5"] == ("e", None, "#NUM!"), "an infinity"
        assert cells["B8"] == (None, None, "1E+300")
        assert cells["D5"] == "two\nlines" and cells["D8"] == " padded "
        assert cells["E2"] == (None, "2", "25569"), "1970-01-01"
        assert cells["E5"] == (None, "2", "1"), "1900-01-01"
        assert cells["E6"] == (None, "2", "2958465"), "9999-12-31"
        assert cells["F2"] == (None, "3", "25569") and cells["F6"][2].startswith("25568.99998842")
        assert cells["G2"] == "low" and "G5" not in cells
    print("the workbooks are zip archives of well-formed parts, and the sample sheet holds its cells")


check_xlsx()


def check_dta():
    """The Stata files of `save` (release 0.11.0, step 22), each read here by Stata's own
    description of its version, with nothing but `struct`: the fixed fields of versions 113
    to 115, and the named sections of versions 117 to 119 with every entry of the map at
    its section. Every byte of a file is accounted for. No file has a time stamp or a data
    label, each variable is in the storage type its values need, each long text is defined
    once, in the order of the rows, and each set of value labels is as long as it says.
    Version 119 splits the reference to a long text into three bytes and five, which R's
    `haven` 2.5.5 does not read, so `long_text_119.dta` is checked here alone."""
    import struct

    def text(field):
        return field.split(b"\0", 1)[0]

    def label_table(raw, at, name_field):
        (length,) = struct.unpack_from("<i", raw, at)
        name = text(raw[at + 4:at + 4 + name_field])
        at += 4 + name_field
        assert raw[at:at + 3] == b"\0\0\0", "the padding of a set of value labels"
        at += 3
        n, text_length = struct.unpack_from("<ii", raw, at)
        assert length == 8 + 8 * n + text_length, "the length of a set of value labels"
        offsets = struct.unpack_from("<%di" % n, raw, at + 8)
        codes = struct.unpack_from("<%di" % n, raw, at + 8 + 4 * n)
        texts = raw[at + 8 + 8 * n:at + length]
        assert texts.endswith(b"\0") and list(offsets) == sorted(offsets)
        assert list(codes) == sorted(codes), "the codes of a set of value labels in order"
        return name, {code: text(texts[offset:]) for code, offset in zip(codes, offsets)}, at + length

    def parse(raw):
        tagged = raw.startswith(b"<stata_dta>")
        at = 0

        def take(size):
            nonlocal at
            at += size
            assert at <= len(raw), "the file ends early"
            return raw[at - size:at]

        def tag(name):
            assert take(len(name)) == name, (name, at)

        if tagged:
            tag(b"<stata_dta><header><release>")
            version = int(take(3))
            tag(b"</release><byteorder>LSF</byteorder><K>")
            k = struct.unpack("<I" if version == 119 else "<H", take(4 if version == 119 else 2))[0]
            tag(b"</K><N>")
            n = struct.unpack("<I" if version == 117 else "<Q", take(4 if version == 117 else 8))[0]
            tag(b"</N><label>")
            assert take(1 if version == 117 else 2).strip(b"\0") == b"", "a data label"
            tag(b"</label><timestamp>")
            assert take(1) == b"\0", "a time stamp"
            tag(b"</timestamp></header>")
            sections = [0, at]
            tag(b"<map>")
            offsets = list(struct.unpack("<14Q", take(112)))
            tag(b"</map>")
            name_field, label_field = (33, 81) if version == 117 else (129, 321)
            format_field = 49 if version == 117 else 57
            sections.append(at)
            tag(b"<variable_types>")
            types = struct.unpack("<%dH" % k, take(2 * k))
            tag(b"</variable_types>")
            sections.append(at)
            tag(b"<varnames>")
        else:
            version = raw[0]
            assert raw[1:4] == b"\x02\x01\x00", "least significant byte first, a data file"
            k, n = struct.unpack_from("<HI", raw, 4)
            at = 10
            assert take(81 + 18).strip(b"\0") == b"", "a data label or a time stamp"
            name_field, label_field, format_field = 33, 81, 12 if version == 113 else 49
            types = take(k)
        names = [text(take(name_field)).decode("utf-8" if version >= 118 else "ascii") for _ in range(k)]
        if tagged:
            tag(b"</varnames>")
            sections.append(at)
            tag(b"<sortlist>")
        assert take((4 if version == 119 else 2) * (k + 1)).strip(b"\0") == b"", "a sort order"
        if tagged:
            tag(b"</sortlist>")
            sections.append(at)
            tag(b"<formats>")
        formats = [text(take(format_field)).decode("ascii") for _ in range(k)]
        if tagged:
            tag(b"</formats>")
            sections.append(at)
            tag(b"<value_label_names>")
        sets = [text(take(name_field)) for _ in range(k)]
        if tagged:
            tag(b"</value_label_names>")
            sections.append(at)
            tag(b"<variable_labels>")
        labels = [text(take(label_field)) for _ in range(k)]
        if tagged:
            tag(b"</variable_labels>")
            sections.append(at)
            tag(b"<characteristics></characteristics>")
            sections.append(at)
            tag(b"<data>")
            kinds = {65530: ("byte", 1), 65529: ("int", 2), 65528: ("long", 4), 65526: ("double", 8), 32768: ("strL", 8)}
        else:
            assert take(5) == b"\0" * 5, "characteristics"
            kinds = {251: ("byte", 1), 252: ("int", 2), 253: ("long", 4), 255: ("double", 8)}
        storage = [kinds.get(t, ("str%d" % t, t)) for t in types]
        assert all(t in kinds or 1 <= t <= (2045 if tagged else 244) for t in types), types
        rows, references = [], []
        for row in range(n):
            values = []
            for column, (kind, size) in enumerate(storage):
                field = take(size)
                if kind == "strL":
                    whole = int.from_bytes(field, "little")
                    v_bits = {117: 32, 118: 16, 119: 24}[version]
                    v, o = whole & ((1 << v_bits) - 1), whole >> v_bits
                    # A reference is to the value's own place, or (0,0) for an empty text.
                    assert (v, o) in ((0, 0), (column + 1, row + 1)), (v, o, column, row)
                    if (v, o) != (0, 0):
                        references.append((v, o))
                    values.append((v, o))
                elif kind.startswith("str"):
                    values.append(text(field))
                else:
                    values.append(struct.unpack({"byte": "<b", "int": "<h", "long": "<i", "double": "<d"}[kind], field)[0])
            rows.append(values)
        long_texts = {}
        if tagged:
            tag(b"</data>")
            sections.append(at)
            tag(b"<strls>")
            defined = []
            while raw[at:at + 3] == b"GSO":
                at += 3
                v = struct.unpack("<I", take(4))[0]
                o = struct.unpack("<I" if version == 117 else "<Q", take(4 if version == 117 else 8))[0]
                kind, length = struct.unpack("<BI", take(5))
                content = take(length)
                assert kind == 130 and content.endswith(b"\0") and b"\0" not in content[:-1], (v, o)
                assert len(content) > 1, "an empty text is the reference (0,0), with no entry"
                defined.append((v, o))
                long_texts[(v, o)] = content[:-1]
            assert defined == references, "each long text defined once, in the order of the data"
            tag(b"</strls>")
            sections.append(at)
            tag(b"<value_labels>")
        value_labels = {}
        while (raw[at:at + 5] == b"<lbl>") if tagged else at < len(raw):
            if tagged:
                tag(b"<lbl>")
            name, table, at = label_table(raw, at, name_field)
            value_labels[name] = table
            if tagged:
                tag(b"</lbl>")
        if tagged:
            tag(b"</value_labels>")
            sections.append(at)
            tag(b"</stata_dta>")
            sections.append(at)
            assert offsets == sections, "each entry of the map at its section"
        assert at == len(raw), "bytes after the end"
        assert sorted(value_labels) == sorted(s for s in sets if s), "a set of labels for each variable that names one"
        return {
            "version": version, "names": names, "storage": [kind for kind, _ in storage], "formats": formats,
            "sets": sets, "labels": labels, "rows": rows, "long_texts": long_texts, "value_labels": value_labels,
        }

    files = {}
    for name in sorted(os.listdir(folder)):
        if name.endswith(".dta"):
            with open(os.path.join(folder, name), "rb") as f:
                files[name] = parse(f.read())
    assert len(files) == 14, sorted(files)
    versions = {"sample_113.dta": 113, "sample_114.dta": 114, "sample_115.dta": 115, "sample_117.dta": 117,
                "sample_119.dta": 119, "edges_113.dta": 113, "edges_114.dta": 114, "edges_117.dta": 117,
                "edges_119.dta": 119, "long_text_119.dta": 119}
    for name, file in files.items():
        assert file["version"] == versions.get(name, 118), name

    missing = {"byte": 101, "int": 32741, "long": 2147483621}
    the_missing_double = struct.unpack("<d", bytes.fromhex("000000000000e07f"))[0]
    for name in ("sample.dta", "sample_113.dta", "sample_114.dta", "sample_115.dta", "sample_117.dta", "sample_119.dta"):
        file = files[name]
        assert file["names"] == ["id", "x", "flag", "note", "day", "at", "level"], name
        assert file["storage"] == ["byte", "double", "byte", "str13", "long", "double", "byte"], (name, file["storage"])
        assert file["formats"] == ["%8.0g", "%10.0g", "%8.0g", "%13s", "%td", "%tc", "%8.0g"], name
        assert file["sets"] == [b"", b"", b"", b"", b"", b"", b"level"], name
        assert file["value_labels"] == {b"level": {1: b"low", 2: b"mid", 3: b"high"}}, name
        rows = file["rows"]
        assert rows[0] == [1, 1.5, 1, b"plain", 3653, 315619200000.0, 1], (name, rows[0])
        assert rows[2][2] == missing["byte"] and rows[2][4] == missing["long"] and rows[2][5] == the_missing_double
        assert rows[3][1] == the_missing_double, "an infinity is written as missing"
        assert rows[5][1] == the_missing_double and rows[5][3] == b"", "a missing number and a missing text"
        assert struct.pack("<d", rows[1][1]) == struct.pack("<d", -0.0), "minus zero keeps its sign"
        assert rows[4][4] == 2932896 + 3653, "31 December 9999"
        assert rows[3][5] == 1704067200123.0 + 315619200000.0, "a time rounded to the millisecond"
        assert rows[6][3] == b" padded ", "the blank at the end of a text is kept"
        assert rows[7][3] == "naïve café".encode("utf-8" if file["version"] >= 118 else "cp1252"), name
        assert rows[3][6] == missing["byte"]

    edges = files["edges.dta"]
    assert edges["storage"] == [
        "byte", "int", "long", "double", "double", "str2045", "strL", "long", "double", "byte", "int", "int",
        "int", "int", "byte", "byte", "byte", "double", "byte",
    ], edges["storage"]
    assert edges["names"][14:18] == ["gross_sales__total_", "_2019", "_if", "größe"]
    assert [row[0] for row in edges["rows"][:4]] == [-127, 100, 0, missing["byte"]]
    assert [row[1] for row in edges["rows"][:5]] == [-128, 101, 32740, -32767, missing["int"]]
    assert [row[2] for row in edges["rows"][:5]] == [32741, -32768, 2147483620, -2147483647, missing["long"]]
    assert [row[6] for row in edges["rows"]] == [(7, 1), (0, 0), (0, 0), (7, 4), (7, 5), (7, 6), (7, 7), (7, 8)]
    assert edges["long_texts"][(7, 1)] == b"y" * 2046 and edges["long_texts"][(7, 5)] == "é".encode("utf-8") * 2500
    assert edges["long_texts"][(7, 8)] == b"last "
    assert edges["value_labels"][b"rated"] == {1: b"low", 2: b"mid", 3: b"high", 2147483622: b"refused"}
    assert edges["value_labels"][b"group"] == {1: b"north", 2: b"south", 3: b"nowhere"}
    assert len(edges["labels"][18]) == 80 and edges["labels"][9] == 'Region, with "quotes" and é'.encode("utf-8")
    old = files["edges_117.dta"]
    assert old["long_texts"][(19, 5)] == "é".encode("cp1252") * 2500 and old["long_texts"][(19, 7)] == b"\x80"
    assert old["labels"][7] == 'Region, with "quotes" and é'.encode("cp1252")
    assert files["edges_114.dta"]["rows"][6][17] == "€ and Ÿ, “quoted”".encode("cp1252")
    assert files["edges_113.dta"]["formats"][5] == "%td" and files["edges_114.dta"]["formats"][5] == "%tdDD/NN/CCYY"
    assert files["empty.dta"]["rows"] == [] and files["empty.dta"]["storage"] == ["byte", "str1"]

    # Long text in version 119: the reference is three bytes of the variable and five of the row.
    long = files["long_text_119.dta"]
    assert long["storage"] == ["strL", "long", "strL"], long["storage"]
    assert [row[0] for row in long["rows"]] == [(1, 1), (0, 0), (0, 0), (1, 4), (1, 5), (1, 6), (1, 7), (1, 8)]
    assert [row[2] for row in long["rows"]] == [(3, 1), (0, 0), (3, 3), (3, 4), (0, 0), (3, 6), (3, 7), (0, 0)]
    assert long["long_texts"][(3, 7)] == b"6" + b"z" * 2050 and len(long["long_texts"]) == 11
    print("the Stata files of versions 113 to 119 are laid out as Stata describes each, byte for byte")


check_dta()
