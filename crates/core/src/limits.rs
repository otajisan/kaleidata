//! Size limits for charts, in one place.
//!
//! Charts beyond these sizes are unreadable or slow to draw, so chart rules
//! reject them (or the core aggregates / samples the data first). Change a
//! limit here, not in the rules.

/// Most categories on a bar chart axis.
pub const MAX_BAR_CATEGORIES: u64 = 50;

/// Most slices in a pie chart.
pub const MAX_PIE_SLICES: u64 = 12;

/// Most rectangles at the top level of a treemap (the `color` categories).
pub const MAX_TREEMAP_CATEGORIES: u64 = 50;

/// Most rectangles within each top-level rectangle of a treemap (the
/// `detail` categories), so that there are at most
/// `MAX_TREEMAP_CATEGORIES * MAX_TREEMAP_DETAILS` in all.
pub const MAX_TREEMAP_DETAILS: u64 = 20;

/// Most categories on each axis of a heatmap.
pub const MAX_HEATMAP_CATEGORIES: u64 = 50;

/// Most bins in a histogram.
pub const MAX_HISTOGRAM_BINS: usize = 50;

/// Fewest values (missing ones excluded) that make a histogram.
pub const MIN_HISTOGRAM_VALUES: u64 = 5;

/// Most boxes (categories) in a box plot.
pub const MAX_BOXPLOT_CATEGORIES: u64 = 30;

/// Most outliers drawn per box; more are thinned to evenly spaced ranks.
pub const MAX_BOXPLOT_OUTLIERS: usize = 50;

/// Fewest rows that make a box plot.
pub const MIN_BOXPLOT_ROWS: u64 = 5;

/// Most series (values of the `color` column) in a bar or line chart.
pub const MAX_SERIES: u64 = 10;

/// Most categories on the axis of a bar chart with series; each category has
/// up to `MAX_SERIES` bars.
pub const MAX_SERIES_BAR_CATEGORIES: u64 = 20;

/// Most points on a line chart; longer series are aggregated per time step.
pub const MAX_LINE_POINTS: usize = 2_000;

/// Most bubbles on a bubble chart (a scatter plot with sizes); larger data is
/// sampled. Fewer than plain points: bubbles overlap.
pub const MAX_BUBBLE_POINTS: usize = 1_000;

/// Most points on a scatter plot; larger data is sampled.
pub const MAX_SCATTER_POINTS: usize = 5_000;

/// Most rows shown in a table chart.
pub const MAX_TABLE_ROWS: usize = 1_000;

/// Most columns shown in a table chart.
pub const MAX_TABLE_COLUMNS: usize = 100;

/// Most left-out candidates counted per rule (ADR-0016). Counting walks the
/// column combinations without building them; beyond this the count is shown
/// as "at least".
pub const MAX_OMITTED_COUNT: u64 = 10_000;

/// Most column checks per rule while listing candidates (ADR-0016). Wide
/// data has many combinations even when few of them pass; listing stops
/// here, and the omitted count is then shown as "at least".
pub const MAX_LISTING_STEPS: u64 = 1_000_000;

/// Most candidates listed per kind of chart (and, separately, most rejected
/// ones). Wide data has many column combinations; each candidate scans every
/// row when built, and beyond this the gallery would be unusable anyway.
pub const MAX_CANDIDATES_PER_KIND: usize = 50;
