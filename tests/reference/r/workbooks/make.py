"""The workbooks of `tests/reference/r/excel_read.R` that R does not write (release 0.11.0, step
21b; Language Reference, section 6.1), written with Python's own `zipfile` from parts written
here by hand, as the format's standard describes them.

- `cached.xlsx`: formulas with the values a spreadsheet saved with them, a formula with none,
  cells holding errors of Excel, true and false, a string written in the cell itself, and the
  string result of a formula. R's `openxlsx` writes formulas without their values.
- `made_1904.xlsx`: `made.xlsx`, which `excel_read.R` writes with `openxlsx`, with its dates
  counted from 1 January 1904, as the workbooks of Excel for the Mac once were. Only the
  workbook's flag changes, so that each date cell reads four years and a day later.
- `book.ods`: an OpenDocument spreadsheet with the values of `ods_twin.xlsx`, which
  `excel_read.R` writes, and two cells no workbook of R holds: a length of time and a merged
  area. No package of R's library reads OpenDocument, so the Rust test holds this file to what
  Zeff reads from its twin.

Run with `python3 -I tests/reference/r/workbooks/make.py` after `made.xlsx` exists. The files are
kept, so the bytes of Python's own deflate do not matter.
"""

import os
import re
import zipfile

here = os.path.dirname(os.path.abspath(__file__))
DATE = (2026, 12, 17, 9, 30, 0)


def write_zip(name, parts, stored_first=False):
    with zipfile.ZipFile(os.path.join(here, name), "w") as archive:
        for i, (part, text) in enumerate(parts):
            info = zipfile.ZipInfo(part, DATE)
            info.compress_type = (
                zipfile.ZIP_STORED if stored_first and i == 0 else zipfile.ZIP_DEFLATED
            )
            archive.writestr(info, text.encode("utf-8"))


def cached():
    rows = [
        # The names.
        '<row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c><c r="B1" t="inlineStr"><is><t>b</t></is></c>'
        '<c r="C1" t="inlineStr"><is><t>sum</t></is></c><c r="D1" t="inlineStr"><is><t>err</t></is></c>'
        '<c r="E1" t="inlineStr"><is><t>flag</t></is></c><c r="F1" t="inlineStr"><is><t>word</t></is></c></row>',
        '<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c><c r="C2"><f>A2+B2</f><v>3</v></c>'
        '<c r="D2" t="e"><v>#DIV/0!</v></c><c r="E2" t="b"><v>1</v></c>'
        '<c r="F2" t="inlineStr"><is><t>hi</t></is></c></row>',
        '<row r="3"><c r="A3"><v>4</v></c><c r="B3"><v>5.5</v></c><c r="C3"><f>A3+B3</f><v>9.5</v></c>'
        '<c r="D3" t="e"><v>#N/A</v></c><c r="E3" t="b"><v>0</v></c>'
        '<c r="F3" t="str"><f>"x"&amp;"y"</f><v>xy</v></c></row>',
        '<row r="4"><c r="A4"><v>7</v></c><c r="C4"><f>A4*2</f></c><c r="D4"><v>10</v></c>'
        '<c r="E4" t="b"><v>1</v></c></row>',
    ]
    sheet = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
        '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
        '<dimension ref="A1:F4"/><sheetData>' + "".join(rows) + "</sheetData></worksheet>"
    )
    write_zip(
        "cached.xlsx",
        [
            (
                "[Content_Types].xml",
                '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
                '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
                '<Default Extension="xml" ContentType="application/xml"/>'
                '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
                '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
                "</Types>",
            ),
            (
                "_rels/.rels",
                '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
                '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>'
                "</Relationships>",
            ),
            (
                "xl/workbook.xml",
                '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
                'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
                '<sheets><sheet name="Results" sheetId="1" r:id="rId1"/></sheets></workbook>',
            ),
            (
                "xl/_rels/workbook.xml.rels",
                '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
                '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>'
                "</Relationships>",
            ),
            ("xl/worksheets/sheet1.xml", sheet),
        ],
    )


def made_1904():
    source = os.path.join(here, "made.xlsx")
    with zipfile.ZipFile(source) as archive:
        parts = [(info.filename, archive.read(info).decode("utf-8")) for info in archive.infolist()]
    changed = []
    for name, text in parts:
        if name == "xl/workbook.xml":
            if "<workbookPr" in text:
                text = re.sub(r"<workbookPr([^/>]*)/?>", r'<workbookPr date1904="1"\1/>', text, count=1)
            else:
                text = text.replace("<sheets>", '<workbookPr date1904="1"/><sheets>', 1)
            assert 'date1904="1"' in text
        changed.append((name, text))
    write_zip("made_1904.xlsx", changed)


def ods():
    def cell(kind, value, shown, extra=""):
        if kind == "string":
            return f'<table:table-cell office:value-type="string"{extra}><text:p>{shown}</text:p></table:table-cell>'
        attribute = {
            "float": "office:value",
            "boolean": "office:boolean-value",
            "date": "office:date-value",
            "time": "office:time-value",
        }[kind]
        return (
            f'<table:table-cell office:value-type="{kind}" {attribute}="{value}"{extra}>'
            f"<text:p>{shown}</text:p></table:table-cell>"
        )

    empty = "<table:table-cell/>"
    names = ["id", "x", "flag", "note", "day", "at", "span"]
    rows = [
        "".join(cell("string", None, n) for n in names),
        cell("float", "1", "1") + cell("float", "1.5", "1.5") + cell("boolean", "true", "TRUE")
        + cell("string", None, "plain") + cell("date", "2023-03-15", "15/03/23")
        + cell("date", "2026-01-31T09:30:00", "31/01/26 09:30") + cell("time", "PT9H30M15S", "09:30:15"),
        cell("float", "2", "2") + empty + cell("boolean", "false", "FALSE")
        + cell("string", None, "naïve café") + cell("date", "1969-12-31", "31/12/69")
        + empty + cell("time", "PT36H", "36:00:00"),
        cell("float", "3", "3") + cell("float", "-0.25", "-0.25") + empty
        + cell("string", None, "spans two", ' table:number-columns-spanned="2" table:number-rows-spanned="1"')
        + "<table:covered-table-cell/>" + cell("date", "2000-02-29T23:59:59", "29/02/00 23:59") + empty,
    ]
    table = (
        '<table:table table:name="Sheet1">'
        + "".join(f"<table:table-row>{r}</table:table-row>" for r in rows)
        + '<table:table-row table:number-rows-repeated="3"><table:table-cell table:number-columns-repeated="7"/></table:table-row>'
        + '</table:table><table:table table:name="Notes"><table:table-row>'
        + cell("string", None, "a second sheet")
        + "</table:table-row></table:table>"
    )
    content = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" '
        'xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" '
        'xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2">'
        "<office:body><office:spreadsheet>" + table + "</office:spreadsheet></office:body>"
        "</office:document-content>"
    )
    manifest = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">'
        '<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>'
        '<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>'
        "</manifest:manifest>"
    )
    write_zip(
        "book.ods",
        [
            ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
            ("content.xml", content),
            ("META-INF/manifest.xml", manifest),
        ],
        stored_first=True,
    )


if __name__ == "__main__":
    cached()
    made_1904()
    ods()
