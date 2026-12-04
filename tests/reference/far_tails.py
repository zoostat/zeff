"""Reference values in the far tails of the distributions (release 0.10.0, step 46a2).

Four sets, each computed with Python's `decimal` module at 70 significant digits by the
routines of `special.py` beside this file, and rounded once to the nearest double:

- the inverses of the regularised incomplete gamma and beta functions at lower-tail
  probabilities from 1e-30 down to 1e-300, at first parameters from 1/2 to 500,000, where
  `special.json` stops at 1e-10;
- the points of `r/distributions.json` at which R's own figure is not accurate to twelve
  digits, so that it cannot say whether the engine's is right;
- Student's t from 100 to 1e20 degrees of freedom, where R's file has no set between 30
  and a million;
- the incomplete gamma and beta functions themselves at a parameter from 100,000 to a
  thousand million, at points up to eight standard deviations from the mean.

The second set, in more words:

`tests/reference/r/distributions.json` holds R's figures for every family at fifteen digits,
and the engine agrees with all but a few of them within the 1e-12 of its class. The few are
points where R itself is not accurate to twelve digits: Student's t with a million degrees of
freedom, where R's `pt` switches to a normal approximation above 400,000; quantiles of t and
of F deep in a tail, which R's `qt` and `qbeta` find by a search that stops early or gives
up at nought; and a
density so small that it is no longer a normal double. A figure of R's that is itself
approximate cannot say whether the engine's is right.

This script computes those points independently, with Python's `decimal` module at 70
significant digits and the routines of `special.py` beside it (the regularised incomplete
beta and gamma functions and their inverses), each value rounded once to the nearest double,
and writes `tests/reference/far_tails.json`. The test `every_family.rs` of the package
`dist` holds the engine to these values at those points and to R's everywhere else, and
`reference_far_tails.rs` of the kernel `zeff-numeric` holds the two inverses to the first set.

Run with `python3 -I tests/reference/far_tails.py`; continuous integration re-runs it and
fails if anything committed differs.
"""

import importlib.util
import json
import os
import platform
from decimal import Decimal

here = os.path.dirname(os.path.abspath(__file__))

# The routines of special.py, loaded by path: `-I` keeps this folder off the module path.
_spec = importlib.util.spec_from_file_location("special", os.path.join(here, "special.py"))
special = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(special)

HALF = Decimal("0.5")


def t_lower(df, x):
    """P(T <= x) for x < 0: half the incomplete beta at df / (df + x^2)."""
    z = df / (df + x * x)
    return special.incomplete_beta(df / 2, HALF, z)[0] / 2


def t_quantile(df, p):
    """The x with P(T <= x) = p. The smaller tail is solved for, and the sign follows."""
    tail = p if p < HALF else 1 - p
    z = special.incomplete_beta_inverse(df / 2, HALF, 2 * tail, False)
    x = (df * (1 - z) / z).sqrt()
    # The root is checked against the tail it was found from, to twenty digits where a double
    # has sixteen: a search that stopped short must not pass for a reference.
    assert abs(t_lower(df, -x) / tail - 1) < Decimal("1e-20"), (df, p)
    return -x if p < HALF else x


def f_quantile(df1, df2, p):
    """The x with P(F <= x) = p: the inverse incomplete beta w gives df2 w / (df1 (1 - w))."""
    w = special.incomplete_beta_inverse(df1 / 2, df2 / 2, p, False)
    return df2 * w / (df1 * (1 - w))


def gamma_density(shape, rate, x):
    return rate * special.gamma_density(shape, rate * x)


# Each point: the family, its parameters, the quantity and where it is taken, all as R's file
# writes them, so that the test finds the point by the same words.
POINTS = [
    ("t", {"df": "3"}, "quantile", "9.9999999999999936e-301"),
    ("t", {"df": "1000000"}, "lower", "-5"),
    ("t", {"df": "1000000"}, "lower", "-2"),
    ("t", {"df": "1000000"}, "upper", "1.96"),
    ("t", {"df": "1000000"}, "upper", "2.5"),
    ("t", {"df": "1000000"}, "upper", "3"),
    ("t", {"df": "1000000"}, "upper", "5"),
    ("t", {"df": "1000000"}, "upper", "10"),
    ("t", {"df": "1000000"}, "quantile", "9.9999999999999936e-301"),
    ("t", {"df": "1000000"}, "quantile", "9.9999999999999995e-21"),
    ("t", {"df": "1000000"}, "quantile", "1e-10"),
    ("t", {"df": "1000000"}, "quantile", "9.9999999999999995e-07"),
    ("t", {"df": "1000000"}, "quantile", "0.001"),
    ("t", {"df": "1000000"}, "quantile", "0.999"),
    ("t", {"df": "1000000"}, "quantile", "0.99999899999999997"),
    ("t", {"df": "1000000"}, "quantile", "0.99999999989999999"),
    ("f", {"df1": "3", "df2": "20"}, "quantile", "9.9999999999999936e-301"),
    ("f", {"df1": "3", "df2": "20"}, "quantile", "9.9999999999999995e-21"),
    ("f", {"df1": "3", "df2": "20"}, "quantile", "1e-10"),
    ("f", {"df1": "3", "df2": "20"}, "quantile", "9.9999999999999995e-07"),
    ("f", {"df1": "1", "df2": "1"}, "quantile", "9.9999999999999995e-21"),
    ("f", {"df1": "1", "df2": "1"}, "quantile", "1e-10"),
    ("f", {"df1": "1", "df2": "1"}, "quantile", "9.9999999999999995e-07"),
    ("f", {"df1": "1", "df2": "1"}, "quantile", "0.001"),
    ("f", {"df1": "100", "df2": "1000"}, "quantile", "9.9999999999999936e-301"),
    ("gamma", {"shape": "100", "rate": "0.10000000000000001"}, "pdf", "0.25"),
]


# Student's t at many degrees of freedom: the lower tail and the quantile over a grid, from
# 100 to 1e20. R's file has no set between 30 and a million. (At 1e20 the difference of
# df / (df + x^2) from one is 1e-17 of it at the least, which 70 digits hold with room.)
LARGE_DF = ["100", "1000", "3000", "10000", "30000", "100000", "400000", "400001", "1000000",
            "10000000", "100000000", "10000000000", "1000000000000", "10000000000000000",
            "100000000000000000000"]
LARGE_X = ["-40", "-30", "-20", "-10", "-7", "-5", "-3", "-2", "-1", "-0.5", "-0.1", "-0.001"]
LARGE_P = ["1e-300", "1e-100", "1e-20", "1e-10", "1e-06", "0.001", "0.025", "0.25", "0.4"]


# The inverses deep in a lower tail: the x with P(a, x) = p, and the x with I_x(a, b) = p.
DEEP_P = ["1e-30", "1e-50", "1e-100", "1e-150", "1e-200", "1e-250", "1e-300"]
GAMMA_SHAPES = ["0.5", "5", "50", "500", "5000", "500000"]
BETA_PAIRS = [("0.5", "0.5"), ("2", "3"), ("50", "500"), ("500", "500"), ("500", "0.5"),
              ("5000", "0.5"), ("50000", "0.5"), ("200000", "0.5")]


# The two incomplete functions at a large parameter, at points a given number of standard
# deviations from the mean: the gamma function at shape a and x = a + z sqrt(a), the beta
# function at (a, b) and x = mean + z sd. `special.json` stops at 100,000 for the gamma function
# and has two such pairs for the beta.
STEPS = ["-8", "-4", "-1", "0", "1", "4", "8"]
LARGE_SHAPES = ["100000", "1000000", "10000000", "100000000", "1000000000"]
LARGE_PAIRS = [("500000", "0.5"), ("0.5", "500000"), ("3", "1000000"), ("1000000", "3"),
               ("500000", "500000"), ("5000000", "5000000"), ("100000000", "100000000"),
               ("100000000", "2"), ("30000", "70000"), ("300000", "700000")]


def to_argument(x):
    """A point as the double the engine is given, and that double exactly."""
    y = float(x)
    return repr(y), Decimal(y)


def exact(text):
    """The double a text names, exactly, as a Decimal."""
    return Decimal(float(text))


def deep_root(root, leading):
    """A root of an inverse as a double. The search of special.py starts at 1e-320, below
    which nothing is a normal double; a root it leaves there lies below every double when
    the leading term of the tail, `leading`, puts it under 1e-330, and is then nought."""
    if root < Decimal("2e-320"):
        assert leading < Decimal("1e-330"), (root, leading)
        return "0.0"
    return special.to_double(root)


def gamma_inverse(a, p):
    # The lower tail begins as x^a / (a Gamma(a)).
    leading = ((p.ln() + a.ln() + special.lgamma(a)) / a).exp()
    return deep_root(special.incomplete_gamma_inverse(a, p, False), leading)


def beta_inverse(a, b, p):
    # The lower tail begins as x^a / (a B(a, b)).
    leading = ((p.ln() + a.ln() + special.lbeta(a, b)) / a).exp()
    return deep_root(special.incomplete_beta_inverse(a, b, p, False), leading)


def value(family, params, quantity, at):
    x = exact(at)
    p = {name: exact(text) for name, text in params.items()}
    if family == "t" and quantity == "lower":
        return t_lower(p["df"], x)
    if family == "t" and quantity == "upper":
        # The upper tail at x is the lower tail at -x.
        return t_lower(p["df"], -x)
    if family == "t" and quantity == "quantile":
        return t_quantile(p["df"], x)
    if family == "f" and quantity == "quantile":
        return f_quantile(p["df1"], p["df2"], x)
    if family == "gamma" and quantity == "pdf":
        return gamma_density(p["shape"], p["rate"], x)
    raise ValueError(f"{family} {quantity}")


def main():
    out = {
        "reference": {
            "software": f"Python {platform.python_version()}, decimal module at {special.PREC} digits",
            "note": "the far tails; every value computed exactly and rounded once to the nearest "
                    "double",
        },
        "points": [],
    }
    for family, params, quantity, at in POINTS:
        out["points"].append({
            "family": family,
            "params": params,
            "quantity": quantity,
            "at": at,
            "value": special.to_double(value(family, params, quantity, at)),
        })
    out["t_large_df"] = []
    for df in LARGE_DF:
        # The quantiles stop at 1e16: beyond it the root of the incomplete beta function lies
        # within 1e-17 of one, where the search of special.py no longer closes on it (the
        # check in `t_quantile` says so), and the quantile is the normal's to every digit.
        with_quantiles = exact(df) <= Decimal("1e16")
        out["t_large_df"].append({
            "df": df,
            "x": LARGE_X,
            "lower": [special.to_double(t_lower(exact(df), exact(x))) for x in LARGE_X],
            "p": LARGE_P if with_quantiles else [],
            "quantile": [special.to_double(t_quantile(exact(df), exact(p))) for p in LARGE_P]
                        if with_quantiles else [],
        })
    out["incomplete_gamma_inverse"] = []
    for a in GAMMA_SHAPES:
        out["incomplete_gamma_inverse"].append({
            "a": a,
            "p": DEEP_P,
            "x": [gamma_inverse(exact(a), exact(p)) for p in DEEP_P],
        })
    out["incomplete_beta_inverse"] = []
    for a, b in BETA_PAIRS:
        out["incomplete_beta_inverse"].append({
            "a": a,
            "b": b,
            "p": DEEP_P,
            "x": [beta_inverse(exact(a), exact(b), exact(p)) for p in DEEP_P],
        })
    out["incomplete_gamma_large"] = []
    for a_text in LARGE_SHAPES:
        a = exact(a_text)
        xs, lower, upper = [], [], []
        for z in STEPS:
            written, x = to_argument(a + Decimal(z) * a.sqrt())
            p, q = special.incomplete_gamma(a, x)
            xs.append(written)
            lower.append(special.to_double(p))
            upper.append(special.to_double(q))
        out["incomplete_gamma_large"].append({"a": a_text, "x": xs, "lower": lower, "upper": upper})
    out["incomplete_beta_large"] = []
    for a_text, b_text in LARGE_PAIRS:
        a, b = exact(a_text), exact(b_text)
        mean = a / (a + b)
        sd = (a * b / ((a + b) ** 2 * (a + b + 1))).sqrt()
        xs, lower, upper = [], [], []
        for z in STEPS:
            point = mean + Decimal(z) * sd
            if not 0 < point < 1:
                continue
            written, x = to_argument(point)
            if not 0 < x < 1:
                continue
            low, up = special.incomplete_beta(a, b, x)
            xs.append(written)
            lower.append(special.to_double(low))
            upper.append(special.to_double(up))
        out["incomplete_beta_large"].append(
            {"a": a_text, "b": b_text, "x": xs, "lower": lower, "upper": upper})
    path = os.path.join(here, "far_tails.json")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    print("wrote", path)


if __name__ == "__main__":
    main()
