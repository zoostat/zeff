"""The edge-case datasets of release 0.10.0, step 46h (Engine and Project Specification,
section 13, "Edge-case datasets"; testing handbook, section 1): four fixed files for the four
conditions that had none: clusters and fixed-effect groups of one row, exact collinearity,
extreme weights and empty groups. Every value is made by whole-number arithmetic and written
as a short decimal, so the files are the same on every platform. Run with
`python3 -I tests/reference/edge_datasets.py`; it writes `tests/datasets/singletons.csv`,
`collinear.csv`, `extreme_weights.csv` and `empty_groups.csv`.

The methods that take a cluster, a fixed effect, a formula, weights or groups are run on these
files by `crates/zeff-engine/tests/edge_datasets.rs`, and R's answers, where R has one, are
written by `tests/reference/r/edge_datasets.R`.
"""

import os

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(here, "..", "datasets")


def tenths(n):
    """A whole number of tenths as a decimal text: 37 is 3.7, -5 is -0.5."""
    sign = "-" if n < 0 else ""
    n = abs(n)
    return f"{sign}{n // 10}.{n % 10}"


def write(name, header, rows):
    with open(os.path.join(folder, name), "w", encoding="utf-8", newline="") as out:
        out.write(",".join(header) + "\n")
        for row in rows:
            out.write(",".join(str(cell) for cell in row) + "\n")
    print("wrote", name, len(rows), "rows")


def noise(i):
    """A fixed scatter of whole numbers from -8 to 8."""
    return (i * 37 + (i * i) % 11) % 17 - 8


# singletons.csv: forty rows. `firm` has ten firms, three of them of one row (f01, f02, f03);
# `arm` has three groups, the third of one row; `pair` puts every row in a firm of its own but
# for two rows, so that all but one cluster are singletons.
sizes = [1, 1, 1, 4, 4, 5, 5, 6, 6, 7]
rows = []
i = 0
for firm, size in enumerate(sizes, start=1):
    for _ in range(size):
        i += 1
        x = (i * 7) % 23 + firm
        y = 20 + 3 * x + 5 * firm + noise(i) * 4
        treated = 1 if (i * 5) % 3 == 0 else 0
        arm = "c" if i == 17 else ("a" if i % 2 == 0 else "b")
        pair = 1 if i in (39, 40) else i + 1
        rows.append([i, tenths(y), tenths(x * 10), f"f{firm:02d}", arm, treated, pair])
write("singletons.csv", ["id", "y", "x", "firm", "arm", "treated", "pair"], rows)

# collinear.csv: thirty rows. `x3` is `x1 + x2` and `x4` is twice `x1`, exactly; `one` is the
# constant 1; `d_day`, `d_evening` and `d_night` are the indicators of `shift` and sum to one
# in every row; `z1` and `z2` are instruments, `z2` three times `z1`; `high` is a binary
# outcome that overlaps in `x1`.
rows = []
for i in range(1, 31):
    x1 = (i * 7) % 13 + 1
    x2 = (i * 5) % 11 + 2
    shift = ["day", "evening", "night"][i % 3]
    z1 = (i * 3) % 7 + x1
    y = 100 + 20 * x1 - 15 * x2 + [0, 30, -20][i % 3] + noise(i) * 6
    high = 1 if (x1 + noise(i)) > 6 else 0
    rows.append([
        i, tenths(y), x1, x2, x1 + x2, 2 * x1, 1, shift,
        1 if shift == "day" else 0, 1 if shift == "evening" else 0, 1 if shift == "night" else 0,
        z1, 3 * z1, high,
    ])
write(
    "collinear.csv",
    ["id", "y", "x1", "x2", "x3", "x4", "one", "shift", "d_day", "d_evening", "d_night", "z1", "z2", "high"],
    rows,
)

# extreme_weights.csv: thirty rows. `w_wide` runs over eighteen powers of ten; `w_one` puts all
# the weight on one row; `w_zero` is zero on a third of the rows; `w_tiny` and `w_huge` are
# equal weights at the two ends of the range; `w_count` is a whole number of copies, one row of
# a million; `w_negative` and `w_missing` are 1 but for one row each.
rows = []
for i in range(1, 31):
    x = (i * 7) % 13 + 1
    y = 50 + 4 * x + noise(i) * 3
    group = "m" if i % 2 == 0 else "n"
    passed = 1 if (x + noise(i)) > 5 else 0
    w_wide = "1e" + str((i * 7) % 19 - 9)
    w_one = 1 if i == 12 else 0
    w_zero = 0 if i % 3 == 0 else 2
    w_count = 1000000 if i == 5 else (i % 4) + 1
    w_negative = -1 if i == 9 else 1
    w_missing = "" if i == 21 else 1
    rows.append([i, tenths(y), x, group, passed, w_wide, w_one, w_zero, "1e-300", "1e300", w_count, w_negative, w_missing])
write(
    "extreme_weights.csv",
    ["id", "y", "x", "group", "passed", "w_wide", "w_one", "w_zero", "w_tiny", "w_huge", "w_count", "w_negative", "w_missing"],
    rows,
)

# empty_groups.csv: thirty rows. `site` has four sites: every `y` of site `d` is missing, so
# the group is empty once the missing values are left out, and site `c` has one value of `y`
# left; `ward` is missing on six rows, a group with no name; `kept` marks the rows of sites
# `a` and `b`, for a frame filtered to them in which `c` and `d` have no row at all.
rows = []
for i in range(1, 31):
    site = "abcd"[i % 4] if i <= 24 else "ab"[i % 2]
    x = (i * 5) % 11 + 1
    y = 30 + 2 * x + noise(i) * 2 + {"a": 0, "b": 12, "c": -6, "d": 0}[site]
    y_text = tenths(y)
    if site == "d" or (site == "c" and i != 6):
        y_text = ""
    ward = "" if i % 5 == 0 else ("north" if i % 2 == 0 else "south")
    passed = 1 if (x + noise(i)) > 5 else 0
    rows.append([i, y_text, x, site, ward, passed, 1 if site in "ab" else 0, (i % 3) + 1])
write("empty_groups.csv", ["id", "y", "x", "site", "ward", "passed", "kept", "w"], rows)
