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

The standard deviation, plain and weighted, of `tiny` and of `offset` multiplied by 2^600
(release 0.11.0, step 52a; open decision #362): the variance of the first is near 1e-602 and of
the second near 1e360, neither of which a double holds, and the standard deviation of each is
an ordinary number. The weights are 2 where `offset` is above 1000000000.5 and 1 elsewhere, as
frequency weights (a row counted so many times, the divisor their sum less one) and as analytic
weights (scaled to sum to the number of rows, the divisor the rows less one, as Stata's
`summarize [aweight]`).

Robust and clustered standard errors of a least-squares fit (the same step): the outcome
`offset` less 1000000000 on `wide` / 1e7 plus that outcome and on the indicator of `offset`
above 1000000000.5, each variable the double the engine forms, the fit and its sandwiches in
exact arithmetic. HC1 is the sandwich times N / (N - k), HC2 and HC3 divide a row's squared
residual by one less its leverage and by that squared, and the clustered one sums the scores
within the ten clusters of the outcome's first decimal and is multiplied by G / (G - 1) times
(N - 1) / (N - k). The engine is held to these with the variables as they are and with each
multiplied by powers of ten to either end of the scale, where the t of an estimate does not
change.
"""

import csv
import json
import math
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


def deviation(xs, ws=None, frequency=False):
    """The standard deviation in 60 digits: plain, or weighted by `ws`."""
    n = len(xs)
    if ws is None:
        m = mean(xs)
        return decimal(sum(((x - m) ** 2 for x in xs), Fraction(0)) / (n - 1)).sqrt()
    total = sum(ws, Fraction(0))
    m = sum((w * x for w, x in zip(ws, xs)), Fraction(0)) / total
    squares = sum((w * (x - m) ** 2 for w, x in zip(ws, xs)), Fraction(0))
    if frequency:
        return decimal(squares / (total - 1)).sqrt()
    return decimal(squares * n / total / (n - 1)).sqrt()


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
# `offset` carried up by 2^600: its deviations, near 1e180, have squares past the largest number.
columns["offset_far"] = [x * 2**600 for x in columns["offset"]]
weights = [Fraction(2) if x > Fraction("1000000000.5") else Fraction(1) for x in columns["offset"]]

def inverse(a):
    """The inverse of a square matrix of fractions, by elimination."""
    n = len(a)
    m = [list(row) + [Fraction(int(i == j)) for j in range(n)] for i, row in enumerate(a)]
    for c in range(n):
        pivot = next(r for r in range(c, n) if m[r][c] != 0)
        m[c], m[pivot] = m[pivot], m[c]
        m[c] = [v / m[c][c] for v in m[c]]
        for r in range(n):
            if r != c:
                m[r] = [v - m[r][c] * w for v, w in zip(m[r], m[c])]
    return [row[n:] for row in m]


def product(a, b):
    return [[sum((a[i][l] * b[l][j] for l in range(len(b))), Fraction(0)) for j in range(len(b[0]))] for i in range(len(a))]


def robust(y, regressors, clusters):
    """The standard errors and the t of each regressor of a least-squares fit with an
    intercept, under HC1, HC2, HC3 and clustered standard errors, in exact arithmetic."""
    n = len(y)
    x = [[Fraction(1)] + [column[r] for column in regressors.values()] for r in range(n)]
    k = len(x[0])
    cross = [[sum((row[i] * row[j] for row in x), Fraction(0)) for j in range(k)] for i in range(k)]
    bread = inverse(cross)
    moments_ = [[sum((row[i] * v for row, v in zip(x, y)), Fraction(0))] for i in range(k)]
    estimates = [row[0] for row in product(bread, moments_)]
    residuals = [v - sum((b * c for b, c in zip(estimates, row)), Fraction(0)) for row, v in zip(x, y)]
    leverage = [sum((row[i] * bread[i][j] * row[j] for i in range(k) for j in range(k)), Fraction(0)) for row in x]

    def sandwich(meat, factor):
        return [[factor * v for v in row] for row in product(product(bread, meat), bread)]

    def meat_of(weights):
        return [[sum((w * row[i] * row[j] for w, row in zip(weights, x)), Fraction(0)) for j in range(k)] for i in range(k)]

    groups = sorted(set(clusters))
    sums = {g: [Fraction(0)] * k for g in groups}
    for row, e, g in zip(x, residuals, clusters):
        sums[g] = [s + c * e for s, c in zip(sums[g], row)]
    clustered = [[sum((sums[g][i] * sums[g][j] for g in groups), Fraction(0)) for j in range(k)] for i in range(k)]
    count = Fraction(len(groups))
    variances = {
        "hc1": sandwich(meat_of([e * e for e in residuals]), Fraction(n, n - k)),
        "hc2": sandwich(meat_of([e * e / (1 - h) for e, h in zip(residuals, leverage)]), Fraction(1)),
        "hc3": sandwich(meat_of([e * e / (1 - h) ** 2 for e, h in zip(residuals, leverage)]), Fraction(1)),
        "cluster": sandwich(clustered, count / (count - 1) * Fraction(n - 1, n - k)),
    }
    figures = {}
    for kind, v in variances.items():
        figures[kind] = {}
        for at, name in enumerate(regressors, start=1):
            error = decimal(v[at][at]).sqrt()
            figures[kind][name] = {
                "std_error": written(error),
                "t": written(decimal(estimates[at]) / error),
            }
    return figures


# The variables of the fit as the engine forms them, each a double: the subtraction is exact,
# the division, the sum and the product by ten are rounded once.
outcome = [float(row["offset"]) - 1000000000.0 for row in rows]
slope = [float(row["wide"]) / 1e7 + u for row, u in zip(rows, outcome)]
above = [1.0 if float(row["offset"]) > 1000000000.5 else 0.0 for row in rows]
tenths = [math.floor(u * 10.0) for u in outcome]

out = {
    "reference": {
        "software": "Python fractions and decimal (standard library): exact sums, one square root in 60 digits",
        "python": platform.python_version(),
    },
    "rows": len(rows),
    "correlation": {},
    "covariance": {},
    "shape": {},
    "deviation": {},
    "robust": robust(
        [Fraction(v) for v in outcome],
        {"z": [Fraction(v) for v in slope], "h": [Fraction(v) for v in above]},
        tenths,
    ),
    "clusters": len(set(tenths)),
}
for a, b in (("offset", "wide"), ("offset", "tiny"), ("wide", "tiny"), ("tiny", "wide_up")):
    out["correlation"][f"{a} and {b}"] = written(pearson(columns[a], columns[b]))
for a, b in (("offset", "wide"), ("offset", "tiny"), ("wide", "tiny")):
    out["covariance"][f"{a} and {b}"] = written(covariance(columns[a], columns[b]))
for name in ("wide", "tiny", "wide_up", "wide_far"):
    out["shape"][name] = shape(columns[name])

for name in ("tiny", "offset_far", "wide"):
    out["deviation"][name] = {
        "plain": written(deviation(columns[name])),
        "frequency": written(deviation(columns[name], weights, frequency=True)),
        "analytic": written(deviation(columns[name], weights)),
    }

with open(os.path.join(here, "small_scale.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, indent=1, ensure_ascii=False)
    f.write("\n")
print(f"Python {platform.python_version()}: wrote small_scale.json")
