//! The variance layer (Engine and Project Specification, section 8.3, point 2): one computation
//! of every kind of standard error from an estimator's scores and bread, for every model. The
//! rulings of release 0.4.0: `classical` is σ²(XᵀX)⁻¹; `robust` is HC1, N/(N − k) times the
//! sandwich of the scores; `hc2` and `hc3` scale each observation's score by its leverage, with
//! no further factor; a
//! cluster is a dependence structure, the scores summed within it (CR1), with Stata's
//! small-sample adjustment G/(G − 1) · (N − 1)/(N − k); the t table uses N − k degrees of
//! freedom, or G − 1 when clustered. Under frequency weights every row stands for its weight's
//! worth of observations, so N is the sum of the weights and each row's score sum carries its
//! weight once; analytic and sampling weights enter the scores as the weighted design carries
//! them.

use crate::design::Design;
use crate::estimator::{Estimator, Fitted};
use zeff_kernels::product::{matmul, transpose_matmul};
use zeff_kernels::{Matrix, sum};
use zeff_numeric::order::WeightKind;

/// The kinds of standard error (Language Reference, section 6, `se:` and `cluster:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Classical,
    Hc1,
    Hc2,
    Hc3,
    /// CR1 over the clusters given.
    Cluster,
}

/// The clusters of the rows used: each row's cluster, the number of clusters and how many hold
/// one observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clusters {
    pub of_row: Vec<usize>,
    pub count: usize,
    pub singletons: usize,
}

impl Clusters {
    /// The clusters from a group index over the rows used (an effect's, or one built over the
    /// cluster variable): renumbered in the order the groups first appear along the rows, which
    /// is the order [`Clusters::from_keys`] gives, so that the sums of the sandwich run in the
    /// same order whichever way the index was built.
    pub fn from_groups(group_of_row: &[usize], groups: usize) -> Clusters {
        let mut renumbered: Vec<usize> = vec![usize::MAX; groups];
        let mut sizes: Vec<usize> = Vec::new();
        let of_row: Vec<usize> = group_of_row
            .iter()
            .map(|&g| {
                if renumbered[g] == usize::MAX {
                    renumbered[g] = sizes.len();
                    sizes.push(0);
                }
                sizes[renumbered[g]] += 1;
                renumbered[g]
            })
            .collect();
        Clusters {
            of_row,
            count: sizes.len(),
            singletons: sizes.iter().filter(|s| **s == 1).count(),
        }
    }

    /// The clusters from a key per row used, in the order the keys first appear.
    pub fn from_keys(keys: &[String]) -> Clusters {
        let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let mut sizes: Vec<usize> = Vec::new();
        let of_row = keys
            .iter()
            .map(|key| {
                let next = sizes.len();
                let cluster = *index.entry(key.as_str()).or_insert(next);
                if cluster == sizes.len() {
                    sizes.push(0);
                }
                sizes[cluster] += 1;
                cluster
            })
            .collect();
        Clusters {
            of_row,
            count: sizes.len(),
            singletons: sizes.iter().filter(|s| **s == 1).count(),
        }
    }
}

/// Why no variance could be computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarianceError {
    /// Clustered errors need two clusters at least.
    OneCluster,
    /// HC2 and HC3 divide by one minus each observation's leverage, and this many observations
    /// have leverage one (each alone in a cell of the design), so the factor is infinite.
    LeverageOne(usize),
    /// The computed matrix differs from its transpose by more than rounding can explain: a wrong
    /// product, reported as an internal error.
    Asymmetric,
    /// The variance of the estimate at this place among the kept columns is not nought and is
    /// below the smallest normal number, so that it comes out as nought or keeps few of its
    /// digits: its standard error would print as 0 and its t as infinite (release 0.11.0, step
    /// 52a; open decision #362).
    Vanished(usize),
    /// The variance of the estimate at this place is above the largest number: its standard
    /// error would print as infinite, its t as 0 and its p-value as 1 (the same step).
    Overflowed(usize),
    /// The scores of the column at this place, the regressor times the residuals, are below the
    /// size at which a number keeps its digits (about 1.6e-291), so that no robust or clustered
    /// variance can be formed from them (the same step).
    ScoresVanished(usize),
}

/// The first estimate whose variance is lost to the arithmetic, if any. A variance is lost
/// when it is below the smallest normal number though the model it belongs to has residuals to
/// speak of (`residuals_count`, asked only then): they are more than the rounding of the
/// outcome, and not so small that their own squares are lost, which the fit refuses before it
/// comes here. An exact fit, whose residuals are nought or rounding, has variances that say
/// nothing whatever their size, and stands. Under a sandwich the sum of the sizes of the
/// entry's terms, `magnitudes`, must be as small too: an entry whose terms cancel is a nought
/// that is true, and one whose terms each fall below the smallest number is lost. The caller
/// leaves out of `residuals_count` an estimate every one of whose terms is nought exactly
/// ([`scored`]), such as the level of a category that holds one observation.
fn lost_square(
    v: &Matrix,
    magnitudes: Option<&Matrix>,
    residuals_count: &dyn Fn(usize) -> bool,
) -> Option<usize> {
    (0..v.rows()).find(|&i| {
        v.get(i, i) < f64::MIN_POSITIVE
            && magnitudes.is_none_or(|m| m.get(i, i) < f64::MIN_POSITIVE)
            && residuals_count(i)
    })
}

/// The symmetric matrix of [`symmetrised`], or the place of an estimate whose variance is lost
/// to the arithmetic at either end of its range. `divided` says that the variance was divided
/// by residual degrees of freedom that are positive: with none, a variance that is not finite
/// is the caller's to refuse for that reason.
fn finished(
    v: &Matrix,
    condition_number: f64,
    magnitudes: Option<&Matrix>,
    residuals_count: &dyn Fn(usize) -> bool,
    divided: bool,
) -> Result<Matrix, VarianceError> {
    // A variance above the largest number is infinite, or no number where terms of both signs
    // are, and the entries beside it may be as well, so it is looked for before the two
    // triangles are compared. The sandwich is formed in scaled units, so that nothing on the
    // way to a variance is larger than the variance.
    if divided
        && let Some(at) = (0..v.rows()).find(|&i| !v.get(i, i).is_finite() && residuals_count(i))
    {
        return Err(VarianceError::Overflowed(at));
    }
    let symmetric = symmetrised(v, condition_number, magnitudes)?;
    match lost_square(&symmetric, magnitudes, residuals_count) {
        Some(at) => Err(VarianceError::Vanished(at)),
        None => Ok(symmetric),
    }
}

/// The matrix made symmetric from its lower triangle, after a check that the two triangles agree
/// to within rounding. A sandwich B M B is symmetric in exact arithmetic, but its two triangles
/// are summed in different orders, and the cancellation in an ill-conditioned bread (a regressor
/// such as a calendar year, far from zero and barely varying) magnifies the difference, so the
/// check is relative to each entry's scale, √(Vᵢᵢ Vⱼⱼ), and to the condition number.
fn symmetrised(
    v: &Matrix,
    condition_number: f64,
    magnitudes: Option<&Matrix>,
) -> Result<Matrix, VarianceError> {
    let k = v.rows();
    let tolerance = (1e-6_f64).max(100.0 * f64::EPSILON * condition_number);
    // An entry that is rounding residue of an exact zero (a rank-one meat, where a column's
    // scores cancel) has no scale of its own: the matrix's largest variance lends it one, and so
    // does the sum of the sizes of the terms that made the entry (`magnitudes`, the product of
    // the absolute bread and meat), which bounds the rounding of a sum however much it cancels;
    // a perfect fit's sandwich is nothing but such cancellation (the formula fuzz target found
    // both cases).
    let largest = (0..k).fold(0.0_f64, |m, i| m.max(v.get(i, i)));
    for i in 0..k {
        for j in 0..i {
            let (a, b) = (v.get(i, j), v.get(j, i));
            let scale = (v.get(i, i) * v.get(j, j))
                .sqrt()
                .max(a.abs().max(b.abs()))
                .max(1e-8 * largest)
                .max(magnitudes.map_or(0.0, |m| m.get(i, j).max(m.get(j, i))));
            if !(a - b).abs().is_finite() || (a - b).abs() > tolerance * scale + f64::MIN_POSITIVE {
                return Err(VarianceError::Asymmetric);
            }
        }
    }
    // A variance that is an exact zero in arithmetic (a coefficient whose scores cancel) may be
    // a negative residue in floating point: within the same bound it is zero, so that a true
    // negative variance, an error of the order of the terms, stays an internal error.
    let diagonal = |i: usize| {
        let value = v.get(i, i);
        let bound = tolerance * (1e-8 * largest).max(magnitudes.map_or(0.0, |m| m.get(i, i)))
            + f64::MIN_POSITIVE;
        if value < 0.0 && -value <= bound {
            0.0
        } else {
            value
        }
    };
    Ok(Matrix::from_fn(k, k, |i, j| {
        if i == j {
            diagonal(i)
        } else if i > j {
            v.get(i, j)
        } else {
            v.get(j, i)
        }
    }))
}

/// The variance of the estimates under `kind`, and the degrees of freedom of the t table.
/// `absorbed` counts the parameters of the fixed effects projected out of the design (section
/// 7.2; the ruling of release 0.6.0 on degrees of freedom), which join the kept columns in
/// every N − k; zero without `fe:`.
pub fn variance(
    kind: Kind,
    estimator: &dyn Estimator,
    design: &Design,
    fitted: &Fitted,
    bread: &Matrix,
    clusters: Option<&Clusters>,
    absorbed: usize,
) -> Result<(Matrix, usize), VarianceError> {
    let k = fitted.kept.len();
    layered(
        kind,
        design,
        fitted,
        k,
        &|block| estimator.scores(fitted, block, block.start),
        bread,
        &|divisor| {
            let sigma2 = fitted.residual_sum_of_squares / divisor;
            Matrix::from_fn(k, k, |i, j| sigma2 * bread.get(i, j))
        },
        &|_| fitted.residuals_count(),
        clusters,
        absorbed,
    )
}

/// The joint variance of the estimates of several models on one design: the same columns, an
/// outcome each, as the first stages of a two-stage fit are (release 0.8.0, step 12c). `fits`
/// are the models' fits, each with the same kept columns, and `bread` is the bread they share.
/// The matrix is square of order kept columns × models, a model's estimates together and the
/// models in order; each block on its diagonal is what [`variance`] gives that model, and the
/// blocks off it are the covariances between two models' estimates under the same `kind`.
pub fn joint_variance(
    kind: Kind,
    estimator: &dyn Estimator,
    design: &Design,
    fits: &[&Fitted],
    bread: &Matrix,
    clusters: Option<&Clusters>,
    absorbed: usize,
) -> Result<Matrix, VarianceError> {
    let lead = fits[0];
    let k = lead.kept.len();
    let q = fits.len();
    // The bread of the models together: theirs, once per model.
    let together = Matrix::from_fn(k * q, k * q, |i, j| {
        if i / k == j / k {
            bread.get(i % k, j % k)
        } else {
            0.0
        }
    });
    layered(
        kind,
        design,
        lead,
        k,
        &|block| {
            let each: Vec<Matrix> = fits
                .iter()
                .map(|fit| estimator.scores(fit, block, block.start))
                .collect();
            Matrix::from_fn(block.x.rows(), k * q, |r, c| each[c / k].get(r, c % k))
        },
        &together,
        &|divisor| {
            // The covariance of two models' residuals times the bread; a model with itself by
            // its own residual sum of squares, as `variance` has it.
            let sigma = Matrix::from_fn(q, q, |a, b| {
                if a == b {
                    fits[a].residual_sum_of_squares / divisor
                } else {
                    zeff_kernels::dot(&fits[a].residuals, &fits[b].residuals) / divisor
                }
            });
            Matrix::from_fn(k * q, k * q, |i, j| {
                sigma.get(i / k, j / k) * bread.get(i % k, j % k)
            })
        },
        &|i| fits[i / k].residuals_count(),
        clusters,
        absorbed,
    )
    .map(|(v, _)| v)
    .map_err(|e| match e {
        // The place among one model's kept columns, whichever model it is.
        VarianceError::Vanished(at) => VarianceError::Vanished(at % k),
        VarianceError::Overflowed(at) => VarianceError::Overflowed(at % k),
        VarianceError::ScoresVanished(at) => VarianceError::ScoresVanished(at % k),
        other => other,
    })
}

/// The variance layer's one computation. `lead` gives the leverages and the condition number
/// (those of the design, the same for every model on it); `own` is the number of kept columns
/// of one model, which with `absorbed` is the k of every N − k; `scores` gives the scores of a
/// block, one column per entry of `bread`'s order; `classical` gives the classical variance
/// from the divisor N − k; `residuals_count` says whether the model an entry of the matrix
/// belongs to has residuals to speak of, by which a variance that is lost is told from one
/// that is nought.
#[allow(clippy::too_many_arguments)]
fn layered(
    kind: Kind,
    design: &Design,
    lead: &Fitted,
    own: usize,
    scores: &dyn Fn(&crate::design::Block) -> Matrix,
    bread: &Matrix,
    classical: &dyn Fn(f64) -> Matrix,
    residuals_count: &dyn Fn(usize) -> bool,
    clusters: Option<&Clusters>,
    absorbed: usize,
) -> Result<(Matrix, usize), VarianceError> {
    let fitted = lead;
    let k = bread.rows();
    // The parameters in every N − k: the kept columns and the absorbed effects'.
    let parameters = (own + absorbed) as f64;
    // N: the rows used, or the sum of the frequency weights.
    let n = match design.weight_kind {
        Some(WeightKind::Frequency) => design.weight_total(),
        _ => design.n() as f64,
    };
    let df = (n - parameters).max(0.0) as usize;
    match kind {
        Kind::Classical => {
            let vcov = classical(n - parameters);
            Ok((
                finished(
                    &vcov,
                    fitted.condition_number,
                    None,
                    residuals_count,
                    n > parameters,
                )?,
                df,
            ))
        }
        Kind::Hc1 | Kind::Hc2 | Kind::Hc3 => {
            if matches!(kind, Kind::Hc2 | Kind::Hc3) {
                let at_one = (0..fitted.leverage.len())
                    .filter(|&row| 1.0 - observation_leverage(design, fitted, row) <= LEVERAGE_ONE)
                    .count();
                if at_one > 0 {
                    return Err(VarianceError::LeverageOne(at_one));
                }
            }
            // The meat, and beside it the sum of the sizes of its terms, which bounds the
            // rounding of each entry however much the terms cancel. `multipliers`, when given,
            // are the powers of two the columns of the scores are multiplied by first.
            let accumulate = |multipliers: Option<&[f64]>| {
                let mut meat = Matrix::zeros(k, k);
                let mut meat_bound = Matrix::zeros(k, k);
                let mut score_sizes = vec![0.0_f64; k];
                for block in design.blocks() {
                    let mut scores = scores(&block);
                    for (c, size) in score_sizes.iter_mut().enumerate() {
                        *size =
                            (0..scores.rows()).fold(*size, |m, r| m.max(scores.get(r, c).abs()));
                    }
                    if let Some(multipliers) = multipliers {
                        scores = Matrix::from_fn(scores.rows(), k, |r, c| {
                            scores.get(r, c) * multipliers[c]
                        });
                    }
                    let scaled = Matrix::from_fn(scores.rows(), k, |r, c| {
                        let row = block.start + r;
                        scores.get(r, c) * row_factor(kind, design, fitted, row)
                    });
                    let part = transpose_matmul(&scaled, &scores);
                    meat = Matrix::from_fn(k, k, |i, j| meat.get(i, j) + part.get(i, j));
                    let sizes = transpose_matmul(&absolute(&scaled), &absolute(&scores));
                    meat_bound =
                        Matrix::from_fn(k, k, |i, j| meat_bound.get(i, j) + sizes.get(i, j));
                }
                (meat, meat_bound, score_sizes)
            };
            let (meat, meat_bound, score_sizes) = accumulate(None);
            if let Some(at) = scores_too_small(&score_sizes, residuals_count) {
                return Err(VarianceError::ScoresVanished(at));
            }
            let multipliers = score_multipliers(&score_sizes);
            // Scores of a size whose squares a number holds were squared as they are, and the
            // meat is brought to the scaled units exactly. Scores beyond that are scaled
            // first: their squares would have been lost or infinite.
            let (meat, meat_bound) = if score_sizes
                .iter()
                .all(|&size| size == 0.0 || (SQUARED_SAFELY.0..=SQUARED_SAFELY.1).contains(&size))
            {
                (
                    rescaled(&meat, &multipliers),
                    rescaled(&meat_bound, &multipliers),
                )
            } else {
                let (meat, meat_bound, _) = accumulate(Some(&multipliers));
                (meat, meat_bound)
            };
            // HC1 is HC0 scaled by N/(N − k); HC2 and HC3 correct by the leverage alone, as R's
            // sandwich and Stata's hc2 and hc3 options do.
            let adjustment = if kind == Kind::Hc1 {
                n / (n - parameters)
            } else {
                1.0
            };
            let (vcov, magnitudes) = sandwich(bread, &meat, &meat_bound, &multipliers, adjustment);
            Ok((
                finished(
                    &vcov,
                    fitted.condition_number,
                    Some(&magnitudes),
                    &|i| scored(bread, &score_sizes, i) && residuals_count(i),
                    n > parameters,
                )?,
                df,
            ))
        }
        Kind::Cluster => {
            let clusters = clusters.expect("clusters for clustered errors");
            if clusters.count < 2 {
                return Err(VarianceError::OneCluster);
            }
            // Each cluster's summed scores, and the sums of their sizes for the rounding bound.
            let mut sums: Vec<Vec<f64>> = vec![vec![0.0; k]; clusters.count];
            let mut sizes: Vec<Vec<f64>> = vec![vec![0.0; k]; clusters.count];
            let mut score_sizes = vec![0.0_f64; k];
            for block in design.blocks() {
                let scores = scores(&block);
                for r in 0..scores.rows() {
                    let cluster = clusters.of_row[block.start + r];
                    for c in 0..k {
                        sums[cluster][c] += scores.get(r, c);
                        sizes[cluster][c] += scores.get(r, c).abs();
                        score_sizes[c] = score_sizes[c].max(scores.get(r, c).abs());
                    }
                }
            }
            if let Some(at) = scores_too_small(&score_sizes, residuals_count) {
                return Err(VarianceError::ScoresVanished(at));
            }
            // The sums are brought to scaled units, exactly, before their products are formed:
            // a column's by the largest sum of its sizes over a cluster.
            let largest_sums: Vec<f64> = (0..k)
                .map(|c| sizes.iter().fold(0.0_f64, |m, s| m.max(s[c])))
                .collect();
            let multipliers = score_multipliers(&largest_sums);
            let meat = Matrix::from_fn(k, k, |i, j| {
                let products: Vec<f64> = sums
                    .iter()
                    .map(|s| (s[i] * multipliers[i]) * (s[j] * multipliers[j]))
                    .collect();
                sum(&products)
            });
            let meat_bound = Matrix::from_fn(k, k, |i, j| {
                let products: Vec<f64> = sizes
                    .iter()
                    .map(|s| (s[i] * multipliers[i]) * (s[j] * multipliers[j]))
                    .collect();
                sum(&products)
            });
            let g = clusters.count as f64;
            let adjustment = g / (g - 1.0) * (n - 1.0) / (n - parameters);
            let (vcov, magnitudes) = sandwich(bread, &meat, &meat_bound, &multipliers, adjustment);
            Ok((
                finished(
                    &vcov,
                    fitted.condition_number,
                    Some(&magnitudes),
                    &|i| scored(bread, &score_sizes, i) && residuals_count(i),
                    n > parameters,
                )?,
                clusters.count - 1,
            ))
        }
    }
}

/// The sizes of a column's largest score between which the scores are squared as they are:
/// 2 to the power −300 and 300. Within them a square, a product with a factor of the leverage
/// and a sum over every row are numbers with all their digits.
const SQUARED_SAFELY: (f64, f64) = (
    f64::from_bits((1023 - 300) << 52),
    f64::from_bits((1023 + 300) << 52),
);

/// The smallest size a column's largest score may have: 2 to the power 56 times the smallest
/// normal number, about 1.6e-291. Below it the scores that matter beside the largest are
/// themselves below the smallest normal number and have lost digits before any scaling.
const SMALLEST_SCORE: f64 = f64::from_bits((1 + 56) << 52);

/// The first column whose scores are not nought and are too small to have kept their digits,
/// in a model with residuals to speak of: the products of a regressor and the residuals where
/// both are in very small units.
fn scores_too_small(score_sizes: &[f64], residuals_count: &dyn Fn(usize) -> bool) -> Option<usize> {
    (0..score_sizes.len())
        .find(|&j| score_sizes[j] > 0.0 && score_sizes[j] < SMALLEST_SCORE && residuals_count(j))
}

/// For each column of the scores the power of two that brings `sizes`' entry into [1, 2), and
/// 1 for a column that is nought throughout or whose size is no number. Multiplying by it is
/// exact, so a variance formed in the scaled units is to the bit the one formed without them
/// wherever nothing overflowed or was lost.
fn score_multipliers(sizes: &[f64]) -> Vec<f64> {
    sizes
        .iter()
        .map(|&size| {
            if size > 0.0 && size.is_finite() {
                zeff_numeric::power_of_two_scale(size)
            } else {
                1.0
            }
        })
        .collect()
}

/// A meat formed from the scores as they are, brought to the units of scores multiplied by
/// `multipliers`: each entry times its row's and its column's multiplier.
fn rescaled(meat: &Matrix, multipliers: &[f64]) -> Matrix {
    Matrix::from_fn(meat.rows(), meat.cols(), |i, j| {
        meat.get(i, j) * multipliers[i] * multipliers[j]
    })
}

/// The sandwich bread × meat × bread times the adjustment, and the sum of the sizes of the
/// terms of each of its entries, from a meat in scaled units: the bread is divided by the
/// multipliers on the side that meets the meat, columns on the left and rows on the right, so
/// that no product on the way is larger or smaller than the variances themselves. A robust
/// variance of an outcome and a regressor both in very small units, whose scores' squares fall
/// below the smallest number, or both in very large units, whose squares are infinite, is
/// right by this where the variance itself is a number (release 0.11.0, step 52a).
fn sandwich(
    bread: &Matrix,
    meat: &Matrix,
    meat_bound: &Matrix,
    multipliers: &[f64],
    adjustment: f64,
) -> (Matrix, Matrix) {
    let k = bread.rows();
    let left = Matrix::from_fn(k, k, |i, j| bread.get(i, j) / multipliers[j]);
    let right = Matrix::from_fn(k, k, |i, j| bread.get(i, j) / multipliers[i]);
    let product = matmul(&matmul(&left, meat), &right);
    let sizes = matmul(&matmul(&absolute(&left), meat_bound), &absolute(&right));
    (
        Matrix::from_fn(k, k, |i, j| adjustment * product.get(i, j)),
        Matrix::from_fn(k, k, |i, j| adjustment * sizes.get(i, j)),
    )
}

/// Whether the variance of the estimate at `i` under a sandwich has a term that is not nought:
/// an entry of its row of the bread beside a column with a score that is not nought,
/// `score_sizes` being the largest score of each column in size. Without one the variance is
/// nought exactly and not lost: the level of a category that holds one observation, whose
/// residual is nought, in a design whose columns do not overlap.
fn scored(bread: &Matrix, score_sizes: &[f64], i: usize) -> bool {
    (0..bread.cols()).any(|j| bread.get(i, j) != 0.0 && score_sizes[j] > 0.0)
}

/// A matrix's entries in size.
fn absolute(m: &Matrix) -> Matrix {
    Matrix::from_fn(m.rows(), m.cols(), |i, j| m.get(i, j).abs())
}

/// The factor a row's score product takes in the meat: 1 under HC1; 1/(1 − h) and 1/(1 − h)²
/// under HC2 and HC3, with h the leverage of one observation; under frequency weights a row
/// stands for w observations each of leverage h/w, whose products sum to the row's divided by w.
/// How close to one an observation's leverage may come before HC2 and HC3 are refused: nearer
/// than this, the factor 1 / (1 − h) is beyond a hundred million and the variance is noise.
const LEVERAGE_ONE: f64 = 1e-8;

/// The leverage of one observation of `row`: the row's leverage, or under frequency weights the
/// row's leverage shared among the observations it stands for.
fn observation_leverage(design: &Design, fitted: &Fitted, row: usize) -> f64 {
    match (design.weight_kind, &design.weights) {
        (Some(WeightKind::Frequency), Some(w)) => fitted.leverage[row] / w[row],
        _ => fitted.leverage[row],
    }
}

fn row_factor(kind: Kind, design: &Design, fitted: &Fitted, row: usize) -> f64 {
    let copies = match (design.weight_kind, &design.weights) {
        (Some(WeightKind::Frequency), Some(w)) => w[row],
        _ => 1.0,
    };
    let leverage = observation_leverage(design, fitted, row);
    let base = 1.0 / copies;
    match kind {
        Kind::Hc2 => base / (1.0 - leverage),
        Kind::Hc3 => base / ((1.0 - leverage) * (1.0 - leverage)),
        _ => base,
    }
}

/// The effective sample size of the weights, (Σw)² / Σw² (Kish), and the rows: the extreme-weight
/// warning (W1003) compares the two.
pub fn effective_sample_size(weights: &[f64]) -> f64 {
    let total = sum(weights);
    let squares: Vec<f64> = weights.iter().map(|w| w * w).collect();
    let total_squares = sum(&squares);
    if total_squares > 0.0 {
        total * total / total_squares
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix from its rows.
    fn of(rows: &[&[f64]]) -> Matrix {
        Matrix::from_rows(&rows.iter().map(|r| r.to_vec()).collect::<Vec<_>>())
    }

    /// A variance below the smallest normal number is named where the model has residuals to
    /// speak of and stands where it has none (release 0.11.0, step 52a; open decision #362).
    /// Under a sandwich it is lost only if the sizes of its terms are as small: a nought whose
    /// terms cancel is true. A variance above the largest number is named in the same way, and
    /// left to the caller where no degrees of freedom are left to divide by.
    #[test]
    fn a_variance_no_number_holds_is_named_where_the_residuals_count() {
        let small = of(&[&[1.0, 0.0], &[0.0, 1e-320]]);
        let nought = of(&[&[1.0, 0.0], &[0.0, 0.0]]);
        for v in [&small, &nought] {
            assert_eq!(
                finished(v, 1.0, None, &|_| true, true),
                Err(VarianceError::Vanished(1))
            );
            assert_eq!(finished(v, 1.0, None, &|_| false, true).as_ref(), Ok(v));
            // The estimate asked about is the one whose variance is lost.
            assert_eq!(finished(v, 1.0, None, &|i| i == 0, true).as_ref(), Ok(v));
        }
        let edge = of(&[&[1.0, 0.0], &[0.0, f64::MIN_POSITIVE]]);
        assert_eq!(
            finished(&edge, 1.0, None, &|_| true, true).as_ref(),
            Ok(&edge)
        );
        let terms_that_cancel = of(&[&[1.0, 0.0], &[0.0, 1e-300]]);
        assert_eq!(
            finished(&nought, 1.0, Some(&terms_that_cancel), &|_| true, true).as_ref(),
            Ok(&nought)
        );
        let terms_too_small = of(&[&[1.0, 0.0], &[0.0, 1e-320]]);
        assert_eq!(
            finished(&nought, 1.0, Some(&terms_too_small), &|_| true, true),
            Err(VarianceError::Vanished(1))
        );
        let infinite = of(&[&[1.0, 1.0], &[1.0, f64::INFINITY]]);
        assert_eq!(
            finished(&infinite, 1.0, None, &|_| true, true),
            Err(VarianceError::Overflowed(1))
        );
        assert!(finished(&infinite, 1.0, None, &|_| false, true).is_ok());
        assert!(finished(&infinite, 1.0, None, &|_| true, false).is_ok());
        // Terms of both signs that are each too large leave no number: the same refusal.
        let no_number = of(&[&[1.0, 0.0], &[0.0, f64::NAN]]);
        assert_eq!(
            finished(&no_number, 1.0, None, &|_| true, true),
            Err(VarianceError::Overflowed(1))
        );
    }

    /// The sandwich in scaled units is the sandwich formed without them, to the bit, where
    /// nothing is lost on either way, and it is formed where the other cannot be: a score
    /// near 1e-280 has a square no number holds, and its variance is an ordinary number.
    #[test]
    fn the_sandwich_in_scaled_units_is_the_sandwich_to_the_bit() {
        let bread = of(&[
            &[2.3, -0.31, 0.017],
            &[-0.31, 0.71, 0.23],
            &[0.017, 0.23, 31.9],
        ]);
        let meat = of(&[&[4.1, 1.7, -2.9], &[1.7, 9.3, 0.31], &[-2.9, 0.31, 0.127]]);
        let bound = of(&[&[4.3, 1.9, 3.1], &[1.9, 9.7, 0.37], &[3.1, 0.37, 0.129]]);
        let two = |p: u64| f64::from_bits(p << 52);
        let plain = sandwich(&bread, &meat, &bound, &[1.0, 1.0, 1.0], 1.3);
        for multipliers in [
            [two(1023 - 40), two(1023 + 7), two(1023 + 300)],
            [two(1023 + 450), two(1023 + 450), two(1023 - 450)],
        ] {
            let scaled = sandwich(
                &bread,
                &rescaled(&meat, &multipliers),
                &rescaled(&bound, &multipliers),
                &multipliers,
                1.3,
            );
            for i in 0..3 {
                for j in 0..3 {
                    assert_eq!(scaled.0.get(i, j).to_bits(), plain.0.get(i, j).to_bits());
                    assert_eq!(scaled.1.get(i, j).to_bits(), plain.1.get(i, j).to_bits());
                }
            }
        }
        // One estimate whose scores are near 2^-930, about 1e-280, and whose bread is near
        // 2^930 squared: the meat of the scores as they are would be 3 × 2^-1860, which is
        // nought, and the variance is 1.5 × 3 × 1.5.
        let multiplier = [two(1023 + 930)];
        assert_eq!(score_multipliers(&[1.5 * two(1023 - 930)]), multiplier);
        let far = sandwich(
            &of(&[&[1.5 * two(1023 + 930)]]),
            &of(&[&[3.0]]),
            &of(&[&[3.0]]),
            &multiplier,
            1.0,
        );
        assert_eq!((far.0.get(0, 0), far.1.get(0, 0)), (6.75, 6.75));
    }

    /// The multiplier of a column of scores brings its largest into [1, 2), and is 1 for a
    /// column of noughts or of no number; scores that are not nought and below about 1.6e-291
    /// have lost their digits, which is said only of a model with residuals to speak of.
    #[test]
    fn the_multipliers_of_the_scores_and_the_scores_too_small() {
        let sizes = [0.0, 3.0, f64::NAN, f64::INFINITY, 1e-300, 1e300];
        let multipliers = score_multipliers(&sizes);
        assert_eq!((multipliers[0], multipliers[1]), (1.0, 0.5));
        assert_eq!((multipliers[2], multipliers[3]), (1.0, 1.0));
        for at in [4, 5] {
            assert!((1.0..2.0).contains(&(sizes[at] * multipliers[at])));
        }
        assert_eq!(scores_too_small(&[0.0, 1e-295, 1e-280], &|_| true), Some(1));
        assert_eq!(scores_too_small(&[0.0, 1e-295, 1e-280], &|_| false), None);
        assert_eq!(
            scores_too_small(&[0.0, 1e-295, 1e-296], &|j| j == 2),
            Some(2)
        );
        assert_eq!(scores_too_small(&[0.0, 1.7e-291, 1.0], &|_| true), None);
        assert_eq!(scores_too_small(&[0.0, 1.5e-291, 1.0], &|_| true), Some(1));
        assert_eq!(SQUARED_SAFELY, (2f64.powi(-300), 2f64.powi(300)));
    }

    /// A variance under a sandwich has a term that is not nought when its row of the bread
    /// meets a column whose scores are not all nought.
    #[test]
    fn a_sandwich_variance_is_scored_through_its_row_of_the_bread() {
        let apart = of(&[&[1.0, 0.0], &[0.0, 2.0]]);
        assert!(!scored(&apart, &[0.0, 3.0], 0));
        assert!(scored(&apart, &[0.0, 3.0], 1));
        assert!(!scored(&apart, &[0.0, 0.0], 1));
        let together = of(&[&[1.0, 0.5], &[0.5, 2.0]]);
        assert!(scored(&together, &[0.0, 3.0], 0));
        assert!(!scored(&together, &[0.0, 0.0], 0));
    }

    /// The two triangles must agree to within rounding at the entry's scale: a difference of a
    /// thousandth is a fault, one at rounding size is not, and the lower triangle is the one
    /// kept.
    #[test]
    fn a_difference_beyond_rounding_is_a_fault() {
        let far = of(&[&[1.0, 1.0], &[1.001, 1.0]]);
        assert!(matches!(
            symmetrised(&far, 1.0, None),
            Err(VarianceError::Asymmetric)
        ));
        let near = of(&[&[1.0, 1.0], &[1.0 + 1e-12, 1.0]]);
        let s = symmetrised(&near, 1.0, None).unwrap();
        assert_eq!((s.get(0, 1), s.get(1, 0)), (1.0 + 1e-12, 1.0 + 1e-12));
    }

    /// An ill-conditioned bread widens the tolerance in proportion to its condition number: the
    /// same thousandth is rounding at a condition number of 10¹² and a fault at 10³.
    #[test]
    fn the_condition_number_widens_the_tolerance() {
        let v = of(&[&[1.0, 1.0], &[1.001, 1.0]]);
        assert!(symmetrised(&v, 1e12, None).is_ok());
        assert!(matches!(
            symmetrised(&v, 1e3, None),
            Err(VarianceError::Asymmetric)
        ));
    }

    /// The scale of an entry is the geometric mean of its two variances: at variances of 10⁻⁶ a
    /// difference of 2 × 10⁻¹¹ is a fault, far beyond a millionth of that scale.
    #[test]
    fn a_difference_is_judged_at_the_entry_scale() {
        let v = of(&[&[1e-6, 1e-6], &[1e-6 + 2e-11, 1e-6]]);
        assert!(matches!(
            symmetrised(&v, 1.0, None),
            Err(VarianceError::Asymmetric)
        ));
    }

    /// An entry with no scale of its own (the residue of an exact zero) borrows a
    /// hundred-millionth of the largest variance: with a largest of 100 that lends 10⁻⁶, so a
    /// difference of 3 × 10⁻¹³ is rounding and one of 10⁻⁸ is a fault.
    #[test]
    fn an_entry_without_scale_borrows_from_the_largest_variance() {
        let residue = of(&[&[100.0, 0.0], &[3e-13, 0.0]]);
        assert!(symmetrised(&residue, 1.0, None).is_ok());
        let fault = of(&[&[100.0, 0.0], &[1e-8, 0.0]]);
        assert!(matches!(
            symmetrised(&fault, 1.0, None),
            Err(VarianceError::Asymmetric)
        ));
    }

    /// Only the difference of the two triangles is judged: entries at the edge of the floating
    /// range, whose sum would overflow, are accepted when they agree.
    #[test]
    fn entries_at_the_edge_of_the_range_are_accepted() {
        let v = of(&[&[1e308, 1e308], &[1e308, 1e308]]);
        let s = symmetrised(&v, 1.0, None).unwrap();
        assert_eq!(s.get(0, 1), 1e308);
    }

    /// The bound is inclusive: a difference of exactly a millionth of the scale is accepted.
    #[test]
    fn a_difference_at_the_bound_is_accepted() {
        let v = of(&[&[1.0, 1e-6], &[0.0, 1.0]]);
        let s = symmetrised(&v, 1.0, None).unwrap();
        assert_eq!((s.get(0, 1), s.get(1, 0)), (0.0, 0.0));
    }

    /// A negative variance within the rounding bound of an exact zero is zero, a larger one
    /// stays what it is for the caller to refuse: with a largest variance of 100 the bound is
    /// 10⁻¹², so −10⁻¹⁴ is zero and −10⁻⁹ is kept.
    #[test]
    fn a_negative_residue_within_the_bound_is_zero() {
        let residue = of(&[&[-1e-14, 0.0], &[0.0, 100.0]]);
        assert_eq!(symmetrised(&residue, 1.0, None).unwrap().get(0, 0), 0.0);
        let negative = of(&[&[-1e-9, 0.0], &[0.0, 100.0]]);
        assert_eq!(symmetrised(&negative, 1.0, None).unwrap().get(0, 0), -1e-9);
    }

    /// With no scale at all (a zero matrix with a residue of the smallest normal size), the
    /// smallest normal number is the bound, so that the residue is zero rather than a negative
    /// variance.
    #[test]
    fn a_residue_without_scale_is_zero() {
        let v = of(&[&[-f64::MIN_POSITIVE]]);
        assert_eq!(symmetrised(&v, 1.0, None).unwrap().get(0, 0), 0.0);
    }
}
