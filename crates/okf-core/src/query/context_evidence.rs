use super::super::engine::LocalFailure;
use super::super::evidence::{DependencyKind, Diagnostic, Membership, QueryResult};
use super::graph::Locator;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Cause {
    pub code: String,
    message: String,
    retryable: bool,
    subject: Option<String>,
}

pub(super) type Causes = BTreeSet<Cause>;

impl Cause {
    pub fn scoped(failure: &LocalFailure, subject: String) -> Self {
        Self {
            code: failure.code.clone(),
            message: failure.message.clone(),
            retryable: failure.retryable,
            subject: Some(subject),
        }
    }

    pub fn source(failure: &LocalFailure, source: &Locator) -> Self {
        let subject = if failure.code == "lock-busy" {
            bundle_locator(source.bundle())
        } else {
            source.locator()
        };
        Self::scoped(failure, subject)
    }

    pub fn generic(code: &str) -> Self {
        Self {
            code: code.into(),
            message: "Population membership remains unexamined".into(),
            retryable: false,
            subject: None,
        }
    }

    pub fn attribute(name: &str, location: &str, reason: &str, source: String) -> Self {
        Self {
            code: "edge-attribute-unavailable".into(),
            message: format!("Cannot represent edge attribute {name:?} at {location} ({reason})"),
            retryable: false,
            subject: Some(source),
        }
    }

    pub fn predicate(code: &str, field: &str, source: &Locator) -> Self {
        Self {
            code: code.into(),
            message: format!("Cannot establish predicate value for {field:?}"),
            retryable: false,
            subject: Some(source.locator()),
        }
    }
}

pub(super) fn link_causes(result: &mut QueryResult, rule: &str, causes: &Causes) -> Vec<String> {
    let mut ids = Vec::with_capacity(causes.len());
    for cause in causes {
        let subject = cause.subject.as_deref().unwrap_or(rule);
        if let Some(record) = result.diagnostics.iter_mut().find(|record| {
            record.code == cause.code
                && record.message == cause.message
                && record.retryable == cause.retryable
                && record.affected.iter().any(|id| id == subject)
        }) {
            if !record.affected.iter().any(|id| id == rule) {
                record.affected.push(rule.into());
            }
            ids.push(record.id.clone());
        } else {
            let id = format!("diagnostic-{}", result.diagnostics.len() + 1);
            let mut affected = vec![subject.into()];
            if subject != rule {
                affected.push(rule.into());
            }
            result.diagnostics.push(Diagnostic {
                id: id.clone(),
                code: cause.code.clone(),
                message: cause.message.clone(),
                retryable: cause.retryable,
                affected,
            });
            ids.push(id);
        }
    }
    ids
}

fn bundle_locator(bundle: Option<&str>) -> String {
    bundle.unwrap_or("primary").into()
}

#[derive(Clone, Default)]
pub(super) struct Uses {
    sources: BTreeSet<(DependencyKind, String)>,
    inventories: BTreeSet<String>,
}

impl Uses {
    pub fn document(&mut self, source: &Locator) {
        self.sources
            .insert((DependencyKind::Document, source.locator()));
        self.scope(source.bundle());
    }

    pub fn scope(&mut self, bundle: Option<&str>) {
        self.sources
            .insert((DependencyKind::Selection, bundle_locator(bundle)));
    }

    pub fn manifest(&mut self, bundle: Option<&str>) {
        self.scope(bundle);
        self.sources.insert((
            DependencyKind::Manifest,
            format!(
                "{}/{}",
                bundle_locator(bundle),
                crate::bundle::manifest::FILENAME
            ),
        ));
    }

    pub fn ontology(&mut self, bundle: Option<&str>) {
        self.manifest(bundle);
        self.sources.insert((
            DependencyKind::Ontology,
            format!("{}/ontology", bundle_locator(bundle)),
        ));
    }

    pub fn inventory(&mut self, id: String) {
        self.inventories.insert(id);
    }

    pub fn extend(&mut self, other: &Self) {
        self.sources.extend(other.sources.iter().cloned());
        self.inventories.extend(other.inventories.iter().cloned());
    }
}

#[derive(Default)]
pub(super) struct Consumers {
    sources: BTreeMap<(DependencyKind, String), BTreeSet<String>>,
    inventories: BTreeMap<String, BTreeSet<String>>,
}

impl Consumers {
    pub fn add(&mut self, rule: &str, usage: &Uses) {
        for source in &usage.sources {
            self.sources
                .entry(source.clone())
                .or_default()
                .insert(rule.into());
        }
        for inventory in &usage.inventories {
            self.inventories
                .entry(inventory.clone())
                .or_default()
                .insert(rule.into());
        }
    }

    pub fn apply(
        &self,
        sources: &mut [super::super::evidence::Dependency],
        inventories: &mut [Membership],
    ) {
        for source in sources {
            let kind = match source.kind {
                DependencyKind::Absence => DependencyKind::Document,
                other => other,
            };
            if let Some(consumers) = self.sources.get(&(kind, source.locator.clone())) {
                source.consumers = consumers.iter().cloned().collect();
            }
        }
        for inventory in inventories {
            if let Some(consumers) = self.inventories.get(&inventory.id) {
                inventory.consumers = consumers.iter().cloned().collect();
            }
        }
    }
}
