//! The estimator trait (Engine and Project Specification, section 8.3, point 2): every model
//! provides its design, its fit, each observation's scores and its bread, and one variance layer
//! computes every kind of standard error from the last two. `Design::build` is the design step
//! every estimator shares.

use crate::design::{Block, Design};
use zeff_core::runtime::{CallContext, Fail};
use zeff_kernels::Matrix;

/// What a fit found: the columns kept and dropped, the estimates of the kept columns, the
/// scaled R factor the variance layer reads, and the rows' residuals, fitted values and
/// leverages.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    /// The design's columns with an estimate, in the design's order.
    pub kept: Vec<usize>,
    /// The design's columns dropped as collinear with the columns before them, the zero and
    /// vanishing columns among them.
    pub omitted: Vec<usize>,
    /// The omitted columns that are zero in every row used: a category level with no
    /// observations, or a constant zero.
    pub zero: Vec<usize>,
    /// The omitted columns whose values are not zero but too small for their squares to be
    /// represented (below 1e-150 in size), so that no norm can scale them.
    pub vanishing: Vec<usize>,
    /// The omitted columns whose values are too large for their squares to be represented
    /// (above 1e150 in size), so that no norm can scale them either.
    pub oversized: Vec<usize>,
    /// One estimate per kept column, in the units of the data.
    pub estimates: Vec<f64>,
    /// The R factor of the kept columns scaled to unit norm, `kept.len()` square.
    pub r: Matrix,
    /// The scale of each kept column: the reciprocal of its norm.
    pub scales: Vec<f64>,
    pub residuals: Vec<f64>,
    pub fitted: Vec<f64>,
    pub leverage: Vec<f64>,
    pub residual_sum_of_squares: f64,
    /// The condition number of the scaled R.
    pub condition_number: f64,
}

/// One model: how it is fitted, and what the variance layer needs from it.
pub trait Estimator {
    /// Estimates and what the fit found; an iterative fit adds its convergence to the notes.
    fn fit(&self, ctx: &mut CallContext<'_>, design: &Design) -> Result<Fitted, Fail>;

    /// Each observation's contribution to the estimating equations, for the rows of a block:
    /// one row per observation, one column per kept term.
    fn scores(&self, fitted: &Fitted, block: &Block, first_row: usize) -> Matrix;

    /// The Hessian or its equivalent: for least squares, (XᵀX)⁻¹ in the units of the data.
    fn bread(&self, fitted: &Fitted) -> Matrix;
}

/// Whether the squares of the residuals `values` are lost to the arithmetic: their sum of
/// squares, `sum`, is nought or below the smallest normal number, and some residual is more
/// than the rounding of an outcome whose largest value is `outcome` in size leaves (one part
/// in a thousand million of it). A residual below about 1e-154 in size has a square the
/// arithmetic takes for nought, so that a fit whose residuals are all that small has a
/// residual sum of squares of nought though it does not fit exactly; an exact fit, whose
/// residuals are nought or the last bits of its rounding, is no such case.
pub fn squares_vanish(values: &[f64], sum: f64, outcome: f64) -> bool {
    sum < f64::MIN_POSITIVE && beyond_rounding(values, outcome)
}

/// Whether some residual of `values` is more than the rounding of an outcome whose largest
/// value is `outcome` in size leaves, one part in a thousand million of it: the fit is then not
/// an exact one.
pub fn beyond_rounding(values: &[f64], outcome: f64) -> bool {
    outcome != 0.0
        && values
            .iter()
            .any(|value| value.is_finite() && value.abs() > 1e-9 * outcome.abs())
}

impl Fitted {
    /// Whether the fit has residuals to speak of: their sum of squares is a normal number, and
    /// some residual is more than the rounding of the outcome, which is the fitted value and
    /// the residual together. A variance formed from such residuals is not nought, so that one
    /// below the smallest normal number is lost to the arithmetic (release 0.11.0, step 52a).
    pub fn residuals_count(&self) -> bool {
        self.residual_sum_of_squares >= f64::MIN_POSITIVE && {
            let outcome = self
                .fitted
                .iter()
                .zip(&self.residuals)
                .map(|(fitted, residual)| (fitted + residual).abs())
                .filter(|size| size.is_finite())
                .fold(0.0_f64, f64::max);
            beyond_rounding(&self.residuals, outcome)
        }
    }
}
