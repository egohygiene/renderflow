//! Bounded read-only route comparison for a finite Studio selection.
//! Each source represents an independently retained original. Graph scores
//! describe the transformations only, not the capture quality of the originals.
use super::derivative_path::derivative_edge_identity;
use super::{
    DerivativePathConstraints, DerivativePathError, DerivativePathEvidence,
    DerivativePathPolicy, Format, SelectedDerivativePath, TransformGraph,
};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy)]
pub struct Original<'a> {
    pub id: &'a str,
    pub format: Format,
}

#[derive(Debug, Serialize)]
pub struct Route {
    pub target: String,
    pub original: String,
    pub source_format: String,
    pub eligible_originals: usize,
    pub evidence: DerivativePathEvidence,
    pub edges: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub schema_version: &'static str,
    pub routes: Vec<Route>,
    pub unreachable: Vec<String>,
    pub execution_authorized: bool,
}

struct Choice<'a> {
    original: Original<'a>,
    selected: SelectedDerivativePath,
}

impl Choice<'_> {
    // Same fidelity-first order as a single derivative search. Compare
    // identities directly, before any JSON escaping of the path vector.
    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        let a = &self.selected.evidence;
        let b = &other.selected.evidence;
        b.total_quality.total_cmp(&a.total_quality)
            .then_with(|| a.hops.cmp(&b.hops))
            .then_with(|| a.optimization_cost.total_cmp(&b.optimization_cost))
            .then_with(|| self.selected.path.steps.iter().map(derivative_edge_identity)
                .cmp(other.selected.path.steps.iter().map(derivative_edge_identity)))
            .then_with(|| self.original.id.cmp(other.original.id))
    }
}

impl TransformGraph {
    /// Use a graph already filtered to the reviewed providers. Search limits
    /// apply to every original/target pair. Exhaustion invalidates the whole
    /// preview, including any provisional winner found for a different source.
    pub fn studio_routes(
        &self,
        originals: &[Original<'_>],
        targets: &[Format],
        policy: &DerivativePathPolicy,
    ) -> Result<Preview, DerivativePathError> {
        let bad = |message: &str| DerivativePathError::InvalidPolicy(message.into());
        if !(1..=8).contains(&originals.len()) || !(1..=64).contains(&targets.len())
            || policy.max_candidates > 10_000 || policy.max_hops > 16 {
            return Err(bad("Studio permits 1..8 originals, 1..64 targets, 16 hops and 10000 candidates per pair"));
        }
        let mut ids = HashSet::new();
        if originals.iter().any(|o| o.id.is_empty() || o.id.len() > 80
            || !o.id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !ids.insert(o.id))
            || targets.iter().collect::<HashSet<_>>().len() != targets.len() {
            return Err(bad("distinct original IDs and target formats required"));
        }

        let mut report = Preview {
            schema_version: "renderflow.studio-routes/v1",
            routes: Vec::new(),
            unreachable: Vec::new(),
            execution_authorized: false,
        };
        let mut ordered = targets.to_vec();
        ordered.sort_by_key(ToString::to_string);
        for target in ordered {
            let mut choices = Vec::new();
            for &original in originals {
                if let Some(selected) = self.select_derivative_path(
                    original.format, target, &DerivativePathConstraints::default(), policy,
                )? {
                    choices.push(Choice { original, selected });
                }
            }
            let eligible_originals = choices.len();
            let Some(winner) = choices.into_iter().min_by(Choice::compare) else {
                report.unreachable.push(target.to_string());
                continue;
            };
            report.routes.push(Route {
                target: target.to_string(),
                original: winner.original.id.into(),
                source_format: winner.original.format.to_string(),
                eligible_originals,
                edges: winner.selected.path.steps.iter().map(derivative_edge_identity).collect(),
                evidence: winner.selected.evidence,
            });
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::TransformEdge;

    fn graph() -> TransformGraph {
        use Format::*;
        let mut graph = TransformGraph::new();
        for (from, to, cost, quality) in [
            (Wav, Flac, 1.0, 1.0), (Flac, Wav, 0.0, 1.0),
            (Flac, Mp3, 2.0, 0.95), (Flac, Opus, 2.0, 0.98),
            (Aiff, Mp3, 1.0, 0.87),
        ] {
            graph.add_transform(TransformEdge::new(from, to, cost, quality));
        }
        graph
    }

    const SOURCES: [Original<'static>; 2] = [
        Original { id: "mix", format: Format::Wav },
        Original { id: "alternate", format: Format::Aiff },
    ];

    #[test]
    fn competition_favors_fidelity_and_forbids_round_trips() {
        let policy = DerivativePathPolicy::default();
        for order in [SOURCES, [SOURCES[1], SOURCES[0]]] {
            let p = graph().studio_routes(&order, &[Format::Wav, Format::Mp3], &policy).unwrap();
            let mp3 = &p.routes[0];
            assert_eq!((mp3.original.as_str(), mp3.eligible_originals), ("mix", 2));
            assert_eq!(mp3.edges.len(), 2);
            assert!((mp3.evidence.cumulative_loss - 0.05).abs() < 1e-6);
            assert_eq!(p.routes[1].evidence.hops, 0);
            assert!(!p.execution_authorized);
        }
    }

    #[test]
    fn refuse_incomplete_search_and_distinguish_loss_exclusions() {
        let mut policy = DerivativePathPolicy { max_loss: Some(0.04), ..Default::default() };
        let p = graph().studio_routes(&SOURCES, &[Format::Mp3], &policy).unwrap();
        assert_eq!(p.unreachable, ["mp3"]);
        policy.max_candidates = 1;
        assert!(matches!(
            graph().studio_routes(&SOURCES, &[Format::Mp3], &policy),
            Err(DerivativePathError::CandidateLimitExceeded { .. })
        ));
    }
}
