"""The first inputs of the fuzz targets of the readers of `import` and of the unpacking of a
package (release 0.11.0, step 66): the files of the repository that the tests of each reader
read, each written as its target takes it. A target's first byte or bytes choose its options
(see the head of each file of `fuzz_targets/`), so a seed is a file after the bytes that
choose none. A workbook is also written as its parts, unpacked, with the line the targets
cut them at between two, since bytes changed at random seldom unpack; so are the files of a
zip archive, for the target of packed files.

Python's standard library only. Usage, from the root of the repository:
    python3 -I fuzz/reader_seeds.py <the corpus folder, as fuzz/corpus>
"""

import glob
import io
import os
import sys
import warnings
import zipfile

BETWEEN = b"\n--part--\n"

# The parts of a workbook and of a spreadsheet, in the order their targets name them.
XLSX_PARTS = [
    "[Content_Types].xml",
    "_rels/.rels",
    "xl/workbook.xml",
    "xl/_rels/workbook.xml.rels",
    "xl/worksheets/sheet1.xml",
    "xl/sharedStrings.xml",
    "xl/styles.xml",
]
ODS_PARTS = ["mimetype", "META-INF/manifest.xml", "content.xml", "styles.xml", "settings.xml"]

# The largest file written as a seed: the fuzzer's inputs grow to the largest of its corpus,
# and a long input is slow to change usefully.
LARGEST = 64 * 1024


def files(*patterns):
    found = []
    for pattern in patterns:
        found.extend(sorted(glob.glob(pattern)))
    return [path for path in found if os.path.isfile(path)]


def read(path):
    with open(path, "rb") as file:
        return file.read()


def write(folder, name, content):
    if len(content) > LARGEST:
        return 0
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, name), "wb") as file:
        file.write(content)
    return 1


def name_of(path):
    return path.replace("/", "_")


def parts_of(path, names):
    """The parts of a zip archive under `names`, in order, an absent one empty: None where
    the file is not a zip archive."""
    try:
        with zipfile.ZipFile(path) as archive:
            held = set(archive.namelist())
            return BETWEEN.join(archive.read(name) if name in held else b"" for name in names)
    except zipfile.BadZipFile:
        return None


def main(corpus):
    written = {}

    def seed(target, name, content):
        written[target] = written.get(target, 0) + write(os.path.join(corpus, target), name, content)

    # Fixed-width text: widths of 5, 10 and 4 characters (bytes 20, 25, 19: a width is the
    # byte's remainder by 32, less 15), then a zero, then the file.
    for path in files("tests/reference/fwf/*"):
        seed("fixed", name_of(path), bytes([0, 20, 25, 19, 0]) + read(path))

    # JSON: no option, and the file named as JSON Lines.
    for path in files("tests/reference/json/*"):
        how = 1 if path.endswith(".jsonl") else 0
        seed("json", name_of(path), bytes([how]) + read(path))

    # Stata: each version the tests read, and the survey of the replication sample.
    for path in files(
        "tests/reference/dta/*.dta",
        "tests/reference/r/dta_files/*.dta",
        "tests/reference/exports/*.dta",
        "samples/replication/data/*.dta",
    ):
        seed("stata", name_of(path), bytes([0]) + read(path))

    # SPSS: the files laid out by hand and those R wrote, in each packing and order of bytes,
    # and the portable files.
    for path in files(
        "tests/reference/sav/*.sav",
        "tests/reference/sav/*.zsav",
        "tests/reference/r/sav_files/*sav",
        "tests/reference/exports/*.sav",
        "tests/reference/exports/*.zsav",
        "tests/reference/por/*.por",
    ):
        seed("spss", name_of(path), bytes([0]) + read(path))

    # SAS: the data files laid out by hand, of 32 bits and of 64, in either order of bytes
    # and each packing, the one SAS wrote, and the transport files of versions 5 and 8.
    for path in files(
        "tests/reference/sas/*.sas7bdat",
        "tests/reference/xpt/*.xpt",
    ):
        seed("sas", name_of(path), bytes([0]) + read(path))
    # And the catalogues of formats, each read beside the data file that names its formats.
    for path in files("tests/reference/sascat/*.sas7bcat"):
        seed("sas", name_of(path), bytes([16]) + read(path))
    # And the transport files of several tables, each with a table named: the last of
    # three, the second of the two that ship, and a name the file does not hold.
    three = "tests/reference/xpt/built_three.xpt"
    shipped = "packages/tier1/datasets/data/sleep.xpt"
    seed("sas", "third_" + name_of(three), bytes([32]) + read(three))
    seed("sas", "drugs_" + name_of(shipped), bytes([64]) + read(shipped))
    seed("sas", "third_" + name_of(shipped), bytes([32]) + read(shipped))

    # Workbooks: as they are, and the `.xlsx` ones as their parts.
    for path in files(
        "tests/reference/r/workbooks/*.xls*",
        "tests/reference/exports/*.xlsx",
        "samples/replication/data/*.xlsx",
    ):
        seed("excel", name_of(path), bytes([0]) + read(path))
        parts = parts_of(path, XLSX_PARTS)
        if parts is not None:
            seed("excel", "parts_" + name_of(path), bytes([1]) + parts)
    # A workbook whose rows are not numbered in digits (release 0.12.0, step 12d; #471): its
    # second and third sheets asked for by number, and each such sheet in the place of the
    # first among the parts, where it is the one read.
    by_place = "tests/reference/r/workbooks/row_numbers.xlsx"
    seed("excel", "sheet_2_" + name_of(by_place), bytes([(2 << 6) | 2]) + read(by_place))
    seed("excel", "sheet_3_" + name_of(by_place), bytes([(3 << 6) | 2]) + read(by_place))
    for number in (2, 3, 4, 5):
        names = [
            f"xl/worksheets/sheet{number}.xml" if name == "xl/worksheets/sheet1.xml" else name
            for name in XLSX_PARTS
        ]
        seed("excel", f"parts_sheet_{number}_" + name_of(by_place), bytes([1]) + parts_of(by_place, names))
    for path in files("tests/reference/r/workbooks/*.ods"):
        seed("ods", name_of(path), bytes([0]) + read(path))
        parts = parts_of(path, ODS_PARTS)
        if parts is not None:
            seed("ods", "parts_" + name_of(path), bytes([1]) + parts)

    # Parquet and Arrow files, as R, pyarrow and Zeff write them.
    for path in files(
        "tests/reference/r/parquet_files/*.parquet",
        "tests/reference/exports/*.parquet",
        "tests/datasets/*.parquet",
        "packages/tier1/datasets/data/*.parquet",
        "samples/replication/data/*.parquet",
    ):
        seed("parquet", name_of(path), bytes([0]) + read(path))
    for path in files(
        "tests/reference/r/arrow_files/*",
        "tests/reference/exports/*.arrow",
        "tests/datasets/*.arrow",
    ):
        seed("arrow", name_of(path), bytes([0]) + read(path))

    # Packed files: as they are, under the name `data/file.csv.gz` (the first byte 0) or
    # `data/file.zip` (4); and the content of each, for the target to pack: with gzip (1), or
    # as a zip archive of its files (2 with the name of an archive).
    for path in files("tests/reference/packed/*"):
        content = read(path)
        how = 4 if path.endswith(".zip") else 0
        seed("packed", name_of(path), bytes([how]) + content)
    for path in files("tests/reference/fwf/*", "tests/reference/json/*", "tests/datasets/*.csv"):
        seed("packed", "gzip_" + name_of(path), bytes([1]) + read(path))
    several = BETWEEN.join(read(path) for path in files("tests/reference/json/*")[:3])
    seed("packed", "zip_of_three", bytes([2 | 4]) + several)

    # A replication package: the archive of a small project as a package holds one (a
    # project file, a script, a record of its run, the files of a data root), written with
    # 32 bits and with 64; the same with a name that leaves the package, a folder as an entry
    # of its own, and a name twice; and its files for the target to pack, each a name on a
    # line and then the content (the first byte 1).
    project = [
        ("zeff.toml", b'[project]\nname = "p"\nzeff = "0.11.0"\nedition = "preview"\n'),
        ("scripts/main.zeff", read("samples/replication/scripts/main.zeff")),
        (".zeff/runs/2026-12-24T10-00-00/run.json", b'{"schema": 1, "script": "scripts/main.zeff"}\n'),
        (".zeff/roots/lfs/staff.csv", read("tests/reference/fwf/people.fwf")),
        ("data/wages.csv", b"id,wage\n1,10.5\n2,12\n"),
    ]

    def archive_of(entries, sixty_four=False):
        out = io.BytesIO()
        # A name twice is meant, in one of the archives.
        warnings.simplefilter("ignore", UserWarning)
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
            for name, content in entries:
                info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                with archive.open(info, "w", force_zip64=sixty_four) as entry:
                    entry.write(content)
        return out.getvalue()

    seed("package", "project", bytes([0]) + archive_of(project))
    seed("package", "project_64", bytes([0]) + archive_of(project, sixty_four=True))
    seed("package", "leaves", bytes([0]) + archive_of(project + [("../evil.zeff", b"print(1)\n")]))
    seed("package", "folder", bytes([0]) + archive_of([("scripts/", b"")] + project))
    seed("package", "twice", bytes([0]) + archive_of(project + [project[1]]))
    seed("package", "zeros", bytes([0]) + archive_of([("data/zeros.csv", b"0\n" * 30000)]))
    named = BETWEEN.join(name.encode("utf-8") + b"\n" + content for name, content in project)
    seed("package", "files", bytes([1]) + named)
    seed("package", "files_leaving", bytes([1]) + named + BETWEEN + b"scripts/../../evil.zeff\nprint(1)\n")

    for target in sorted(written):
        print(f"{target}: {written[target]} seeds")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
