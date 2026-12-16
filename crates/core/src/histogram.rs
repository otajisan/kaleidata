//! Binning of one numeric column for histograms (ADR-0010).
//!
//! The number of bins follows Sturges' rule, `ceil(log2 n) + 1`, capped by the
//! caller. The width is then rounded to a "nice" number (1, 2 or 5 times a
//! power of ten, and at least 1 for integer columns) so that the bin edges
//! read well, and widened further while there are too many bins. Two passes over the column, no sort and no copy of the values.

use crate::rule::Unrepresentable;
use crate::table::{Column, Table};

/// Equal-width bins of one numeric column.
///
/// Bin `i` holds the values in `[edges[i], edges[i + 1])`; the last bin also
/// holds its upper edge when that is the largest value of a float column.
#[derive(Clone, PartialEq)]
pub struct Bins {
    /// Bin edges, increasing; one more than `counts`.
    pub edges: Vec<f64>,
    /// Number of values in each bin.
    pub counts: Vec<u64>,
    /// Number of values binned (missing values are skipped).
    pub values: u64,
}

// Edges are derived from user data; show the shape only.
impl std::fmt::Debug for Bins {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Bins(<{} bins redacted>)", self.counts.len())
    }
}

/// Bins the numeric column `index` into at most `max_bins` equal-width bins.
///
/// Fails with `NotNumeric` for other columns, `TooFewCategories` when every
/// value is the same (or there is none), and `InvalidSpec` when the edges
/// cannot be represented as distinct finite numbers or an integer is beyond
/// ±2^53 (where distinct integers share one `f64`). Non-finite floats are
/// skipped like missing values.
pub fn histogram(table: &Table, index: usize, max_bins: usize) -> Result<Bins, Unrepresentable> {
    let column = table
        .columns
        .get(index)
        .ok_or(Unrepresentable::MissingColumn { column: index })?;
    let integer = match column {
        Column::Integer(_) => true,
        Column::Float(_) => false,
        _ => return Err(Unrepresentable::NotNumeric { column: index }),
    };

    let mut values = 0_u64;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for_each_number(column, &mut |v| {
        values += 1;
        min = min.min(v);
        max = max.max(v);
    });
    // Checked on the integers: converting first would round 2^53 + 1 down.
    if let Column::Integer(v) = column
        && v.iter()
            .flatten()
            .any(|n| n.unsigned_abs() > MAX_EXACT_INTEGER)
    {
        return Err(Unrepresentable::InvalidSpec);
    }
    if values == 0 || min >= max {
        return Err(Unrepresentable::TooFewCategories {
            column: index,
            min: 2,
            actual: u64::from(values > 0),
        });
    }

    let bins = sturges(values).clamp(1, max_bins.max(1));
    // Divide before subtracting so that a range wider than f64::MAX stays finite.
    let mut raw = max / bins as f64 - min / bins as f64;
    if integer {
        raw = raw.max(1.0);
    }
    let mut width = Width::near(raw).ok_or(Unrepresentable::InvalidSpec)?;
    let (first, count) = loop {
        let w = width.value();
        let first = (min / w).floor();
        let last = (max / w).floor();
        let mut count = last - first + 1.0;
        // A float maximum on an edge closes the last bin instead of opening one.
        if !integer && width.edge(last) == max && count > 1.0 {
            count -= 1.0;
        }
        if count <= max_bins.max(1) as f64 {
            break (first, count as usize);
        }
        width = width.next().ok_or(Unrepresentable::InvalidSpec)?;
    };

    let mut edges = Vec::with_capacity(count + 1);
    let mut previous = f64::NEG_INFINITY;
    for i in 0..=count {
        let edge = width.edge(first + i as f64);
        if !edge.is_finite() || edge <= previous {
            return Err(Unrepresentable::InvalidSpec);
        }
        edges.push(edge);
        previous = edge;
    }
    // Rounding must not leave a value outside the bins.
    if edges.first().is_none_or(|&e| min < e) || edges.last().is_none_or(|&e| max > e) {
        return Err(Unrepresentable::InvalidSpec);
    }

    let mut counts = vec![0_u64; count];
    let w = width.value();
    for_each_number(column, &mut |v| {
        let guess = (v / w).floor() - first;
        let mut i = if guess <= 0.0 {
            0
        } else {
            (guess as usize).min(count - 1)
        };
        // Division rounds; settle the bin against the edges themselves.
        while i > 0 && edges.get(i).is_some_and(|&e| v < e) {
            i -= 1;
        }
        while i + 1 < count && edges.get(i + 1).is_some_and(|&e| v >= e) {
            i += 1;
        }
        if let Some(c) = counts.get_mut(i) {
            *c += 1;
        }
    });
    Ok(Bins {
        edges,
        counts,
        values,
    })
}

fn for_each_number(column: &Column, f: &mut dyn FnMut(f64)) {
    match column {
        Column::Integer(v) => v.iter().flatten().for_each(|&n| f(n as f64)),
        Column::Float(v) => v
            .iter()
            .flatten()
            .filter(|n| n.is_finite())
            .for_each(|&n| f(n)),
        _ => {}
    }
}

/// Largest integer that `f64` holds exactly next to its neighbours (2^53).
const MAX_EXACT_INTEGER: u64 = 1 << 53;

/// Sturges' rule: `ceil(log2 n) + 1` bins for `n` values.
fn sturges(n: u64) -> usize {
    let log2 = if n <= 1 { 0 } else { (n - 1).ilog2() + 1 };
    log2 as usize + 1
}

/// A bin width of `mantissa * 10^exponent`, with `mantissa` in {1, 2, 5}.
#[derive(Clone, Copy)]
struct Width {
    mantissa: f64,
    exponent: i32,
}

impl Width {
    /// The nice width nearest to `raw` on a log scale (as d3's tick steps:
    /// 1 below √2, 2 below √10, 5 below √50, else 10), or `None` if `raw` is
    /// not a positive finite number. It is never below the power of ten
    /// under `raw`, so a raw width of at least 1 gives a width of at least 1.
    fn near(raw: f64) -> Option<Self> {
        if !(raw.is_finite() && raw > 0.0) {
            return None;
        }
        // Largest power of ten not above `raw`.
        let mut exponent = 0;
        let mut power = 1.0;
        while power * 10.0 <= raw {
            power *= 10.0;
            exponent += 1;
        }
        while power > raw {
            power /= 10.0;
            exponent -= 1;
        }
        let error = raw / power;
        let (mantissa, exponent) = if error >= 7.071 {
            (1.0, exponent + 1)
        } else if error >= 3.162 {
            (5.0, exponent)
        } else if error >= std::f64::consts::SQRT_2 {
            (2.0, exponent)
        } else {
            (1.0, exponent)
        };
        Width { mantissa, exponent }.usable()
    }

    /// The next larger nice width.
    fn next(self) -> Option<Self> {
        let next = match self.mantissa {
            m if m < 2.0 => Width {
                mantissa: 2.0,
                ..self
            },
            m if m < 5.0 => Width {
                mantissa: 5.0,
                ..self
            },
            _ => Width {
                mantissa: 1.0,
                exponent: self.exponent + 1,
            },
        };
        next.usable()
    }

    /// `Some(self)` if the width is a positive finite number: below about
    /// 1e-308 the power of ten overflows and the width would be zero.
    fn usable(self) -> Option<Self> {
        let value = self.value();
        (value.is_finite() && value > 0.0).then_some(self)
    }

    fn value(self) -> f64 {
        self.edge(1.0)
    }

    /// `steps` widths from zero. Dividing by an exact power of ten keeps
    /// decimal edges such as 0.3 exact as written.
    fn edge(self, steps: f64) -> f64 {
        let power = pow10(self.exponent.unsigned_abs());
        if self.exponent >= 0 {
            steps * self.mantissa * power
        } else {
            steps * self.mantissa / power
        }
    }
}

fn pow10(exponent: u32) -> f64 {
    let mut power = 1.0;
    for _ in 0..exponent {
        power *= 10.0;
    }
    power
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sturges_matches_ceil_log2_plus_one() {
        assert_eq!(sturges(1), 1);
        assert_eq!(sturges(2), 2);
        assert_eq!(sturges(5), 4);
        assert_eq!(sturges(8), 4);
        assert_eq!(sturges(9), 5);
        assert_eq!(sturges(100_000), 18);
    }

    #[test]
    fn widths_are_the_nearest_one_two_or_five_times_a_power_of_ten() {
        let value = |raw: f64| Width::near(raw).map(Width::value);
        assert_eq!(value(1.0), Some(1.0));
        assert_eq!(value(1.25), Some(1.0));
        assert_eq!(value(1.5), Some(2.0));
        assert_eq!(value(3.0), Some(2.0));
        assert_eq!(value(4.0), Some(5.0));
        assert_eq!(value(7.5), Some(10.0));
        assert_eq!(value(12.5), Some(10.0));
        assert_eq!(value(0.225), Some(0.2));
        assert_eq!(value(0.04), Some(0.05));
        assert_eq!(value(0.0), None);
        assert_eq!(value(f64::INFINITY), None);
        assert!(Width::near(1e308).and_then(Width::next).is_none());
        assert_eq!(value(2.5e-311), None);
    }
}
