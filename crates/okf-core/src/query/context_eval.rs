//! Named and inline context evaluation over a single guarded read session.

#[path = "context_graph.rs"]
mod graph;
#[path = "context_evidence.rs"]
mod observation;
#[path = "context_plan.rs"]
mod plan;
#[path = "context_requirement.rs"]
mod requirement;

use super::context_predicate::{PredicateEvaluation, Truth, validate_operands};
use super::definition::{
    BaselineMode, BranchStart, Purpose, QueryDefinition, QueryStart as DeclaredStart, Required,
    SectionSelector, Selection, SourceMode,
};
use super::engine::{
    DocumentObservation, ExactRead, ReadSession, evaluate_reads, evaluate_reads_with_allowance,
    fit_encoded_result,
};
use super::evidence::{
    Coverage, DecodeLimits, Dependency, DependencyKind, Diagnostic, Execution, Inclusion,
    ObservationCheck, ObservationMethod, ObservationState, QueryBaseline, QueryIdentity, QueryKind,
    QueryResult, ReadStatus, Requirement, Satisfaction, encoded_size, semantic_sha256,
};
use crate::bundle::settings::{SavedQuery, UnversionedSavedQuery};
use crate::error::{FailureReason, OkfError, Result};
use crate::model::concept::ConceptId;
use crate::model::link::LogicalReference;
use crate::model::standard::{Timestamp, parse_timestamp};
use graph::{Candidate, Gap, Graph, Inventories, InventoryRechecks, Limits, Locator, Population};
use observation::{Cause, Causes, Consumers, Uses, link_causes};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub type QueryInputs = BTreeMap<String, Value>;

/// The caller's starting population. Preset starts are owned by the definition.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum QueryStart {
    Concept {
        bundle: Option<String>,
        id: ConceptId,
    },
    Preset,
}

impl QueryStart {
    pub fn concept(bundle: Option<String>, id: ConceptId) -> Self {
        Self::Concept { bundle, id }
    }

    /// Accept a logical reference or a primary-bundle-relative concept ID.
    pub fn parse_concept(raw: &str) -> Result<Self> {
        if let Some(reference) = LogicalReference::parse(raw)? {
            if reference.fragment.is_some() {
                return Err(OkfError::usage(
                    "query start cannot include a section fragment",
                ));
            }
            return Ok(Self::concept(
                Some(reference.bundle),
                ConceptId::parse(&reference.path)?,
            ));
        }
        Ok(Self::concept(None, ConceptId::parse(raw)?))
    }
}

/// Request bounded explanation entries in addition to ordinary derivation evidence.
#[derive(Debug, Clone, Default)]
pub struct ExplainOptions {
    entries: Option<usize>,
}

impl ExplainOptions {
    pub fn with_entries(mut self, entries: usize) -> Self {
        self.entries = Some(entries);
        self
    }
}

/// The definition visible under the primary interpretation barrier.
#[derive(Debug, Clone)]
pub struct QueryContract {
    definition: Option<QueryDefinition>,
    unversioned_definition_sha256: Option<String>,
}

impl QueryContract {
    /// Build a guarded preflight contract from an already selected saved definition.
    pub fn for_saved_query(entry: &SavedQuery) -> Result<Self> {
        let (definition, unversioned_definition_sha256) = match entry {
            SavedQuery::Unversioned(definition) => {
                (None, Some(unversioned_definition_sha256(definition)?))
            }
            SavedQuery::V2(definition) => (Some(definition.as_ref().clone()), None),
        };
        Ok(Self {
            definition,
            unversioned_definition_sha256,
        })
    }

    /// Query contract selected by preflight: 1 for an unversioned definition, 2 for the compiler.
    pub fn version(&self) -> u32 {
        if self.definition.is_some() { 2 } else { 1 }
    }
    /// The compiler definition, when the saved query declares `query_version: 2`.
    pub fn definition(&self) -> Option<&QueryDefinition> {
        self.definition.as_ref()
    }
    /// Check whether the unversioned query adapter sees the same definition selected in preflight.
    pub fn matches_unversioned_definition(
        &self,
        definition: &UnversionedSavedQuery,
    ) -> Result<bool> {
        Ok(self.unversioned_definition_sha256.as_deref()
            == Some(unversioned_definition_sha256(definition)?.as_str()))
    }
}

/// A plan and its observed coverage without acquisition or requirement decisions.
#[derive(Debug, Clone)]
pub struct QueryPreview {
    query: QueryIdentity,
    evaluated_at: String,
    examination: Coverage,
    execution: Execution,
    selections: Vec<Value>,
    sources: Vec<Dependency>,
}

impl QueryPreview {
    pub fn query(&self) -> &QueryIdentity {
        &self.query
    }
    pub fn evaluated_at(&self) -> &str {
        &self.evaluated_at
    }
    pub fn examination(&self) -> Coverage {
        self.examination
    }
    pub fn execution(&self) -> Execution {
        self.execution
    }
    pub fn selections(&self) -> &[Value] {
        &self.selections
    }
    pub fn sources(&self) -> &[Dependency] {
        &self.sources
    }
}

#[derive(Debug)]
enum Definition {
    Named(String),
    Inline(Box<QueryDefinition>),
}

#[derive(Debug)]
pub(crate) struct ContextQueryRequest {
    definition: Definition,
    start: QueryStart,
    inputs: QueryInputs,
    expected: Option<QueryBaseline>,
    explain: Option<ExplainOptions>,
}

impl ContextQueryRequest {
    pub(crate) fn named(name: String, start: QueryStart, inputs: QueryInputs) -> Self {
        Self::new(Definition::Named(name), start, inputs)
    }
    pub(crate) fn inline(
        definition: QueryDefinition,
        start: QueryStart,
        inputs: QueryInputs,
    ) -> Self {
        Self::new(Definition::Inline(Box::new(definition)), start, inputs)
    }
    fn new(definition: Definition, start: QueryStart, inputs: QueryInputs) -> Self {
        Self {
            definition,
            start,
            inputs,
            expected: None,
            explain: None,
        }
    }
    pub(crate) fn with_expected(mut self, baseline: QueryBaseline) -> Self {
        self.expected = Some(baseline);
        self
    }
    pub(crate) fn with_explain(mut self, options: ExplainOptions) -> Self {
        self.explain = Some(options);
        self
    }
}

pub(crate) fn query_contract(session: &ReadSession, name: &str) -> Result<QueryContract> {
    let (settings, _) = session
        .interpretation(None)
        .ok_or_else(|| OkfError::Internal("primary query interpretation is unavailable".into()))?;
    let entry = settings
        .settings
        .saved_queries
        .get(name)
        .ok_or_else(|| OkfError::usage(format!("unknown saved query {name:?}")))?;
    QueryContract::for_saved_query(entry)
}

fn unversioned_definition_sha256(definition: &UnversionedSavedQuery) -> Result<String> {
    semantic_sha256("okf-legacy-saved-query:1", definition)
}

struct ContextRun {
    definition: QueryDefinition,
    start: Start,
    inputs: QueryInputs,
    identity: QueryIdentity,
    at: Timestamp,
    limits: Limits,
    expected: Option<QueryBaseline>,
}

enum Start {
    Concept(Locator),
    Preset {
        bundle: Option<String>,
        name: String,
        preset: Option<Box<plan::Preset>>,
    },
}

impl ContextRun {
    fn prepare(
        session: &mut ReadSession,
        request: ContextQueryRequest,
        preview: bool,
    ) -> Result<(Self, plan::Plan)> {
        let (kind, name, definition) = match request.definition {
            Definition::Named(name) => {
                let definition = query_contract(session, &name)?.definition.ok_or_else(|| {
                    OkfError::usage(format!(
                        "saved query {name:?} is unversioned; compiler evaluation requires query_version: 2"
                    ))
                })?;
                (QueryKind::Named, Some(name), definition)
            }
            Definition::Inline(definition) => (QueryKind::Inline, None, *definition),
        };
        let inputs = definition.bind_inputs(&request.inputs)?;
        if definition.source().mode() == SourceMode::Current
            && (session.is_historical() || session.has_explicit_evaluation_time())
        {
            return Err(OkfError::usage(
                "current source mode requires current sources and the captured clock",
            ));
        }
        if !preview
            && definition.source().baseline() == BaselineMode::Match
            && request.expected.is_none()
        {
            return Err(OkfError::usage(
                "source.baseline: match requires an expected evaluation baseline",
            ));
        }
        if !preview
            && request
                .expected
                .as_ref()
                .is_some_and(|expected| !expected.is_usable())
        {
            return Err(OkfError::usage(
                "expected query baseline lacks complete observations",
            ));
        }
        let at = parse_timestamp(&session.evaluated_at).expect("validated session time");
        validate_operands(
            definition
                .branches()
                .iter()
                .flat_map(|branch| {
                    branch.where_.iter().chain(
                        branch
                            .steps
                            .iter()
                            .flat_map(|step| step.filters.edge.iter().chain(&step.filters.related)),
                    )
                })
                .chain(
                    definition
                        .requirements()
                        .iter()
                        .flat_map(|requirement| plan::assertion_predicates(&requirement.assert)),
                ),
            &inputs,
            at,
        )?;
        session.apply_query_limits(&definition.limits());
        let owner = session.context().primary.id.clone();
        let (population, start, start_identity) = match (definition.from(), request.start) {
            (DeclaredStart::Concept, QueryStart::Concept { bundle, id }) => {
                let id = ConceptId::parse(id.as_str())?;
                if id.as_str().contains(['#', '?'])
                    || id.as_str().chars().any(char::is_control)
                    || bundle
                        .as_deref()
                        .is_some_and(|id| !crate::bundle::catalog::valid_id(id))
                {
                    return Err(OkfError::usage("invalid query starting concept"));
                }
                let locator = Locator {
                    bundle: bundle.or_else(|| owner.clone()),
                    id: id.0,
                };
                let types = match session
                    .read_document(locator.bundle.as_deref(), &ConceptId(locator.id.clone()))
                {
                    DocumentObservation::Present(document) => {
                        graph::type_key(&locator, &document.concept)
                            .map_or_else(plan::Types::unavailable, plan::Types::for_type)
                    }
                    _ => plan::Types::for_bundle(session, locator.bundle.as_deref()),
                };
                let identity = json!({"concept":locator.locator()});
                (
                    plan::PopulationType::seed(types),
                    Start::Concept(locator),
                    identity,
                )
            }
            (DeclaredStart::List(start) | DeclaredStart::Search(start), QueryStart::Preset) => {
                let search = matches!(definition.from(), DeclaredStart::Search(_));
                let (population, preset) = plan::preset(session, start, search)?;
                let bundle = start.bundle.clone().or_else(|| owner.clone());
                let identity = json!({"preset":start.preset,"bundle":bundle,"operation":if search {"search"} else {"list"}});
                (
                    population,
                    Start::Preset {
                        bundle,
                        name: start.preset.clone(),
                        preset: preset.map(Box::new),
                    },
                    identity,
                )
            }
            (DeclaredStart::Concept, _) => {
                return Err(OkfError::usage("this query requires a starting concept"));
            }
            (_, QueryStart::Concept { .. }) => {
                return Err(OkfError::usage("this query owns its preset start"));
            }
        };
        let plan = plan::compile(session, &definition, population, &inputs)?;
        let authored_definition_sha256 = semantic_sha256(
            "okf-query-authored-definition:2",
            definition.authored_value(),
        )?;
        let mut normalized = serde_json::to_value(&definition)
            .map_err(|error| OkfError::Internal(error.to_string()))?;
        if let Some(source) = normalized["source"].as_object_mut() {
            source.remove("baseline");
        }
        let identity = QueryIdentity {
            kind,
            owner,
            name,
            start: Some(start_identity),
            authored_definition_sha256,
            evaluation_definition_sha256: semantic_sha256("okf-query-definition:2", &normalized)?,
            inputs: json!(inputs),
        };
        let limits = Limits {
            edges: session.limits().edges(),
            derivations: session.limits().derivations(),
            trace: request.explain.map(|options| {
                options
                    .entries
                    .unwrap_or(usize::MAX)
                    .min(session.limits().trace_entries())
            }),
        };
        Ok((
            Self {
                definition,
                start,
                inputs,
                identity,
                at,
                limits,
                expected: request.expected,
            },
            plan,
        ))
    }
}

struct SelectionCoverage {
    rule: String,
    mandatory: bool,
    reasons: Vec<String>,
    causes: Causes,
}

struct BranchUse {
    own: Uses,
    inherited: Uses,
    ancestors: BTreeSet<String>,
}

fn branch_parents(start: &BranchStart) -> &[String] {
    match start {
        BranchStart::Ref(name) => std::slice::from_ref(name),
        BranchStart::Union(names) => names,
        BranchStart::List(_) | BranchStart::Search(_) => &[],
    }
}

fn correlated_uses(
    child: &str,
    parent: &str,
    definition: &QueryDefinition,
    uses: &BTreeMap<String, BranchUse>,
) -> Uses {
    let mut needed = BTreeSet::from([child]);
    let mut result = uses[parent].inherited.clone();
    for branch in definition.branches().iter().rev() {
        if branch.id != parent
            && needed.remove(branch.id.as_str())
            && uses[&branch.id].ancestors.contains(parent)
        {
            result.extend(&uses[&branch.id].own);
            needed.extend(branch_parents(&branch.from).iter().map(String::as_str));
        }
    }
    result
}

struct Evaluated {
    selections: Vec<Selected>,
    requirements: Vec<(Requirement, Causes)>,
    coverage_gaps: Vec<SelectionCoverage>,
    consumers: Consumers,
    branch_gaps: Vec<(String, Causes)>,
    derivations: Vec<Value>,
    memberships: Vec<super::evidence::Membership>,
    inventories: Inventories,
    explanation: super::evidence::Explanation,
    partial: bool,
}

fn evaluate_graph(
    session: &mut ReadSession,
    run: &ContextRun,
    plan: &plan::Plan,
    preview: bool,
    inventory_rechecks: Option<&InventoryRechecks>,
) -> Result<Evaluated> {
    let mut graph = Graph::new(
        session,
        PredicateEvaluation {
            inputs: &run.inputs,
            now: run.at,
        },
        run.limits,
        inventory_rechecks,
    );
    let mut consumers = Consumers::default();
    let initial = match &run.start {
        Start::Concept(locator) => graph.seed("$start", locator.clone()),
        Start::Preset {
            bundle,
            name,
            preset,
        } => graph.preset("$start", bundle.as_deref(), name, preset.as_deref())?,
    };
    let start_uses = std::mem::take(&mut graph.uses);
    consumers.add("$start", &start_uses);
    let mut branch_uses = BTreeMap::from([(
        "$start".to_owned(),
        BranchUse {
            own: start_uses.clone(),
            inherited: start_uses,
            ancestors: BTreeSet::new(),
        },
    )]);
    let mut populations = BTreeMap::from([("$start".to_owned(), initial)]);
    for branch in run.definition.branches() {
        let mut result = match &branch.from {
            BranchStart::Ref(name) => populations[name].clone(),
            BranchStart::Union(names) => {
                let mut union = Population::default();
                for name in names {
                    union.extend(&populations[name]);
                }
                union
            }
            BranchStart::List(start) | BranchStart::Search(start) => graph.preset(
                &branch.id,
                start.bundle.as_deref(),
                &start.preset,
                plan.branch_presets[&branch.id].as_ref(),
            )?,
        };
        graph.filter(&branch.id, &mut result, branch.type_.as_ref(), &[]);
        for (index, step) in branch.steps.iter().enumerate() {
            result = graph.step(&branch.id, index, step, &result)?;
        }
        graph.filter(&branch.id, &mut result, None, &branch.where_);
        result.mark_origins(&branch.id);
        let own = std::mem::take(&mut graph.uses);
        let mut inherited = own.clone();
        let mut ancestors = BTreeSet::new();
        for parent in branch_parents(&branch.from) {
            inherited.extend(&branch_uses[parent].inherited);
            ancestors.insert(parent.clone());
            ancestors.extend(branch_uses[parent].ancestors.iter().cloned());
        }
        consumers.add(&branch.id, &inherited);
        branch_uses.insert(
            branch.id.clone(),
            BranchUse {
                own,
                inherited,
                ancestors,
            },
        );
        populations.insert(branch.id.clone(), result);
    }

    let mut selections = Vec::new();
    let mut coverage_gaps = Vec::new();
    for selection in run.definition.selections() {
        let population = &populations[&selection.from];
        let mut mandatory_coverage = !matches!(selection.required, Required::Fixed(false))
            && population.remainder.is_partial(None);
        let mut coverage_causes = population.remainder.causes(None);
        let mut selection_uses = branch_uses[&selection.from].inherited.clone();
        for candidate in population.candidates.values() {
            if candidate.membership == Truth::False && candidate.gap.is_none() {
                continue;
            }
            let index = selections.len() + 1;
            let selected = Selected::new(selection, candidate, index)?;
            if candidate.membership == Truth::Unknown && selected.required != Some(false) {
                mandatory_coverage = true;
                coverage_causes.extend(candidate.causes.iter().cloned());
            }
            if let Some(locator) = &candidate.locator {
                selection_uses.document(locator);
                if !selection.project.is_empty() {
                    selection_uses.ontology(locator.bundle());
                }
            }
            selections.push(selected);
        }
        if population.is_partial() {
            coverage_gaps.push(SelectionCoverage {
                rule: selection.id.clone(),
                mandatory: mandatory_coverage,
                reasons: population.remainder.reasons.iter().cloned().collect(),
                causes: coverage_causes,
            });
        }
        consumers.add(&selection.id, &selection_uses);
    }
    let requirements = if preview {
        Vec::new()
    } else {
        requirement::evaluate(&mut graph, &run.definition, &populations)
            .into_iter()
            .zip(run.definition.requirements())
            .map(|((requirement, causes, mut usage), authored)| {
                if let Some(parent) = &authored.for_each {
                    usage.extend(&correlated_uses(
                        &authored.in_,
                        parent,
                        &run.definition,
                        &branch_uses,
                    ));
                } else {
                    usage.extend(&branch_uses[&authored.in_].inherited);
                }
                consumers.add(&authored.id, &usage);
                (requirement, causes)
            })
            .collect()
    };
    let partial = populations.values().any(Population::is_partial);
    let branch_gaps = populations
        .iter()
        .filter_map(|(branch, population)| {
            let mut causes = population.remainder.causes(None);
            for candidate in population.candidates.values() {
                if candidate.membership == Truth::Unknown {
                    causes.extend(candidate.causes.iter().cloned());
                }
                causes.extend(candidate.attribute_causes.iter().cloned());
            }
            (!causes.is_empty()).then(|| (branch.clone(), causes))
        })
        .collect();
    let explanation = graph.explanation();
    Ok(Evaluated {
        selections,
        requirements,
        coverage_gaps,
        consumers,
        branch_gaps,
        derivations: graph.derivations,
        memberships: graph.memberships,
        inventories: graph.inventories,
        explanation,
        partial,
    })
}

pub(crate) fn preview_context(
    mut session: ReadSession,
    request: ContextQueryRequest,
) -> Result<QueryPreview> {
    let (run, plan) = ContextRun::prepare(&mut session, request, true)?;
    session.check_operation_guidance(&["query"])?;
    let mut evaluated = evaluate_graph(&mut session, &run, &plan, true, None)?;
    let mut observed = evaluate_reads(&mut session, Vec::new())?;
    let inventory_rechecks = InventoryRechecks::collect(
        &session,
        std::mem::take(&mut evaluated.inventories),
        &observed.baseline.scope,
    );
    if invalidated(&observed) || inventory_rechecks.changed() {
        evaluated = evaluate_graph(&mut session, &run, &plan, true, Some(&inventory_rechecks))?;
    }
    evaluated.consumers.apply(&mut observed.sources, &mut []);
    let selections = evaluated
        .selections
        .iter()
        .map(|selected| {
            json!({
                "rule":selected.rule, "source":selected.locator, "selector":selected.selector,
                "purpose":selected.purpose, "required":selected.required,
                "reason":selected.gap.as_ref().map(|gap| &gap.failure.code),
            })
        })
        .collect();
    Ok(QueryPreview {
        query: run.identity,
        evaluated_at: session.evaluated_at.clone(),
        selections,
        examination: if evaluated.partial {
            Coverage::Partial
        } else {
            observed.outcome.examination
        },
        execution: observed.outcome.execution,
        sources: observed.sources,
    })
}

pub(crate) fn evaluate_context(
    mut session: ReadSession,
    request: ContextQueryRequest,
) -> Result<QueryResult> {
    let (run, plan) = ContextRun::prepare(&mut session, request, false)?;
    session.check_operation_guidance(&["query"])?;
    let mut evaluated = evaluate_graph(&mut session, &run, &plan, false, None)?;
    let mut result = evaluate_reads(&mut session, evaluation_rows(&evaluated))?;
    let inventory_rechecks = InventoryRechecks::collect(
        &session,
        std::mem::take(&mut evaluated.inventories),
        &result.baseline.scope,
    );
    if invalidated(&result) || inventory_rechecks.changed() {
        evaluated = evaluate_graph(&mut session, &run, &plan, false, Some(&inventory_rechecks))?;
        result = evaluate_reads(&mut session, evaluation_rows(&evaluated))?;
    }

    let mut initial = Some(result);
    for compact_all in [false, true] {
        let (attempt, excess) = admit_evaluation(&mut session, &run, &evaluated, initial.take());
        if excess == 0
            || !attempt
                .as_ref()
                .is_err_and(|error| error.reason() == Some(FailureReason::ResourceLimit))
        {
            return attempt;
        }
        // One measured batch normally suffices. If the diagnostic records consume the
        // released space, make one final attempt with all remaining space-saving omissions.
        let target = if compact_all { usize::MAX } else { excess };
        if !evaluated.omit_terminal_attributes(target)? {
            return attempt;
        }
    }
    admit_evaluation(&mut session, &run, &evaluated, None).0
}

fn admit_evaluation(
    session: &mut ReadSession,
    run: &ContextRun,
    evaluated: &Evaluated,
    mut initial_result: Option<QueryResult>,
) -> (Result<QueryResult>, usize) {
    let max = session
        .limits()
        .encoded_result_bytes()
        .min(DecodeLimits::default().max_bytes());
    let mut excess = 0;
    let attempt = fit_encoded_result(max, |allowance| {
        let result = if let Some(result) = initial_result.take() {
            result
        } else {
            evaluate_reads_with_allowance(session, evaluation_rows(evaluated), allowance)?
        };
        let result = finish_evaluation(result, run, evaluated)?;
        excess = encoded_size(&result)?.saturating_sub(max);
        Ok(result)
    });
    (attempt, excess)
}

impl Evaluated {
    /// Raw terminal attribute values provide optional evidence for already interpreted
    /// selections. Batch large values by encoded size before rebuilding the report.
    fn omit_terminal_attributes(&mut self, target_bytes: usize) -> Result<bool> {
        let reason = "encoded result byte limit";
        let marker_bytes = encoded_size(&reason)?;
        let mut candidates = Vec::new();
        for (index, derivation) in self.derivations.iter().enumerate() {
            if let Some(attributes) = derivation["terminal"]["attributes"].as_object() {
                for (name, value) in attributes {
                    let bytes = encoded_size(value)?.saturating_sub(marker_bytes);
                    if bytes > 0 {
                        candidates.push((bytes, index, name.clone()));
                    }
                }
            }
        }
        candidates.sort_unstable_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then_with(|| left.1.cmp(&right.1))
                .then_with(|| left.2.cmp(&right.2))
        });

        let mut released = 0_usize;
        let mut omitted = BTreeMap::<String, Causes>::new();
        for (bytes, index, name) in candidates {
            if released >= target_bytes {
                break;
            }
            let derivation = &mut self.derivations[index];
            let id = derivation["id"].as_str().unwrap_or_default().to_owned();
            let rule = derivation["branch"].as_str().unwrap_or_default().to_owned();
            let terminal = &mut derivation["terminal"];
            let source: Locator =
                serde_json::from_value(terminal["source"].clone()).map_err(|error| {
                    OkfError::Internal(format!("invalid terminal source identity: {error}"))
                })?;
            let location = terminal["location"].as_str().unwrap_or_default();
            let cause = Cause::attribute(&name, location, reason, source.locator());
            if let Some(attributes) = terminal["attributes"].as_object_mut() {
                attributes.remove(&name);
            }
            if !terminal["unavailable_attributes"].is_object() {
                terminal["unavailable_attributes"] = json!({});
            }
            terminal["unavailable_attributes"][name] = json!(reason);
            self.branch_gaps.push((rule, [cause.clone()].into()));
            omitted.entry(id).or_default().insert(cause);
            released = released.saturating_add(bytes);
        }
        for selection in &mut self.selections {
            if let Some(causes) = selection.selector["derivation"]
                .as_str()
                .and_then(|id| omitted.get(id))
            {
                selection.causes.extend(causes.iter().cloned());
            }
        }
        Ok(released > 0)
    }
}

fn finish_evaluation(
    mut result: QueryResult,
    run: &ContextRun,
    evaluated: &Evaluated,
) -> Result<QueryResult> {
    result.query = run.identity.clone();
    finish_selections(&mut result, &evaluated.selections, &evaluated.coverage_gaps);
    for (branch, causes) in &evaluated.branch_gaps {
        link_causes(&mut result, branch, causes);
    }
    for (requirement, causes) in &evaluated.requirements {
        let mut requirement = requirement.clone();
        requirement.diagnostic_ids = link_causes(&mut result, &requirement.rule, causes);
        result.requirements.push(requirement);
    }
    result.derivations.clone_from(&evaluated.derivations);
    result.explanation.clone_from(&evaluated.explanation);
    result
        .baseline
        .membership
        .clone_from(&evaluated.memberships);
    evaluated
        .consumers
        .apply(&mut result.sources, &mut result.baseline.membership);
    result.outcome.examination = if evaluated.partial
        || result.outcome.execution == Execution::Cancelled
        || result.baseline.scope.iter().any(|scope| !scope.available)
    {
        Coverage::Partial
    } else {
        Coverage::Complete
    };
    result.outcome.satisfaction = result
        .requirements
        .iter()
        .fold(Satisfaction::NotApplicable, |status, requirement| {
            requirement::combine(status, requirement.status)
        });
    append_query_dependencies(&mut result)?;
    result.seal_with_expected(
        run.expected.as_ref(),
        run.definition.source().baseline() == BaselineMode::Match,
    )
}

fn invalidated(result: &QueryResult) -> bool {
    result.sources.iter().any(|dependency| {
        (matches!(
            dependency.kind,
            DependencyKind::Document | DependencyKind::Absence
        ) && dependency.state != ObservationState::Unavailable
            && dependency.check != ObservationCheck::Unchanged)
            || dependency.check == ObservationCheck::Changed
    })
}

fn append_query_dependencies(result: &mut QueryResult) -> Result<()> {
    let definition_locator = result.query.name.clone().unwrap_or_else(|| "inline".into());
    let inputs_digest = semantic_sha256(
        "okf-query-inputs:2",
        &json!({
            "start":result.query.start,"inputs":result.query.inputs,
        }),
    )?;
    for (kind, locator, raw, semantic) in [
        (
            DependencyKind::QueryDefinition,
            definition_locator,
            Some(result.query.authored_definition_sha256.clone()),
            result.query.evaluation_definition_sha256.clone(),
        ),
        (
            DependencyKind::BoundInputs,
            "inputs".into(),
            None,
            inputs_digest,
        ),
    ] {
        result.sources.push(Dependency {
            id: format!("dependency-{}", result.sources.len() + 1),
            kind,
            locator,
            state: ObservationState::Present,
            raw_sha256: raw,
            semantic_sha256: Some(semantic.clone()),
            checked_sha256: Some(semantic),
            check: ObservationCheck::Unchanged,
            observation_method: ObservationMethod::Semantic,
            consumers: vec!["evaluation".into()],
        });
    }
    Ok(())
}

struct Selected {
    rule: String,
    key: String,
    locator: Option<Locator>,
    declaring_source: Option<Locator>,
    selector: Value,
    section: RequestedSection,
    project: Vec<String>,
    purpose: Option<String>,
    purpose_missing: bool,
    required: Option<bool>,
    gap: Option<Gap>,
    causes: Causes,
}

impl Selected {
    fn new(selection: &Selection, candidate: &Candidate, index: usize) -> Result<Self> {
        let edge = candidate
            .terminal
            .as_ref()
            .map(|terminal| &terminal.occurrence);
        let required = match &selection.required {
            Required::Fixed(required) => Some(*required),
            Required::Edge(attribute) => edge
                .and_then(|edge| edge.attributes.get(attribute))
                .and_then(yaml_serde::Value::as_bool),
        };
        let (purpose, purpose_missing) = match &selection.purpose {
            None => (None, false),
            Some(Purpose::Literal(purpose)) => (Some(purpose.clone()), false),
            Some(Purpose::Edge(attribute)) => {
                let value = edge
                    .and_then(|edge| edge.attributes.get(attribute))
                    .and_then(yaml_serde::Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .map(str::to_owned);
                let missing = value.is_none();
                (value, missing)
            }
        };
        let mut gap = candidate.gap.clone();
        let section = match section_request(selection, candidate) {
            Ok(section) => section,
            Err(failure) => {
                if gap.is_none() {
                    gap = Some(failure);
                }
                RequestedSection::default()
            }
        };
        if candidate.membership == Truth::Unknown && gap.is_none() {
            gap = Some(Gap::unknown(
                "membership-unknown",
                "candidate inclusion cannot be established",
            ));
        }
        let mut project = selection.project.clone();
        if !selection.body && selection.section.is_none() && project.is_empty() {
            project = ["$id", "$bundle", "$version"]
                .into_iter()
                .map(str::to_owned)
                .collect();
        }
        let selector = json!({
            "body":section.body,"section":section.titles,"fragment":section.fragment,
            "project":project,"authored_locator":edge.map(|edge| edge.raw()),
            "terminal_occurrence":edge.map(|edge| &edge.key),
            "derivation":candidate.derivation,
        });
        Ok(Self {
            rule: selection.id.clone(),
            key: format!("selection-{index}"),
            locator: candidate.locator.clone(),
            declaring_source: edge.map(|edge| edge.source().clone()),
            selector,
            section,
            project,
            purpose,
            purpose_missing,
            required,
            gap,
            causes: candidate
                .attribute_causes
                .iter()
                .chain(
                    candidate
                        .causes
                        .iter()
                        .filter(|_| candidate.membership == Truth::Unknown),
                )
                .cloned()
                .collect(),
        })
    }

    fn read(&self) -> Option<ExactRead> {
        let source = self.locator.as_ref()?;
        Some(ExactRead {
            key: self.key.clone(),
            bundle: source.bundle.clone(),
            id: ConceptId(source.id.clone()),
            body: self.section.body,
            section: self.section.titles.clone(),
            fragment: self.section.fragment.clone(),
            project: self.project.clone(),
            purpose: self.purpose.clone(),
            required: self.required.unwrap_or(true),
            context_projection: true,
            preserve_cached: true,
            override_failure: self
                .gap
                .as_ref()
                .map(|gap| (gap.status, gap.failure.clone())),
        })
    }
}

fn evaluation_rows(evaluated: &Evaluated) -> Vec<ExactRead> {
    evaluated
        .selections
        .iter()
        .filter_map(Selected::read)
        .collect()
}

#[derive(Default)]
struct RequestedSection {
    body: bool,
    titles: Option<Vec<String>>,
    fragment: Option<String>,
}

fn section_request(
    selection: &Selection,
    candidate: &Candidate,
) -> std::result::Result<RequestedSection, Gap> {
    match &selection.section {
        None => Ok(RequestedSection {
            body: selection.body,
            ..RequestedSection::default()
        }),
        Some(SectionSelector::Path(titles)) => Ok(RequestedSection {
            titles: Some(titles.clone()),
            ..RequestedSection::default()
        }),
        Some(SectionSelector::FromReference) => {
            let terminal = candidate.terminal.as_ref().ok_or_else(|| {
                if candidate.membership == Truth::Unknown {
                    Gap::unknown(
                        "selector-context-unavailable",
                        "terminal occurrence is unavailable",
                    )
                } else {
                    Gap::failed(
                        "selector-context-mismatch",
                        "selection has no terminal target occurrence",
                    )
                }
            })?;
            if terminal.incoming {
                return Err(Gap::failed(
                    "selector-context-mismatch",
                    "incoming traversal reaches the authored source",
                ));
            }
            let edge = &terminal.occurrence;
            let titles = edge
                .attributes
                .get("section")
                .map(|value| {
                    value
                        .as_sequence()
                        .and_then(|values| {
                            let path = values
                                .iter()
                                .map(|title| {
                                    title
                                        .as_str()
                                        .filter(|title| !title.trim().is_empty())
                                        .map(str::to_owned)
                                })
                                .collect::<Option<Vec<_>>>()?;
                            (!path.is_empty()).then_some(path)
                        })
                        .ok_or_else(|| {
                            Gap::failed(
                                "invalid-section-selector",
                                "authored section attribute is not a full heading path",
                            )
                        })
                })
                .transpose()?;
            let fragment = edge
                .raw()
                .split_once('#')
                .map(|(_, fragment)| fragment.to_owned());
            if fragment.is_some()
                && crate::model::link::classify(edge.raw())
                    == crate::model::link::LinkKind::External
                && !crate::model::link::is_logical_reference(edge.raw())
            {
                return Err(Gap::failed(
                    "unsupported-selector",
                    "external URI fragments do not identify a local concept section",
                ));
            }
            Ok(RequestedSection {
                body: titles.is_none() && fragment.is_none(),
                titles,
                fragment,
            })
        }
    }
}

fn finish_selections(
    result: &mut QueryResult,
    selected: &[Selected],
    coverage_gaps: &[SelectionCoverage],
) {
    let mut acquired: BTreeMap<_, _> = std::mem::take(&mut result.inclusions)
        .into_iter()
        .filter_map(|record| Some((record.caller_key.clone()?, record)))
        .collect();
    result.request_outcomes.clear();
    result.requirements.clear();
    if selected.is_empty() && coverage_gaps.is_empty() {
        result.outcome.acquisition = Coverage::NotRequested;
    }
    for (index, selection) in selected.iter().enumerate() {
        let index = index + 1;
        let Some(mut inclusion) = acquired.remove(&selection.key).or_else(|| {
            let source = selection.declaring_source.clone()?;
            let gap = selection.gap.as_ref()?;
            let diagnostic = add_diagnostic(result, gap, &selection.rule, Some(&source));
            Some(Inclusion {
                id: String::new(),
                rule: String::new(),
                source,
                selector: Value::Null,
                purpose: selection.purpose.clone(),
                required: selection.required.unwrap_or(true),
                caller_key: None,
                status: gap.status,
                passage_id: None,
                projection_id: None,
                diagnostic_ids: vec![diagnostic],
            })
        }) else {
            continue;
        };
        inclusion.id = format!("inclusion-{index}");
        inclusion.caller_key = None;
        inclusion.rule = selection.rule.clone();
        inclusion.selector = selection.selector.clone();
        for id in link_causes(result, &selection.rule, &selection.causes) {
            if !inclusion.diagnostic_ids.contains(&id) {
                inclusion.diagnostic_ids.push(id);
            }
        }
        if selection.purpose_missing {
            inclusion.diagnostic_ids.push(add_diagnostic(
                result,
                &Gap::unknown(
                    "selection-purpose-unavailable",
                    "declared edge purpose is missing or ill-typed",
                ),
                &selection.rule,
                Some(&inclusion.source),
            ));
        }
        if selection.required.is_none() {
            inclusion.diagnostic_ids.push(add_diagnostic(
                result,
                &Gap::unknown(
                    "selection-required-unavailable",
                    "declared edge required flag is missing or ill-typed",
                ),
                &selection.rule,
                Some(&inclusion.source),
            ));
        }
        if inclusion.status != ReadStatus::Acquired {
            result.outcome.acquisition = Coverage::Partial;
        }
        if inclusion.required {
            let status = if selection.required.is_none() {
                Satisfaction::Unknown
            } else {
                match inclusion.status {
                    ReadStatus::Acquired => Satisfaction::Passed,
                    ReadStatus::Failed => Satisfaction::Failed,
                    ReadStatus::Unknown => Satisfaction::Unknown,
                }
            };
            result.requirements.push(Requirement {
                id: format!("selection-obligation-{index}"),
                rule: selection.rule.clone(), population: json!({"selection":selection.rule}),
                status,
                evidence: json!({"inclusion":inclusion.id,"passage_id":inclusion.passage_id,"projection_id":inclusion.projection_id}),
                diagnostic_ids: inclusion.diagnostic_ids.clone(),
            });
        }
        result.inclusions.push(inclusion);
    }
    for (index, coverage) in coverage_gaps.iter().enumerate() {
        let SelectionCoverage {
            rule,
            mandatory,
            reasons,
            causes,
        } = coverage;
        result.outcome.acquisition = Coverage::Partial;
        let diagnostic = add_diagnostic(
            result,
            &Gap::unknown(
                "selection-coverage-unknown",
                "selection membership remains partially examined",
            ),
            rule,
            None,
        );
        let mut diagnostic_ids = link_causes(result, rule, causes);
        if *mandatory {
            diagnostic_ids.push(diagnostic);
            result.requirements.push(Requirement {
                id: format!("selection-coverage-{}", index + 1),
                rule: rule.clone(),
                population: json!({"selection":rule}),
                status: Satisfaction::Unknown,
                evidence: json!({"reason":"selection-coverage-unknown","reasons":reasons}),
                diagnostic_ids,
            });
        }
    }
}

fn add_diagnostic(
    result: &mut QueryResult,
    gap: &Gap,
    affected: &str,
    source: Option<&Locator>,
) -> String {
    let id = format!("diagnostic-{}", result.diagnostics.len() + 1);
    let mut affected = vec![affected.to_owned()];
    if let Some(source) = source {
        affected.push(source.locator());
    }
    result.diagnostics.push(Diagnostic {
        id: id.clone(),
        code: gap.failure.code.clone(),
        message: gap.failure.message.clone(),
        retryable: gap.failure.retryable,
        affected,
    });
    id
}
