use super::*;
use crate::{
    bundle::catalog,
    error::OkfError,
    model::{concept::ConceptId, standard::parse_timestamp},
    query::metadata,
};
use std::collections::{BTreeMap, BTreeSet};

fn invalid(message: impl Into<String>) -> OkfError {
    OkfError::usage(format!("invalid query evidence: {}", message.into()))
}

fn require(valid: bool, message: &str) -> Result<()> {
    if valid { Ok(()) } else { Err(invalid(message)) }
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
fn opt_digest(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(digest)
}
fn nonempty(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}
fn headings(values: &[String]) -> bool {
    !values.is_empty()
        && values
            .iter()
            .all(|title| !title.trim().is_empty() && !title.contains(['\r', '\n', '\0']))
}

fn index<'a, T>(
    records: &'a [T],
    id: impl Fn(&T) -> &str,
    kind: &str,
) -> Result<BTreeMap<&'a str, &'a T>> {
    let mut records_by_id = BTreeMap::new();
    for record in records {
        let key = id(record);
        if !nonempty(key) || records_by_id.insert(key, record).is_some() {
            return Err(invalid(format!("empty or duplicate {kind} ID {key:?}")));
        }
    }
    Ok(records_by_id)
}

fn references<'a, T>(
    ids: &[String],
    targets: &BTreeMap<&str, &'a T>,
    kind: &str,
) -> Result<Vec<&'a T>> {
    let mut seen = BTreeSet::new();
    ids.iter()
        .map(|id| {
            if !seen.insert(id) {
                return Err(invalid(format!("duplicate {kind} reference {id:?}")));
            }
            targets
                .get(id.as_str())
                .copied()
                .ok_or_else(|| invalid(format!("unresolved {kind} reference {id:?}")))
        })
        .collect()
}

fn identity(
    kind: QueryKind,
    owner: Option<&str>,
    name: Option<&str>,
    start: Option<&Value>,
) -> Result<()> {
    require(owner.is_none_or(catalog::valid_id), "invalid query owner")?;
    require(
        match kind {
            QueryKind::Exact => name.is_none() && start.is_none(),
            QueryKind::Named => {
                name.is_some_and(nonempty) && start.is_some_and(|value| !value.is_null())
            }
            QueryKind::Inline => name.is_none() && start.is_some_and(|value| !value.is_null()),
        },
        "invalid request kind, name, or start",
    )
}

fn source_identity(source: &SourceIdentity) -> Result<()> {
    require(
        source.bundle.as_deref().is_none_or(catalog::valid_id),
        "invalid source bundle identity",
    )?;
    require(
        ConceptId::parse(&source.id).is_ok_and(|id| id.as_str() == source.id)
            && !source.id.contains(['#', '?'])
            && !source.id.chars().any(char::is_control),
        "invalid normalized source concept identity",
    )
}

fn passage_provenance(
    source: &SourceIdentity,
    ids: &[String],
    dependencies: &BTreeMap<&str, &Dependency>,
) -> Result<()> {
    source_identity(source)?;
    let sources = references(ids, dependencies, "source-dependency")?;
    require(
        sources.iter().all(|source| source.checked())
            && sources.iter().any(|record| {
                record.kind == DependencyKind::Document
                    && record.state == ObservationState::Present
                    && record.locator == source.locator()
            }),
        "payload must reference its checked, present source document",
    )
}

fn passage_span(selector: &PassageSelector, bytes: usize) -> Result<()> {
    if let PassageSelector::Section {
        titles,
        byte_start,
        byte_end,
        line_start,
        line_end,
    } = selector
    {
        require(
            headings(titles)
                && *line_start > 0
                && line_start <= line_end
                && byte_end.checked_sub(*byte_start) == Some(bytes),
            "invalid section passage span",
        )?;
    }
    Ok(())
}

fn outcome(value: &Outcome) -> Result<()> {
    require(
        value.examination != Coverage::NotRequested
            && (value.execution != Execution::Cancelled || value.examination == Coverage::Partial),
        "examination coverage disagrees with execution",
    )
}

pub(super) fn baseline(value: &QueryBaseline) -> Result<()> {
    require(
        value.artifact == "okf-query-baseline"
            && value.artifact_version == 1
            && value.query_contract == 2
            && value.binding_scope == "evaluation",
        "unsupported baseline artifact, version, contract, or binding scope",
    )?;
    require(
        parse_timestamp(&value.evaluated_at).is_some(),
        "invalid baseline evaluation instant",
    )?;
    let query = &value.query;
    identity(
        query.kind,
        query.owner.as_deref(),
        query.name.as_deref(),
        query.start.as_ref(),
    )?;
    require(
        digest(&query.authored_definition_sha256)
            && digest(&query.evaluation_definition_sha256)
            && digest(&query.inputs_sha256),
        "malformed query identity digest",
    )?;
    outcome(&value.coverage)?;
    let mut scopes = BTreeSet::new();
    require(!value.scope.is_empty(), "baseline has no scope binding")?;
    for scope in &value.scope {
        require(
            scope.bundle.as_deref().is_none_or(catalog::valid_id) && scopes.insert(&scope.bundle),
            "invalid or duplicate scope identity",
        )?;
        require(
            opt_digest(&scope.selection_sha256),
            "malformed scope selection digest",
        )?;
        if scope.available {
            require(
                scope.selection_sha256.is_some()
                    && (scope.root_binding.is_some() || scope.observed_version.is_some()),
                "available scope lacks observed binding",
            )?;
        }
    }
    require(
        scopes.contains(&query.owner),
        "primary owner is outside the recorded scope",
    )?;
    require(
        value.coverage.examination != Coverage::Complete
            || value.scope.iter().all(|scope| scope.available),
        "complete examination includes an unavailable scope",
    )?;
    let dependencies = index(&value.dependencies, Dependency::id, "dependency")?;
    let mut keys = BTreeSet::new();
    for dep in &value.dependencies {
        require(
            nonempty(&dep.locator) && keys.insert(compare::dependency_key(dep)),
            "duplicate or empty dependency locator",
        )?;
        require(
            opt_digest(&dep.raw_sha256)
                && opt_digest(&dep.semantic_sha256)
                && opt_digest(&dep.checked_sha256),
            "malformed source digest",
        )?;
        require(
            match dep.state {
                ObservationState::Present => {
                    dep.raw_sha256.is_some() || dep.semantic_sha256.is_some()
                }
                ObservationState::Absent => dep.raw_sha256.is_none(),
                ObservationState::Unavailable => dep.check != ObservationCheck::Unchanged,
            },
            "source state and digests disagree",
        )?;
        if dep.kind == DependencyKind::Document && dep.state == ObservationState::Present {
            require(
                dep.raw_sha256.is_some(),
                "available document lacks its raw-byte digest",
            )?;
        }
        if dep.kind == DependencyKind::Absence {
            require(
                dep.state != ObservationState::Present,
                "absence observation claims a present source",
            )?;
        }
        if dep.observation_method == ObservationMethod::WorkingTreeRechecked
            && dep.check == ObservationCheck::Unchanged
        {
            require(
                dep.raw_sha256 == dep.checked_sha256,
                "working-tree digests disagree despite an unchanged check",
            )?;
        }
        if dep.observation_method == ObservationMethod::WorkingTree {
            require(
                dep.check != ObservationCheck::Unchanged,
                "unrechecked working-tree observation claims unchanged",
            )?;
        }
    }
    let mut memberships = BTreeSet::new();
    for member in &value.membership {
        require(
            nonempty(&member.id)
                && memberships.insert(&member.id)
                && scopes.contains(&member.bundle),
            "invalid or duplicate membership identity",
        )?;
        require(
            opt_digest(&member.inventory_sha256)
                && match member.coverage {
                    Coverage::Complete => member.inventory_sha256.is_some(),
                    Coverage::Partial => !member.reasons.is_empty(),
                    Coverage::NotRequested => false,
                },
            "invalid membership digest or coverage",
        )?;
    }
    index(
        &value.passages,
        |passage| passage.id.as_str(),
        "baseline passage",
    )?;
    let mut representations = BTreeSet::new();
    for passage in &value.passages {
        let span = match passage.selector {
            PassageSelector::Body => None,
            PassageSelector::Section {
                byte_start,
                byte_end,
                ..
            } => Some((byte_start, byte_end)),
        };
        require(
            representations.insert((&passage.source, span)),
            "duplicate passage representation",
        )?;
        require(
            value
                .scope
                .iter()
                .any(|scope| scope.available && scope.bundle == passage.source.bundle),
            "baseline passage source is unavailable or outside its scope",
        )?;
        require(
            digest(&passage.payload_sha256),
            "malformed baseline passage digest",
        )?;
        passage_span(&passage.selector, passage.bytes)?;
        passage_provenance(
            &passage.source,
            &passage.source_dependency_ids,
            &dependencies,
        )?;
    }
    require(
        codec::baseline_checksum(value)? == value.baseline_sha256,
        "baseline checksum mismatch",
    )
}

pub(super) fn aggregate_requirements(requirements: &[Requirement]) -> Satisfaction {
    requirements
        .iter()
        .map(|row| row.status)
        .fold(Satisfaction::NotApplicable, combine_satisfaction)
}

fn combine_satisfaction(left: Satisfaction, right: Satisfaction) -> Satisfaction {
    use Satisfaction::*;
    match (left, right) {
        (Failed, _) | (_, Failed) => Failed,
        (Unknown, _) | (_, Unknown) => Unknown,
        (Passed, _) | (_, Passed) => Passed,
        _ => NotApplicable,
    }
}

pub(super) fn result(value: &QueryResult) -> Result<()> {
    require(
        value.artifact == "okf-query-result"
            && value.artifact_version == 1
            && value.query_contract == 2,
        "unsupported result artifact, version, or contract",
    )?;
    require(
        parse_timestamp(&value.evaluated_at).is_some(),
        "invalid evaluation instant",
    )?;
    identity(
        value.query.kind,
        value.query.owner.as_deref(),
        value.query.name.as_deref(),
        value.query.start.as_ref(),
    )?;
    require(
        value.query.inputs.is_object(),
        "typed query inputs must be a mapping",
    )?;
    outcome(&value.outcome)?;
    baseline(&value.baseline)?;
    require(
        value.baseline.query == BaselineIdentity::new(&value.query)?
            && value.baseline.coverage == value.outcome
            && value.baseline.evaluated_at == value.evaluated_at
            && value.baseline.dependencies == value.sources
            && value.baseline.passages.iter().eq(value
                .passages
                .iter()
                .map(BaselinePassage::from)
                .collect::<Vec<_>>()
                .iter()),
        "embedded baseline does not describe the result",
    )?;

    let dependencies = index(&value.sources, Dependency::id, "dependency")?;
    let diagnostics = index(&value.diagnostics, Diagnostic::id, "diagnostic")?;
    for diagnostic in &value.diagnostics {
        require(
            nonempty(&diagnostic.code)
                && !diagnostic.message.trim().is_empty()
                && (diagnostic.code != "lock-busy" || diagnostic.retryable),
            "malformed diagnostic",
        )?;
    }
    let passages = index(&value.passages, Passage::id, "passage")?;
    for passage in &value.passages {
        passage_span(&passage.selector, passage.bytes)?;
        require(
            passage.bytes == passage.text.len()
                && passage.payload_sha256 == sha256_hex(passage.text.as_bytes()),
            "passage byte count or checksum mismatch",
        )?;
        if let PassageSelector::Section {
            line_start,
            line_end,
            ..
        } = passage.selector
        {
            require(
                line_end
                    .checked_sub(line_start)
                    .and_then(|lines| lines.checked_add(1))
                    == Some(passage.text.lines().count()),
                "section line count mismatch",
            )?;
        }
        passage_provenance(
            &passage.source,
            &passage.source_dependency_ids,
            &dependencies,
        )?;
    }
    let projections = index(&value.projections, Projection::id, "projection")?;
    let mut projected_fields = BTreeSet::new();
    for projection in &value.projections {
        require(
            projected_fields.insert((&projection.source, &projection.fields)),
            "duplicate projection representation",
        )?;
        require(
            value
                .baseline
                .scope
                .iter()
                .any(|scope| scope.available && scope.bundle == projection.source.bundle),
            "projection source is unavailable or outside the result scope",
        )?;
        validate_projection(projection, &dependencies, &diagnostics)?;
    }
    let inclusions = index(&value.inclusions, Inclusion::id, "inclusion")?;
    for inclusion in inclusions.values() {
        let refs = ResultReferences {
            diagnostics: &diagnostics,
            passages: &passages,
            projections: &projections,
        };
        refs.selection(
            &inclusion.source,
            inclusion.status,
            inclusion.passage_id.as_deref(),
            inclusion.projection_id.as_deref(),
            &inclusion.diagnostic_ids,
        )?;
        validate_inclusion_selector(inclusion, &passages, &projections)?;
    }
    let mut referenced_passages = BTreeSet::new();
    let mut referenced_projections = BTreeSet::new();
    for inclusion in &value.inclusions {
        referenced_passages.extend(inclusion.passage_id.as_deref());
        referenced_projections.extend(inclusion.projection_id.as_deref());
    }
    require(
        referenced_passages.len() == passages.len()
            && referenced_projections.len() == projections.len(),
        "unreferenced payload record",
    )?;

    if value.query.kind == QueryKind::Exact {
        validate_exact(value, &diagnostics, &passages, &projections)?;
    } else {
        require(
            value.request_outcomes.is_empty()
                && value
                    .inclusions
                    .iter()
                    .all(|inclusion| inclusion.caller_key.is_none()),
            "nonexact result contains exact caller keys or outcomes",
        )?;
        validate_selection_obligations(&value.requirements, &inclusions, &diagnostics)?;
    }
    index(&value.requirements, Requirement::id, "requirement")?;
    for requirement in &value.requirements {
        require(
            nonempty(&requirement.rule)
                && !requirement.population.is_null()
                && requirement.status != Satisfaction::NotApplicable,
            "malformed requirement",
        )?;
        references(&requirement.diagnostic_ids, &diagnostics, "diagnostic")?;
        if value.query.kind != QueryKind::Exact {
            if requirement.id.starts_with("selection-coverage-") {
                validate_selection_coverage(requirement, &diagnostics, &value.outcome)?;
            } else if requirement.id != "baseline-match"
                && !requirement.id.starts_with("selection-obligation-")
            {
                validate_authored_requirement(requirement, value.outcome.examination)?;
            }
        }
    }
    require(
        aggregate_requirements(&value.requirements) == value.outcome.satisfaction,
        "requirement records and aggregate satisfaction disagree",
    )?;
    let derivations = validate_derivations(&value.derivations)?;
    for inclusion in &value.inclusions {
        if let Some(derivation) = inclusion
            .selector
            .get("derivation")
            .filter(|value| !value.is_null())
        {
            require(
                derivation
                    .as_str()
                    .is_some_and(|id| derivations.contains(id)),
                "inclusion references an unknown derivation",
            )?;
        }
    }
    require(
        value.explanation.coverage != Coverage::NotRequested
            || (value.explanation.entries.is_empty() && value.explanation.reasons.is_empty()),
        "unrequested explanation carries evidence",
    )?;
    let mut baseline_requirements = value
        .requirements
        .iter()
        .filter(|requirement| requirement.id == "baseline-match");
    if let Some(comparison) = &value.baseline_comparison {
        require(
            !comparison.components().is_empty()
                && comparison.status() == comparison.recompute_status(),
            "baseline comparison outcomes disagree",
        )?;
        if let Some(requirement) = baseline_requirements.next() {
            let status = match comparison.status() {
                ComparisonStatus::Matched => Satisfaction::Passed,
                ComparisonStatus::Changed => Satisfaction::Failed,
                ComparisonStatus::Unknown => Satisfaction::Unknown,
            };
            require(
                requirement.rule == "baseline-match"
                    && requirement.status == status
                    && requirement.evidence == json!({"comparison":comparison.status()}),
                "baseline match requirement disagrees with comparison evidence",
            )?;
        } else if value.query.kind == QueryKind::Exact {
            return Err(invalid(
                "exact baseline comparison lacks its mandatory match requirement",
            ));
        }
    }
    require(
        baseline_requirements.next().is_none(),
        "baseline match requirement lacks unique comparison evidence",
    )?;
    require(
        codec::result_checksum(value)? == value.result_sha256,
        "result checksum mismatch",
    )
}

fn validate_authored_requirement(requirement: &Requirement, examination: Coverage) -> Result<()> {
    let population = &requirement.population;
    let branch = population.get("in").and_then(Value::as_str);
    let parent = population.get("for_each");
    require(
        requirement.id.strip_prefix("authored:") == Some(requirement.rule.as_str())
            && population
                .as_object()
                .is_some_and(|object| object.len() == 2)
            && branch.is_some_and(|name| !name.trim().is_empty())
            && parent.is_some_and(|parent| {
                parent.is_null() || parent.as_str().is_some_and(|name| !name.trim().is_empty())
            }),
        "invalid authored requirement identity or population",
    )?;
    match parent.and_then(Value::as_str) {
        Some(parent) => validate_parent_obligations(requirement, parent, examination),
        None => validate_count_summary(&requirement.evidence, examination),
    }
}

fn validate_count_summary(summary: &Value, examination: Coverage) -> Result<()> {
    require(
        summary.as_object().is_some_and(|object| object.len() == 9),
        "invalid requirement count summary",
    )?;
    let count = |field| {
        summary[field]
            .as_u64()
            .ok_or_else(|| invalid(format!("requirement count summary has invalid {field}")))
    };
    let members = count("definite_members")?;
    let witnesses = count("definite_witnesses")?;
    let counterexamples = count("definite_counterexamples")?;
    let lower = count("lower")?;
    require(
        lower == witnesses && witnesses <= members && counterexamples <= members,
        "requirement count bounds disagree with definite member and witness counts",
    )?;
    match summary["unexamined"].as_bool() {
        Some(true) => require(
            examination == Coverage::Partial
                && [
                    "possible_members",
                    "possible_witnesses",
                    "possible_counterexamples",
                    "upper",
                ]
                .into_iter()
                .all(|field| summary.get(field).is_some_and(Value::is_null)),
            "unexamined requirement count must have unbounded upper counts and partial examination",
        ),
        Some(false) => {
            let possible_members = count("possible_members")?;
            let possible_witnesses = count("possible_witnesses")?;
            let possible_counterexamples = count("possible_counterexamples")?;
            let upper = count("upper")?;
            require(
                upper == possible_witnesses
                    && witnesses <= possible_witnesses
                    && counterexamples <= possible_counterexamples
                    && members <= possible_members
                    && possible_witnesses <= possible_members
                    && possible_counterexamples <= possible_members
                    && possible_members
                        <= possible_witnesses.saturating_add(possible_counterexamples),
                "requirement count bounds disagree with possible member and witness counts",
            )
        }
        None => Err(invalid(
            "requirement count summary lacks an examination flag",
        )),
    }
}

fn validate_parent_obligations(
    requirement: &Requirement,
    parent: &str,
    examination: Coverage,
) -> Result<()> {
    let evidence = &requirement.evidence;
    let coverage = evidence["parent_coverage"].as_str();
    require(
        evidence.as_object().is_some_and(|object| object.len() == 2)
            && (coverage == Some("complete")
                || (coverage == Some("partial") && examination == Coverage::Partial)),
        "invalid parent obligation coverage",
    )?;
    let obligations = evidence["obligations"]
        .as_array()
        .ok_or_else(|| invalid("parent requirement lacks its obligations array"))?;
    let mut origins = BTreeSet::new();
    let mut unknown_parent = false;
    let mut aggregate = Satisfaction::NotApplicable;
    for obligation in obligations {
        let status = Satisfaction::deserialize(&obligation["status"])
            .map_err(|_| invalid("invalid parent obligation status"))?;
        if obligation.get("reason").is_some() {
            require(
                !unknown_parent
                    && *obligation
                        == json!({"status":"unknown","reason":"parent-coverage-unknown"}),
                "invalid or duplicate unknown parent coverage obligation",
            )?;
            unknown_parent = true;
        } else {
            let origin = &obligation["origin"];
            require(
                obligation
                    .as_object()
                    .is_some_and(|object| object.len() == 3)
                    && status != Satisfaction::NotApplicable
                    && origin.as_object().is_some_and(|object| object.len() == 2)
                    && origin["branch"].as_str() == Some(parent)
                    && origin["source"].get("bundle").is_some(),
                "invalid parent obligation origin or status",
            )?;
            let source = SourceIdentity::deserialize(&origin["source"])
                .map_err(|_| invalid("invalid parent obligation source"))?;
            source_identity(&source)?;
            require(origins.insert(source), "duplicate parent obligation origin")?;
            validate_count_summary(&obligation["evidence"], examination)?;
        }
        aggregate = combine_satisfaction(aggregate, status);
    }
    require(
        unknown_parent == (coverage == Some("partial")),
        "parent obligation coverage disagrees with its unknown obligation",
    )?;
    // A proven empty parent population can pass or fail under the authored empty policy.
    require(
        if obligations.is_empty() {
            matches!(
                requirement.status,
                Satisfaction::Passed | Satisfaction::Failed
            )
        } else {
            requirement.status == aggregate
        },
        "parent obligation statuses disagree with aggregate requirement satisfaction",
    )
}

fn validate_selection_coverage(
    requirement: &Requirement,
    diagnostics: &BTreeMap<&str, &Diagnostic>,
    outcome: &Outcome,
) -> Result<()> {
    let coverage_diagnostics = requirement
        .diagnostic_ids
        .iter()
        .filter_map(|id| diagnostics.get(id.as_str()))
        .filter(|diagnostic| {
            diagnostic.code == "selection-coverage-unknown"
                && diagnostic.affected == [requirement.rule.as_str()]
        })
        .count();
    require(
        outcome.acquisition == Coverage::Partial
            && outcome.examination == Coverage::Partial
            && requirement.status == Satisfaction::Unknown
            && requirement.population == json!({"selection":requirement.rule})
            && coverage_diagnostics == 1
            && requirement
                .evidence
                .as_object()
                .is_some_and(|object| object.len() == 2)
            && requirement.evidence["reason"].as_str() == Some("selection-coverage-unknown")
            && requirement.evidence["reasons"]
                .as_array()
                .is_some_and(|reasons| {
                    reasons
                        .iter()
                        .all(|reason| reason.as_str().is_some_and(nonempty))
                }),
        "invalid selection coverage obligation",
    )
}

fn validate_projection(
    projection: &Projection,
    dependencies: &BTreeMap<&str, &Dependency>,
    diagnostics: &BTreeMap<&str, &Diagnostic>,
) -> Result<()> {
    require(
        !projection.fields.is_empty() && projection.fields.len() == projection.cells.len(),
        "projection fields and cells have different or zero counts",
    )?;
    for (field, cell) in projection.fields.iter().zip(&projection.cells) {
        if !matches!(
            field.as_str(),
            "$generated_at" | "$latest_verified_at" | "$verification_current"
        ) {
            metadata::validate_projection_field(field)?;
        }
        require(
            cell.get("field").and_then(Value::as_str) == Some(field),
            "projection cell is out of selector order",
        )?;
        let present = cell.get("present").and_then(Value::as_bool);
        let fields = cell.as_object().map_or(0, serde_json::Map::len);
        if field.starts_with('$') {
            if cell.get("availability").and_then(Value::as_str) == Some("unknown") {
                require(
                    fields == 4
                        && present == Some(false)
                        && cell.get("value").is_none()
                        && cell
                            .get("diagnostic_id")
                            .and_then(Value::as_str)
                            .is_some_and(|id| diagnostics.contains_key(id)),
                    "invalid unknown computed projection",
                )?;
            } else {
                require(
                    fields == 3 && present == Some(true) && cell.get("value").is_some(),
                    "invalid computed projection cell",
                )?;
            }
        } else {
            let occurrences = cell
                .get("occurrences")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("authored cell has no occurrences array"))?;
            let empty_lists = cell
                .get("empty_lists")
                .and_then(Value::as_u64)
                .ok_or_else(|| invalid("authored cell has no empty-list count"))?;
            require(
                fields == 4 && present == Some(!occurrences.is_empty() || empty_lists > 0),
                "authored cell and presence disagree",
            )?;
            let mut paths = BTreeSet::new();
            for occurrence in occurrences {
                require(
                    occurrence
                        .as_object()
                        .is_some_and(|object| object.len() == 2)
                        && occurrence.get("value").is_some()
                        && occurrence
                            .get("path")
                            .and_then(Value::as_str)
                            .is_some_and(|path| paths.insert(path)),
                    "invalid or repeated projection occurrence",
                )?;
            }
        }
    }
    require(
        codec::projection_checksum(projection)? == projection.projection_sha256,
        "projection checksum mismatch",
    )?;
    passage_provenance(
        &projection.source,
        &projection.source_dependency_ids,
        dependencies,
    )
}

fn validate_selection_obligations(
    requirements: &[Requirement],
    inclusions: &BTreeMap<&str, &Inclusion>,
    diagnostics: &BTreeMap<&str, &Diagnostic>,
) -> Result<()> {
    let mut covered = BTreeSet::new();
    for requirement in requirements.iter().filter(|record| {
        record.id.starts_with("selection-obligation-") || record.evidence.get("inclusion").is_some()
    }) {
        let inclusion = requirement
            .evidence
            .get("inclusion")
            .and_then(Value::as_str)
            .and_then(|id| inclusions.get(id))
            .ok_or_else(|| invalid("selection obligation references an unknown inclusion"))?;
        let required_unknown = inclusion.diagnostic_ids.iter().any(|id| {
            diagnostics
                .get(id.as_str())
                .is_some_and(|diagnostic| diagnostic.code == "selection-required-unavailable")
        });
        let expected = if required_unknown {
            Satisfaction::Unknown
        } else {
            acquisition_satisfaction(inclusion.status)
        };
        require(
            requirement.id.starts_with("selection-obligation-")
                && inclusion.required
                && covered.insert(inclusion.id.as_str())
                && requirement.rule == inclusion.rule
                && requirement.population == json!({"selection": inclusion.rule})
                && requirement.status == expected
                && requirement.diagnostic_ids == inclusion.diagnostic_ids
                && requirement.evidence
                    == json!({"inclusion": inclusion.id, "passage_id": inclusion.passage_id, "projection_id": inclusion.projection_id}),
            "selection obligation disagrees with its required inclusion",
        )?;
    }
    require(
        inclusions
            .values()
            .all(|inclusion| !inclusion.required || covered.contains(inclusion.id.as_str())),
        "required inclusion lacks a selection obligation",
    )
}

fn acquisition_satisfaction(status: ReadStatus) -> Satisfaction {
    match status {
        ReadStatus::Acquired => Satisfaction::Passed,
        ReadStatus::Failed => Satisfaction::Failed,
        ReadStatus::Unknown => Satisfaction::Unknown,
    }
}

fn validate_inclusion_selector(
    inclusion: &Inclusion,
    passages: &BTreeMap<&str, &Passage>,
    projections: &BTreeMap<&str, &Projection>,
) -> Result<()> {
    let selector = &inclusion.selector;
    let body = selector
        .get("body")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid("inclusion selector lacks a body operand"))?;
    let titles: Option<Vec<String>> = serde_json::from_value(
        selector
            .get("section")
            .cloned()
            .ok_or_else(|| invalid("inclusion selector lacks section operand"))?,
    )
    .map_err(|_| invalid("invalid inclusion section operand"))?;
    let fragment = selector
        .get("fragment")
        .ok_or_else(|| invalid("inclusion selector lacks fragment operand"))?;
    let fields = selector
        .get("project")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("inclusion selector lacks projection operands"))?;
    require(
        titles.as_deref().is_none_or(headings)
            && (fragment.is_string() || fragment.is_null())
            && fields.iter().all(Value::is_string),
        "invalid inclusion selector operands",
    )?;
    let content = body || titles.is_some() || !fragment.is_null();
    require(
        !body || (titles.is_none() && fragment.is_null()),
        "inclusion selector combines whole body and section operands",
    )?;
    if let Some(id) = inclusion.passage_id.as_deref() {
        let passage = passages[id];
        require(
            match &passage.selector {
                PassageSelector::Body => body,
                PassageSelector::Section {
                    titles: acquired, ..
                } => {
                    !body
                        && content
                        && titles
                            .as_ref()
                            .is_none_or(|requested| requested == acquired)
                        && fragment.as_str().is_none_or(|anchor| {
                            let heading = passage.text.lines().next().unwrap_or_default();
                            crate::query::section::SectionIndex::new(heading)
                                .by_fragment(anchor)
                                .is_ok()
                        })
                }
            },
            "inclusion passage disagrees with requested selector",
        )?;
    }
    let mut projection_available = fields.is_empty();
    if let Some(id) = inclusion.projection_id.as_deref() {
        let projection = projections[id];
        require(
            fields
                .iter()
                .filter_map(Value::as_str)
                .eq(projection.fields.iter().map(String::as_str)),
            "inclusion projection disagrees with requested selectors",
        )?;
        projection_available = projection_complete(projection);
        require(
            projection
                .cells
                .iter()
                .filter_map(|cell| cell.get("diagnostic_id").and_then(Value::as_str))
                .all(|id| {
                    inclusion
                        .diagnostic_ids
                        .iter()
                        .any(|reference| reference == id)
                }),
            "inclusion does not reference its unavailable projection diagnostic",
        )?;
    }
    if inclusion.status == ReadStatus::Acquired {
        require(
            content == inclusion.passage_id.is_some() && projection_available,
            "acquired inclusion is missing a requested representation",
        )?;
    }
    Ok(())
}

fn projection_complete(projection: &Projection) -> bool {
    projection
        .cells
        .iter()
        .all(|cell| cell.get("availability").and_then(Value::as_str) != Some("unknown"))
}

struct ResultReferences<'a> {
    diagnostics: &'a BTreeMap<&'a str, &'a Diagnostic>,
    passages: &'a BTreeMap<&'a str, &'a Passage>,
    projections: &'a BTreeMap<&'a str, &'a Projection>,
}

impl ResultReferences<'_> {
    fn selection(
        &self,
        source: &SourceIdentity,
        status: ReadStatus,
        passage: Option<&str>,
        projection: Option<&str>,
        diagnostic_ids: &[String],
    ) -> Result<()> {
        source_identity(source)?;
        references(diagnostic_ids, self.diagnostics, "diagnostic")?;
        require(
            passage.is_none_or(|id| self.passages.get(id).is_some_and(|p| p.source == *source)),
            "unresolved or incompatible passage reference",
        )?;
        require(
            projection.is_none_or(|id| {
                self.projections
                    .get(id)
                    .is_some_and(|p| p.source == *source)
            }),
            "unresolved or incompatible projection reference",
        )?;
        if status == ReadStatus::Acquired {
            require(
                passage.is_some() || projection.is_some(),
                "acquired selection has no payload",
            )?;
        } else {
            require(
                !diagnostic_ids.is_empty(),
                "unacquired selection has no attributable diagnostic",
            )?;
        }
        Ok(())
    }
}

fn validate_exact(
    value: &QueryResult,
    diagnostics: &BTreeMap<&str, &Diagnostic>,
    passages: &BTreeMap<&str, &Passage>,
    projections: &BTreeMap<&str, &Projection>,
) -> Result<()> {
    require(
        !value.request_outcomes.is_empty()
            && value
                .query
                .inputs
                .as_object()
                .is_some_and(serde_json::Map::is_empty),
        "exact result must have request outcomes and empty query inputs",
    )?;
    require(
        value.inclusions.len() == value.request_outcomes.len(),
        "exact request outcomes and inclusions have different counts",
    )?;
    let mut keys = BTreeSet::new();
    let dependencies = ResultReferences {
        diagnostics,
        passages,
        projections,
    };
    let mut any_gap = false;
    let mut rows_with_requirements = BTreeMap::new();
    for requirement in &value.requirements {
        if requirement.id == "baseline-match" {
            continue;
        }
        let key = requirement.population.get("key").and_then(Value::as_str);
        require(
            requirement.rule == "exact-acquisition"
                && key.is_some_and(|key| rows_with_requirements.insert(key, requirement).is_none()),
            "malformed or duplicate exact acquisition requirement",
        )?;
    }
    for (row, inclusion) in value.request_outcomes.iter().zip(&value.inclusions) {
        require(
            !row.key.trim().is_empty() && keys.insert(&row.key),
            "empty or duplicate exact request key",
        )?;
        require(
            !row.body || row.section.is_none(),
            "exact selector combines a body and section",
        )?;
        require(
            row.section.as_deref().is_none_or(headings)
                && (row.body || row.section.is_some() || !row.project.is_empty()),
            "invalid or empty exact selector",
        )?;
        for field in &row.project {
            metadata::validate_projection_field(field)?;
        }
        require(
            inclusion.caller_key.as_deref() == Some(&row.key)
                && inclusion.source == row.source
                && inclusion.purpose == row.purpose
                && inclusion.required == row.required
                && inclusion.status == row.status
                && inclusion.passage_id == row.passage_id
                && inclusion.projection_id == row.projection_id
                && inclusion.diagnostic_ids == row.diagnostic_ids
                && inclusion.rule == "exact"
                && inclusion.selector
                    == json!({"body":row.body,"section":row.section,"fragment":null,"project":row.project}),
            "exact outcome and inclusion do not correspond",
        )?;
        dependencies.selection(
            &row.source,
            row.status,
            row.passage_id.as_deref(),
            row.projection_id.as_deref(),
            &row.diagnostic_ids,
        )?;
        if let Some(id) = row.passage_id.as_deref() {
            let selector = &passages[id].selector;
            require(
                match selector {
                    PassageSelector::Body => row.body,
                    PassageSelector::Section { titles, .. } => row.section.as_ref() == Some(titles),
                },
                "exact passage does not satisfy its requested selector",
            )?;
        }
        if let Some(id) = row.projection_id.as_deref() {
            require(
                row.project == projections[id].fields,
                "exact projection differs from the requested fields",
            )?;
        }
        let projection_available = row
            .projection_id
            .as_deref()
            .map_or(row.project.is_empty(), |id| {
                projection_complete(projections[id])
            });
        let complete = (row.passage_id.is_some() == (row.body || row.section.is_some()))
            && projection_available;
        require(
            complete == (row.status == ReadStatus::Acquired),
            "exact outcome status disagrees with its acquired representations",
        )?;
        any_gap |= row.status != ReadStatus::Acquired;
        let requirement = rows_with_requirements.remove(row.key.as_str());
        let status = acquisition_satisfaction(row.status);
        require(
            if row.required {
                requirement.is_some_and(|requirement| requirement.status == status
                && requirement.diagnostic_ids == row.diagnostic_ids
                && requirement.evidence == json!({"key":row.key,"passage_id":row.passage_id,"projection_id":row.projection_id}))
            } else {
                requirement.is_none()
            },
            "exact acquisition requirement disagrees with its keyed request outcome",
        )?;
    }
    require(
        rows_with_requirements.is_empty(),
        "exact acquisition requirement references an unknown caller key",
    )?;
    require(
        value.outcome.acquisition
            == if any_gap {
                Coverage::Partial
            } else {
                Coverage::Complete
            },
        "exact acquisition coverage disagrees with the request outcomes",
    )?;
    let request_digest = exact_definition_sha256(&value.request_outcomes)?;
    require(
        value.query.authored_definition_sha256 == request_digest
            && value.query.evaluation_definition_sha256 == request_digest,
        "exact request definition digest mismatch",
    )
}

fn validate_derivations(records: &[Value]) -> Result<BTreeSet<&str>> {
    let mut seen = BTreeSet::new();
    for record in records {
        let id = record
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| nonempty(id))
            .ok_or_else(|| invalid("missing derivation identity"))?;
        if let Some(parent) = record.get("predecessor").filter(|value| !value.is_null()) {
            require(
                parent.as_str().is_some_and(|parent| seen.contains(parent)),
                "invalid derivation predecessor",
            )?;
        }
        require(seen.insert(id), "duplicate derivation identity")?;
    }
    Ok(seen)
}
