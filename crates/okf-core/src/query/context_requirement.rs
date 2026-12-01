use super::super::context_predicate::Truth;
use super::super::definition::{Assertion, CountUnit, Empty, QueryDefinition, Requirement};
use super::super::evidence::{Requirement as Outcome, Satisfaction};
use super::super::section::SectionIndex;
use super::graph::{Graph, Locator, OccurrenceKey, Origin, Population};
use super::observation::{Causes, Uses};
use super::plan::assertion_predicates;
use super::section_request;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    Concept(Locator),
    Passage(Locator, Option<(usize, usize)>),
    Occurrence(OccurrenceKey),
    Unresolved(OccurrenceKey),
    UnresolvedPassage(Option<Locator>, Option<OccurrenceKey>, String),
}

#[derive(Clone, Copy, Default)]
struct Evidence {
    membership: Truth,
    witness: Truth,
    counterexample: Truth,
}

impl Evidence {
    fn new(membership: Truth, predicate: Truth) -> Self {
        Self {
            membership,
            witness: membership.and(predicate),
            counterexample: membership.and(predicate.not()),
        }
    }

    fn union(&mut self, other: Self) {
        self.membership = self.membership.or(other.membership);
        self.witness = self.witness.or(other.witness);
        self.counterexample = self.counterexample.or(other.counterexample);
    }
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    lower: usize,
    upper: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Summary {
    definite_members: usize,
    possible_members: usize,
    definite_witnesses: usize,
    possible_witnesses: usize,
    definite_counterexamples: usize,
    possible_counterexamples: usize,
    remainder: bool,
}

impl Summary {
    fn observe(&mut self, evidence: Evidence) {
        self.definite_members += usize::from(evidence.membership == Truth::True);
        self.possible_members += usize::from(evidence.membership != Truth::False);
        self.definite_witnesses += usize::from(evidence.witness == Truth::True);
        self.possible_witnesses += usize::from(evidence.witness != Truth::False);
        self.definite_counterexamples += usize::from(evidence.counterexample == Truth::True);
        self.possible_counterexamples += usize::from(evidence.counterexample != Truth::False);
    }

    fn bounds(self) -> Bounds {
        Bounds {
            lower: self.definite_witnesses,
            upper: (!self.remainder).then_some(self.possible_witnesses),
        }
    }

    fn outcome(self, assertion: &Assertion, empty: Empty) -> Satisfaction {
        use Satisfaction::*;
        match assertion {
            Assertion::Any(_) => {
                if self.definite_witnesses > 0 {
                    Passed
                } else if self.remainder || self.possible_witnesses > 0 {
                    Unknown
                } else {
                    Failed
                }
            }
            Assertion::None(_) => {
                if self.definite_witnesses > 0 {
                    Failed
                } else if self.remainder || self.possible_witnesses > 0 {
                    Unknown
                } else {
                    Passed
                }
            }
            Assertion::All(_) => {
                if self.definite_counterexamples > 0 {
                    Failed
                } else if self.remainder || self.possible_counterexamples > 0 {
                    Unknown
                } else if matches!(empty, Empty::Pass) || self.definite_members > 0 {
                    Passed
                } else if self.possible_members == 0 {
                    Failed
                } else {
                    Unknown
                }
            }
            Assertion::Count(count) => {
                let Bounds { lower, upper } = self.bounds();
                if count.max.is_some_and(|max| lower > max)
                    || count.min.zip(upper).is_some_and(|(min, upper)| upper < min)
                {
                    Failed
                } else if count.min.is_none_or(|min| lower >= min)
                    && count
                        .max
                        .is_none_or(|max| upper.is_some_and(|upper| upper <= max))
                {
                    Passed
                } else {
                    Unknown
                }
            }
        }
    }

    fn json(self) -> Value {
        let Bounds { lower, upper } = self.bounds();
        json!({
            "definite_members":self.definite_members,
            "possible_members":if self.remainder {None} else {Some(self.possible_members)},
            "definite_witnesses":self.definite_witnesses,
            "possible_witnesses":if self.remainder {None} else {Some(self.possible_witnesses)},
            "definite_counterexamples":self.definite_counterexamples,
            "possible_counterexamples":if self.remainder {None} else {Some(self.possible_counterexamples)},
            "lower":lower,"upper":upper,"unexamined":self.remainder,
        })
    }
}

pub(super) fn evaluate(
    graph: &mut Graph<'_>,
    definition: &QueryDefinition,
    populations: &BTreeMap<String, Population>,
) -> Vec<(Outcome, Causes, Uses)> {
    definition
        .requirements()
        .iter()
        .map(|requirement| {
            let population = &populations[&requirement.in_];
            let (status, evidence, causes) = if let Some(parent) = &requirement.for_each {
                per_parent(
                    graph,
                    definition,
                    requirement,
                    population,
                    parent,
                    &populations[parent],
                )
            } else {
                let (summary, causes) = summarize(graph, definition, requirement, population, None);
                (
                    summary.outcome(&requirement.assert, requirement.empty),
                    summary.json(),
                    causes,
                )
            };
            let outcome = Outcome {
                id: format!("authored:{}", requirement.id),
                rule: requirement.id.clone(),
                population: json!({"in":requirement.in_,"for_each":requirement.for_each}),
                status,
                evidence,
                diagnostic_ids: Vec::new(),
            };
            let causes = if status == Satisfaction::Unknown {
                causes
            } else {
                Causes::new()
            };
            (outcome, causes, std::mem::take(&mut graph.uses))
        })
        .collect()
}

fn per_parent(
    graph: &mut Graph<'_>,
    definition: &QueryDefinition,
    requirement: &Requirement,
    population: &Population,
    parent_id: &str,
    parents: &Population,
) -> (Satisfaction, Value, Causes) {
    let mut parent_membership = BTreeMap::<Locator, Truth>::new();
    let mut unknown_coverage = parents.remainder.is_partial(None);
    let mut causes = parents.remainder.causes(None);
    let mut parent_causes = BTreeMap::<Locator, Causes>::new();
    for candidate in parents.candidates.values() {
        if let Some(locator) = &candidate.locator {
            parent_membership
                .entry(locator.clone())
                .and_modify(|observed| *observed = observed.or(candidate.membership))
                .or_insert(candidate.membership);
            if candidate.membership == Truth::Unknown {
                parent_causes
                    .entry(locator.clone())
                    .or_default()
                    .extend(candidate.causes.iter().cloned());
            }
        } else if candidate.membership == Truth::Unknown {
            unknown_coverage = true;
            causes.extend(candidate.causes.iter().cloned());
        }
    }
    let mut obligations = Vec::new();
    let mut status = Satisfaction::Passed;
    for (source, membership) in parent_membership {
        match membership {
            Truth::False => {}
            Truth::Unknown => {
                unknown_coverage = true;
                causes.extend(parent_causes.remove(&source).unwrap_or_default());
            }
            Truth::True => {
                let origin = Origin {
                    branch: parent_id.into(),
                    source,
                };
                let (summary, origin_causes) =
                    summarize(graph, definition, requirement, population, Some(&origin));
                let result = summary.outcome(&requirement.assert, requirement.empty);
                if result == Satisfaction::Unknown {
                    causes.extend(origin_causes);
                }
                status = combine(status, result);
                obligations
                    .push(json!({"origin":origin,"status":result,"evidence":summary.json()}));
            }
        }
    }
    if unknown_coverage {
        status = combine(status, Satisfaction::Unknown);
        obligations
            .push(json!({"status":Satisfaction::Unknown,"reason":"parent-coverage-unknown"}));
    } else if obligations.is_empty() && matches!(requirement.empty, Empty::Fail) {
        status = Satisfaction::Failed;
    }
    (
        status,
        json!({"obligations":obligations,"parent_coverage":if unknown_coverage {"partial"} else {"complete"}}),
        causes,
    )
}

pub(super) fn combine(left: Satisfaction, right: Satisfaction) -> Satisfaction {
    use Satisfaction::*;
    match (left, right) {
        (Failed, _) | (_, Failed) => Failed,
        (Unknown, _) | (_, Unknown) => Unknown,
        (Passed, _) | (_, Passed) => Passed,
        _ => NotApplicable,
    }
}

fn summarize(
    graph: &mut Graph<'_>,
    definition: &QueryDefinition,
    requirement: &Requirement,
    population: &Population,
    origin: Option<&Origin>,
) -> (Summary, Causes) {
    let predicate = assertion_predicates(&requirement.assert);
    let unit = if let Assertion::Count(count) = &requirement.assert {
        count.unit
    } else {
        CountUnit::Concept
    };
    let mut examined = BTreeMap::<Unit, Evidence>::new();
    let remainder = population.remainder.is_partial(origin);
    let mut causes = population.remainder.causes(origin);
    for candidate in population.candidates.values() {
        let mut membership = origin.map_or(candidate.membership, |origin| {
            candidate.origins.get(origin).copied().unwrap_or_default()
        });
        if unit == CountUnit::Occurrence {
            membership = origin.map_or(candidate.occurrence_membership, |origin| {
                candidate
                    .occurrence_origins
                    .get(origin)
                    .copied()
                    .unwrap_or_default()
            });
        }
        if membership == Truth::False {
            continue;
        }
        let results = match unit {
            CountUnit::Concept => match &candidate.locator {
                Some(locator) => vec![Unit::Concept(locator.clone())],
                None => candidate
                    .terminal
                    .as_ref()
                    .map(|edge| Unit::Unresolved(edge.occurrence.key.clone()))
                    .into_iter()
                    .collect(),
            },
            CountUnit::Occurrence => candidate
                .terminal
                .as_ref()
                .map(|edge| Unit::Occurrence(edge.occurrence.key.clone()))
                .into_iter()
                .collect(),
            CountUnit::Passage => {
                let mut passages = Vec::new();
                let locator = candidate.locator.as_ref();
                let document = locator.and_then(|locator| graph.read(locator).ok());
                let index = document
                    .as_ref()
                    .map(|document| SectionIndex::new(&document.concept.body));
                for selection in definition.selections().iter().filter(|selection| {
                    selection.from == requirement.in_ && selection.section.is_some()
                }) {
                    let requested = section_request(selection, candidate);
                    match (requested, &index, locator) {
                        (Ok(section), Some(index), Some(locator)) => {
                            let span = if section.body {
                                Some(None)
                            } else {
                                index
                                    .by_reference(
                                        section.fragment.as_deref(),
                                        section.titles.as_deref(),
                                    )
                                    .ok()
                                    .map(|span| {
                                        let range = span.bytes();
                                        Some((range.start, range.end))
                                    })
                            };
                            if let Some(span) = span {
                                passages.push(Unit::Passage(locator.clone(), span));
                            }
                        }
                        (Err(gap), _, _)
                            if gap.status == super::super::evidence::ReadStatus::Failed => {}
                        _ => {
                            passages.push(Unit::UnresolvedPassage(
                                locator.cloned(),
                                candidate
                                    .terminal
                                    .as_ref()
                                    .map(|edge| edge.occurrence.key.clone()),
                                selection.id.clone(),
                            ));
                        }
                    }
                }
                passages
            }
        };
        if results.is_empty() {
            continue;
        }
        let evaluated = if predicate.is_empty() {
            Truth::True
        } else if let Some(locator) = &candidate.locator {
            let (evaluation, details) = graph.evaluate_document(predicate, locator);
            causes.extend(details);
            graph.explain(|| json!({
                "requirement":requirement.id,"endpoint":locator,"origin":origin,
                "membership":membership,"predicate":evaluation.truth,"details":evaluation.reasons,
            }));
            evaluation.truth
        } else {
            Truth::Unknown
        };
        if membership == Truth::Unknown {
            let affects_settlement = match requirement.assert {
                Assertion::All(_) => {
                    !matches!(requirement.empty, Empty::Pass) || evaluated != Truth::True
                }
                _ => evaluated != Truth::False,
            };
            if affects_settlement {
                causes.extend(candidate.causes.iter().cloned());
            }
        }
        for unit in results {
            let membership = if matches!(unit, Unit::UnresolvedPassage(..)) {
                membership.and(Truth::Unknown)
            } else {
                membership
            };
            examined
                .entry(unit)
                .or_default()
                .union(Evidence::new(membership, evaluated));
        }
    }
    let mut summary = Summary {
        remainder,
        ..Summary::default()
    };
    for evidence in examined.into_values() {
        summary.observe(evidence);
    }
    (summary, causes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uncertain_membership_never_proves_a_witness_or_counterexample() {
        let mut summary = Summary::default();
        summary.observe(Evidence::new(Truth::Unknown, Truth::False));
        assert_eq!(
            summary.outcome(&Assertion::All(vec![]), Empty::Pass),
            Satisfaction::Unknown
        );
        assert_eq!(
            summary.outcome(&Assertion::Any(vec![]), Empty::Fail),
            Satisfaction::Failed
        );
        let mut summary = Summary::default();
        summary.observe(Evidence::new(Truth::Unknown, Truth::True));
        assert_eq!(
            summary.outcome(&Assertion::Any(vec![]), Empty::Fail),
            Satisfaction::Unknown
        );
        assert_eq!(
            summary.outcome(&Assertion::None(vec![]), Empty::Fail),
            Satisfaction::Unknown
        );
        assert_eq!(
            summary.outcome(&Assertion::All(vec![]), Empty::Fail),
            Satisfaction::Unknown
        );
        assert_eq!(
            summary.outcome(&Assertion::All(vec![]), Empty::Pass),
            Satisfaction::Passed
        );
        assert_eq!(summary.bounds().lower, 0);
        assert_eq!(summary.bounds().upper, Some(1));
    }

    #[test]
    fn existential_and_count_minimum_can_pass_on_partial_evidence() {
        let mut summary = Summary {
            remainder: true,
            ..Summary::default()
        };
        summary.observe(Evidence::new(Truth::True, Truth::True));
        assert_eq!(
            summary.outcome(&Assertion::Any(vec![]), Empty::Fail),
            Satisfaction::Passed
        );
        assert_eq!(
            summary.outcome(&Assertion::None(vec![]), Empty::Fail),
            Satisfaction::Failed
        );
        assert_eq!(summary.bounds().lower, 1);
        assert_eq!(summary.bounds().upper, None);
    }
}
