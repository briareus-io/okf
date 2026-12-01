//! Owned evidence, versioned codecs, and comparison for context query results.
//!
//! Use [`encode_result`] to persist the owned [`QueryResult`] returned by a read session.
//! Load it with [`decode_result`] before using its passages, per-request outcomes, or
//! requirements. For a subsequent evaluation, [`compare_baseline`] compares the two
//! results’ baselines and reports component-level changes. Use [`encode_baseline`] and
//! [`decode_baseline`] when only the evaluation binding and observations are needed.
//!
//! [`encode_result`]: crate::query::evidence::encode_result
//! [`QueryResult`]: crate::query::evidence::QueryResult
//! [`decode_result`]: crate::query::evidence::decode_result
//! [`compare_baseline`]: crate::query::evidence::compare_baseline
//! [`encode_baseline`]: crate::query::evidence::encode_baseline
//! [`decode_baseline`]: crate::query::evidence::decode_baseline
mod codec;
mod compare;
mod validate;

#[cfg(test)]
mod tests;

use crate::error::Result;
use crate::fingerprint::canonicalize::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) use codec::encoded_size;
pub use codec::{
    DecodeLimits, decode_baseline, decode_json, decode_result, encode_baseline, encode_result,
    semantic_sha256,
};
pub use compare::{BaselineComparison, ComparisonComponent, ComparisonStatus, compare_baseline};

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryKind {
    Exact,
    Named,
    Inline,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Execution {
    Completed,
    Cancelled,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coverage {
    Complete,
    Partial,
    NotRequested,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Satisfaction {
    Passed,
    Failed,
    Unknown,
    NotApplicable,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReadStatus {
    Acquired,
    Failed,
    Unknown,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DependencyKind {
    QueryDefinition,
    BoundInputs,
    Selection,
    Manifest,
    Ontology,
    Document,
    Absence,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationState {
    Present,
    Absent,
    Unavailable,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationCheck {
    Unchanged,
    Changed,
    Unavailable,
    NotPerformed,
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationMethod {
    ImmutableRevision,
    WorkingTreeRechecked,
    WorkingTree,
    Semantic,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub(crate) execution: Execution,
    pub(crate) examination: Coverage,
    pub(crate) acquisition: Coverage,
    pub(crate) satisfaction: Satisfaction,
}

impl Outcome {
    pub fn execution(&self) -> Execution {
        self.execution
    }
    pub fn examination(&self) -> Coverage {
        self.examination
    }
    pub fn acquisition(&self) -> Coverage {
        self.acquisition
    }
    pub fn satisfaction(&self) -> Satisfaction {
        self.satisfaction
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QueryIdentity {
    pub(crate) kind: QueryKind,
    pub(crate) owner: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) start: Option<Value>,
    pub(crate) authored_definition_sha256: String,
    pub(crate) evaluation_definition_sha256: String,
    pub(crate) inputs: Value,
}

impl QueryIdentity {
    pub fn kind(&self) -> QueryKind {
        self.kind
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }
    pub fn start(&self) -> Option<&Value> {
        self.start.as_ref()
    }
    pub fn inputs(&self) -> &Value {
        &self.inputs
    }
    pub fn authored_definition_sha256(&self) -> &str {
        &self.authored_definition_sha256
    }
    pub fn evaluation_definition_sha256(&self) -> &str {
        &self.evaluation_definition_sha256
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceIdentity {
    pub(crate) bundle: Option<String>,
    pub(crate) id: String,
}

impl SourceIdentity {
    pub fn bundle(&self) -> Option<&str> {
        self.bundle.as_deref()
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn locator(&self) -> String {
        self.bundle.as_ref().map_or_else(
            || self.id.clone(),
            |bundle| format!("okf://{bundle}{}", self.id),
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeObservation {
    pub(crate) bundle: Option<String>,
    pub(crate) requested_version: Option<String>,
    pub(crate) observed_version: Option<String>,
    pub(crate) root_binding: Option<String>,
    pub(crate) selection_sha256: Option<String>,
    pub(crate) available: bool,
}

impl ScopeObservation {
    pub fn bundle(&self) -> Option<&str> {
        self.bundle.as_deref()
    }
    pub fn requested_version(&self) -> Option<&str> {
        self.requested_version.as_deref()
    }
    pub fn observed_version(&self) -> Option<&str> {
        self.observed_version.as_deref()
    }
    pub fn root_binding(&self) -> Option<&str> {
        self.root_binding.as_deref()
    }
    pub fn selection_sha256(&self) -> Option<&str> {
        self.selection_sha256.as_deref()
    }
    pub fn available(&self) -> bool {
        self.available
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub(crate) id: String,
    pub(crate) kind: DependencyKind,
    pub(crate) locator: String,
    pub(crate) state: ObservationState,
    #[serde(rename = "source_sha256")]
    pub(crate) raw_sha256: Option<String>,
    pub(crate) semantic_sha256: Option<String>,
    pub(crate) checked_sha256: Option<String>,
    pub(crate) check: ObservationCheck,
    pub(crate) observation_method: ObservationMethod,
    pub(crate) consumers: Vec<String>,
}

impl Dependency {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn kind(&self) -> DependencyKind {
        self.kind
    }
    pub fn locator(&self) -> &str {
        &self.locator
    }
    pub fn source_sha256(&self) -> Option<&str> {
        self.raw_sha256.as_deref()
    }
    /// Digest of the effective semantic input, when recorded separately from the source bytes.
    pub fn semantic_sha256(&self) -> Option<&str> {
        self.semantic_sha256.as_deref()
    }
    /// Digest observed in the completion check, when that check observed digestible evidence.
    pub fn checked_sha256(&self) -> Option<&str> {
        self.checked_sha256.as_deref()
    }
    pub fn state(&self) -> ObservationState {
        self.state
    }
    pub fn check(&self) -> ObservationCheck {
        self.check
    }
    pub fn observation_method(&self) -> ObservationMethod {
        self.observation_method
    }
    /// Identifiers of the rules or read requests that used this dependency.
    pub fn consumers(&self) -> &[String] {
        &self.consumers
    }

    fn checked(&self) -> bool {
        self.state != ObservationState::Unavailable && self.check == ObservationCheck::Unchanged
    }
}

/// Evidence about the inventory used to establish a query population's membership.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub(crate) id: String,
    pub(crate) population: Value,
    pub(crate) bundle: Option<String>,
    pub(crate) selector: Value,
    pub(crate) inventory_sha256: Option<String>,
    pub(crate) coverage: Coverage,
    pub(crate) reasons: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) consumers: Vec<String>,
}

impl Membership {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn population(&self) -> &Value {
        &self.population
    }
    pub fn bundle(&self) -> Option<&str> {
        self.bundle.as_deref()
    }
    pub fn selector(&self) -> &Value {
        &self.selector
    }
    pub fn inventory_sha256(&self) -> Option<&str> {
        self.inventory_sha256.as_deref()
    }
    pub fn coverage(&self) -> Coverage {
        self.coverage
    }
    pub fn reasons(&self) -> &[String] {
        &self.reasons
    }
    /// Identifiers of the query rules whose populations used this inventory.
    pub fn consumers(&self) -> &[String] {
        &self.consumers
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum PassageSelector {
    Body,
    Section {
        titles: Vec<String>,
        byte_start: usize,
        byte_end: usize,
        line_start: usize,
        line_end: usize,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    pub(crate) id: String,
    pub(crate) source: SourceIdentity,
    pub(crate) selector: PassageSelector,
    pub(crate) text: String,
    pub(crate) payload_sha256: String,
    pub(crate) bytes: usize,
    pub(crate) source_dependency_ids: Vec<String>,
}

impl Passage {
    pub(crate) fn new(
        id: String,
        source: SourceIdentity,
        selector: PassageSelector,
        text: String,
        source_dependency_ids: Vec<String>,
    ) -> Self {
        let payload_sha256 = sha256_hex(text.as_bytes());
        let bytes = text.len();
        Self {
            id,
            source,
            selector,
            text,
            payload_sha256,
            bytes,
            source_dependency_ids,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn source(&self) -> &SourceIdentity {
        &self.source
    }
    pub fn selector(&self) -> &PassageSelector {
        &self.selector
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn payload_sha256(&self) -> &str {
        &self.payload_sha256
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn source_dependency_ids(&self) -> &[String] {
        &self.source_dependency_ids
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub(crate) id: String,
    pub(crate) source: SourceIdentity,
    pub(crate) fields: Vec<String>,
    pub(crate) cells: Vec<Value>,
    pub(crate) source_dependency_ids: Vec<String>,
    pub(crate) projection_sha256: String,
}

impl Projection {
    pub(crate) fn new(
        id: String,
        source: SourceIdentity,
        fields: Vec<String>,
        cells: Vec<Value>,
        source_dependency_ids: Vec<String>,
    ) -> Self {
        Self {
            id,
            source,
            fields,
            cells,
            source_dependency_ids,
            projection_sha256: String::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn source(&self) -> &SourceIdentity {
        &self.source
    }
    pub fn fields(&self) -> &[String] {
        &self.fields
    }
    pub fn cells(&self) -> &[Value] {
        &self.cells
    }
    pub fn source_dependency_ids(&self) -> &[String] {
        &self.source_dependency_ids
    }
    pub fn projection_sha256(&self) -> &str {
        &self.projection_sha256
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExactOutcome {
    pub(crate) key: String,
    #[serde(flatten)]
    pub(crate) source: SourceIdentity,
    pub(crate) body: bool,
    pub(crate) section: Option<Vec<String>>,
    pub(crate) project: Vec<String>,
    pub(crate) purpose: Option<String>,
    pub(crate) required: bool,
    pub(crate) status: ReadStatus,
    pub(crate) passage_id: Option<String>,
    pub(crate) projection_id: Option<String>,
    pub(crate) diagnostic_ids: Vec<String>,
}

impl ExactOutcome {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn source(&self) -> &SourceIdentity {
        &self.source
    }
    /// Whether the original request selected the whole body.
    pub fn body(&self) -> bool {
        self.body
    }
    /// Requested heading-title path, including when acquisition failed.
    pub fn section(&self) -> Option<&[String]> {
        self.section.as_deref()
    }
    /// Requested metadata selectors in their declared order.
    pub fn project(&self) -> &[String] {
        &self.project
    }
    pub fn purpose(&self) -> Option<&str> {
        self.purpose.as_deref()
    }
    pub fn status(&self) -> ReadStatus {
        self.status
    }
    pub fn required(&self) -> bool {
        self.required
    }
    pub fn passage_id(&self) -> Option<&str> {
        self.passage_id.as_deref()
    }
    pub fn projection_id(&self) -> Option<&str> {
        self.projection_id.as_deref()
    }
    pub fn diagnostic_ids(&self) -> &[String] {
        &self.diagnostic_ids
    }

    fn operands(&self) -> Value {
        json!({"key": self.key, "bundle": self.source.bundle, "id": self.source.id,
            "body": self.body, "section": self.section, "project": self.project,
            "purpose": self.purpose, "required": self.required})
    }
}

pub(crate) fn exact_definition_sha256(rows: &[ExactOutcome]) -> Result<String> {
    let reads = rows.iter().map(ExactOutcome::operands).collect::<Vec<_>>();
    semantic_sha256(
        "okf-query-definition:2",
        &json!({"request_version": 1, "reads": reads}),
    )
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inclusion {
    pub(crate) id: String,
    pub(crate) rule: String,
    pub(crate) source: SourceIdentity,
    pub(crate) selector: Value,
    pub(crate) purpose: Option<String>,
    pub(crate) required: bool,
    pub(crate) caller_key: Option<String>,
    pub(crate) status: ReadStatus,
    pub(crate) passage_id: Option<String>,
    pub(crate) projection_id: Option<String>,
    pub(crate) diagnostic_ids: Vec<String>,
}

impl Inclusion {
    pub fn rule(&self) -> &str {
        &self.rule
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn source(&self) -> &SourceIdentity {
        &self.source
    }
    pub fn selector(&self) -> &Value {
        &self.selector
    }
    pub fn purpose(&self) -> Option<&str> {
        self.purpose.as_deref()
    }
    pub fn status(&self) -> ReadStatus {
        self.status
    }
    pub fn required(&self) -> bool {
        self.required
    }
    pub fn caller_key(&self) -> Option<&str> {
        self.caller_key.as_deref()
    }
    pub fn passage_id(&self) -> Option<&str> {
        self.passage_id.as_deref()
    }
    pub fn projection_id(&self) -> Option<&str> {
        self.projection_id.as_deref()
    }
    pub fn diagnostic_ids(&self) -> &[String] {
        &self.diagnostic_ids
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    pub(crate) id: String,
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) retryable: bool,
    pub(crate) affected: Vec<String>,
}

impl Diagnostic {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn code(&self) -> &str {
        &self.code
    }
    pub fn message(&self) -> &str {
        &self.message
    }
    pub fn retryable(&self) -> bool {
        self.retryable
    }
    pub fn affected(&self) -> &[String] {
        &self.affected
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub(crate) id: String,
    pub(crate) rule: String,
    pub(crate) population: Value,
    pub(crate) status: Satisfaction,
    pub(crate) evidence: Value,
    pub(crate) diagnostic_ids: Vec<String>,
}

impl Requirement {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn rule(&self) -> &str {
        &self.rule
    }
    pub fn population(&self) -> &Value {
        &self.population
    }
    pub fn status(&self) -> Satisfaction {
        self.status
    }
    pub fn evidence(&self) -> &Value {
        &self.evidence
    }
    pub fn diagnostic_ids(&self) -> &[String] {
        &self.diagnostic_ids
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Explanation {
    pub(crate) coverage: Coverage,
    pub(crate) entries: Vec<Value>,
    pub(crate) reasons: Vec<String>,
}

impl Default for Explanation {
    fn default() -> Self {
        Self {
            coverage: Coverage::NotRequested,
            entries: Vec::new(),
            reasons: Vec::new(),
        }
    }
}

impl Explanation {
    pub fn coverage(&self) -> Coverage {
        self.coverage
    }
    pub fn entries(&self) -> &[Value] {
        &self.entries
    }
    pub fn reasons(&self) -> &[String] {
        &self.reasons
    }
}

/// Digest and source provenance of a passage retained in an evaluation baseline.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselinePassage {
    id: String,
    source: SourceIdentity,
    selector: PassageSelector,
    payload_sha256: String,
    bytes: usize,
    source_dependency_ids: Vec<String>,
}

impl BaselinePassage {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn source(&self) -> &SourceIdentity {
        &self.source
    }
    pub fn selector(&self) -> &PassageSelector {
        &self.selector
    }
    pub fn payload_sha256(&self) -> &str {
        &self.payload_sha256
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn source_dependency_ids(&self) -> &[String] {
        &self.source_dependency_ids
    }
}

impl From<&Passage> for BaselinePassage {
    fn from(passage: &Passage) -> Self {
        Self {
            id: passage.id.clone(),
            source: passage.source.clone(),
            selector: passage.selector.clone(),
            payload_sha256: passage.payload_sha256.clone(),
            bytes: passage.bytes,
            source_dependency_ids: passage.source_dependency_ids.clone(),
        }
    }
}

/// Request identity and input digest bound by an evaluation baseline.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineIdentity {
    kind: QueryKind,
    owner: Option<String>,
    name: Option<String>,
    start: Option<Value>,
    authored_definition_sha256: String,
    evaluation_definition_sha256: String,
    inputs_sha256: String,
}

impl BaselineIdentity {
    pub fn kind(&self) -> QueryKind {
        self.kind
    }
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn start(&self) -> Option<&Value> {
        self.start.as_ref()
    }
    pub fn authored_definition_sha256(&self) -> &str {
        &self.authored_definition_sha256
    }
    pub fn evaluation_definition_sha256(&self) -> &str {
        &self.evaluation_definition_sha256
    }
    /// Digest of the starting selection together with the bound input values.
    pub fn inputs_sha256(&self) -> &str {
        &self.inputs_sha256
    }

    fn new(query: &QueryIdentity) -> Result<Self> {
        let inputs_sha256 = semantic_sha256(
            "okf-query-inputs:2",
            &json!({"start":query.start,"inputs":query.inputs}),
        )?;
        Ok(Self {
            kind: query.kind,
            owner: query.owner.clone(),
            name: query.name.clone(),
            start: query.start.clone(),
            authored_definition_sha256: query.authored_definition_sha256.clone(),
            evaluation_definition_sha256: query.evaluation_definition_sha256.clone(),
            inputs_sha256,
        })
    }
}

// Deserialization lives on a private serde helper, so callers must pass through the checked
// decoder. The macro keeps storage and its serde field declarations in a single place.
macro_rules! saved_artifact {
    ($(#[$documentation:meta])* $name:ident, $wire:ident, $remote:literal {
        $($(#[$attrs:meta])* $visibility:vis $field:ident: $ty:ty,)*
    }) => {
        $(#[$documentation])*
        #[derive(Clone, Debug, Eq, PartialEq, Serialize)]
        pub struct $name {
            $($(#[$attrs])* $visibility $field: $ty,)*
        }

        #[derive(Deserialize)]
        #[serde(remote = $remote, deny_unknown_fields)]
        struct $wire {
            $($(#[$attrs])* $field: $ty,)*
        }
    };
}

saved_artifact! {
/// The observed, evaluation-bound dependencies and coverage of a query result.
QueryBaseline, BaselineWire, "QueryBaseline" {
    artifact: String,
    artifact_version: u32,
    query_contract: u32,
    binding_scope: String,
    query: BaselineIdentity,
    evaluated_at: String,
    pub(crate) scope: Vec<ScopeObservation>,
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) membership: Vec<Membership>,
    passages: Vec<BaselinePassage>,
    coverage: Outcome,
    baseline_sha256: String,
}
}

fn deserialize_baseline<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<QueryBaseline, D::Error> {
    BaselineWire::deserialize(deserializer)
}

impl QueryBaseline {
    pub fn artifact_version(&self) -> u32 {
        self.artifact_version
    }
    pub fn query_contract(&self) -> u32 {
        self.query_contract
    }
    pub fn binding_scope(&self) -> &str {
        &self.binding_scope
    }
    pub fn query(&self) -> &BaselineIdentity {
        &self.query
    }
    pub fn passages(&self) -> &[BaselinePassage] {
        &self.passages
    }
    pub fn baseline_sha256(&self) -> &str {
        &self.baseline_sha256
    }
    pub fn evaluated_at(&self) -> &str {
        &self.evaluated_at
    }
    pub fn coverage(&self) -> &Outcome {
        &self.coverage
    }
    pub fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }
    pub fn scope(&self) -> &[ScopeObservation] {
        &self.scope
    }
    pub fn membership(&self) -> &[Membership] {
        &self.membership
    }

    /// Whether the baseline can establish the complete expected evaluation state.
    pub fn is_usable(&self) -> bool {
        self.coverage.execution == Execution::Completed
            && self.coverage.examination == Coverage::Complete
            && self.scope.iter().all(|scope| scope.available)
            && self.dependencies.iter().all(Dependency::checked)
            && self
                .membership
                .iter()
                .all(|membership| membership.coverage == Coverage::Complete)
    }
}

saved_artifact! {
/// A self-contained acquired result. Rendering and decoding do not access the original sources.
/// Load external content using [`decode_result`], which validates the complete evidence.
///
/// ```compile_fail
/// let result: okf_core::query::evidence::QueryResult = serde_json::from_str("{}").unwrap();
/// ```
QueryResult, ResultWire, "QueryResult" {
    artifact: String,
    artifact_version: u32,
    query_contract: u32,
    pub(crate) query: QueryIdentity,
    evaluated_at: String,
    pub(crate) outcome: Outcome,
    pub(crate) sources: Vec<Dependency>,
    pub(crate) request_outcomes: Vec<ExactOutcome>,
    pub(crate) inclusions: Vec<Inclusion>,
    pub(crate) passages: Vec<Passage>,
    pub(crate) projections: Vec<Projection>,
    pub(crate) requirements: Vec<Requirement>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) derivations: Vec<Value>,
    pub(crate) explanation: Explanation,
    #[serde(deserialize_with = "deserialize_baseline")]
    pub(crate) baseline: QueryBaseline,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline_comparison: Option<BaselineComparison>,
    result_sha256: String,
}
}

impl QueryResult {
    pub(crate) fn new(query: QueryIdentity, evaluated_at: String, outcome: Outcome) -> Self {
        let baseline = QueryBaseline {
            artifact: "okf-query-baseline".into(),
            artifact_version: 1,
            query_contract: 2,
            binding_scope: "evaluation".into(),
            query: BaselineIdentity {
                kind: query.kind,
                owner: None,
                name: None,
                start: None,
                authored_definition_sha256: String::new(),
                evaluation_definition_sha256: String::new(),
                inputs_sha256: String::new(),
            },
            evaluated_at: evaluated_at.clone(),
            scope: Vec::new(),
            dependencies: Vec::new(),
            membership: Vec::new(),
            passages: Vec::new(),
            coverage: outcome.clone(),
            baseline_sha256: String::new(),
        };
        Self {
            artifact: "okf-query-result".into(),
            artifact_version: 1,
            query_contract: 2,
            query,
            evaluated_at,
            outcome,
            sources: Vec::new(),
            request_outcomes: Vec::new(),
            inclusions: Vec::new(),
            passages: Vec::new(),
            projections: Vec::new(),
            requirements: Vec::new(),
            diagnostics: Vec::new(),
            derivations: Vec::new(),
            explanation: Explanation::default(),
            baseline,
            baseline_comparison: None,
            result_sha256: String::new(),
        }
    }

    pub(crate) fn seal(self) -> Result<Self> {
        self.seal_with_expected(None, false)
    }

    pub(crate) fn seal_with_expected(
        mut self,
        expected: Option<&QueryBaseline>,
        mandatory: bool,
    ) -> Result<Self> {
        use crate::error::OkfError;
        if mandatory && expected.is_none() {
            return Err(OkfError::usage(
                "baseline-match requires an expected baseline",
            ));
        }
        if expected.is_some_and(|expected| !expected.is_usable()) {
            return Err(OkfError::usage(
                "expected query baseline lacks complete observations",
            ));
        }
        if self.query.kind == QueryKind::Exact {
            let digest = exact_definition_sha256(&self.request_outcomes)?;
            self.query.authored_definition_sha256.clone_from(&digest);
            self.query.evaluation_definition_sha256 = digest;
        }
        for projection in &mut self.projections {
            projection.projection_sha256 = codec::projection_checksum(projection)?;
        }
        self.baseline.query = BaselineIdentity::new(&self.query)?;
        self.baseline.dependencies.clone_from(&self.sources);
        self.baseline.passages = self.passages.iter().map(BaselinePassage::from).collect();
        self.baseline.coverage = self.outcome.clone();
        if let Some(expected) = expected {
            let comparison = compare_baseline(expected, &self.baseline);
            if mandatory {
                let status = match comparison.status {
                    ComparisonStatus::Matched => Satisfaction::Passed,
                    ComparisonStatus::Changed => Satisfaction::Failed,
                    ComparisonStatus::Unknown => Satisfaction::Unknown,
                };
                self.requirements.push(Requirement {
                    id: "baseline-match".into(),
                    rule: "baseline-match".into(),
                    population: json!({"kind":"evaluation"}),
                    status,
                    evidence: json!({"comparison":comparison.status}),
                    diagnostic_ids: Vec::new(),
                });
                self.outcome.satisfaction = validate::aggregate_requirements(&self.requirements);
                self.baseline.coverage.satisfaction = self.outcome.satisfaction;
            }
            self.baseline_comparison = Some(comparison);
        }
        self.baseline.baseline_sha256 = codec::baseline_checksum(&self.baseline)?;
        self.result_sha256 = codec::result_checksum(&self)?;
        validate::result(&self)?;
        Ok(self)
    }

    pub fn artifact_version(&self) -> u32 {
        self.artifact_version
    }
    pub fn query_contract(&self) -> u32 {
        self.query_contract
    }
    pub fn query(&self) -> &QueryIdentity {
        &self.query
    }
    pub fn evaluated_at(&self) -> &str {
        &self.evaluated_at
    }
    pub fn outcome(&self) -> &Outcome {
        &self.outcome
    }
    pub fn sources(&self) -> &[Dependency] {
        &self.sources
    }
    pub fn request_outcomes(&self) -> &[ExactOutcome] {
        &self.request_outcomes
    }
    pub fn inclusions(&self) -> &[Inclusion] {
        &self.inclusions
    }
    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }
    pub fn projections(&self) -> &[Projection] {
        &self.projections
    }
    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    pub fn derivations(&self) -> &[Value] {
        &self.derivations
    }
    pub fn explanation(&self) -> &Explanation {
        &self.explanation
    }
    pub fn baseline(&self) -> &QueryBaseline {
        &self.baseline
    }
    pub fn baseline_comparison(&self) -> Option<&BaselineComparison> {
        self.baseline_comparison.as_ref()
    }
    pub fn result_sha256(&self) -> &str {
        &self.result_sha256
    }
}
