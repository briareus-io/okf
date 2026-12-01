use super::{
    Coverage, Dependency, DependencyKind, Execution, Membership, QueryBaseline, ScopeObservation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComparisonStatus {
    Matched,
    Changed,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonComponent {
    kind: String,
    identity: Value,
    status: ComparisonStatus,
}

impl ComparisonComponent {
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn identity(&self) -> &Value {
        &self.identity
    }
    pub fn status(&self) -> ComparisonStatus {
        self.status
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineComparison {
    pub(super) status: ComparisonStatus,
    pub(super) components: Vec<ComparisonComponent>,
}

impl BaselineComparison {
    pub fn status(&self) -> ComparisonStatus {
        self.status
    }
    pub fn components(&self) -> &[ComparisonComponent] {
        &self.components
    }

    pub(super) fn recompute_status(&self) -> ComparisonStatus {
        aggregate(&self.components)
    }
}

/// Compare observations under the evaluation binding. A known change takes precedence over
/// unknown evidence. Equal partial observations never establish complete agreement.
pub fn compare_baseline(expected: &QueryBaseline, actual: &QueryBaseline) -> BaselineComparison {
    let mut components = Vec::new();
    let expected_usable = expected.is_usable();
    let actual_usable = actual.is_usable();
    let mut add = |kind: &str, identity: Value, status| {
        components.push(ComparisonComponent {
            kind: kind.into(),
            identity,
            status,
        });
    };
    let prior = &expected.query;
    let current = &actual.query;
    add(
        "request",
        Value::Null,
        comparison_status(
            (&prior.kind, &prior.owner, &prior.name)
                == (&current.kind, &current.owner, &current.name),
        ),
    );
    add(
        "definition",
        Value::Null,
        comparison_status(
            prior.evaluation_definition_sha256 == current.evaluation_definition_sha256,
        ),
    );
    add(
        "start",
        Value::Null,
        comparison_status(prior.start == current.start),
    );
    add(
        "inputs",
        Value::Null,
        comparison_status(prior.inputs_sha256 == current.inputs_sha256),
    );

    let mut scope = BTreeMap::new();
    for row in &expected.scope {
        scope.entry(&row.bundle).or_insert((None, None)).0 = Some(row);
    }
    for row in &actual.scope {
        scope.entry(&row.bundle).or_insert((None, None)).1 = Some(row);
    }
    for (identity, (prior, current)) in scope {
        add(
            "selection",
            serde_json::json!(identity),
            match (prior, current) {
                (Some(prior), Some(current)) => scope_status(prior, current),
                (None, None) => unreachable!(),
                _ => ComparisonStatus::Changed,
            },
        );
    }

    let mut dependencies = BTreeMap::new();
    for row in &expected.dependencies {
        dependencies
            .entry(dependency_key(row))
            .or_insert((None, None))
            .0 = Some(row);
    }
    for row in &actual.dependencies {
        dependencies
            .entry(dependency_key(row))
            .or_insert((None, None))
            .1 = Some(row);
    }
    for ((kind, locator), (prior, current)) in dependencies {
        let status = match (prior, current) {
            (Some(prior), Some(current)) => dependency_status(prior, current),
            (Some(row), None) => missing_status(actual, row.checked()),
            (None, Some(row)) => missing_status(expected, row.checked()),
            (None, None) => unreachable!(),
        };
        add(
            "dependency",
            serde_json::json!({"kind":kind,"locator":locator}),
            status,
        );
    }

    let mut membership = BTreeMap::new();
    for row in &expected.membership {
        membership.entry(&row.id).or_insert((None, None)).0 = Some(row);
    }
    for row in &actual.membership {
        membership.entry(&row.id).or_insert((None, None)).1 = Some(row);
    }
    for (identity, (prior, current)) in membership {
        let status = match (prior, current) {
            (Some(prior), Some(current)) => membership_status(prior, current),
            (Some(row), None) => missing_status(actual, row.coverage == Coverage::Complete),
            (None, Some(row)) => missing_status(expected, row.coverage == Coverage::Complete),
            (None, None) => unreachable!(),
        };
        add("membership", serde_json::json!(identity), status);
    }

    let mut passages = BTreeMap::new();
    for row in &expected.passages {
        passages
            .entry((&row.source, &row.selector))
            .or_insert((None, None))
            .0 = Some(row);
    }
    for row in &actual.passages {
        passages
            .entry((&row.source, &row.selector))
            .or_insert((None, None))
            .1 = Some(row);
    }
    for ((source, selector), (prior, current)) in passages {
        let status = match (prior, current) {
            (Some(prior), Some(current)) => comparison_status(
                (&prior.payload_sha256, prior.bytes) == (&current.payload_sha256, current.bytes),
            ),
            (Some(_), None) if actual_usable => ComparisonStatus::Changed,
            (None, Some(_)) if expected_usable => ComparisonStatus::Changed,
            _ => ComparisonStatus::Unknown,
        };
        add(
            "passage",
            serde_json::json!({"source":source,"selector":selector}),
            status,
        );
    }

    add(
        "coverage",
        Value::Null,
        if expected_usable && actual_usable {
            ComparisonStatus::Matched
        } else {
            ComparisonStatus::Unknown
        },
    );
    BaselineComparison {
        status: aggregate(&components),
        components,
    }
}

pub(super) fn dependency_key(dependency: &Dependency) -> (DependencyKind, &str) {
    let kind = match dependency.kind {
        DependencyKind::Absence => DependencyKind::Document,
        kind => kind,
    };
    (kind, dependency.locator.as_str())
}

fn scope_status(prior: &ScopeObservation, current: &ScopeObservation) -> ComparisonStatus {
    if prior.requested_version != current.requested_version {
        return ComparisonStatus::Changed;
    }
    if !prior.available || !current.available {
        return ComparisonStatus::Unknown;
    }
    comparison_status(
        (
            &prior.observed_version,
            &prior.root_binding,
            &prior.selection_sha256,
        ) == (
            &current.observed_version,
            &current.root_binding,
            &current.selection_sha256,
        ),
    )
}

fn dependency_status(prior: &Dependency, current: &Dependency) -> ComparisonStatus {
    if !prior.checked() || !current.checked() {
        return ComparisonStatus::Unknown;
    }
    comparison_status((prior.state, binding(prior)) == (current.state, binding(current)))
}

fn binding(observation: &Dependency) -> Option<&str> {
    match observation.kind {
        DependencyKind::Document | DependencyKind::Absence => observation.raw_sha256.as_deref(),
        _ => observation
            .semantic_sha256
            .as_deref()
            .or(observation.raw_sha256.as_deref()),
    }
}

fn membership_status(prior: &Membership, current: &Membership) -> ComparisonStatus {
    if (&prior.population, &prior.bundle, &prior.selector)
        != (&current.population, &current.bundle, &current.selector)
    {
        return ComparisonStatus::Changed;
    }
    if prior.coverage != Coverage::Complete || current.coverage != Coverage::Complete {
        return ComparisonStatus::Unknown;
    }
    comparison_status(prior.inventory_sha256 == current.inventory_sha256)
}

fn missing_status(baseline: &QueryBaseline, established: bool) -> ComparisonStatus {
    if established
        && baseline.coverage.execution == Execution::Completed
        && baseline.coverage.examination == Coverage::Complete
    {
        ComparisonStatus::Changed
    } else {
        ComparisonStatus::Unknown
    }
}

fn comparison_status(matches: bool) -> ComparisonStatus {
    if matches {
        ComparisonStatus::Matched
    } else {
        ComparisonStatus::Changed
    }
}

fn aggregate(components: &[ComparisonComponent]) -> ComparisonStatus {
    if components
        .iter()
        .any(|component| component.status == ComparisonStatus::Changed)
    {
        ComparisonStatus::Changed
    } else if components
        .iter()
        .any(|component| component.status == ComparisonStatus::Unknown)
    {
        ComparisonStatus::Unknown
    } else {
        ComparisonStatus::Matched
    }
}
