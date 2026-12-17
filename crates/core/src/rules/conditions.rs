//! Declarative conditions of a chart rule, and the generic code that turns
//! them into candidates and checks.

use crate::limits::{MAX_CANDIDATES_PER_KIND, MAX_LISTING_STEPS, MAX_OMITTED_COUNT};
use crate::rule::{Binding, Candidates, Unrepresentable};
use crate::schema::{ColumnProfile, MeasureType, Schema};
use crate::spec::Channel;

/// What a channel needs from the column bound to it.
#[derive(Debug, Clone, Copy)]
pub struct ChannelCondition {
    /// Channel the column drives.
    pub channel: Channel,
    /// Levels of measurement the column may have.
    pub measures: &'static [MeasureType],
    /// Fewest distinct values.
    pub min_cardinality: u64,
    /// Most distinct values.
    pub max_cardinality: u64,
    /// Largest share of missing values.
    pub max_missing_ratio: f64,
    /// Whether the chart also works without this channel.
    pub optional: bool,
}

/// Everything a kind of chart needs, in one place.
#[derive(Debug, Clone, Copy)]
pub struct Conditions {
    /// Channels in binding order; each is bound to a different column.
    pub channels: &'static [ChannelCondition],
    /// Fewest rows.
    pub min_rows: u64,
    /// True if swapping the first two channels gives the same chart (only
    /// the binding with the lower column first is listed).
    pub symmetric: bool,
}

/// Measures usable as categories.
pub const CATEGORICAL: &[MeasureType] = &[MeasureType::Nominal, MeasureType::Ordinal];
/// Measures usable as amounts.
pub const QUANTITATIVE: &[MeasureType] = &[MeasureType::Quantitative];
/// Measures usable as time.
pub const TEMPORAL: &[MeasureType] = &[MeasureType::Temporal];

/// Default upper bound of missing values on a channel.
pub const MAX_MISSING_RATIO: f64 = 0.5;

impl Conditions {
    /// Lists candidate bindings from the schema, in column order.
    ///
    /// Columns are tried per channel by measure. A column of the right measure
    /// that fails its channel's schema conditions (cardinality, missing ratio)
    /// ends a binding there: that binding is listed so that building it gives
    /// the reason, but it is not extended further and it does not use up the
    /// room for bindings that pass. With too few rows, the empty binding alone
    /// is listed for the same reason. Passing and failing bindings are each
    /// capped at `MAX_CANDIDATES_PER_KIND`; passing ones come first.
    ///
    /// The ones beyond the caps are counted, up to `MAX_OMITTED_COUNT`
    /// (ADR-0016). Listing goes on until the passing bindings are full and the
    /// count is full too (so that failing bindings never crowd out passing
    /// ones), or until `MAX_LISTING_STEPS` column checks.
    pub fn candidates(&self, schema: &Schema) -> Candidates {
        if schema.row_count < self.min_rows {
            return Candidates {
                bindings: vec![Binding::default()],
                omitted: 0,
                at_least: false,
            };
        }
        // A required channel that no column can fill ends every binding
        // before it, so do not walk the channels after it.
        let depth = self
            .channels
            .iter()
            .position(|condition| {
                !condition.optional
                    && !schema
                        .columns
                        .iter()
                        .any(|profile| condition.measures.contains(&profile.measure))
            })
            .unwrap_or(self.channels.len());
        let mut found = Found {
            reachable: depth,
            ..Found::default()
        };
        let mut current = Binding::default();
        self.extend(schema, 0, &mut current, &mut found);
        found.passing.extend(found.failing);
        Candidates {
            bindings: found.passing,
            omitted: found.omitted,
            at_least: found.stopped || found.omitted >= MAX_OMITTED_COUNT,
        }
    }

    fn extend(&self, schema: &Schema, depth: usize, current: &mut Binding, found: &mut Found) {
        let Some(condition) = self.channels.get(depth) else {
            if !current.channels.is_empty() || self.channels.is_empty() {
                if found.passing.len() < MAX_CANDIDATES_PER_KIND {
                    found.passing.push(current.clone());
                } else {
                    found.omit();
                }
            }
            return;
        };
        if depth >= found.reachable {
            return;
        }
        for (index, profile) in schema.columns.iter().enumerate() {
            if found.done() {
                return;
            }
            found.steps += 1;
            if !condition.measures.contains(&profile.measure)
                || current.channels.values().any(|&used| used == index)
            {
                continue;
            }
            if self.symmetric
                && depth == 1
                && self
                    .channels
                    .first()
                    .and_then(|first| current.channels.get(&first.channel))
                    .is_some_and(|&first| index < first)
            {
                continue;
            }
            current.channels.insert(condition.channel, index);
            if check_channel(condition, index, profile).is_ok() {
                self.extend(schema, depth + 1, current, found);
            } else if found.failing.len() < MAX_CANDIDATES_PER_KIND {
                found.failing.push(current.clone());
            } else {
                found.omit();
            }
            current.channels.remove(&condition.channel);
        }
        if condition.optional && !found.done() {
            self.extend(schema, depth + 1, current, found);
        }
    }

    /// Checks the schema-level conditions of a binding: row count, and the
    /// measure, cardinality and missing ratio of every bound column, in
    /// channel order.
    pub fn check(&self, schema: &Schema, binding: &Binding) -> Result<(), Unrepresentable> {
        if schema.row_count < self.min_rows {
            return Err(Unrepresentable::NotEnoughRows {
                min: self.min_rows,
                actual: schema.row_count,
            });
        }
        for condition in self.channels {
            let Some(&column) = binding.channels.get(&condition.channel) else {
                if condition.optional {
                    continue;
                }
                return Err(Unrepresentable::UnboundChannel {
                    channel: condition.channel,
                });
            };
            let profile = schema
                .column(column)
                .ok_or(Unrepresentable::MissingColumn { column })?;
            check_channel(condition, column, profile)?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Found {
    passing: Vec<Binding>,
    failing: Vec<Binding>,
    /// Bindings beyond the caps, never built; at most `MAX_OMITTED_COUNT`.
    omitted: u64,
    /// Column checks so far.
    steps: u64,
    /// True once listing stopped before walking every combination.
    stopped: bool,
    /// Depth of the first required channel that no column can fill (the
    /// number of channels if there is none).
    reachable: usize,
}

impl Found {
    /// Counts a binding left out by the caps.
    fn omit(&mut self) {
        if self.omitted < MAX_OMITTED_COUNT {
            self.omitted += 1;
        }
    }

    /// True if listing should stop: the passing bindings and the count are
    /// both full, or the work is used up. Marks the listing as stopped early.
    fn done(&mut self) -> bool {
        let counted =
            self.passing.len() >= MAX_CANDIDATES_PER_KIND && self.omitted >= MAX_OMITTED_COUNT;
        if counted || self.steps >= MAX_LISTING_STEPS {
            self.stopped = true;
        }
        self.stopped
    }
}

fn check_channel(
    condition: &ChannelCondition,
    column: usize,
    profile: &ColumnProfile,
) -> Result<(), Unrepresentable> {
    if !condition.measures.contains(&profile.measure) {
        return Err(Unrepresentable::WrongMeasure { column });
    }
    if profile.cardinality > condition.max_cardinality {
        return Err(Unrepresentable::TooManyCategories {
            column,
            limit: condition.max_cardinality,
            actual: profile.cardinality,
        });
    }
    if profile.cardinality < condition.min_cardinality {
        return Err(Unrepresentable::TooFewCategories {
            column,
            min: condition.min_cardinality,
            actual: profile.cardinality,
        });
    }
    if profile.missing_ratio > condition.max_missing_ratio {
        return Err(Unrepresentable::TooManyMissing {
            column,
            limit: condition.max_missing_ratio,
            actual: profile.missing_ratio,
        });
    }
    Ok(())
}
