use std::cmp::Ordering;

use crate::AxisScale;

type GridSpacerFn<'a> = dyn Fn(GridInput) -> Vec<GridMark> + 'a;
pub type GridSpacer<'a> = Box<GridSpacerFn<'a>>;

/// Input for "grid spacer" functions.
///
/// See [`crate::Plot::x_grid_spacer()`] and [`crate::Plot::y_grid_spacer()`].
#[derive(Debug, Clone, Copy)]
pub struct GridInput {
    /// Min/max of the visible data range (the values at the two edges of the
    /// plot, for the current axis).
    pub bounds: (f64, f64),

    /// Recommended (but not required) lower-bound on the step size returned by
    /// custom grid spacers.
    ///
    /// Computed as the ratio between the diagram's bounds (in plot coordinates)
    /// and the viewport (in frame/window coordinates), scaled up to
    /// represent the minimal possible step.
    ///
    /// Always positive.
    ///
    /// The unit depends on [`Self::scale`]:
    /// - [`AxisScale::Linear`]: value units.
    /// - [`AxisScale::Log10`] / [`AxisScale::Log2`]: **exponent units** (e.g.
    ///   decades for base 10), since a uniform step in value space is not
    ///   uniform on screen. See [`default_grid_spacer`].
    pub base_step_size: f64,

    /// The scale of the axis the grid is for.
    pub scale: AxisScale,
}

/// One mark (horizontal or vertical line) in the background grid of a plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridMark {
    /// X or Y value in the plot.
    pub value: f64,

    /// The (approximate) distance to the next value of same thickness.
    ///
    /// Determines how thick the grid line is painted. It's not important that
    /// `step_size` matches the difference between two `value`s precisely,
    /// but rather that grid marks of same thickness have same `step_size`.
    /// For example, months can have a different number of days, but
    /// consistently using a `step_size` of 30 days is a valid approximation.
    pub step_size: f64,
}

/// Recursively splits the grid into `base` subdivisions (e.g. 100, 10, 1).
///
/// The logarithmic base, expressing how many times each grid unit is
/// subdivided. 10 is a typical value, others are possible though.
pub fn log_grid_spacer(log_base: i64) -> GridSpacer<'static> {
    let log_base = log_base as f64;
    Box::new(move |input: GridInput| linear_axis_marks(log_base, input.bounds, input.base_step_size))
}

fn linear_axis_marks(log_base: f64, bounds: (f64, f64), base_step_size: f64) -> Vec<GridMark> {
    // handle degenerate cases
    if base_step_size.abs() < f64::EPSILON {
        return Vec::new();
    }

    // The distance between two of the thinnest grid lines is "rounded" up
    // to the next-bigger power of base
    let smallest_visible_unit = next_power(base_step_size, log_base);

    let step_sizes = [
        smallest_visible_unit,
        smallest_visible_unit * log_base,
        smallest_visible_unit * log_base * log_base,
    ];

    generate_marks(step_sizes, bounds)
}

/// The default grid spacer, for any axis scale (see [`GridInput::scale`]).
///
/// - Linear axes: the same as [`log_grid_spacer`]`(10)`.
/// - Logarithmic axes ([`GridInput::base_step_size`] in exponent units):
///   - Major marks at integer powers of the base. When powers are packed too
///     tightly, they are thinned (every 10th, 100th power...).
///   - When a single power interval is wider than the minimum spacing, each
///     interval is subdivided linearly (e.g. 2..9 × 10^k, or finer when
///     zoomed in to less than a decade).
///   - Every mark's `step_size` is the value distance to the next mark of the
///     same level, so the plot's on-screen fade logic works unchanged.
pub fn default_grid_spacer() -> GridSpacer<'static> {
    Box::new(default_grid_marks)
}

fn default_grid_marks(input: GridInput) -> Vec<GridMark> {
    match input.scale.log_base() {
        Some(base) => log_axis_marks(base, input.bounds, input.base_step_size),
        None => linear_axis_marks(10.0, input.bounds, input.base_step_size),
    }
}

fn log_axis_marks(base: f64, (min, max): (f64, f64), exponent_step: f64) -> Vec<GridMark> {
    // Degenerate cases: nothing positive to show, or no sensible density.
    if max.is_nan() || max <= 0.0 || !exponent_step.is_finite() || exponent_step <= 0.0 || base <= 1.0 {
        return Vec::new();
    }
    let min = min.max(f64::MIN_POSITIVE);
    let (exp_min, exp_max) = (min.log(base), max.log(base));
    if exp_min > exp_max {
        return Vec::new();
    }

    let mut marks = Vec::new();

    // 1. Major marks: the linear spacer run in exponent space, never finer than
    //    one whole power.
    let exp_unit = next_power(exponent_step, 10.0).max(1.0);
    for exp_mark in generate_marks([exp_unit, exp_unit * 10.0, exp_unit * 100.0], (exp_min, exp_max)) {
        let exponent = exp_mark.value.round() as i32;
        let stride = exp_mark.step_size.round() as i32;
        let value = base.powi(exponent);
        marks.push(GridMark {
            value,
            // On screen, value -> value + step_size spans exactly `stride` powers.
            step_size: base.powi(exponent + stride) - value,
        });
    }

    // 2. Minor marks: only once a single power interval is wider than the
    //    minimum spacing (otherwise they would all be faded out anyway).
    if exponent_step < 1.0 {
        let ln_base = base.ln();
        for k in (exp_min.floor() as i32)..=(exp_max.floor() as i32) {
            let lo = base.powi(k);
            let hi = base.powi(k + 1);
            let range = (lo.max(min), hi.min(max));
            if range.0 >= range.1 {
                continue;
            }

            // Value covered by the minimum spacing at the bottom of the
            // interval. That is the densest point, so it bounds the finest step.
            let local_step = range.0 * ln_base * exponent_step;
            let s = next_power(local_step, 10.0);

            marks.extend(
                generate_marks([s, s * 10.0, s * 100.0], range)
                    .into_iter()
                    // The power itself is already a major mark.
                    .filter(|m| (m.value - lo).abs() > lo * 1e-9),
            );
        }
    }

    marks.sort_by(|a, b| cmp_f64(a.value, b.value));
    marks
}

/// Splits the grid into uniform-sized spacings (e.g. 100, 25, 1).
///
/// This function should return 3 positive step sizes, designating where the
/// lines in the grid are drawn. Lines are thicker for larger step sizes.
/// Ordering of returned value is irrelevant.
///
/// Why only 3 step sizes? Three is the number of different line thicknesses
/// that egui typically uses in the grid. Ideally, those 3 are not hardcoded
/// values, but depend on the visible range (accessible through `GridInput`).
pub fn uniform_grid_spacer<'a>(spacer: impl Fn(GridInput) -> [f64; 3] + 'a) -> GridSpacer<'a> {
    let get_marks = move |input: GridInput| -> Vec<GridMark> {
        let bounds = input.bounds;
        let step_sizes = spacer(input);
        generate_marks(step_sizes, bounds)
    };

    Box::new(get_marks)
}

/// Returns next bigger power in given base
/// e.g.
/// ```ignore
/// use egui_plot::next_power;
/// assert_eq!(next_power(0.01, 10.0), 0.01);
/// assert_eq!(next_power(0.02, 10.0), 0.1);
/// assert_eq!(next_power(0.2,  10.0), 1);
/// ```
fn next_power(value: f64, base: f64) -> f64 {
    debug_assert_ne!(value, 0.0, "Bad input"); // can be negative (typical for Y axis)
    base.powi(value.abs().log(base).ceil() as i32)
}

/// Fill in all values between [min, max] which are a multiple of `step_size`
fn generate_marks(step_sizes: [f64; 3], bounds: (f64, f64)) -> Vec<GridMark> {
    let mut steps = vec![];
    fill_marks_between(&mut steps, step_sizes[0], bounds);
    fill_marks_between(&mut steps, step_sizes[1], bounds);
    fill_marks_between(&mut steps, step_sizes[2], bounds);

    // Remove duplicates:
    // This can happen because we have overlapping steps, e.g.:
    // step_size[0] =   10  =>  [-10, 0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100,
    // 110, 120] step_size[1] =  100  =>  [     0,
    // 100          ] step_size[2] = 1000  =>  [     0
    // ]

    steps.sort_by(|a, b| cmp_f64(a.value, b.value));

    let min_step = step_sizes.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let eps = 0.1 * min_step; // avoid putting two ticks too closely together

    let mut deduplicated: Vec<GridMark> = Vec::with_capacity(steps.len());
    for step in steps {
        if let Some(last) = deduplicated.last_mut()
            && (last.value - step.value).abs() < eps
        {
            // Keep the one with the largest step size
            if last.step_size < step.step_size {
                *last = step;
            }
            continue;
        }
        deduplicated.push(step);
    }

    deduplicated
}

#[test]
fn test_generate_marks() {
    fn approx_eq(a: &GridMark, b: &GridMark) -> bool {
        (a.value - b.value).abs() < 1e-10 && a.step_size == b.step_size
    }

    let gm = |value, step_size| GridMark { value, step_size };

    let marks = generate_marks([0.01, 0.1, 1.0], (2.855, 3.015));
    let expected = vec![
        gm(2.86, 0.01),
        gm(2.87, 0.01),
        gm(2.88, 0.01),
        gm(2.89, 0.01),
        gm(2.90, 0.1),
        gm(2.91, 0.01),
        gm(2.92, 0.01),
        gm(2.93, 0.01),
        gm(2.94, 0.01),
        gm(2.95, 0.01),
        gm(2.96, 0.01),
        gm(2.97, 0.01),
        gm(2.98, 0.01),
        gm(2.99, 0.01),
        gm(3.00, 1.),
        gm(3.01, 0.01),
    ];

    let mut problem = if marks.len() == expected.len() {
        None
    } else {
        Some(format!(
            "Different lengths: got {}, expected {}",
            marks.len(),
            expected.len()
        ))
    };

    for (i, (a, b)) in marks.iter().zip(&expected).enumerate() {
        if !approx_eq(a, b) {
            problem = Some(format!("Mismatch at index {i}: {a:?} != {b:?}"));
            break;
        }
    }

    if let Some(problem) = problem {
        panic!("Test failed: {problem}. Got: {marks:#?}, expected: {expected:#?}");
    }
}

fn cmp_f64(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(ord) => ord,
        None => a.is_nan().cmp(&b.is_nan()),
    }
}

/// Fill in all values between [min, max] which are a multiple of `step_size`
fn fill_marks_between(out: &mut Vec<GridMark>, step_size: f64, (min, max): (f64, f64)) {
    debug_assert!(min <= max, "Bad plot bounds: min: {min}, max: {max}");
    let first = (min / step_size).ceil() as i64;
    let last = (max / step_size).ceil() as i64;

    let marks_iter = (first..last).map(|i| {
        let value = (i as f64) * step_size;
        GridMark { value, step_size }
    });
    out.extend(marks_iter);
}

#[cfg(test)]
mod log_axis_tests {
    use super::*;

    fn values(marks: &[GridMark]) -> Vec<f64> {
        marks.iter().map(|m| m.value).collect()
    }

    fn assert_values(marks: &[GridMark], expected: &[f64]) {
        let got = values(marks);
        assert_eq!(got.len(), expected.len(), "got {got:?}, expected {expected:?}");
        for (g, e) in got.iter().zip(expected) {
            assert!((g - e).abs() <= e.abs() * 1e-9, "got {got:?}, expected {expected:?}");
        }
    }

    #[test]
    fn majors_only_when_decades_are_tight() {
        // More than a decade per min spacing: exp_unit = 10, so only every 10th
        // power gets a mark, and no minor marks are generated.
        let marks = log_axis_marks(10.0, (1.0, 1e3), 1.5);
        assert_values(&marks, &[1.0]);

        // Lower bound is inclusive, upper exclusive (same as `generate_marks`).
        let marks = log_axis_marks(10.0, (1e-20, 1e20), 3.0);
        assert_values(&marks, &[1e-20, 1e-10, 1.0, 1e10]);
    }

    #[test]
    fn decade_step_size_spans_one_decade() {
        let marks = log_axis_marks(10.0, (1.0, 1e3), 0.9);
        let ten = marks.iter().find(|m| m.value == 10.0).unwrap();
        // 10 -> 100 is one decade on screen.
        assert_eq!(ten.step_size, 90.0);
    }

    #[test]
    fn minor_marks_within_decades() {
        // ~0.05 decades per min spacing: one decade ≈ 160px at 8px spacing.
        let marks = log_axis_marks(10.0, (1.0, 100.0), 0.05);
        let mut expected = vec![];
        for m in 1..10 {
            expected.push(m as f64);
        }
        for m in 1..10 {
            expected.push(m as f64 * 10.0);
        }
        assert_values(&marks, &expected);
    }

    #[test]
    fn zoomed_inside_one_decade_goes_linear() {
        // 200..300 with very fine exponent step: should get steps of 1 (or finer).
        let marks = log_axis_marks(10.0, (200.0, 300.0), 0.0005);
        assert!(marks.len() > 50, "{:?}", values(&marks));
        assert!(marks.iter().all(|m| (200.0..300.0).contains(&m.value)));
        let at_250 = marks.iter().find(|m| m.value == 250.0).unwrap();
        assert_eq!(at_250.step_size, 10.0);
    }

    #[test]
    fn base2_majors_are_powers_of_two() {
        let marks = log_axis_marks(2.0, (1.0, 64.0), 1.5);
        // exp_unit = 10 -> only 2^0 visible
        assert_values(&marks, &[1.0]);
        let marks = log_axis_marks(2.0, (1.0, 64.0), 0.9);
        let majors: Vec<f64> = marks
            .iter()
            .filter(|m| m.value.log2().fract() == 0.0)
            .map(|m| m.value)
            .collect();
        assert_eq!(majors, vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0]);
    }

    #[test]
    fn non_positive_bounds() {
        assert!(log_axis_marks(10.0, (-5.0, -1.0), 0.1).is_empty());
        // Lower bound clamped; must not explode in mark count.
        let marks = log_axis_marks(10.0, (0.0, 10.0), 2.0);
        assert!(marks.len() < 100);
    }
}
