//! The basic chart rules and the evaluation of every candidate.
//!
//! Candidates are listed from the schema by measure only; the cardinality,
//! missing-ratio and row-count conditions are checked when building, so that
//! every rejected candidate gets a reason for the debug list.

mod conditions;
mod kinds;

use serde::{Deserialize, Serialize};

pub use conditions::{ChannelCondition, Conditions, MAX_MISSING_RATIO};
pub use kinds::{BarRule, HeatmapRule, LineRule, PieRule, ScatterRule, TableRule};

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

/// The result of trying every candidate of every basic rule.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    /// Charts that can be drawn, by kind and then by column order. Every spec
    /// passed `ChartSpec::validate`.
    pub specs: Vec<ChartSpec>,
    /// Candidates that could not be drawn, in the same order.
    pub rejected: Vec<Rejected>,
}

impl std::fmt::Debug for Evaluation {
    // Specs hold user data; show counts only.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evaluation")
            .field("specs", &self.specs.len())
            .field("rejected", &self.rejected)
            .finish()
    }
}

/// The six basic rules, in gallery order. `seed` drives scatter sampling.
pub fn basic_rules(seed: u64) -> Vec<Box<dyn ChartRule>> {
    vec![
        Box::new(TableRule),
        Box::new(BarRule),
        Box::new(LineRule),
        Box::new(ScatterRule { seed }),
        Box::new(PieRule),
        Box::new(HeatmapRule),
    ]
}

/// Lists the candidates of every basic rule and builds each one.
///
/// Ordering is simple (kind, then column order); scoring comes in M2.
pub fn evaluate(table: &Table, seed: u64) -> Evaluation {
    let mut specs = Vec::new();
    let mut rejected = Vec::new();
    for rule in basic_rules(seed) {
        for binding in rule.candidates(&table.schema) {
            let built = rule.build(table, &binding).and_then(|spec| {
                spec.validate()
                    .map(|()| spec)
                    .map_err(|_| Unrepresentable::InvalidSpec)
            });
            match built {
                Ok(spec) => specs.push(spec),
                Err(reason) => rejected.push(Rejected {
                    kind: rule.kind(),
                    binding,
                    reason,
                }),
            }
        }
    }
    Evaluation { specs, rejected }
}
