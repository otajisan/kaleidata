//! The basic chart rules and the evaluation of every candidate.
//!
//! Candidates are listed from the schema by measure only; the cardinality,
//! missing-ratio and row-count conditions are checked when building, so that
//! every rejected candidate gets a reason for the debug list.

mod conditions;
mod kinds;

use serde::{Deserialize, Serialize};

pub use conditions::{ChannelCondition, Conditions, MAX_MISSING_RATIO};
pub use kinds::{
    BarRule, BoxplotRule, BubbleRule, HeatmapRule, HistogramRule, LineRule, NestedTreemapRule,
    PieRule, ScatterRule, SeriesBarRule, SeriesLineRule, TableRule, TreemapRule,
};

use crate::limits::MAX_OMITTED_COUNT;
use crate::rank::rank;
use crate::rule::{Binding, ChartRule, Unrepresentable};
use crate::spec::{ChartKind, ChartSpec};
use crate::table::Table;

/// A candidate that was not turned into a chart, and why.
///
/// Holds column indexes only, never names or values (ADR-0001).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rejected {
    /// Kind of chart.
    pub kind: ChartKind,
    /// Column assignment that was tried.
    pub binding: Binding,
    /// Why it could not be drawn.
    pub reason: Unrepresentable,
}

/// Candidates of one kind that were left out by `MAX_CANDIDATES_PER_KIND`
/// and never tried (ADR-0016).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Omitted {
    /// Kind of chart.
    pub kind: ChartKind,
    /// How many were left out, counted up to `MAX_OMITTED_COUNT` per rule.
    pub count: u64,
    /// True if a rule stopped counting at `MAX_OMITTED_COUNT`, so that there
    /// may be more than `count`.
    pub at_least: bool,
}

/// The result of trying every candidate of every basic rule.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    /// Charts that can be drawn, in gallery order (`rank`, ADR-0007). Every
    /// spec passed `ChartSpec::validate`.
    pub specs: Vec<ChartSpec>,
    /// Candidates that could not be drawn, by kind and then in the order the
    /// rule listed them.
    pub rejected: Vec<Rejected>,
    /// Kinds with candidates that were left out and never tried, in rule
    /// order. Kinds with none are not listed.
    pub omitted: Vec<Omitted>,
}

impl std::fmt::Debug for Evaluation {
    // Specs hold user data; show counts only.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evaluation")
            .field("specs", &self.specs.len())
            .field("rejected", &self.rejected)
            .field("omitted", &self.omitted)
            .finish()
    }
}

/// The basic rules, in the order their candidates are tried. `seed` drives scatter sampling.
pub fn basic_rules(seed: u64) -> Vec<Box<dyn ChartRule>> {
    vec![
        Box::new(TableRule),
        Box::new(BarRule),
        Box::new(LineRule),
        Box::new(ScatterRule { seed }),
        Box::new(PieRule),
        Box::new(HeatmapRule),
        Box::new(HistogramRule),
        Box::new(BoxplotRule),
        Box::new(SeriesBarRule),
        Box::new(SeriesLineRule),
        Box::new(BubbleRule { seed }),
        Box::new(TreemapRule),
        Box::new(NestedTreemapRule),
    ]
}

/// Lists the candidates of every basic rule, builds each one and orders the
/// charts for the gallery (`rank`, ADR-0007).
pub fn evaluate(table: &Table, seed: u64) -> Evaluation {
    let mut built_specs = Vec::new();
    let mut rejected = Vec::new();
    let mut omitted: Vec<Omitted> = Vec::new();
    for rule in basic_rules(seed) {
        let candidates = rule.candidates(&table.schema);
        if candidates.omitted > 0 {
            let at_least = candidates.omitted >= MAX_OMITTED_COUNT;
            match omitted.iter_mut().find(|o| o.kind == rule.kind()) {
                Some(entry) => {
                    entry.count = entry.count.saturating_add(candidates.omitted);
                    entry.at_least |= at_least;
                }
                None => omitted.push(Omitted {
                    kind: rule.kind(),
                    count: candidates.omitted,
                    at_least,
                }),
            }
        }
        for binding in candidates.bindings {
            let built = rule.build(table, &binding).and_then(|spec| {
                spec.validate()
                    .map(|()| spec)
                    .map_err(|_| Unrepresentable::InvalidSpec)
            });
            match built {
                Ok(spec) => built_specs.push((spec, binding)),
                Err(reason) => rejected.push(Rejected {
                    kind: rule.kind(),
                    binding,
                    reason,
                }),
            }
        }
    }
    let specs = rank(built_specs, &table.schema);
    Evaluation {
        specs,
        rejected,
        omitted,
    }
}
