"""The zip archives the reader of `kernel/zeff-zip` is tested on, written by Python's own
`zipfile` (release 0.11.0, step 21b), so that the reader meets archives another writer made.

- `python.zip`: an entry stored, one packed with deflate, an empty one, and a name that is not
  ASCII, written to a file, so that every size is in the local headers.
- `zip64.zip`: the same entries with every record of 64 bits, as an archive larger than 4 GB has.
- `streamed.zip`: the same entries written to a stream that cannot seek back, so that each entry's
  sizes and checksum follow its data in a descriptor and its local header has zeros.

Run with `python3 -I kernel/zeff-zip/tests/files/make.py`. The files are kept, so the bytes of
Python's own deflate, which follow the zlib it was built with, do not matter.
"""

import io
import os
import zipfile

here = os.path.dirname(os.path.abspath(__file__))
DATE = (2026, 12, 17, 9, 30, 0)
TEXT = ("<row>" + "value, " * 400 + "</row>\n").encode("utf-8")
ENTRIES = [
    ("stored.xml", b"<a>stored as it is</a>", zipfile.ZIP_STORED),
    ("xl/worksheets/sheet1.xml", TEXT * 20, zipfile.ZIP_DEFLATED),
    ("empty", b"", zipfile.ZIP_DEFLATED),
    ("données/café.xml", "<t>été</t>".encode("utf-8"), zipfile.ZIP_DEFLATED),
]


def write(archive, force_zip64=False):
    for name, data, method in ENTRIES:
        info = zipfile.ZipInfo(name, DATE)
        info.compress_type = method
        with archive.open(info, "w", force_zip64=force_zip64) as f:
            f.write(data)


class OneWay(io.RawIOBase):
    """A stream that can only be written forward, as a pipe is."""

    def __init__(self):
        self.out = bytearray()

    def writable(self):
        return True

    def write(self, b):
        self.out += b
        return len(b)


with zipfile.ZipFile(os.path.join(here, "python.zip"), "w") as archive:
    write(archive)
# Python writes the records of 64 bits where a size, an offset or the count passes its limit,
# so the limits are lowered to nothing for this one archive.
limits = (zipfile.ZIP64_LIMIT, zipfile.ZIP_FILECOUNT_LIMIT)
zipfile.ZIP64_LIMIT, zipfile.ZIP_FILECOUNT_LIMIT = 0, 0
with zipfile.ZipFile(os.path.join(here, "zip64.zip"), "w", allowZip64=True) as archive:
    write(archive, force_zip64=True)
zipfile.ZIP64_LIMIT, zipfile.ZIP_FILECOUNT_LIMIT = limits
stream = OneWay()
with zipfile.ZipFile(stream, "w") as archive:
    write(archive)
with open(os.path.join(here, "streamed.zip"), "wb") as f:
    f.write(bytes(stream.out))
print("wrote python.zip, zip64.zip and streamed.zip")
