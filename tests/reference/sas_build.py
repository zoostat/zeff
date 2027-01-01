"""SAS data files built byte by byte, for `import` to read (release 0.12.0, step 9a).

`import` reads `.sas7bdat` files (Language Reference, sections 4.3 and 6.1). No program at
hand writes one that holds what a reader must be tried on: there is no SAS on this machine,
and R's `haven` writes neither a packed file nor one in the other order of bytes. This script
lays out small files from what is known of the format: a header, and pages of one size that
hold the description of the columns in pieces called subheaders and then the rows. One table
of 28 columns and 12 rows is written six ways: with numbers of 32 bits and of 64, the least
or the most significant byte first, the rows plain or packed by either of the two packings
SAS has (run lengths, and the scheme of Ross). Beside it: a file in UTF-8, one in
Windows-1251 and one in Latin-1, with names, labels and values beyond ASCII; a file of what
`import` has a note for; a file of two wide rows that uses every command of each packing; a
file of 300 columns, whose description runs over many pages; a file of no rows; and a file
packed by the scheme of Ross in which a copied stretch runs on into itself. Nothing
here uses the engine, and no SAS wrote or read a file.

The layout was checked against the one data file SAS wrote that ships with `haven`
(`examples/iris.sas7bdat`), which is read where it lies and not copied. Each packing is
unpacked again here, by the rule a reader follows, before a file is written.

Beside the files, in `sas/`, the script writes `built.json`: for each file, what a reader
must find in it. A number is described with 17 significant digits, a date as whole days since
1970, a time as whole milliseconds since 1970, a span of time in seconds, and a period as its
count from 1970. A missing value is `null`. The Rust tests hold the reader to that
description, and `tests/reference/r/sas_read.R` says what R's `haven` reads from the same
files.

From step 9d the script also lays out catalogues of formats, `.sas7bcat`, in `sascat/`,
with one data file whose columns name the formats. A catalogue holds, for each format, the
values that have a label and the labels. SAS publishes nothing of its layout, so a catalogue
is laid out here as R's `haven` reads one, and `sascat/built.json` says what each holds.

Two more files are written among the datasets Zeff ships,
`packages/tier1/datasets/data/sleep.sas7bdat` and `sleep.sas7bcat`: the `sleep` dataset, from
its CSV file there, as a SAS data file whose column `group` names the format `DRUG`, and the
catalogue that holds the format. The help page of `import` reads them in its example of
`catalog:`. Zeff writes no SAS file, so they are laid out here.

Continuous integration runs the script and compares what it writes with the committed
copies. Run with `python3 -I tests/reference/sas_build.py`.
"""

import datetime
import json
import math
import os
import platform
import struct

folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sas")

MAGIC = bytes.fromhex("000000000000000000000000c2ea8160b31411cfbd92080009c7318c181f1011")

# The days from 1960, where SAS counts from, to 1970.
TO_1970 = 3653


class Layout:
    """How a file writes its numbers: in 32 or 64 bits, and in which order of bytes."""

    def __init__(self, wide, little, gap):
        self.wide, self.little, self.gap = wide, little, gap
        self.word_size = 8 if wide else 4
        self.order = "little" if little else "big"

    def i(self, value, size):
        return value.to_bytes(size, self.order, signed=value < 0)

    def word(self, value):
        return self.i(value, self.word_size)

    def signature(self, value):
        """The 32 bits that name a subheader. In 64 bits a small negative number keeps its
        sign. The two that are no such number are written both ways, since files of both
        kinds are met: with nothing above them where the least significant byte comes first,
        and with their sign where the most significant does (the only form `haven` reads
        there)."""
        if self.wide and (value >= 0xFFFF0000 or not self.little):
            return self.i(value - (1 << 32), 8)
        return self.i(value, self.word_size)

    def double(self, value):
        return struct.pack(("<" if self.little else ">") + "d", value)


class Column:
    """A column: how it is stored, how it is shown, and what a reader must make of it."""

    def __init__(self, name, width, shown, reads, values, label=""):
        self.name, self.width, self.label, self.reads = name, width, label, reads
        self.format, self.format_width, self.format_decimals = shown
        self.values = values
        self.text = reads == "Str"


def missing(tag):
    """The eight bytes of a missing number, most significant first: `.`, `._` or `.A` to
    `.Z`."""
    third = {".": 0xFE, "_": 0xFF}.get(tag)
    if third is None:
        third = 0xFD - (ord(tag) - ord("A"))
    return bytes([0xFF, 0xFF, third, 0, 0, 0, 0, 0])


def stored(column, value, encoding):
    """The bytes of a value, a number with its most significant byte first."""
    if column.text:
        data = value if isinstance(value, bytes) else value.encode(encoding)
        assert len(data) <= column.width, (column.name, value)
        return data.ljust(column.width, b" ")
    if value is None:
        return missing(".")[:column.width]
    if isinstance(value, str):
        return missing(value)[:column.width]
    return struct.pack(">d", value)[:column.width]


def number_held(column, value):
    """The double a reader finds: the stored bytes, with nothing for those cut off."""
    return struct.unpack(">d", stored(column, value, None).ljust(8, b"\0"))[0]


def months_since_1970(days_from_1960):
    day = datetime.date(1960, 1, 1) + datetime.timedelta(days=days_from_1960)
    return (day.year - 1970) * 12 + day.month - 1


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


# ----- the two packings, and each unpacked again -----

def rle(row, used):
    """A row packed by run lengths, the packing SAS names `SASYZCRL`."""
    out = bytearray()
    literal = bytearray()

    def flush():
        nonlocal literal
        while literal:
            n = len(literal)
            if n >= 64 + 4096:
                take, command = min(n, 64 + 4096 + 4095), 1
                out.extend([0x10 | (take - 4160) >> 8, (take - 4160) & 255])
            elif n >= 112 or 64 <= n < 96:
                take, command = min(n, 64 + 4095), 0
                out.extend([0x00 | (take - 64) >> 8, (take - 64) & 255])
            elif n >= 96:
                take, command = n, 2
                out.append(0x20 | (take - 96))
            else:
                take = n
                first, command = next((f, c) for f, c in ((49, 11), (33, 10), (17, 9), (1, 8))
                                      if n >= f)
                out.append(command << 4 | (take - first))
            used.add(command)
            out.extend(literal[:take])
            literal = literal[take:]

    at = 0
    while at < len(row):
        byte = row[at]
        run = 1
        while at + run < len(row) and row[at + run] == byte:
            run += 1
        special = {0x40: (0x50, 0xD0), 0x20: (0x60, 0xE0), 0x00: (0x70, 0xF0)}.get(byte)
        if special and run >= 2:
            flush()
            long, short = special
            if run >= 17:
                run = min(run, 17 + 4095)
                out.extend([long | (run - 17) >> 8, (run - 17) & 255])
                used.add(long >> 4)
            else:
                out.append(short | (run - 2))
                used.add(short >> 4)
            at += run
        elif not special and run >= 3:
            flush()
            if run >= 18:
                run = min(run, 18 + 4095)
                out.extend([0x40 | (run - 18) >> 8, (run - 18) & 255, byte])
                used.add(4)
            else:
                out.extend([0xC0 | (run - 3), byte])
                used.add(12)
            at += run
        else:
            literal.append(byte)
            at += 1
    flush()
    return bytes(out)


def unrle(data):
    out = bytearray()
    at = 0
    while at < len(data):
        command, low = data[at] >> 4, data[at] & 15
        at += 1
        copy = insert = byte = 0
        if command in (0, 1):
            copy = (low << 8) + data[at] + 64 + 4096 * command
            at += 1
        elif command == 2:
            copy = low + 96
        elif command == 4:
            insert, byte = (low << 8) + data[at] + 18, data[at + 1]
            at += 2
        elif command in (5, 6, 7):
            insert, byte = (low << 8) + data[at] + 17, {5: 0x40, 6: 0x20, 7: 0}[command]
            at += 1
        elif command in (8, 9, 10, 11):
            copy = low + {8: 1, 9: 17, 10: 33, 11: 49}[command]
        elif command == 12:
            insert, byte = low + 3, data[at]
            at += 1
        elif command in (13, 14, 15):
            insert, byte = low + 2, {13: 0x40, 14: 0x20, 15: 0}[command]
        else:
            raise ValueError("no command 3")
        assert at + copy <= len(data)
        out += data[at:at + copy]
        at += copy
        out += bytes([byte]) * insert
    return bytes(out)


def rdc(row, used, overlap=False):
    """A row packed by the scheme of Ross, the packing SAS names `SASYZCR2`. A stretch copied
    from earlier in the row may run on into itself only where `overlap` allows it."""
    items = []
    at = 0
    n = len(row)
    while at < n:
        byte = row[at]
        run = 1
        while at + run < n and row[at + run] == byte and run < 4114:
            run += 1
        best, back = 0, 0
        for start in range(max(0, at - 4098), at - 2):
            length = 0
            most = 271 if overlap else min(271, at - start)
            while at + length < n and length < most and row[start + length] == row[at + length]:
                length += 1
            if length > best:
                best, back = length, at - start
        if run >= 3 and run >= best:
            if run <= 18:
                items.append((0, bytes([run - 3, byte])))
            else:
                items.append((1, bytes([0x10 | ((run - 19) & 15), (run - 19) >> 4, byte])))
            at += run
        elif best >= 16:
            items.append((2, bytes([0x20 | ((back - 3) & 15), (back - 3) >> 4, best - 16])))
            at += best
        elif best >= 3:
            items.append((3, bytes([best << 4 | ((back - 3) & 15), (back - 3) >> 4])))
            at += best
        else:
            items.append((None, bytes([byte])))
            at += 1
    out = bytearray()
    for group in range(0, len(items), 16):
        part = items[group:group + 16]
        bits = sum(0x8000 >> k for k, (command, _) in enumerate(part) if command is not None)
        out.extend([bits >> 8, bits & 255])
        for command, data in part:
            used.add(command)
            out.extend(data)
    return bytes(out)


def unrdc(data):
    out = bytearray()
    at = 0
    while at + 2 <= len(data):
        bits = (data[at] << 8) + data[at + 1]
        at += 2
        for k in range(16):
            if at >= len(data):
                break
            if bits & (0x8000 >> k) == 0:
                out.append(data[at])
                at += 1
                continue
            marker, after = data[at], data[at + 1]
            at += 2
            if marker >> 4 == 0:
                out += bytes([after]) * (3 + marker)
            elif marker >> 4 == 1:
                out += bytes([data[at]]) * (19 + (marker & 15) + after * 16)
                at += 1
            else:
                count = marker >> 4
                if count == 2:
                    count = 16 + data[at]
                    at += 1
                back = 3 + (marker & 15) + after * 16
                assert back <= len(out)
                for _ in range(count):
                    out.append(out[-back])
    return bytes(out)


# ----- a file -----

def build(columns, wide=False, little=True, gap=0, page_size=1024, header_size=1024,
          packing=None, code=62, encoding="cp1252", name="BUILT", label="", unpacked=(),
          odd_pages=False, used=None, overlap=False):
    lay = Layout(wide, little, gap)
    word = lay.word_size
    used = set() if used is None else used
    count = len(columns[0].values) if columns else 0
    rows = []
    for k in range(count):
        row = b""
        for column in columns:
            data = stored(column, column.values[k], encoding)
            row += data if not little or column.text else data[::-1]
        rows.append(row)
    row_length = sum(column.width for column in columns)
    bit = 32 if wide else 16
    pointer = 24 if wide else 12
    # A page holds a subheader, its place, and one place more that ends the list.
    room = page_size - bit - 8 - 2 * pointer

    # The texts: in blocks, each small enough for a page. The first begins with the name of
    # the packing and of the step that made the file.
    literal = {None: b" " * 8, "run length": b"SASYZCRL", "Ross": b"SASYZCR2"}[packing]
    blocks = [bytearray(literal + b" " * 8 + b"DATASTEP")]
    block_most = (room - word - 12) // 4 * 4

    def place(string):
        """Where a text stands: its block, how far in from the block's first word, its
        length."""
        data = string if isinstance(string, bytes) else string.encode(encoding)
        if not data:
            return (0, 0, 0)
        while len(blocks[-1]) % 4:
            blocks[-1].append(0)
        if len(blocks[-1]) + len(data) > block_most:
            blocks.append(bytearray())
        at = len(blocks[-1])
        blocks[-1].extend(data)
        return (len(blocks) - 1, 12 + at, len(data))

    label_place = place(label)
    places = [(place(c.name), place(c.format), place(c.label)) for c in columns]
    subheaders = []

    size = bytearray(808 if wide else 480)
    size[0:word] = lay.signature(0xF7F7F7F7)
    size[5 * word:6 * word] = lay.word(row_length)
    size[6 * word:7 * word] = lay.word(count)
    size[9 * word:10 * word] = lay.word(len(columns))
    size[13 * word:14 * word] = lay.word(page_size)
    mix_most = (page_size - bit - 8) // max(row_length, 1)
    size[15 * word:16 * word] = lay.word(mix_most)
    for at, piece in ((len(size) - 130, label_place),
                      (len(size) - 118, (0, 12, 8) if packing else (0, 0, 0))):
        for part in piece:
            size[at:at + 2] = lay.i(part, 2)
            at += 2
    subheaders.append((bytes(size), 0, 0))
    subheaders.append((lay.signature(0xF6F6F6F6) + lay.word(len(columns)) + lay.word(0), 0, 0))
    # The counts of the subheaders, which no reader needs.
    subheaders.append((lay.signature(0xFFFFFC00) + bytes(600 - word if wide else 300), 0, 0))
    for block in blocks:
        while len(block) % 4:
            block.append(0)
        total = word + 12 + len(block)
        subheaders.append((lay.signature(0xFFFFFFFD) + lay.i(total - 4 - 2 * word, 2)
                           + bytes(10) + bytes(block), 0, 1))

    def listed(signature, entries, each):
        most = (room - 2 * word - 12) // each
        for start in range(0, max(len(entries), 1), most):
            part = b"".join(entries[start:start + most])
            total = 2 * word + 12 + len(part)
            subheaders.append((lay.signature(signature) + lay.i(total - 4 - 2 * word, 2)
                               + bytes(6) + part + bytes(word + 4), 0, 1))

    listed(0xFFFFFFFF, [lay.i(block, 2) + lay.i(at, 2) + lay.i(length, 2) + bytes(2)
                        for (block, at, length), _, _ in places], 8)
    entries = []
    at = 0
    for column in columns:
        entries.append(lay.word(at) + lay.i(column.width, 4)
                       + lay.i(0x0400 if column.text else 0x0800, 2)
                       + bytes([2 if column.text else 1, 0]))
        at += column.width
    listed(0xFFFFFFFC, entries, word + 8)
    # The list of the columns, which no reader needs.
    subheaders.append((lay.signature(0xFFFFFFFE) + lay.i(52 - 4 - 2 * word, 2)
                       + bytes(50 - word), 0, 1))
    for column, (_, shown, labelled) in zip(columns, places):
        sub = bytearray(64 if wide else 52)
        sub[0:word] = lay.signature(0xFFFFFBFE)
        sub[3 * word:3 * word + 2] = lay.i(column.format_width, 2)
        sub[3 * word + 2:3 * word + 4] = lay.i(column.format_decimals, 2)
        at = 22 + 3 * word
        for piece in (shown, labelled):
            for part in piece:
                sub[at:at + 2] = lay.i(part, 2)
                at += 2
        subheaders.append((bytes(sub), 0, 0))

    plain = list(rows)
    if packing:
        for k, row in enumerate(rows):
            small = rle(row, used) if packing == "run length" else rdc(row, used, overlap)
            assert (unrle(small) if packing == "run length" else unrdc(small)) == row
            if len(small) < len(row) and k not in unpacked:
                subheaders.append((small, 4, 1))
            else:
                subheaders.append((row, 0, 1))
        plain = []

    # The pages: subheaders from the end of a page backwards, their places at its start.
    pages = []
    queue = list(subheaders)
    mixed_at_odd = False
    mixed = None
    while queue:
        page = bytearray(page_size)
        end = page_size
        pointers = b""
        held = 0
        while queue:
            data, packed, kind = queue[0]
            padded = len(data) + (-len(data)) % 4
            if end - padded < bit + 8 + (held + 2) * pointer:
                break
            end -= padded
            page[end:end + len(data)] = data
            pointers += (lay.word(end) + lay.word(len(data)) + bytes([packed, kind])
                         + bytes(pointer - 2 * word - 2))
            held += 1
            queue.pop(0)
        assert held, "a subheader larger than a page"
        if not queue and not packing:
            # A place that is cut short ends the list, as in a file SAS wrote.
            pointers += lay.word(end) + lay.word(0) + bytes([1, 0]) + bytes(pointer - 2 * word - 2)
            held += 1
        here = []
        kind = 1024 if odd_pages and pages else 0
        if not queue and plain and not odd_pages:
            start = bit + 8 + held * pointer
            mixed_at_odd = mixed_at_odd or start % 8 != 0
            start += start % 8
            while plain and start + (len(here) + 1) * row_length <= end and len(here) < mix_most:
                here.append(plain.pop(0))
            if here:
                kind = 512
                page[start:start + len(here) * row_length] = b"".join(here)
                mixed = len(here)
        page[bit:bit + 8] = lay.i(kind, 2) + lay.i(held + len(here), 2) + lay.i(held, 2) + bytes(2)
        page[bit + 8:bit + 8 + len(pointers)] = pointers
        pages.append(bytes(page))
    if mixed is not None:
        # The row size subheader, the first of the first page, says how many rows lie on the
        # page that holds both subheaders and rows.
        first = bytearray(pages[0])
        size_at = page_size - len(size)
        first[size_at + 15 * word:size_at + 16 * word] = lay.word(mixed)
        pages[0] = bytes(first)
    most = (page_size - bit - 8) // max(row_length, 1)
    while plain:
        if odd_pages:
            # A page of the kind SAS keeps for itself, which holds no rows.
            page = bytearray(b"\xab" * page_size)
            page[bit:bit + 8] = lay.i(-28672, 2) + lay.i(3, 2) + lay.i(0, 2) + bytes(2)
            pages.append(bytes(page))
        page = bytearray(page_size)
        here, plain = plain[:most], plain[most:]
        page[bit:bit + 8] = lay.i(256, 2) + lay.i(len(here), 2) + lay.i(0, 2) + bytes(2)
        page[bit + 8:bit + 8 + len(here) * row_length] = b"".join(here)
        pages.append(bytes(page))

    head = bytearray(header_size)
    head[0:32] = MAGIC
    head[32] = 0x33 if wide else 0x22
    head[33:36] = bytes([0x22, 0x00, 0x33 if gap else 0x32])
    head[36:40] = bytes([0x01, 0x01 if little else 0x00, 0x02, ord("2") if little else ord("1")])
    head[70] = code
    head[84:92] = b"SAS FILE"
    head[92:156] = name.encode("ascii").ljust(64)
    head[156:164] = b"DATA    "
    more = 4 if wide else 0
    # 1 January 2027, in seconds from 1960.
    head[164 + gap:172 + gap] = lay.double(24472.0 * 86400)
    head[172 + gap:180 + gap] = lay.double(24472.0 * 86400)
    head[196 + gap:200 + gap] = lay.i(header_size, 4)
    head[200 + gap:204 + gap] = lay.i(page_size, 4)
    head[204 + gap:204 + gap + word] = lay.word(len(pages))
    head[216 + gap + more:224 + gap + more] = b"9.0401M2"
    head[224 + gap + more:240 + gap + more] = (b"X64_8PRO" if little else b"AIX").ljust(16, b"\0")
    return bytes(head) + b"".join(pages), mixed_at_odd


def describe(columns, wide, little, packing, encoding_name, encoding, name, label):
    variables = {}
    for column in columns:
        # `._` first and then the letters, which is the order SAS sorts them in.
        tags = sorted({"." + v for v in column.values if isinstance(v, str)},
                      key=lambda tag: (tag != "._", tag)) if not column.text else []
        # Without a row to say otherwise, a number shown without decimals is whole.
        reads = column.reads
        if reads == "Float" and not column.values and not column.format_decimals:
            reads = "Int"
        variables[column.name] = {
            "type": reads,
            "format": format_text(column),
            "label": column.label,
            "labels": [],
            "missing_codes": tags,
            "values": [described(column, v, encoding) for v in column.values],
        }
    return {
        "bits": 64 if wide else 32,
        "first_byte": "least" if little else "most",
        "packing": packing or "none",
        "encoding": encoding_name,
        "table": name,
        "label": label,
        "rows": len(columns[0].values) if columns else 0,
        "names": [column.name for column in columns],
        "variables": variables,
    }


# ----- the tables -----

def day(year, month, of_month):
    return float((datetime.date(year, month, of_month) - datetime.date(1960, 1, 1)).days)


def table():
    """Twenty-eight columns and twelve rows: every width of a number, the formats that make
    a date, a time, a span or a period, text, and the missing values SAS has."""
    days = [day(2027, 1, 1), 0.0, -1.0, None, day(1961, 1, 1), day(1582, 10, 15),
            day(9999, 12, 31), day(2000, 2, 29), 10000.0, 1.0, 59.0, 60.0]
    months = [day(2027, 1, 1), day(1960, 1, 1), day(1959, 12, 1), None, day(1960, 2, 1),
              day(2000, 1, 1), day(1970, 1, 1), day(1969, 12, 1), day(2026, 12, 1),
              day(1600, 3, 1), day(2400, 2, 1), day(1960, 3, 1)]
    quarters = [day(2027, 1, 1), day(1960, 1, 1), day(1959, 10, 1), None, day(1960, 4, 1),
                day(2000, 1, 1), day(1970, 1, 1), day(1969, 10, 1), day(2026, 10, 1),
                day(1600, 7, 1), day(2400, 4, 1), day(1960, 7, 1)]
    moments = [24472.0 * 86400 + 3723, 0.0, -1.0, None, 86400.5, 1e9 + 0.25,
               day(1582, 10, 15) * 86400, 2114380800.125, 59.0, 60.0, 3599.75, -86400.0]
    fine = [1e9 + 0.123, 0.001, -0.5, None, 1.5, 2114380800.654, 0.25, 86399.999, 1.001,
            -1.001, 12345.678, 1e9]
    spans = [0.0, 3600.0, None, 86399.0, 0.5, -60.0, 1e6, 59.0, 60.0, 86400.0, 0.25, 7.0]
    cities = ["Orléans", "Zürich", "São Paulo", "", "Malmö", "A Coruña", "Besançon",
              "Tromsø", "Kraków", "Ålesund", "Århus", "Genève"]
    return [
        Column("ID", 8, ("", 0, 0), "Int", [float(k) for k in range(1, 13)], "Identifier"),
        Column("X", 8, ("F", 8, 2), "Float",
               [1.5, -2.25, None, 1e10, 0.0, 3.0, 0.1, 1 / 3, 5e-324, 1.7976931348623157e308,
                -123456.789, 2.5], "A measure"),
        Column("W3", 3, ("", 0, 0), "Int",
               [0.0, 1.0, 2.0, 100.0, 8192.0, -5.0, None, 7.0, 4096.0, 3.0, 255.0, 1024.0],
               "Three bytes"),
        Column("W4", 4, ("", 0, 0), "Float",
               [float(2 ** 20), -7.0, 0.5, 1.25, None, 3.0, float(2 ** 28), 123456.0,
                -0.375, 1e-300, 6.0, 0.0]),
        Column("W5", 5, ("BEST", 12, 0), "Int",
               [float(2 ** 29), -1.0, 0.0, None, 12345678.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0,
                -268435456.0]),
        Column("W6", 6, ("", 0, 0), "Float",
               [0.1, -0.1, 1e100, None, 2.0, 3.5, 1 / 3, 4.0, 5.0, 6.0, 7.0, 8.0]),
        Column("W7", 7, ("", 0, 0), "Int",
               [float(2 ** 44), -float(2 ** 44), 0.0, 1.0, None, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0,
                9.0]),
        Column("BEST", 8, ("BEST", 12, 0), "Float",
               [0.25, 1.0, 2.0, None, -1.75, 1e-10, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]),
        Column("MONEY", 8, ("COMMA", 12, 2), "Float",
               [1234.5, -0.01, None, 1e6, 0.0, 99.99, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "Money"),
        Column("SHARE", 8, ("PERCENT", 8, 1), "Float",
               [0.125, 1.0, 0.0, None, -0.5, 0.999, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6]),
        Column("BORN", 8, ("DATE", 9, 0), "Date", days, "Day of birth"),
        Column("SEEN", 8, ("MMDDYY", 10, 0), "Date", days[1:] + days[:1]),
        Column("YMD", 8, ("YYMMDD", 10, 0), "Date", days[2:] + days[:2]),
        Column("ISO", 8, ("E8601DA", 10, 0), "Date", days[3:] + days[:3]),
        Column("JUL", 4, ("JULIAN", 7, 0), "Date", days[4:] + days[:4]),
        Column("WORDS", 8, ("WORDDATE", 18, 0), "Date", days[5:] + days[:5]),
        Column("MONTH", 8, ("MONYY", 7, 0), "Period:month", months),
        Column("QUARTER", 8, ("YYQ", 6, 0), "Period:quarter", quarters),
        Column("STAMP", 8, ("DATETIME", 20, 0), "DateTime", moments, "A moment"),
        Column("ISOSTAMP", 8, ("E8601DT", 23, 3), "DateTime", fine),
        Column("SPAN", 8, ("TIME", 8, 0), "Duration", spans),
        Column("CLOCK", 8, ("HHMM", 5, 0), "Duration", spans[4:] + spans[:4]),
        Column("NAME", 12, ("$", 12, 0), "Str",
               ["Ann", "Bea", "", "a long name", "x", "Zoe", "  indented", "two  blanks",
                "UPPER", "lower", "12", "a.b,c;d"], "A name"),
        Column("CITY", 16, ("", 0, 0), "Str", cities, "Une ville: où?"),
        Column("FLAG", 1, ("$CHAR", 1, 0), "Str", list("YN YN  YYNNY")),
        Column("EMPTY", 8, ("", 0, 0), "Str", [""] * 12),
        Column("MISS", 8, ("", 0, 0), "Int",
               [1.0, None, "A", "Z", "_", 2.0, "B", None, "A", 3.0, 4.0, "M"],
               "With the missing values SAS has"),
        Column("NOTE", 40, ("$", 40, 0), "Str",
               ["The first note.", "", "A note that fills all forty characters..",
                "@@", "    ", "five", "six", "seven", "eight", "nine", "ten",
                "The last note."]),
    ]


def other_text(kind):
    """A small table whose names, labels and values are beyond ASCII."""
    if kind == "utf8":
        names = ["ID", "Größe", "年", "NAME"]
        label, texts = "Τίτλος", ["Zoë", "東京", "Ωmega", "naïve café", "", "plain"]
        column_label = "Höhe in cm"
    elif kind == "1251":
        names = ["ID", "Рост", "Год", "NAME"]
        label, texts = "Таблица", ["Анна", "Борис", "Ёж", "", "plain", "Яя"]
        column_label = "Рост в см"
    else:
        names = ["ID", "Größe", "Année", "NAME"]
        label, texts = "Übersicht", ["Zoë", "Ærø", "ÿ", "", "plain", "naïve café"]
        column_label = "Höhe in cm"
    return label, [
        Column(names[0], 8, ("", 0, 0), "Int", [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        Column(names[1], 8, ("F", 6, 1), "Float", [170.5, 181.0, None, 165.25, 0.5, 2.0],
               column_label),
        Column(names[2], 8, ("", 0, 0), "Int", [2027.0, 1960.0, 1999.0, None, 2000.0, 1.0]),
        Column(names[3], 24, ("$", 24, 0), "Str", texts, column_label),
    ]


def noted():
    """What `import` has a note for: days that are not whole, days and moments beyond what
    their types hold, and the missing values SAS has."""
    return [
        Column("ID", 8, ("", 0, 0), "Int", [1.0, 2.0, 3.0, 4.0, 5.0]),
        Column("DAY", 8, ("DATE", 9, 0), "Date", [24472.5, 1e12, None, -1e12, 0.25]),
        Column("STAMP", 8, ("DATETIME", 20, 0), "DateTime", [1.0, 1e19, None, -1e19, 2.0]),
        Column("SPAN", 8, ("TIME", 8, 0), "Duration", [1.0, 1e30, None, 2.0, 3.0]),
        Column("MONTH", 8, ("YYMMN", 6, 0), "Period:month",
               [day(2027, 1, 15), day(2027, 2, 1), None, 31.75, 1e15]),
        Column("MISS", 8, ("", 0, 0), "Float", [0.5, "A", "_", None, "Z"]),
        Column("CODE", 3, ("", 0, 0), "Int", [1.0, "B", "B", None, 2.0]),
    ]


def wide_rows():
    """Two rows with long stretches of text and long runs, for every command of a packing."""
    def run(count, start=0):
        return bytes(97 + (start + k) % 23 for k in range(count))

    pieces = [run(5000), b"@" * 20, run(100, 3), b" " * 30, run(70, 5), b"x" * 25, run(20, 7),
              b"@" * 3, run(40, 11), b"y" * 5, run(55, 13), b"z" * 40, run(10, 17), b"  ",
              run(64, 2), b"!!!!", run(300, 1), run(300, 1), b"q" * 400, run(8, 19) * 3, b"."]
    text = b"".join(pieces)
    return [
        Column("ID", 8, ("", 0, 0), "Int", [1.0, 2.0]),
        Column("LONG", len(text), ("$", 0, 0), "Str", [text, text[::-1]]),
        Column("N1", 8, ("", 0, 0), "Float", [0.0, 0.5]),
        Column("N2", 8, ("", 0, 0), "Int", [0.0, 7.0]),
        Column("N3", 8, ("", 0, 0), "Int", [0.0, 0.0]),
    ]


def many():
    return [Column(f"V{k}", 8, ("F", 8, k % 3), "Float" if k % 3 else "Int",
                   [float(k), None, float(-k)], f"Variable {k}" if k % 2 else "")
            for k in range(1, 301)]


def packed_rows():
    """Rows that pack to a small part of what they hold: 400 rows of 4,008 bytes."""
    count = 400
    return [
        Column("N", 8, ("", 0, 0), "Int", [float(k) for k in range(count)]),
        Column("S", 4000, ("$", 0, 0), "Str", [f"row {k}".encode("ascii") for k in range(count)]),
    ]


# ----- catalogues of formats -----

catalogue_folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sascat")


def sortable(value):
    """A number as a catalogue keeps it: eight bytes, the most significant first, changed so
    that the bytes sort as the numbers do. A number of nought or more has its sign bit set,
    and a number below nought has every bit turned over. A missing value, given as `.`, `._`
    or `.A` to `.Z`, sorts below every number."""
    if isinstance(value, str):
        bits = int.from_bytes(missing(value[1:] or "."), "big")
    else:
        bits = struct.unpack(">Q", struct.pack(">d", value))[0]
    bits = bits ^ 0xFFFFFFFFFFFFFFFF if bits >> 63 else bits | (1 << 63)
    return struct.pack(">Q", bits)


def catalogue(formats, wide=False, little=True, gap=0, page_size=4096, header_size=1024,
              code=62, encoding="cp1252", spare=0, piece=None, padded=False, other=False):
    """A catalogue of formats. `formats` gives each name with its values and labels, in the
    order the labels stand in. `spare` leaves room for more values than a format has,
    `piece` cuts a format into pieces of that many bytes at the most, and `padded` writes
    the formats with the four bytes more that some have before their counts. `other` puts
    in the index an entry of another kind than a format's, which a reader passes over,
    lets one entry stand eight bytes further on than the last ended, lists two formats in
    the index in the other order than they lie in, and gives one number a second copy
    that differs from the first, which is the one `haven` reads."""
    lay = Layout(wide, little, gap)
    word = lay.word_size
    link_size = 32 if wide else 16
    pages = [bytearray(page_size) for _ in range(3)]
    # Where the next piece goes: the page, counted from 1, and the place on it.
    at = [3, 64]

    def room(size):
        if at[1] + size > page_size:
            pages.append(bytearray(page_size))
            at[0], at[1] = len(pages), 64
        assert at[1] + size <= page_size, "a piece longer than a page"
        here = (at[0], at[1])
        at[1] += size + (-size % 8)
        return here

    def link(next_page, next_place, length):
        out = bytearray(link_size)
        out[0:4] = lay.i(next_page, 4)
        where = 8 if wide else 4
        out[where:where + 2] = lay.i(next_place, 2)
        out[where + 2:where + 4] = lay.i(length, 2)
        return bytes(out)

    begins = []
    for name, pairs in formats:
        text = name.startswith("$")
        long_name = len(name) > 8
        pad = 4 if padded else 0
        # The entries stand in the order of their values, and each says which label is its
        # own.
        entries = []
        labels = b""
        for position, (value, label) in enumerate(pairs):
            if text:
                entry = bytearray(6 + 40 + gap)
                kept = value.encode(encoding).ljust(16)
                assert len(kept) == 16, (name, value)
                entry[-32:-16] = kept
                entry[-16:] = kept
            else:
                entry = bytearray(6 + 32 + gap)
                kept = sortable(value)
                entry[22:30] = kept
                # The eight bytes after a number hold it again. Where they hold another
                # number, the first is the one read.
                entry[30:38] = sortable(199.0) if other and value == 100.0 else kept
            entry[2:4] = lay.i(len(entry) - 6, 2)
            entry[10 + gap:14 + gap] = lay.i(position, 4)
            entries.append((kept, bytes(entry)))
            held = label.encode(encoding)
            labels += bytes(8) + lay.i(len(held), 2) + held + b"\0"
        entries.sort(key=lambda entry: entry[0])
        values = b"".join(entry for _, entry in entries)
        for _ in range(spare):
            entry = bytearray(6 + 32 + gap)
            entry[2:4] = lay.i(len(entry) - 6, 2)
            values += bytes(entry)
        head = bytearray(106 + (32 if wide else 0) + (pad + 16 if pad else 0))
        flags = (0x08 if padded else 0) | ((0x20 if wide else 0x80) if long_name else 0)
        head[2:4] = lay.i(flags, 2)
        head[8:16] = name.encode("ascii")[:8].ljust(8)
        counts = 42 if wide else 38
        head[counts + pad:counts + pad + word] = lay.word(len(pairs) + spare)
        head[counts + pad + word:counts + pad + 2 * word] = lay.word(len(pairs))
        data = bytes(head) + (name.encode("ascii").ljust(32) if long_name else b"") + values + labels
        size = piece or len(data)
        pieces = [data[k:k + size] for k in range(0, len(data), size)]
        places = [room(link_size + len(part)) for part in pieces]
        for k, part in enumerate(pieces):
            next_page, next_place = places[k + 1] if k + 1 < len(pieces) else (0, 0)
            page, place = places[k]
            pages[page - 1][place:place + link_size + len(part)] = \
                link(next_page, next_place, len(part)) + part
        begins.append((name, places[0], "O"))
    if other:
        # What a reader that took every entry for a format's would read as one more format.
        block = bytearray(106 + (32 if wide else 0))
        block[8:16] = b"NOTFMT  "
        page, place = room(link_size + len(block))
        pages[page - 1][place:place + link_size + len(block)] = \
            link(0, 0, len(block)) + bytes(block)
        begins.insert(1, ("NOTFMT", (page, place), "C"))
        # The index need not list the formats in the order they lie in.
        begins[-1], begins[-2] = begins[-2], begins[-1]

    # The index: on the second page, and carried on by pages after those of the formats.
    entry_size = 212 + (72 if wide else 0) + gap
    kind = 50 + (24 if wide else 0) + gap
    page, place = pages[1], 856 + (144 if wide else 0) + 2 * gap
    for position, (name, (block_page, block_place), entry_kind) in enumerate(begins):
        if other and position == 3:
            place += 8
        if place + entry_size > page_size:
            page, place = bytearray(page_size), 16
            pages.append(page)
        entry = bytearray(entry_size)
        entry[0:4] = b"XLSR"
        if wide:
            entry[8:16] = lay.i(block_page, 8)
            entry[16:18] = lay.i(block_place, 2)
        else:
            entry[4:8] = lay.i(block_page, 4)
            entry[8:10] = lay.i(block_place, 2)
        entry[18 + gap:26 + gap] = name.encode("ascii")[:8].ljust(8)
        entry[kind] = ord(entry_kind)
        page[place:place + entry_size] = entry
        place += entry_size

    head = bytearray(header_size)
    head[0:32] = MAGIC
    head[32] = 0x33 if wide else 0x22
    head[33:36] = bytes([0x22, 0x00, 0x33 if gap else 0x32])
    head[36:40] = bytes([0x01, 0x01 if little else 0x00, 0x02, ord("2") if little else ord("1")])
    head[70] = code
    head[84:92] = b"SAS FILE"
    head[92:156] = b"FORMATS".ljust(64)
    head[156:164] = b"CATALOG "
    more = 4 if wide else 0
    head[164 + gap:172 + gap] = lay.double(24472.0 * 86400)
    head[172 + gap:180 + gap] = lay.double(24472.0 * 86400)
    head[196 + gap:200 + gap] = lay.i(header_size, 4)
    head[200 + gap:204 + gap] = lay.i(page_size, 4)
    head[204 + gap:204 + gap + word] = lay.word(len(pages))
    head[216 + gap + more:224 + gap + more] = b"9.0401M2"
    head[224 + gap + more:240 + gap + more] = (b"X64_8PRO" if little else b"AIX").ljust(16, b"\0")
    return bytes(head) + b"".join(bytes(page) for page in pages)


def held_by(formats, encoding_name, wide, little):
    """What a reader must find in a catalogue: each format, in the order the formats lie in
    the file, with its values in the order of their labels. A number is described with 17
    significant digits, a missing value as SAS writes it, and a text as it is."""
    described = []
    for name, pairs in formats:
        labels = []
        for value, label in pairs:
            if name.startswith("$"):
                code = {"text": value.rstrip(" ")}
            elif isinstance(value, str):
                code = {"missing": value}
            else:
                code = {"number": "%.17g" % value}
            labels.append({**code, "label": label.rstrip(" ")})
        described.append({"name": name, "labels": labels})
    return {
        "bits": 64 if wide else 32,
        "first_byte": "least" if little else "most",
        "encoding": encoding_name,
        "formats": described,
    }


def labelled():
    """A table whose columns name formats of a catalogue."""
    return [
        Column("ID", 8, ("", 0, 0), "Int", [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        Column("SEX", 8, ("SEXFMT", 0, 0), "Int", [1.0, 2.0, 1.0, None, "A", "_"],
               "Sex of the respondent"),
        Column("ANSWER", 3, ("$YN", 0, 0), "Str", [b"Y", b"N", b"Y", b"", b"N", b"?"]),
        Column("SCORE", 8, ("SCOREF", 6, 2), "Float", [1.5, -2.0, 0.0, 100.0, -0.1, 0.25]),
        Column("WAVE", 8, ("LONGFORMATNAME", 0, 0), "Int", [7.0, 7.0, 8.0, 7.0, None, 8.0]),
        Column("CITY", 4, ("$CITY", 0, 0), "Str", ["K\u00f6ln", "Bonn", "K\u00f6ln", "", "Rom", "Bonn"]),
        Column("BARE", 8, ("EMPTYF", 0, 0), "Int", [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        Column("OTHER", 8, ("NOSUCH", 0, 0), "Int", [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        Column("SEEN", 8, ("DATE", 9, 0), "Date", [day(2027, 1, k) for k in range(1, 7)]),
        Column("LOWER", 8, ("sexfmt", 0, 0), "Int", [2.0, 2.0, 1.0, 1.0, 2.0, 1.0]),
    ]


def formats_held():
    """The formats of the catalogue the table is read with, and one no column names."""
    return [
        ("SEXFMT", [(1.0, "Male"), (2.0, "Female"), (".A", "Refused"), (".", "Not asked"),
                    ("._", "Not applicable"), (".Z", "Last of the letters")]),
        ("$YN", [("Y", "Yes"), ("N", "No"), ("", "No answer")]),
        ("SCOREF", [(1.5, "one and a half"), (-2.0, "two below nought"), (0.0, "nought"),
                    (100.0, "a hundred"), (-0.1, "a tenth below nought"), (1e300, "very large"),
                    (-1e-300, "just below nought"), (0.1, "a tenth   ")]),
        ("LONGFORMATNAME", [(7.0, "the seventh wave")]),
        ("EMPTYF", []),
        ("$CITY", [("K\u00f6ln", "Cologne, K\u00f6ln on the Rhine"), ("Rom", "Rome"),
                   ("Bonn", "x" * 300)]),
        ("UNUSED", [(9.0, "nine")]),
    ]


def build_catalogues():
    os.makedirs(catalogue_folder, exist_ok=True)
    held = {}

    def keep(file, formats, encoding_name="windows-1252", **how):
        with open(os.path.join(catalogue_folder, file), "wb") as out:
            out.write(catalogue(formats, **how))
        held[file] = held_by(formats, encoding_name, how.get("wide", False),
                             how.get("little", True))

    formats = formats_held()
    keep("formats.sas7bcat", formats)
    keep("formats_64.sas7bcat", formats, wide=True, gap=4, header_size=8192)
    keep("formats_big.sas7bcat", formats, little=False, gap=4, page_size=2048)
    keep("formats_big64.sas7bcat", formats, wide=True, little=False, page_size=8192,
         header_size=8192)
    # Room for more values than a format has, every format in pieces, and the four bytes
    # more before the counts.
    keep("formats_pieces.sas7bcat", formats, spare=3, piece=400, padded=True)
    keep("formats_pieces64.sas7bcat", formats, wide=True, gap=4, spare=2, piece=500,
         padded=True)
    # An entry of the index that is not a format's, and one that stands eight bytes on.
    keep("formats_other.sas7bcat", formats, other=True)
    keep("formats_other64.sas7bcat", formats, wide=True, little=False, gap=4, other=True)
    # Small formats that fill one page, and more of them than the index holds on its own
    # page: the index is carried on by the very next page.
    near = [(f"N{k:02d}F", [(float(k), f"label {k}")]) for k in range(1, 18)]
    keep("formats_near.sas7bcat", near + [("SEXFMT", [(1.0, "Male"), (2.0, "Female")])])
    # Formats in more pieces than the catalogue has pages, which `haven` refuses.
    keep("formats_chain.sas7bcat", formats, piece=100)
    # More formats than the index holds on its page, so that a later page carries it on.
    crowd = [(f"F{k:03d}X", [(float(k), f"label {k}"), (float(-k), f"below {k}")])
             for k in range(1, 41)]
    keep("formats_many.sas7bcat", crowd + formats)
    keep("formats_many64.sas7bcat", crowd + formats, wide=True, gap=4, little=False)
    # Labels and values beyond ASCII, in three encodings.
    for kind, code, encoding, encoding_name in (("utf8", 20, "utf-8", "utf-8"),
                                                ("1251", 61, "cp1251", "windows-1251"),
                                                ("latin1", 29, "latin-1", "iso-8859-1")):
        words = {"utf8": ("\u0434\u0430", "\u043d\u0435\u0442", "\u017dena \u2014 \u00e9t\u00e9"),
                 "1251": ("\u0434\u0430", "\u043d\u0435\u0442", "\u0416\u0435\u043d\u0449\u0438\u043d\u0430"),
                 "latin1": ("oui", "non", "Fran\u00e7aise \u00e2g\u00e9e")}[kind]
        other = [("SEXFMT", [(1.0, "Male"), (2.0, words[2])]),
                 ("$YN", [("Y", words[0]), ("N", words[1])])]
        keep(f"formats_{kind}.sas7bcat", other, encoding_name, code=code, encoding=encoding)

    columns = labelled()
    content, _ = build(columns, name="LABELLED", page_size=4096)
    with open(os.path.join(catalogue_folder, "labelled.sas7bdat"), "wb") as out:
        out.write(content)
    reference = {
        "software": "Python struct module (standard library), each SAS catalogue of formats "
                    "built byte by byte as R's haven reads one",
        "python": platform.python_version(),
        "note": "numbers with 17 significant digits; a missing value as SAS writes it; no "
                "SAS wrote or read a file",
    }
    table = describe(columns, False, True, None, "windows-1252", "cp1252", "LABELLED", "")
    with open(os.path.join(catalogue_folder, "built.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": reference, "files": {"labelled.sas7bdat": table},
                   "catalogues": held}, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print(len(held), "SAS catalogues of formats built")


def build_shipped():
    """The `sleep` dataset as a SAS data file, and the catalogue of the format its column
    `group` names, among the datasets Zeff ships."""
    import csv
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "packages",
                        "tier1", "datasets", "data")
    with open(os.path.join(data, "sleep.csv"), encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    assert len(rows) == 20 and list(rows[0]) == ["extra", "group", "id"], rows[:1]
    columns = [
        Column("extra", 8, ("", 0, 0), "Float", [float(row["extra"]) for row in rows],
               "Extra hours of sleep, against control"),
        Column("group", 8, ("DRUG", 0, 0), "Int", [float(row["group"]) for row in rows],
               "Drug given"),
        Column("id", 8, ("", 0, 0), "Int", [float(row["id"]) for row in rows], "Patient"),
    ]
    content, _ = build(columns, name="SLEEP")
    with open(os.path.join(data, "sleep.sas7bdat"), "wb") as out:
        out.write(content)
    formats = [("DRUG", [(1.0, "dextro-hyoscyamine"), (2.0, "laevo-hyoscyamine")])]
    with open(os.path.join(data, "sleep.sas7bcat"), "wb") as out:
        out.write(catalogue(formats, page_size=2048))
    print("the sleep dataset built as a SAS data file with its catalogue")


def main():
    os.makedirs(folder, exist_ok=True)
    files = {}
    odd_seen = []

    def keep(file, columns, encoding_name="windows-1252", **how):
        used = set()
        content, odd = build(columns, used=used, **how)
        odd_seen.append(odd)
        with open(os.path.join(folder, file), "wb") as out:
            out.write(content)
        files[file] = describe(columns, how.get("wide", False), how.get("little", True),
                               how.get("packing"), encoding_name,
                               how.get("encoding", "cp1252"), how.get("name", "BUILT"),
                               how.get("label", ""))
        return used

    label = "A table built by hand"
    keep("built.sas7bdat", table(), label=label)
    keep("built_64.sas7bdat", table(), wide=True, gap=4, page_size=4096, header_size=4096,
         label=label)
    keep("built_big.sas7bdat", table(), little=False, gap=4, page_size=2048, label=label)
    keep("built_big64.sas7bdat", table(), wide=True, little=False, gap=4, page_size=8192,
         header_size=8192, label=label)
    keep("built_rle.sas7bdat", table(), packing="run length", unpacked=(2,), label=label)
    keep("built_rdc.sas7bdat", table(), wide=True, little=False, gap=4, page_size=4096,
         header_size=8192, packing="Ross", unpacked=(5,), label=label)
    for kind, code, encoding, encoding_name in (("utf8", 20, "utf-8", "utf-8"),
                                                ("1251", 61, "cp1251", "windows-1251"),
                                                ("latin1", 29, "latin-1", "iso-8859-1")):
        title, columns = other_text(kind)
        keep(f"built_{kind}.sas7bdat", columns, encoding_name, code=code, encoding=encoding,
             label=title, name="TEXTS")
    keep("built_notes.sas7bdat", noted(), odd_pages=True, name="NOTES")
    first = keep("built_wide_rle.sas7bdat", wide_rows(), packing="run length",
                 page_size=16384, name="WIDE")
    assert first == {0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15}, sorted(first)
    second = keep("built_wide_rdc.sas7bdat", wide_rows(), packing="Ross", page_size=16384,
                  wide=True, gap=4, header_size=4096, name="WIDE")
    assert second == {None, 0, 1, 2, 3}, second
    keep("built_many.sas7bdat", many(), odd_pages=True, page_size=4096, name="MANY")
    keep("built_none.sas7bdat", [Column(c.name, c.width, (c.format, c.format_width,
                                                           c.format_decimals), c.reads, [],
                                        c.label) for c in table()], page_size=4096, name="NONE")
    # The same on small pages, which `haven` refuses.
    keep("built_none_paged.sas7bdat",
         [Column(c.name, c.width, (c.format, c.format_width, c.format_decimals), c.reads, [],
                 c.label) for c in table()], name="NONE")
    # A stretch copied from earlier in a row that runs on into itself, which `haven` refuses.
    keep("built_overlap.sas7bdat", table(), packing="Ross", overlap=True, page_size=4096,
         label=label)
    # Rows of 1.6 megabytes in a file of some kilobytes, for the limit on what the rows of a
    # packed file may unpack to.
    keep("built_packed.sas7bdat", packed_rows(), packing="run length", page_size=16384,
         name="PACKED")
    assert any(odd_seen), "no file whose rows begin off a multiple of eight"

    reference = {
        "software": "Python struct module (standard library), each SAS data file built byte "
                    "by byte from what is known of the format",
        "python": platform.python_version(),
        "note": "numbers with 17 significant digits; dates in days, times in milliseconds "
                "and periods in counts since 1970; spans of time in seconds; no SAS wrote or "
                "read a file",
    }
    with open(os.path.join(folder, "built.json"), "w", encoding="utf-8") as out:
        json.dump({"reference": reference, "files": files}, out, ensure_ascii=False, indent=1)
        out.write("\n")
    print(len(files), "SAS data files built")
    build_catalogues()
    build_shipped()


if __name__ == "__main__":
    main()
