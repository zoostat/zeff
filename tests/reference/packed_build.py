"""Packed files, for `import` to unpack (release 0.11.0, step 23c; open decisions #117, #415).

`import` reads a file packed with gzip, and a file of a zip archive, as its content (Language
Reference, section 6.1). This script packs a few small tables written out below with the
standard library's `gzip`, `zipfile` and `tarfile`, into `packed/`, and lays out by hand the
files that no packer writes: an archive cut short, an encrypted file, a file packed with a
method other than deflate. Nothing here uses the engine.

`tests/reference/r/packed_read.R` reads the tables through R's `gzfile` and `unz`, and the Rust
test `packages/tier1/data/tests/packed_read.rs` holds `import` to what R reads.

The packed bytes depend on the version of zlib the standard library is built with, so the
script is not run again by continuous integration: the committed files are the reference.
Run with `python3 -I tests/reference/packed_build.py`.
"""

import gzip
import io
import os
import tarfile
import zipfile

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "packed")
DATE = (1980, 1, 1, 0, 0, 0)

PEOPLE = (
    "id,name,wage,start\n"
    '1,"Smith, Ann",12.5,2020-01-15\n'
    "2,Brown,NA,2019-11-02\n"
    "3,Évora,9.75,\n"
    "4,Lee,15,2021-06-30\n"
).encode("utf-8")

FIRMS = b"firm,sector,staff\nA1,retail,12\nB2,food,140\nC3,retail,7\n"

SCORES = b'[{"id": 1, "score": 2.5}, {"id": 2, "score": null}, {"id": 3, "score": -1}]\n'

SEMICOLON = b"id;wage\n1;12,5\n2;9,75\n3;0,5\n"

NOTES = b"These tables are made up for the tests of import.\n"


def gz(content):
    """The content packed with gzip, with no name and no time in its header."""
    return gzip.compress(content, compresslevel=6, mtime=0)


def archive(entries):
    """A zip archive of `(name, content, method)`, each dated 1 January 1980; a name ending
    in `/` is a folder."""
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as z:
        for name, content, method in entries:
            info = zipfile.ZipInfo(name, date_time=DATE)
            info.compress_type = method
            info.external_attr = (0o40755 << 16) | 0x10 if name.endswith("/") else 0o644 << 16
            z.writestr(info, content)
    return out.getvalue()


def headers(data):
    """The offsets of the local headers and of the central directory's entries."""
    local = [i for i in range(len(data) - 3) if data[i : i + 4] == b"PK\x03\x04"]
    central = [i for i in range(len(data) - 3) if data[i : i + 4] == b"PK\x01\x02"]
    return local, central


def with_flag(data, bit):
    """An archive whose entries carry a flag of the general-purpose field, in both headers."""
    data = bytearray(data)
    local, central = headers(data)
    for at in local:
        data[at + 6] |= bit
    for at in central:
        data[at + 8] |= bit
    return bytes(data)


def with_method(data, method):
    """An archive whose entries say they are packed by another method, in both headers."""
    data = bytearray(data)
    local, central = headers(data)
    for at in local:
        data[at + 8 : at + 10] = method.to_bytes(2, "little")
    for at in central:
        data[at + 10 : at + 12] = method.to_bytes(2, "little")
    return bytes(data)


def tar(name, content):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w", format=tarfile.USTAR_FORMAT) as t:
        info = tarfile.TarInfo(name)
        info.size = len(content)
        info.mtime = 0
        t.addfile(info, io.BytesIO(content))
    return out.getvalue()


def main():
    os.makedirs(HERE, exist_ok=True)
    deflate, stored = zipfile.ZIP_DEFLATED, zipfile.ZIP_STORED
    files = {
        # Read by R and by `import`.
        "people.csv.gz": gz(PEOPLE),
        "members.csv.gz": gz(b"id,score\n1,10\n2,20\n") + gz(b"3,30\n4,40\n"),
        "semicolon.csv.gz": gz(SEMICOLON),
        "folder.zip": archive(
            [
                ("data/", b"", stored),
                ("data/people.csv", PEOPLE, deflate),
                ("__MACOSX/data/._people.csv", b"\x00\x05\x16\x07 properties", deflate),
            ]
        ),
        "several.zip": archive(
            [
                ("firms.csv", FIRMS, deflate),
                ("people.csv", PEOPLE, stored),
                ("scores.json", SCORES, deflate),
                ("notes.txt", NOTES, deflate),
            ]
        ),
        # Refused by `import`, each with its message.
        "nested.tar.gz": gz(tar("people.csv", PEOPLE)),
        "twice.csv.gz.zip": archive([("people.csv.gz", gz(PEOPLE), stored)]),
        "cut.csv.gz": gz(PEOPLE)[:-12],
        "empty.zip": archive([("folder/", b"", stored)]),
        "encrypted.zip": with_flag(archive([("people.csv", PEOPLE, stored)]), 0x01),
        "bzip2.zip": with_method(archive([("people.csv", PEOPLE, stored)]), 12),
        # A column of a million zeros: 2 MB of text, a few kilobytes packed, for the limit.
        "zeros.csv.gz": gz(b"x\n" + b"0\n" * 1_000_000),
    }
    for name, data in files.items():
        with open(os.path.join(HERE, name), "wb") as f:
            f.write(data)
        print(f"{name}: {len(data)} bytes")


if __name__ == "__main__":
    main()
