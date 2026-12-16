//! Statistics of one group of values for box plots (ADR-0011).
//!
//! Quartiles use linear interpolation between the closest ranks (type 7 of
//! Hyndman & Fan, the default of R, NumPy and spreadsheets). Whiskers reach
//! the most extreme values within 1.5 IQR of the box (Tukey); values beyond
//! them are outliers.

/// Five numbers and the outliers of one box.
#[derive(Clone, PartialEq)]
pub struct BoxStats {
    /// Smallest value not below `q1 - 1.5 * IQR`.
    pub lower: f64,
    /// First quartile.
    pub q1: f64,
    /// Median.
    pub median: f64,
    /// Third quartile.
    pub q3: f64,
    /// Largest value not above `q3 + 1.5 * IQR`.
    pub upper: f64,
    /// Values beyond the whiskers, ascending; thinned to at most the limit
    /// given to [`box_stats`], keeping the most extreme ones when the limit is
    /// 2 or more.
    pub outliers: Vec<f64>,
    /// Number of outliers before thinning.
    pub outlier_count: usize,
}

// Statistics are derived from user data; show the shape only.
impl std::fmt::Debug for BoxStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BoxStats(<redacted>, {} outliers)", self.outlier_count)
    }
}

/// The `p`-quantile of ascending `sorted` values, interpolated linearly
/// between the closest ranks. `None` if there are no values. `p` must be in
/// `0.0..=1.0`; other values give an unspecified result (never a panic).
pub fn quantile(sorted: &[f64], p: f64) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    let h = last as f64 * p;
    let below = h.floor();
    let t = h - below;
    let i = (below as usize).min(last);
    let low = *sorted.get(i)?;
    if t == 0.0 {
        return Some(low);
    }
    let high = *sorted.get(i + 1).unwrap_or(&low);
    // Weighted rather than `low + t * (high - low)`, which overflows for
    // values of opposite sign near the float limits.
    Some(low * (1.0 - t) + high * t)
}

/// Box statistics of ascending `sorted` values, keeping at most
/// `max_outliers` outliers (evenly spaced ranks that include the lowest and
/// the highest when the limit is 2 or more; the lowest alone for a limit of
/// 1). `None` if there are no values.
pub fn box_stats(sorted: &[f64], max_outliers: usize) -> Option<BoxStats> {
    let q1 = quantile(sorted, 0.25)?;
    let median = quantile(sorted, 0.5)?;
    let q3 = quantile(sorted, 0.75)?;
    let reach = 1.5 * (q3 - q1);
    let (low_fence, high_fence) = (q1 - reach, q3 + reach);
    // An infinite reach (values near the float limits) has no outliers.
    let mut start = 0;
    while sorted.get(start).is_some_and(|&v| v < low_fence) {
        start += 1;
    }
    let mut end = sorted.len();
    while end > start && sorted.get(end - 1).is_some_and(|&v| v > high_fence) {
        end -= 1;
    }
    let lower = *sorted.get(start)?;
    let upper = *sorted.get(end.checked_sub(1)?)?;

    // Outlier `i` counts the low ones first, then the high ones.
    let outlier_count = sorted.len() - (end - start);
    let beyond = |i: usize| sorted.get(if i < start { i } else { i - start + end });
    let keep = outlier_count.min(max_outliers);
    let mut outliers = Vec::with_capacity(keep);
    for k in 0..keep {
        // Evenly spaced ranks, from the lowest to the highest outlier.
        let i = if keep == outlier_count {
            k
        } else if keep < 2 {
            0
        } else {
            k * (outlier_count - 1) / (keep - 1)
        };
        if let Some(&v) = beyond(i) {
            outliers.push(v);
        }
    }
    Some(BoxStats {
        lower,
        q1,
        median,
        q3,
        upper,
        outliers,
        outlier_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantiles_interpolate_between_ranks() {
        let odd = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(quantile(&odd, 0.25), Some(2.0));
        assert_eq!(quantile(&odd, 0.5), Some(3.0));
        assert_eq!(quantile(&odd, 0.75), Some(4.0));
        let even = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(quantile(&even, 0.25), Some(1.75));
        assert_eq!(quantile(&even, 0.5), Some(2.5));
        assert_eq!(quantile(&even, 0.75), Some(3.25));
        assert_eq!(quantile(&even, 0.0), Some(1.0));
        assert_eq!(quantile(&even, 1.0), Some(4.0));
    }

    #[test]
    fn one_value_is_every_quartile() {
        let stats = box_stats(&[7.0], 10).expect("one value");
        assert_eq!(
            [stats.lower, stats.q1, stats.median, stats.q3, stats.upper],
            [7.0; 5]
        );
        assert!(stats.outliers.is_empty());
        assert_eq!(quantile(&[], 0.5), None);
        assert!(box_stats(&[], 10).is_none());
    }

    #[test]
    fn equal_values_have_no_outliers() {
        let stats = box_stats(&[3.0; 6], 10).expect("values");
        assert_eq!(
            [stats.lower, stats.q1, stats.median, stats.q3, stats.upper],
            [3.0; 5]
        );
        assert_eq!(stats.outlier_count, 0);
    }

    #[test]
    fn whiskers_stop_at_the_last_value_within_the_fences() {
        // Q1 = 2.25, Q3 = 6.75, IQR = 4.5: fences at -4.5 and 13.5.
        let values = [-10.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 13.0, 40.0];
        let stats = box_stats(&values, 10).expect("values");
        assert_eq!((stats.q1, stats.median, stats.q3), (2.25, 4.5, 6.75));
        assert_eq!((stats.lower, stats.upper), (1.0, 13.0));
        assert_eq!(stats.outliers, [-10.0, 40.0]);
    }

    #[test]
    fn many_outliers_are_thinned_keeping_the_extremes() {
        let mut values: Vec<f64> = (0..1_000).map(|i| f64::from(i % 3)).collect();
        values.extend((0..50).map(|i| 100.0 + f64::from(i)));
        values.sort_by(f64::total_cmp);
        let stats = box_stats(&values, 5).expect("values");
        assert_eq!(stats.outlier_count, 50);
        assert_eq!(stats.outliers.len(), 5);
        assert_eq!(stats.outliers.first(), Some(&100.0));
        assert_eq!(stats.outliers.last(), Some(&149.0));
    }

    #[test]
    fn small_outlier_limits_are_kept() {
        let values = [-50.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 100.0];
        assert_eq!(box_stats(&values, 0).expect("values").outliers, [0.0; 0]);
        assert_eq!(box_stats(&values, 1).expect("values").outliers, [-50.0]);
        assert_eq!(
            box_stats(&values, 2).expect("values").outliers,
            [-50.0, 100.0]
        );
        let one = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 100.0];
        assert_eq!(box_stats(&one, 0).expect("values").outlier_count, 1);
        assert_eq!(box_stats(&one, 0).expect("values").outliers, [0.0; 0]);
    }

    #[test]
    fn values_near_the_float_limits_stay_finite() {
        let values = [-f64::MAX, -1.0, 0.0, 1.0, f64::MAX];
        let stats = box_stats(&values, 10).expect("values");
        assert!(
            [stats.lower, stats.q1, stats.median, stats.q3, stats.upper]
                .iter()
                .all(|v| v.is_finite())
        );
        assert_eq!(quantile(&[-f64::MAX, f64::MAX], 0.5), Some(0.0));
    }
}
