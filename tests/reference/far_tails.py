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
  thousand million, at points up to eight standard deviations from the mean;
- the incomplete beta function to a parameter of a million million, by quadrature where the
  continued fraction of `special.py` would take too long, and at the points near the mean
  where the engine changes its method, with the density of the beta distribution at the
  same parameters (release 0.11.0, step 50);
- the F, binomial and negative binomial distributions themselves to a parameter of a million
  million, the distribution function, its complement and the density or probability, from
  each family's own parameters: the argument the beta function is given is formed here at
  full precision, where a double holds it to sixteen digits (release 0.11.0, step 50b);
- the inverse of the incomplete beta function deep in its upper tail, and the quantile of
  Student's t up to 10,000 degrees of freedom at probabilities between the tails and the
  centre (release 0.11.0, step 50c).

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

import decimal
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

# The incomplete beta function to a parameter of a million million (release 0.11.0, step 50),
# at the same steps from the mean.
LARGEST_PAIRS = [("1000000000000", "1000000000000"), ("10000000000", "1000000000000"),
                 ("1000000000000", "1000000"), ("1000", "1000000000000"),
                 ("1000000000000", "41"), ("3.3", "10000000000"),
                 ("1000000000000", "0.5"), ("0.5", "1000000000000"),
                 ("10000000000", "10000000000"), ("1000000000", "3000000000"),
                 # A million million million: there the fraction would need a thousand million
                 # terms near the mean, and only the expansion about the mean answers (release
                 # 0.11.0, step 68b).
                 ("1000000000000000000", "3000000000000000000")]
# The same function where its method changes: at deviations a - (a + b) x of x from the mean,
# in units of 1 / (a + b), around a quarter (where the fraction gives way to the mirrored one
# when the larger parameter is first) and around three parts in a hundred of the smaller
# parameter (where the expansion about the mean gives way to the fraction, from a smaller
# parameter of 100).
NEAR_PAIRS = [("300", "0.2"), ("0.2", "300"), ("100000", "0.05"), ("1000", "1"), ("101", "99"),
              ("99", "3000"), ("100", "3000"), ("3000", "100"), ("10000", "1000000"),
              ("1000000", "10000"), ("2000000", "2000000")]
NEAR_DEVIATIONS = ["-1", "-0.26", "-0.24", "-0.1", "0", "0.1", "0.24", "0.26", "1"]
NEAR_PARTS = ["-0.45", "-0.2", "-0.031", "-0.029", "0.029", "0.031", "0.2", "0.45"]
# A minute second parameter just below the mean, where the lower tail is itself minute and
# only the fraction with the larger parameter first gives it directly (the mirrored one gives
# its complement): each pair with its own deviations, all of a quarter or more.
DIRECT_POINTS = [("100000", "0.000001", ["0.26", "0.5", "0.9"]),
                 ("1000000000000", "0.001", ["0.3", "0.7"]),
                 ("0.000001", "5000", ["-0.26", "-0.8"])]
# Beside the mean at a million million million, a few doubles from it and a few hundredths of a
# standard deviation: the fraction would need a thousand million terms there, and only the
# expansion about the mean answers (release 0.11.0, step 68b). One double at a quarter is 222
# of these deviations.
BESIDE_THE_MEAN = [("1000000000000000000", "3000000000000000000",
                    ["-40000000", "-888", "222", "4000000"])]


# The inverse deep in an upper tail: the x with 1 - I_x(a, b) = p. And Student's t between the
# tails and the centre, where the quantile is small beside the square root of the degrees of
# freedom and comes from 1 - x = t^2 / (df + t^2).
UPPER_PAIRS = [("500", "500"), ("50", "500"), ("0.5", "5000"), ("3", "1000000"),
               ("2", "50000000"), ("50", "1000000"), ("0.5", "1000000"), ("500", "0.5"),
               # A second parameter so large that the root is below 1e-11, where one minus the
               # root of the mirrored tail, taken in doubles, holds few of its digits or none
               # (release 0.11.0, step 68b). Here the difference is taken at 70 digits.
               ("2", "50000000000000"), ("2", "50000000000000000"),
               ("0.5", "1000000000000000"), ("30", "1000000000000000000"),
               ("1", "100000000000000000")]
MIDDLE_DF = ["1", "2.5", "5", "30", "300", "1000", "3000", "5000", "9999", "10000"]
MIDDLE_P = ["0.05", "0.1", "0.15", "0.2", "0.3", "0.35", "0.45", "0.49", "0.8", "0.9"]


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


def beta_inverse_upper(a, b, p):
    """The x with 1 - I_x(a, b) = p, as one minus the root of the mirrored lower tail, which
    is the one special.py finds deep in a tail. The root is checked against the tail it was
    found from."""
    y = special.incomplete_beta_inverse(b, a, p, False)
    if y < Decimal("2e-320"):
        # The mirrored root lies below every double: x is one to every digit.
        leading = ((p.ln() + b.ln() + special.lbeta(a, b)) / b).exp()
        assert leading < Decimal("1e-330"), (a, b, p, leading)
        return "1.0"
    x = 1 - y
    if y > Decimal("1e-60"):
        assert abs(special.incomplete_beta(a, b, x)[1] / p - 1) < Decimal("1e-20"), (a, b, p)
    return special.to_double(x)


# ----- the incomplete beta function by quadrature, where its fraction would take too long -----
#
# With t = x e^(-w), the integral of t^(a-1) (1-t)^(b-1) from 0 to x is
# x^a y^(b-1) times the integral over w from 0 of exp(-a w + (b-1) ln(1 + (x/y)(1 - e^(-w)))),
# y = 1 - x: an integrand that is smooth, falls steadily when x is at or below the mean
# a / (a + b), and is integrated by the tanh-sinh rule in 130 digits at two step sizes, 1/64 and 1/128. The two
# must agree to 40 digits (they do to more), and at a pair where the continued fraction of
# special.py is also practicable, the two methods agree to 60 (checked in `main`).

WORK = 130


def _tanh_sinh_nodes(h):
    """The nodes of the tanh-sinh rule with step h: (index, distance from an end as a part
    of the interval, weight), until the weight is below the working precision."""
    half_pi = special.PI / 2
    limit = Decimal(10) ** -(WORK - 10)
    out = []
    k = 0
    while True:
        e = (h * k).exp()
        sinh = (e - 1 / e) / 2
        cosh = (e + 1 / e) / 2
        e2u = (2 * half_pi * sinh).exp()
        weight = half_pi * cosh * 2 * e2u / ((1 + e2u) ** 2)
        if weight < limit:
            return out
        out.append((k, 1 / (1 + e2u), weight))
        k += 1


_NODES = {}


def _node_sum(f, width, h, odd_only):
    """The weighted sum of f over the nodes of the tanh-sinh rule with step h on [0, width]:
    all of them, or those of odd index alone (the ones the rule of step 2h does not have)."""
    if h not in _NODES:
        _NODES[h] = _tanh_sinh_nodes(h)
    total = Decimal(0)
    for k, part, weight in _NODES[h]:
        if k == 0:
            if not odd_only:
                total += weight * f(width / 2)
        elif k % 2 == 1 or not odd_only:
            total += weight * (f(width - width * part) + f(width * part))
    return total


def _below_the_mean(a, b, x, y):
    """I_x(a, b) for x at or below the mean, and the agreement of the two step sizes."""
    ratio = x / y

    def exponent(w):
        return -a * w + (b - 1) * (1 + ratio * (1 - (-w).exp())).ln()

    # The integrand is below the working precision beyond `width`.
    floor = -Decimal(WORK - 15) * Decimal(10).ln()
    width = 1 / (a + b)
    while exponent(width) > floor:
        width *= 2
    lo, hi = width / 2, width
    for _ in range(40):
        mid = (lo + hi) / 2
        if exponent(mid) > floor:
            lo = mid
        else:
            hi = mid

    def integrand(w):
        return exponent(w).exp()

    # The rule at step 1/64, then at 1/128 from the same values and the new nodes between.
    step = Decimal(1) / 64
    at_coarse = _node_sum(integrand, hi, step, False)
    between = _node_sum(integrand, hi, step / 2, True)
    coarse = at_coarse * step * hi
    fine = (at_coarse + between) * (step / 2) * hi
    factor = (a * x.ln() + (b - 1) * y.ln() - special.lbeta(a, b)).exp()
    return factor * fine, abs(coarse / fine - 1)


def beta_by_quadrature(a, b, x):
    """(I_x(a, b), its complement), the smaller side computed directly."""
    with decimal.localcontext() as context:
        context.prec = WORK
        y = 1 - x
        if x * (a + b) <= a:
            lower, agreement = _below_the_mean(a, b, x, y)
            upper = 1 - lower
        else:
            upper, agreement = _below_the_mean(b, a, y, x)
            lower = 1 - upper
        assert agreement < Decimal("1e-40"), (a, b, x, agreement)
    return +lower, +upper


def beta_tails(a, b, x):
    """The incomplete beta function by the fraction of special.py where that is practicable
    (it needs about the square root of the larger parameter in terms when both are large),
    and by quadrature beyond."""
    if max(a, b) <= Decimal("1e8") or min(a, b) <= 1:
        return special.incomplete_beta(a, b, x)
    return beta_by_quadrature(a, b, x)


# The families that read the incomplete beta function, at large parameters: F by its degrees
# of freedom, the binomial by its trials and probability, the negative binomial by its size
# with a probability or with a mean (where the size is far above the mean, the probability is
# one to sixteen digits and only the mean says what the distribution is).
LARGE_F = [("5", "2000000000000"), ("2000000000000", "5"), ("2000000000000", "2000000000000"),
           ("10000000", "3000000000"), ("1", "2000000000000"), ("2000000", "2000000"),
           ("400", "1000000000000"), ("3000000000", "7")]
LARGE_BINOMIAL = [("1000000000000", "0.5"), ("1000000000000", "0.3"),
                  ("1000000000000", "1e-09"), ("1000000000000", "0.999"),
                  ("1000000000", "0.01"), ("1000000", "0.25"), ("1000000000000000", "0.001"),
                  # Few trials and a minute probability: the upper tail is about n p, which a
                  # function given a rounded 1 - p holds to few digits.
                  ("5", "1e-10"), ("1000", "1e-13")]
LARGE_NEGBINOMIAL = [("1000000000000", "0.3"), ("1000000000000", "0.999999"), ("5", "1e-11"),
                     ("0.5", "1e-09"), ("1000000", "1e-06")]
LARGE_NEGBINOMIAL_MEAN = [("1000000", "3000000000000"), ("1000000000000", "1"),
                          ("1000000000000", "1000000000000"), ("1000000000000000000", "5"),
                          ("2.5", "40000000000")]


def whole_steps(mean, sd, last):
    """The whole numbers nearest the mean and each step of standard deviations from it, from
    nought to `last` (or without end), each once and in order."""
    found = []
    for z in STEPS:
        # The sum with nought turns the minus nought that a small negative number rounds to
        # into nought.
        k = (mean + Decimal(z) * sd).to_integral_value() + 0
        if k < 0 or (last is not None and k > last) or k in found:
            continue
        found.append(k)
    return sorted(found)


def f_set(df1_text, df2_text):
    """F at exp(z s) for each step z, s the standard deviation of ln F at large degrees of
    freedom: I_w(df1/2, df2/2) at w = df1 x / (df1 x + df2), and the density."""
    d1, d2 = exact(df1_text), exact(df2_text)
    spread = (2 / d1 + 2 / d2).sqrt()
    xs, lower, upper, pdf = [], [], [], []
    for z in STEPS:
        written, x = to_argument((Decimal(z) * spread).exp())
        total = d1 * x + d2
        w = d1 * x / total
        low, up = beta_tails(d1 / 2, d2 / 2, w)
        xs.append(written)
        lower.append(special.to_double(low))
        upper.append(special.to_double(up))
        pdf.append(special.to_double(
            special.beta_density(d1 / 2, d2 / 2, w) * d1 * d2 / (total * total)))
    return {"family": "f", "params": {"df1": df1_text, "df2": df2_text},
            "x": xs, "lower": lower, "upper": upper, "pdf": pdf}


def binomial_set(n_text, p_text):
    """P(X <= k) = I_(1-p)(n - k, k + 1), and C(n, k) p^k (1 - p)^(n - k) as the beta density
    of (k + 1, n - k + 1) at p over n + 1."""
    n, p = exact(n_text), exact(p_text)
    xs, lower, upper, pdf = [], [], [], []
    for k in whole_steps(n * p, (n * p * (1 - p)).sqrt(), n - 1):
        low, up = beta_tails(n - k, k + 1, 1 - p)
        xs.append(to_argument(k)[0])
        lower.append(special.to_double(low))
        upper.append(special.to_double(up))
        pdf.append(special.to_double(special.beta_density(k + 1, n - k + 1, p) / (n + 1)))
    return {"family": "binomial", "params": {"n": n_text, "p": p_text},
            "x": xs, "lower": lower, "upper": upper, "pdf": pdf}


def negbinomial_set(size_text, p_text, mean_text):
    """P(X <= k) = I_p(size, k + 1), and the probability of k as p times the beta density of
    (size, k + 1) at p over size + k. Given the mean, p = size / (size + mean) is formed here
    at full precision."""
    size = exact(size_text)
    if mean_text is None:
        p = exact(p_text)
        mean = size * (1 - p) / p
        params = {"size": size_text, "p": p_text}
    else:
        mean = exact(mean_text)
        p = size / (size + mean)
        params = {"size": size_text, "mu": mean_text}
    xs, lower, upper, pdf = [], [], [], []
    for k in whole_steps(mean, (mean / p).sqrt(), None):
        written, k = to_argument(k)
        low, up = beta_tails(size, k + 1, p)
        xs.append(written)
        lower.append(special.to_double(low))
        upper.append(special.to_double(up))
        pdf.append(special.to_double(p * special.beta_density(size, k + 1, p) / (size + k)))
    return {"family": "negbinomial", "params": params,
            "x": xs, "lower": lower, "upper": upper, "pdf": pdf}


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
    out["incomplete_beta_largest"] = []
    # The two methods at a pair where both are practicable.
    check_a, check_b = exact("300000"), exact("700000")
    _, check_x = to_argument(Decimal("0.3004"))
    by_fraction = special.incomplete_beta(check_a, check_b, check_x)
    by_quadrature = beta_by_quadrature(check_a, check_b, check_x)
    for one, other in zip(by_fraction, by_quadrature):
        assert abs(one / other - 1) < Decimal("1e-60"), (one, other)
    for a_text, b_text in LARGEST_PAIRS:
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
            low, up = beta_tails(a, b, x)
            xs.append(written)
            lower.append(special.to_double(low))
            upper.append(special.to_double(up))
        out["incomplete_beta_largest"].append(
            {"a": a_text, "b": b_text, "x": xs, "lower": lower, "upper": upper})
    out["incomplete_beta_near_the_mean"] = []
    near = ([(a_text, b_text, None) for a_text, b_text in NEAR_PAIRS] + DIRECT_POINTS
            + BESIDE_THE_MEAN)
    for a_text, b_text, own in near:
        a, b = exact(a_text), exact(b_text)
        smaller = min(a, b)
        if own is None:
            deviations = ([Decimal(d) for d in NEAR_DEVIATIONS]
                          + [Decimal(p) * smaller for p in NEAR_PARTS])
        else:
            deviations = [Decimal(d) for d in own]
        xs, lower, upper = [], [], []
        for deviation in sorted(deviations):
            point = (a - deviation) / (a + b)
            if not 0 < point < 1:
                continue
            written, x = to_argument(point)
            if not 0 < x < 1 or written in xs:
                continue
            low, up = beta_tails(a, b, x)
            xs.append(written)
            lower.append(special.to_double(low))
            upper.append(special.to_double(up))
        out["incomplete_beta_near_the_mean"].append(
            {"a": a_text, "b": b_text, "x": xs, "lower": lower, "upper": upper})
    # The density at the same pairs and steps: x^(a-1) (1-x)^(b-1) / B(a, b).
    out["beta_density_large"] = []
    for a_text, b_text in LARGE_PAIRS + LARGEST_PAIRS:
        a, b = exact(a_text), exact(b_text)
        mean = a / (a + b)
        sd = (a * b / ((a + b) ** 2 * (a + b + 1))).sqrt()
        xs, density = [], []
        for z in STEPS:
            point = mean + Decimal(z) * sd
            if not 0 < point < 1:
                continue
            written, x = to_argument(point)
            if not 0 < x < 1:
                continue
            xs.append(written)
            density.append(special.to_double(special.beta_density(a, b, x)))
        out["beta_density_large"].append({"a": a_text, "b": b_text, "x": xs, "density": density})
    out["incomplete_beta_inverse_upper"] = []
    for a, b in UPPER_PAIRS:
        out["incomplete_beta_inverse_upper"].append({
            "a": a,
            "b": b,
            "p": DEEP_P,
            "x": [beta_inverse_upper(exact(a), exact(b), exact(p)) for p in DEEP_P],
        })
    out["t_quantile_middle"] = []
    for df in MIDDLE_DF:
        out["t_quantile_middle"].append({
            "df": df,
            "p": MIDDLE_P,
            "quantile": [special.to_double(t_quantile(exact(df), exact(p))) for p in MIDDLE_P],
        })
    out["families_large"] = (
        [f_set(df1, df2) for df1, df2 in LARGE_F]
        + [binomial_set(n, p) for n, p in LARGE_BINOMIAL]
        + [negbinomial_set(size, p, None) for size, p in LARGE_NEGBINOMIAL]
        + [negbinomial_set(size, None, mean) for size, mean in LARGE_NEGBINOMIAL_MEAN])
    path = os.path.join(here, "far_tails.json")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    print("wrote", path)


if __name__ == "__main__":
    main()
