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


def check_sav():
    """The SPSS files of `save` (release 0.12.0, step 10a), each read here by the layout of
    the format, with nothing but `struct` and `zlib`. Every byte of a file is accounted
    for: the header, a record for each variable and for each further eight bytes of a text,
    the labels of values with the variables they belong to, the extensions in their order,
    and the cases, packed by a code of one byte for each eight. A `.zsav` has the dictionary
    of its `.sav` but for its name, its layout and its packing, and its blocks unpack to the
    cases of the `.sav`. The measurement level of each variable is read here, which neither
    `haven` nor `foreign` gives."""
    import struct
    import zlib

    sysmis = -1.7976931348623157e308

    def parse(raw):
        assert raw[:4] in (b"$FL2", b"$FL3"), "the name of the format"
        packed = raw[:4] == b"$FL3"
        assert raw[4:64] == b"@(#) SPSS DATA FILE - Zeff".ljust(60), "the program that wrote the file"
        layout, eights, packing, weight, rows = struct.unpack_from("<5i", raw, 64)
        assert (layout, packing, weight) == ((3, 2, 0) if packed else (2, 1, 0)), "the layout, the packing and the weight"
        assert struct.unpack_from("<d", raw, 84) == (100.0,), "the bias of the codes"
        assert raw[92:109] == b"01 Jan 7000:00:00", "one day and time of writing"
        assert raw[109:176] == b" " * 64 + b"\0\0\0", "no label of the file"
        at = 176
        records = []    # (width, print format, name, label, missing count, missing values)
        slots = []      # for each eight of a case: the record it begins, or None
        while struct.unpack_from("<i", raw, at)[0] == 2:
            width, has_label, n_missing, print_format, write_format = struct.unpack_from("<5i", raw, at + 4)
            name = raw[at + 24:at + 32]
            at += 32
            if width == -1:
                assert (has_label, n_missing, print_format, write_format, name) == (0, 0, 0, 0, b" " * 8), "a record that continues a text"
                slots.append(None)
                continue
            assert print_format == write_format, "one format to show and to write"
            label = b""
            if has_label:
                (length,) = struct.unpack_from("<i", raw, at)
                padded = (length + 3) // 4 * 4
                label = raw[at + 4:at + 4 + length]
                assert length > 0 and raw[at + 4 + length:at + 4 + padded] == b" " * (padded - length), "the padding of a label"
                at += 4 + padded
            missing = [raw[at + 8 * i:at + 8 * i + 8] for i in range(abs(n_missing))]
            at += 8 * abs(n_missing)
            slots.append(len(records))
            records.append((width, print_format, name.rstrip(b" ").decode("ascii"), label, n_missing, missing))
        assert len(slots) == eights, "the eights of a case"
        for at_slot, record in enumerate(slots):
            if record is not None:
                more = max((records[record][0] + 7) // 8, 1) - 1
                assert slots[at_slot + 1:at_slot + 1 + more] == [None] * more, "a record for each further eight of a text"
        names = [record[2] for record in records]
        assert len(set(names)) == len(names) and all(name == name.upper() and name for name in names), "the names of eight bytes"
        value_labels = {}
        while struct.unpack_from("<i", raw, at)[0] == 3:
            (n,) = struct.unpack_from("<i", raw, at + 4)
            at += 8
            labels = []
            for _ in range(n):
                value, length = raw[at:at + 8], raw[at + 8]
                padded = (length + 1 + 7) // 8 * 8
                assert raw[at + 9 + length:at + 8 + padded] == b" " * (padded - 1 - length), "the padding of a value label"
                labels.append((value, raw[at + 9:at + 9 + length]))
                at += 8 + padded
            kind, count, index = struct.unpack_from("<3i", raw, at)
            assert (kind, count) == (4, 1) and slots[index - 1] is not None, "the variable a set of labels belongs to"
            record = slots[index - 1]
            assert records[record][0] <= 8 and record not in value_labels, "labels in the dictionary for numbers and short texts"
            value_labels[names[record]] = labels
            at += 12
        extensions = {}
        order = []
        while struct.unpack_from("<i", raw, at)[0] == 7:
            kind, size, count = struct.unpack_from("<3i", raw, at + 4)
            extensions[kind] = raw[at + 16:at + 16 + size * count]
            order.append((kind, size))
            at += 16 + size * count
        expected = [(3, 4), (4, 8), (16, 8)] + ([(11, 4), (13, 1)] if records else [])
        expected += [(kind, 1) for kind in (14, 20, 21, 22) if kind in extensions]
        assert order == expected and 20 in extensions, ("the extensions in their order", order)
        assert struct.unpack("<8i", extensions[3]) == (1, 0, 0, -1, 1, 1, 2, 65001), "the machine's whole numbers"
        highest, lowest = 1.7976931348623157e308, -1.7976931348623155e308
        assert struct.unpack("<3d", extensions[4]) == (sysmis, highest, lowest), "the machine's three numbers"
        assert struct.unpack("<2q", extensions[16]) == (1, rows), "the cases, counted in 64 bits"
        assert extensions[20] == b"UTF-8", "the encoding"
        display = struct.unpack("<%di" % (3 * len(records)), extensions.get(11, b""))
        measures = display[0::3]
        assert all(m in (1, 2, 3) for m in measures), "a level for each record"
        assert list(display[2::3]) == [int(record[0] == 0) for record in records], "texts to the left and numbers to the right"
        long_names = dict(pair.split("=", 1) for pair in extensions.get(13, b"").decode("utf-8").split("\t") if pair)
        wide = {}
        for pair in extensions.get(14, b"").split(b"\0\t"):
            if pair:
                short, width = pair.decode("ascii").split("=")
                assert len(width) == 5, "a width of five digits"
                wide[short] = int(width)
        assert struct.unpack_from("<2i", raw, at) == (999, 0), "the end of the dictionary"
        at += 8
        dictionary = at
        if packed:
            head, trailer, length = struct.unpack_from("<3q", raw, at)
            assert head == at and trailer + length == len(raw), "the list of the blocks at the end of the file"
            bias, zero, block, n = struct.unpack_from("<2q2i", raw, trailer)
            assert (bias, zero, block, length) == (-100, 0, 0x3FF000, 24 + 24 * n), "the head of the list of blocks"
            data, unpacked_at, packed_at = b"", head, head + 24
            for i in range(n):
                was_at, is_at, unpacks_to, size = struct.unpack_from("<2q2i", raw, trailer + 24 + 24 * i)
                assert (was_at, is_at) == (unpacked_at, packed_at) and 0 < unpacks_to <= block, "each block after the one before"
                piece = zlib.decompress(raw[is_at:is_at + size])
                assert len(piece) == unpacks_to, "a block unpacks to the bytes the list says"
                data += piece
                unpacked_at, packed_at = unpacked_at + unpacks_to, packed_at + size
            assert packed_at == trailer, "no byte between the blocks and their list"
        else:
            data = raw[at:]
        # The cases: eight codes, then the eights that the codes say follow.
        cells, at, ended = [], 0, False
        while at < len(data):
            codes = data[at:at + 8]
            assert len(codes) == 8, "the codes in eights"
            at += 8
            for code in codes:
                assert not (ended and code), "only padding after the last value"
                if code == 0:
                    ended = True
                elif code == 253:
                    cells.append(data[at:at + 8])
                    assert len(cells[-1]) == 8, "eight bytes for a value written out"
                    at += 8
                elif code == 254:
                    cells.append(b" " * 8)
                elif code == 255:
                    cells.append(None)
                else:
                    assert 1 <= code <= 251, "a code of a small whole number"
                    cells.append(float(code - 100))
        assert len(cells) == rows * eights, "a value for each eight of each case"
        variables = []
        at_record = 0
        while at_record < len(records):
            width, print_format, short, label, n_missing, missing = records[at_record]
            pieces = 1
            if short in wide:
                pieces = (wide[short] + 251) // 252
                widths = [record[0] for record in records[at_record:at_record + pieces]]
                assert widths == [255] * (pieces - 1) + [wide[short] - 252 * (pieces - 1)], "the pieces of a wide text"
                width = wide[short]
            first = slots.index(at_record)
            values = []
            for row in range(rows):
                cell = cells[row * eights + first]
                if width == 0:
                    assert cell is None or isinstance(cell, float) or len(cell) == 8
                    values.append(cell if cell is None or isinstance(cell, float) else struct.unpack("<d", cell)[0])
                else:
                    value = b""
                    for piece in range(pieces):
                        start = slots.index(at_record + piece)
                        held = records[at_record + piece][0]
                        part = b"".join(cells[row * eights + start + i] for i in range((held + 7) // 8))
                        value += part[:255 if pieces > 1 else held]
                    values.append(value.rstrip(b" "))
            variables.append({
                "name": long_names[short], "width": width, "format": print_format, "label": label,
                "missing": (n_missing, missing), "measure": measures[at_record], "values": values,
            })
            at_record += pieces
        return {"variables": variables, "rows": rows, "value_labels": value_labels, "extensions": extensions,
                "dictionary": raw[:dictionary], "data": data}

    files = {}
    for name in sorted(os.listdir(folder)):
        if name.endswith((".sav", ".zsav")):
            with open(os.path.join(folder, name), "rb") as f:
                files[name] = parse(f.read())
    assert sorted(files) == ["described.sav", "edges.sav", "edges.zsav", "empty.sav", "empty.zsav", "sample.sav",
                             "sample.zsav", "survey.sav", "survey.zsav"], sorted(files)
    for stem in ("edges", "empty", "sample", "survey"):
        plain, packed = files[stem + ".sav"], files[stem + ".zsav"]
        assert packed["data"] == plain["data"], (stem, "the blocks unpack to the cases of the .sav")
        head = bytearray(plain["dictionary"])
        head[3:4], head[64:65], head[72:73] = b"3", b"\x03", b"\x02"
        assert packed["dictionary"] == bytes(head), (stem, "one dictionary but for the name, the layout and the packing")

    def f(kind, width, decimals=0):
        return (kind << 16) | (width << 8) | decimals

    sample = files["sample.sav"]["variables"]
    assert [v["name"] for v in sample] == ["id", "x", "flag", "note", "day", "at", "level"]
    assert [v["format"] for v in sample] == [f(5, 8), f(5, 8, 2), f(5, 8), f(1, 13), f(20, 11), f(22, 27, 6), f(5, 8)]
    assert [v["measure"] for v in sample] == [3, 3, 3, 1, 3, 3, 1]
    assert [v["values"][0] for v in sample] == [1.0, 1.5, 1.0, b"plain", 12219379200.0, 12219379200.0, 1.0]
    assert struct.pack("<d", sample[1]["values"][1]) == struct.pack("<d", -0.0), "minus zero keeps its sign"
    assert sample[1]["values"][3] is None and sample[1]["values"][5] is None, "an infinity and a missing number"
    assert sample[3]["values"][4:8] == [b"", b"", b" padded", "naïve café".encode("utf-8")]
    assert sample[4]["values"][4] == (2932896 + 141428) * 86400.0, "31 December 9999"
    assert files["sample.sav"]["value_labels"] == {"LEVEL": [(struct.pack("<d", float(code)), label) for code, label in
                                                            ((1, b"low"), (2, b"mid"), (3, b"high"))]}

    survey = files["survey.sav"]
    assert [v["measure"] for v in survey["variables"]] == [3, 3, 2, 3, 2, 1, 1, 1, 3]
    assert [v["missing"][0] for v in survey["variables"]] == [-3, -3, 3, -2, 1, 1, 0, 3, 0]
    assert [v["width"] for v in survey["variables"]] == [0, 0, 0, 0, 0, 1, 30, 3, 0]
    income = survey["variables"][0]
    assert income["label"] == b"Income of the household" and income["format"] == f(3, 9)
    assert [struct.unpack("<d", m)[0] for m in income["missing"][1]] == [998.0, 999.0, -1.0]
    assert [struct.unpack("<d", m)[0] for m in survey["variables"][1]["missing"][1]] == [-1.7976931348623155e308, -1.0, 99.5]
    assert [struct.unpack("<d", m)[0] for m in survey["variables"][3]["missing"][1]] == [90.0, 1.7976931348623157e308]
    assert survey["variables"][7]["missing"][1] == [b"-       ", b"?       ", b"n/a     "]
    assert survey["value_labels"]["SEX"] == [(b"f       ", b"female"), (b"m       ", b"male"), (b"x       ", b"not said")]
    town = b"town" + struct.pack("<i", 30)
    labels = b"".join(struct.pack("<i", 30) + code.ljust(30) + struct.pack("<i", len(label)) + label
                      for code, label in ((b"LON", b"London"), (b"PAR", b"Paris"), (b"none", b"No town")))
    assert survey["extensions"][21] == struct.pack("<i", 4) + town + struct.pack("<i", 3) + labels, "the labels of a text wider than eight bytes"
    assert survey["extensions"][22] == struct.pack("<i", 4) + b"town\x01" + struct.pack("<i", 8) + b"none    ", "what such a text declares missing"

    edges = {v["name"]: v for v in files["edges.sav"]["variables"]}
    assert len(edges) == 32 and files["edges.sav"]["rows"] == 8
    assert edges["whole"]["values"][:7] == [-99.0, -100.0, 151.0, 152.0, 0.0, 2.0 ** 53, -2.0 ** 53]
    assert edges["real"]["values"] == [1.7976931348623157e308, None, -1.7976931348623155e308, None, None, 5e-324, -0.0, None]
    assert [len(value) for value in edges["text_600"]["values"]] == [600, 0, 1, 256, 511, 256, 1, 1]
    assert edges["text_600"]["values"][0] == b"a" * 254 + "é".encode("utf-8") + b"b" * 253 + "é".encode("utf-8") + b"c" * 89
    assert edges["text_256"]["values"][0] == b"y" * 254 + "é".encode("utf-8") and edges["text_255"]["width"] == 255
    assert [edges[name]["measure"] for name in ("group", "contrasted", "levelless", "every_value_labelled", "text_9", "day")] == [2, 1, 1, 1, 1, 3]
    assert len(edges["rated"]["label"]) == 254 and edges["rated"]["missing"][0] == -3
    assert edges["four_codes"]["missing"][0] == 0 and edges["code_in_use"]["missing"][0] == 0
    assert edges["day"]["values"][:2] == [0.0, -86400.0], "the first day SPSS counts and the day before"
    assert edges["moment"]["values"][1] == 14018186096.789 and edges["span"]["values"][2] == -1.5
    assert edges["month"]["values"][:3] == [12219379200.0, 12216700800.0, 14018140800.0]
    assert edges["year"]["values"][:3] == [1970.0, 1969.0, 2027.0]
    assert list(edges)[-6:] == ["by_", "a_name", "A_NAME_2", "v1st", "a_name_of_seventy_bytes_" + "é" * 20, "v1"]
    assert files["empty.sav"]["rows"] == 0 and files["empty.sav"]["data"] == b""
    assert [v["width"] for v in files["empty.sav"]["variables"]] == [0, 1]
    assert files["described.sav"]["variables"][7]["format"] == f(21, 12, 3), "a span of time to the millisecond"
    print("the SPSS files are laid out as the format has them, byte for byte, packed by codes and by zlib")


check_sav()
