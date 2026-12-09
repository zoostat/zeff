"""Statistics that owe nothing to the unit of their data, on data at the ends of the number
scale (release 0.10.0, step 48a; open decision #324): Pearson's correlation, the covariance,
the skewness and the kurtosis of the columns of `tests/datasets/magnitudes.csv`, whose `tiny`
holds values near 1e-301, and of its `wide` multiplied by powers of two that carry its cubes
and its fourth powers past the largest number. Run with
`python3 -I tests/reference/small_scale.py`; it writes `tests/reference/small_scale.json`.

Every sum is taken in exact rational arithmetic on the binary values of the file (Python's
`fractions`), and the one square root in 60 digits (`decimal`), so each figure is the
correctly rounded true value. Nothing here is computed by R: R's reader turns a text such as
`5.963705374957432e-301` into a number wrong in its eighth digit (found on 5 December 2026,
open decision #324), so values of this size are never passed to R through a file.

The correlation of two columns is the same whatever power of two either is multiplied by, and
so are the skewness and the kurtosis of one: that is what the engine is held to.
"""

import csv
import json
import os
import platform
from decimal import Decimal, getcontext
from fractions import Fraction

getcontext().prec = 60
here = os.path.dirname(os.path.abspath(__file__))
root = os.path.dirname(os.path.dirname(here))


def decimal(q):
    return Decimal(q.numerator) / Decimal(q.denominator)


def written(d):
    """A value in 60 digits as the nearest double, written with 17 significant digits."""
    return "%.17g" % float(d)


def mean(xs):
    return sum(xs, Fraction(0)) / len(xs)


def moments(xs):
    m = mean(xs)
    n = len(xs)
    return [sum(((x - m) ** k for x in xs), Fraction(0)) / n for k in (2, 3, 4)]


def pearson(xs, ys):
    mx, my = mean(xs), mean(ys)
    sxy = sum(((x - mx) * (y - my) for x, y in zip(xs, ys)), Fraction(0))
    sxx = sum(((x - mx) ** 2 for x in xs), Fraction(0))
    syy = sum(((y - my) ** 2 for y in ys), Fraction(0))
    return decimal(sxy) / (decimal(sxx) * decimal(syy)).sqrt()


def covariance(xs, ys):
    mx, my = mean(xs), mean(ys)
    return decimal(sum(((x - mx) * (y - my) for x, y in zip(xs, ys)), Fraction(0)) / (len(xs) - 1))


def shape(xs):
    n = len(xs)
    m2, m3, m4 = (decimal(m) for m in moments(xs))
    g1 = m3 / (m2 * m2.sqrt())
    g2 = m4 / (m2 * m2) - 3
    return {
        "skewness": written(g1 * (Decimal(n) * (n - 1)).sqrt() / (n - 2)),
        "skewness_unadjusted": written(g1),
        "kurtosis": written(((n + 1) * g2 + 6) * (n - 1) / ((n - 2) * (n - 3))),
        "kurtosis_unadjusted": written(g2),
    }


with open(os.path.join(root, "tests", "datasets", "magnitudes.csv"), encoding="utf-8") as f:
    rows = list(csv.DictReader(f))
columns = {name: [Fraction(float(row[name])) for row in rows] for name in ("offset", "wide", "tiny")}
# `wide` carried up the scale: by 2^300 its fourth powers pass the largest number, by 2^360 its
# cubes do as well. The engine makes the same columns by the same exact multiplications.
columns["wide_up"] = [x * 2**300 for x in columns["wide"]]
columns["wide_far"] = [x * 2**360 for x in columns["wide"]]

out = {
    "reference": {
        "software": "Python fractions and decimal (standard library): exact sums, one square root in 60 digits",
        "python": platform.python_version(),
    },
    "rows": len(rows),
    "correlation": {},
    "covariance": {},
    "shape": {},
}
for a, b in (("offset", "wide"), ("offset", "tiny"), ("wide", "tiny"), ("tiny", "wide_up")):
    out["correlation"][f"{a} and {b}"] = written(pearson(columns[a], columns[b]))
for a, b in (("offset", "wide"), ("offset", "tiny"), ("wide", "tiny")):
    out["covariance"][f"{a} and {b}"] = written(covariance(columns[a], columns[b]))
for name in ("wide", "tiny", "wide_up", "wide_far"):
    out["shape"][name] = shape(columns[name])

with open(os.path.join(here, "small_scale.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, indent=1, ensure_ascii=False)
    f.write("\n")
print(f"Python {platform.python_version()}: wrote small_scale.json")
