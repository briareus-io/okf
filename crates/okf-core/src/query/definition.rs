//! Authored context compiler definitions and their checked predicate representation.
use crate::{
    bundle::catalog::valid_id,
    error::{OkfError, Result},
    model::standard::parse_timestamp,
    ports::structured::{parse_yaml, validate_yaml_value},
    query::{metadata, selector::Selector},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const QUERY_VERSION: u32 = 2;
const START: &str = "$start";

fn usage(message: impl Into<String>) -> OkfError {
    OkfError::Usage(message.into())
}

/// A checked v2 definition for an inline query or a bundle's saved query.
///
/// Use [`Self::parse`] to construct an inline definition from JSON or YAML. That parser
/// validates the authored document before storing both its original form and its typed fields.
/// Serde serialization emits the normalized fields. Use [`Self::authored_value`] to inspect
/// the original declarations.
///
/// ```compile_fail
/// use okf_core::query::definition::QueryDefinition;
///
/// let _: QueryDefinition = serde_json::from_str(r#"{"query_version":2,"from":"concept"}"#).unwrap();
/// ```
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct QueryDefinition {
    fields: DefinitionFields,
    #[serde(skip)]
    authored: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DefinitionFields {
    query_version: u32,
    from: QueryStart,
    #[serde(default)]
    inputs: BTreeMap<String, QueryInput>,
    #[serde(default)]
    branches: Vec<QueryBranch>,
    #[serde(default)]
    select: Vec<Selection>,
    #[serde(default)]
    requirements: Vec<Requirement>,
    #[serde(default)]
    source: SourcePolicy,
    #[serde(default)]
    limits: QueryLimits,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "StartValue", into = "StartValue")]
#[non_exhaustive]
pub enum QueryStart {
    Concept,
    List(PresetStart),
    Search(PresetStart),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "StartValue", into = "StartValue")]
pub(crate) enum BranchStart {
    Ref(String),
    Union(Vec<String>),
    List(PresetStart),
    Search(PresetStart),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum StartValue {
    Name(String),
    Union(Vec<String>),
    List { list: PresetStart },
    Search { search: PresetStart },
}
impl TryFrom<StartValue> for QueryStart {
    type Error = OkfError;
    fn try_from(value: StartValue) -> Result<Self> {
        match value {
            StartValue::Name(name) if name == "concept" => Ok(Self::Concept),
            StartValue::List { list } => Ok(Self::List(list)),
            StartValue::Search { search } => Ok(Self::Search(search)),
            _ => Err(usage("query start must be concept or a list/search preset")),
        }
    }
}
impl From<QueryStart> for StartValue {
    fn from(start: QueryStart) -> Self {
        match start {
            QueryStart::Concept => Self::Name("concept".into()),
            QueryStart::List(list) => Self::List { list },
            QueryStart::Search(search) => Self::Search { search },
        }
    }
}
impl From<StartValue> for BranchStart {
    fn from(value: StartValue) -> Self {
        match value {
            StartValue::Name(name) => Self::Ref(name),
            StartValue::Union(names) => Self::Union(names),
            StartValue::List { list } => Self::List(list),
            StartValue::Search { search } => Self::Search(search),
        }
    }
}
impl From<BranchStart> for StartValue {
    fn from(start: BranchStart) -> Self {
        match start {
            BranchStart::Ref(name) => Self::Name(name),
            BranchStart::Union(names) => Self::Union(names),
            BranchStart::List(list) => Self::List { list },
            BranchStart::Search(search) => Self::Search { search },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetStart {
    pub(crate) preset: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub(crate) bundle: Option<String>,
}
impl PresetStart {
    pub fn preset(&self) -> &str {
        &self.preset
    }

    pub fn bundle(&self) -> Option<&str> {
        self.bundle.as_deref()
    }

    fn validate(&self, explicit_owner: bool) -> Result<()> {
        if self.preset.trim().is_empty()
            || self.bundle.as_deref().is_some_and(|id| !valid_id(id))
            || (explicit_owner && self.bundle.is_none())
        {
            return Err(usage(
                "preset start requires a name and a valid registered bundle ID for an explicit owner",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryInput {
    #[serde(rename = "type")]
    type_: InputType,
    #[serde(default)]
    required: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum InputType {
    String,
    Boolean,
    Integer,
    Number,
    Array,
    Object,
}
impl QueryInput {
    pub fn kind(&self) -> InputType {
        self.type_
    }

    pub fn is_required(&self) -> bool {
        self.required
    }

    pub fn default_value(&self) -> Option<&Value> {
        self.default.as_ref()
    }

    pub fn values(&self) -> Option<&[String]> {
        self.values.as_deref()
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    fn accepts(&self, value: &Value) -> bool {
        match self.type_ {
            InputType::String => value.as_str().is_some_and(|value| {
                self.values
                    .as_ref()
                    .is_none_or(|allowed| allowed.iter().any(|choice| choice == value))
            }),
            InputType::Boolean => value.is_boolean(),
            InputType::Integer => value.is_i64() || value.is_u64(),
            InputType::Number => value.is_number(),
            InputType::Array => value.is_array(),
            InputType::Object => value.is_object(),
        }
    }

    fn validate(&self, name: &str) -> Result<()> {
        if name.trim().is_empty()
            || (self.required && self.default.is_some())
            || self
                .default
                .as_ref()
                .is_some_and(|value| !self.accepts(value))
            || self.values.as_ref().is_some_and(|values| {
                self.type_ != InputType::String || values.is_empty() || !unique(values)
            })
        {
            return Err(usage(format!(
                "invalid declaration or default for query input {name:?}"
            )));
        }
        Ok(())
    }
}

/// Distinguish an omitted key from an explicit YAML/JSON null.
fn present<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QueryBranch {
    pub(crate) id: String,
    pub(crate) from: BranchStart,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub(crate) type_: Option<QualifiedType>,
    #[serde(default)]
    pub(crate) steps: Vec<QueryStep>,
    #[serde(rename = "where", default)]
    pub(crate) where_: Vec<Predicate>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QualifiedType {
    pub(crate) bundle: String,
    pub(crate) concept: String,
}
impl QualifiedType {
    fn validate(&self) -> Result<()> {
        if !valid_id(&self.bundle) || self.concept.trim().is_empty() {
            return Err(usage(
                "qualified type requires a registered bundle ID and concept type",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Links,
    Backlinks,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "StepValue", into = "StepValue")]
pub(crate) struct QueryStep {
    pub(crate) direction: Direction,
    pub(crate) filters: StepFilters,
    pub(crate) source: Option<QualifiedType>,
    pub(crate) target: Option<QualifiedType>,
    pub(crate) repeat: Option<Repeat>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StepValue {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    links: Option<StepFilters>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    backlinks: Option<StepFilters>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<QualifiedType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<QualifiedType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repeat: Option<Repeat>,
}
impl TryFrom<StepValue> for QueryStep {
    type Error = OkfError;
    fn try_from(step: StepValue) -> Result<Self> {
        let (direction, filters) = match (step.links, step.backlinks) {
            (Some(filters), None) => (Direction::Links, filters),
            (None, Some(filters)) => (Direction::Backlinks, filters),
            _ => return Err(usage("step requires exactly one of links and backlinks")),
        };
        Ok(Self {
            direction,
            filters,
            source: step.source,
            target: step.target,
            repeat: step.repeat,
        })
    }
}
impl From<QueryStep> for StepValue {
    fn from(step: QueryStep) -> Self {
        let (links, backlinks) = match step.direction {
            Direction::Links => (Some(step.filters), None),
            Direction::Backlinks => (None, Some(step.filters)),
        };
        Self {
            links,
            backlinks,
            source: step.source,
            target: step.target,
            repeat: step.repeat,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StepFilters {
    pub(crate) kind: Vec<String>,
    pub(crate) inverse_kind: Vec<String>,
    pub(crate) related_type: Vec<String>,
    pub(crate) rule: Vec<String>,
    pub(crate) edge: Vec<Predicate>,
    pub(crate) related: Vec<Predicate>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Repeat {
    pub(crate) max_depth: usize,
}

#[derive(Debug, Clone)]
pub(crate) enum Predicate {
    Compare(Comparison),
    Record(RecordPredicate),
    Decision(DecisionPredicate),
    Or(Vec<Self>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum PredicateValue {
    Legacy(String),
    Compare(Comparison),
    Record { record: RecordPredicate },
    Decision { decision: DecisionPredicate },
}
impl<'de> Deserialize<'de> for Predicate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        match PredicateValue::deserialize(deserializer)? {
            PredicateValue::Legacy(raw) => Self::parse_legacy(&raw).map_err(de::Error::custom),
            PredicateValue::Compare(comparison) => Ok(Self::Compare(comparison)),
            PredicateValue::Record { record } => Ok(Self::Record(record)),
            PredicateValue::Decision { decision } => Ok(Self::Decision(decision)),
        }
    }
}
impl Serialize for Predicate {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Compare(comparison) => comparison.serialize(serializer),
            Self::Record(record) => BTreeMap::from([("record", record)]).serialize(serializer),
            Self::Decision(decision) => {
                BTreeMap::from([("decision", decision)]).serialize(serializer)
            }
            Self::Or(clauses) => clauses
                .iter()
                .map(Self::legacy_clause)
                .collect::<Result<Vec<_>>>()
                .map_err(serde::ser::Error::custom)?
                .join(" OR ")
                .serialize(serializer),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Comparison {
    pub(crate) field: String,
    pub(crate) op: Operator,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub(crate) value: Option<Operand>,
    #[serde(
        rename = "as",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub(crate) as_: Option<ScalarKind>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Operator {
    Eq,
    Ne,
    In,
    NotIn,
    Exists,
    Absent,
    IsNull,
    IsNotNull,
    Lt,
    Lte,
    Gt,
    Gte,
}
impl Operator {
    fn is_presence(self) -> bool {
        matches!(
            self,
            Self::Exists | Self::Absent | Self::IsNull | Self::IsNotNull
        )
    }
    fn is_ordered(self) -> bool {
        matches!(self, Self::Lt | Self::Lte | Self::Gt | Self::Gte)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ScalarKind {
    Number,
    Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub(crate) enum Operand {
    Literal(Value),
    Input(String),
    EvaluationTime { offset_seconds: i64 },
}
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum DynamicOperand {
    Input {
        input: String,
    },
    Evaluation {
        time: TimeOrigin,
        offset_seconds: i64,
    },
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TimeOrigin {
    Evaluation,
}
impl TryFrom<Value> for Operand {
    type Error = OkfError;
    fn try_from(value: Value) -> Result<Self> {
        if value.get("input").is_some() || value.get("time").is_some() {
            let dynamic = serde_json::from_value(value)
                .map_err(|error| usage(format!("invalid typed query operand: {error}")))?;
            return Ok(match dynamic {
                DynamicOperand::Input { input } => Self::Input(input),
                DynamicOperand::Evaluation {
                    time: TimeOrigin::Evaluation,
                    offset_seconds,
                } => Self::EvaluationTime { offset_seconds },
            });
        }
        Ok(Self::Literal(value))
    }
}
impl From<Operand> for Value {
    fn from(operand: Operand) -> Self {
        match operand {
            Operand::Literal(value) => value,
            Operand::Input(input) => json!({ "input": input }),
            Operand::EvaluationTime { offset_seconds } => {
                json!({ "time": "evaluation", "offset_seconds": offset_seconds })
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordPredicate {
    pub(crate) field: String,
    pub(crate) quantifier: Quantifier,
    #[serde(rename = "where")]
    pub(crate) where_: Vec<Predicate>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Quantifier {
    Any,
    All,
    None,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DecisionPredicate {
    pub(crate) field: String,
    pub(crate) pass: Vec<Value>,
    pub(crate) fail: Vec<Value>,
    pub(crate) unknown: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub(crate) id: String,
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) body: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section: Option<SectionSelector>,
    #[serde(default)]
    pub(crate) project: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) purpose: Option<Purpose>,
    #[serde(default)]
    pub(crate) required: Required,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "SectionValue", into = "SectionValue")]
pub(crate) enum SectionSelector {
    Path(Vec<String>),
    FromReference,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum SectionValue {
    Path(Vec<String>),
    Reference { from_reference: bool },
}
impl TryFrom<SectionValue> for SectionSelector {
    type Error = OkfError;
    fn try_from(value: SectionValue) -> Result<Self> {
        match value {
            SectionValue::Path(path)
                if !path.is_empty() && path.iter().all(|part| !part.trim().is_empty()) =>
            {
                Ok(Self::Path(path))
            }
            SectionValue::Reference {
                from_reference: true,
            } => Ok(Self::FromReference),
            _ => Err(usage(
                "section requires a nonempty title path or from_reference: true",
            )),
        }
    }
}
impl From<SectionSelector> for SectionValue {
    fn from(section: SectionSelector) -> Self {
        match section {
            SectionSelector::Path(path) => Self::Path(path),
            SectionSelector::FromReference => Self::Reference {
                from_reference: true,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "PurposeValue", into = "PurposeValue")]
pub(crate) enum Purpose {
    Literal(String),
    Edge(String),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum PurposeValue {
    Literal(String),
    Edge { edge: String },
}
impl From<PurposeValue> for Purpose {
    fn from(value: PurposeValue) -> Self {
        match value {
            PurposeValue::Literal(value) => Self::Literal(value),
            PurposeValue::Edge { edge } => Self::Edge(edge),
        }
    }
}
impl From<Purpose> for PurposeValue {
    fn from(purpose: Purpose) -> Self {
        match purpose {
            Purpose::Literal(value) => Self::Literal(value),
            Purpose::Edge(edge) => Self::Edge { edge },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "RequiredValue", into = "RequiredValue")]
pub(crate) enum Required {
    Fixed(bool),
    Edge(String),
}
impl Default for Required {
    fn default() -> Self {
        Self::Fixed(true)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum RequiredValue {
    Fixed(bool),
    Edge { edge: String },
}
impl From<RequiredValue> for Required {
    fn from(value: RequiredValue) -> Self {
        match value {
            RequiredValue::Fixed(value) => Self::Fixed(value),
            RequiredValue::Edge { edge } => Self::Edge(edge),
        }
    }
}
impl From<Required> for RequiredValue {
    fn from(required: Required) -> Self {
        match required {
            Required::Fixed(value) => Self::Fixed(value),
            Required::Edge(edge) => Self::Edge { edge },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Requirement {
    pub(crate) id: String,
    #[serde(rename = "in")]
    pub(crate) in_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) for_each: Option<String>,
    pub(crate) assert: Assertion,
    #[serde(default)]
    pub(crate) empty: Empty,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Empty {
    Pass,
    #[default]
    Fail,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "AssertionValue", into = "AssertionValue")]
pub(crate) enum Assertion {
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
    None(Vec<Predicate>),
    Count(Count),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum AssertionValue {
    All { all: Vec<Predicate> },
    Any { any: Vec<Predicate> },
    None { none: Vec<Predicate> },
    Count { count: Count },
}
impl From<AssertionValue> for Assertion {
    fn from(assertion: AssertionValue) -> Self {
        match assertion {
            AssertionValue::All { all } => Self::All(all),
            AssertionValue::Any { any } => Self::Any(any),
            AssertionValue::None { none } => Self::None(none),
            AssertionValue::Count { count } => Self::Count(count),
        }
    }
}
impl From<Assertion> for AssertionValue {
    fn from(assertion: Assertion) -> Self {
        match assertion {
            Assertion::All(all) => Self::All { all },
            Assertion::Any(any) => Self::Any { any },
            Assertion::None(none) => Self::None { none },
            Assertion::Count(count) => Self::Count { count },
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Count {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) min: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) max: Option<usize>,
    #[serde(rename = "where", default)]
    pub(crate) where_: Vec<Predicate>,
    #[serde(default)]
    pub(crate) unit: CountUnit,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CountUnit {
    #[default]
    Concept,
    Passage,
    Occurrence,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourcePolicy {
    mode: SourceMode,
    baseline: BaselineMode,
}
impl SourcePolicy {
    pub fn mode(&self) -> SourceMode {
        self.mode
    }

    pub fn baseline(&self) -> BaselineMode {
        self.baseline
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SourceMode {
    #[default]
    Selected,
    Current,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum BaselineMode {
    #[default]
    Compare,
    Match,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryLimits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) documents: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) edges: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) derivations: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) passage_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trace_entries: Option<usize>,
}

impl QueryDefinition {
    /// Parse a standalone JSON/YAML definition using the same grammar as a saved query.
    pub fn parse(text: &str) -> Result<Self> {
        Self::from_checked_yaml_value(parse_yaml(text)?)
    }

    pub(crate) fn from_yaml_value(raw: yaml_serde::Value) -> Result<Self> {
        validate_yaml_value(&raw)?;
        Self::from_checked_yaml_value(raw)
    }

    fn from_checked_yaml_value(raw: yaml_serde::Value) -> Result<Self> {
        let fields: DefinitionFields =
            yaml_serde::from_value(raw.clone()).map_err(|error| usage(error.to_string()))?;
        fields.validate()?;
        let authored = serde_json::to_value(raw)
            .map_err(|error| usage(format!("query definition is not JSON-compatible: {error}")))?;
        Ok(Self { fields, authored })
    }

    pub fn from(&self) -> &QueryStart {
        &self.fields.from
    }

    pub fn source(&self) -> SourcePolicy {
        self.fields.source
    }

    pub fn inputs(&self) -> &BTreeMap<String, QueryInput> {
        &self.fields.inputs
    }

    pub fn limits(&self) -> QueryLimits {
        self.fields.limits
    }

    pub fn selections(&self) -> &[Selection] {
        &self.fields.select
    }

    pub(crate) fn branches(&self) -> &[QueryBranch] {
        &self.fields.branches
    }

    pub(crate) fn requirements(&self) -> &[Requirement] {
        &self.fields.requirements
    }

    /// Preserve shorthand and omitted defaults in the parsed definition.
    pub fn authored_value(&self) -> &Value {
        &self.authored
    }

    /// Bind typed invocation values and check them against their declared uses.
    pub fn bind_inputs(
        &self,
        supplied: &BTreeMap<String, Value>,
    ) -> Result<BTreeMap<String, Value>> {
        self.fields.bind_inputs(supplied)
    }
}

impl DefinitionFields {
    /// Validate version, dependencies, selectors and operand shapes before interpretation.
    fn validate(&self) -> Result<()> {
        if self.query_version != QUERY_VERSION {
            return Err(usage(format!(
                "unsupported query_version {}; supported: {QUERY_VERSION}",
                self.query_version
            )));
        }
        if let QueryStart::List(preset) | QueryStart::Search(preset) = &self.from {
            preset.validate(false)?;
        }
        for (name, declaration) in &self.inputs {
            declaration.validate(name)?;
        }
        self.limits.validate()?;

        let mut populations = BTreeMap::from([(START, Population::default())]);
        for branch in &self.branches {
            check_identifier("branch", &branch.id)?;
            if populations.contains_key(branch.id.as_str()) {
                return Err(usage(format!("duplicate branch ID {:?}", branch.id)));
            }
            if let Some(qualified) = &branch.type_ {
                qualified.validate()?;
            }
            let mut population = Population::default();
            match &branch.from {
                BranchStart::Ref(parent) => population.add_parent(parent, &populations)?,
                BranchStart::Union(parents) => {
                    if parents.is_empty() {
                        return Err(usage(
                            "branch union requires at least one earlier population",
                        ));
                    }
                    for parent in parents {
                        population.add_parent(parent, &populations)?;
                    }
                }
                BranchStart::List(preset) | BranchStart::Search(preset) => preset.validate(true)?,
            }
            for step in &branch.steps {
                step.validate(&self.inputs)?;
                population.links = step.direction == Direction::Links;
                population.backlinks = step.direction == Direction::Backlinks;
            }
            validate_predicates(&branch.where_, &self.inputs, false)?;
            populations.insert(&branch.id, population);
        }

        let mut selection_ids = BTreeSet::new();
        let mut sections = BTreeSet::new();
        for selection in &self.select {
            check_identifier("selection", &selection.id)?;
            if !selection_ids.insert(&selection.id) {
                return Err(usage(format!("duplicate selection ID {:?}", selection.id)));
            }
            let population = find_population(&populations, &selection.from)?;
            selection.validate(population)?;
            if selection.section.is_some() {
                sections.insert(selection.from.as_str());
            }
        }

        let mut requirement_ids = BTreeSet::new();
        for requirement in &self.requirements {
            check_identifier("requirement", &requirement.id)?;
            if !requirement_ids.insert(&requirement.id) {
                return Err(usage(format!(
                    "duplicate requirement ID {:?}",
                    requirement.id
                )));
            }
            let population = find_population(&populations, &requirement.in_)?;
            if let Some(parent) = &requirement.for_each
                && !population.descends_from(parent, &populations)
            {
                return Err(usage(format!(
                    "requirement {:?}: for_each population {parent:?} must be an ancestor of {:?}",
                    requirement.id, requirement.in_
                )));
            }
            let predicates = match &requirement.assert {
                Assertion::All(conditions)
                | Assertion::Any(conditions)
                | Assertion::None(conditions) => conditions,
                Assertion::Count(count) => {
                    count.validate()?;
                    if count.unit == CountUnit::Passage
                        && !sections.contains(requirement.in_.as_str())
                    {
                        return Err(usage(format!(
                            "requirement {:?}: passage count needs a section selection for population {:?}",
                            requirement.id, requirement.in_
                        )));
                    }
                    &count.where_
                }
            };
            validate_predicates(predicates, &self.inputs, false)?;
        }
        Ok(())
    }

    fn bind_inputs(&self, supplied: &BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>> {
        for name in supplied.keys() {
            if !self.inputs.contains_key(name) {
                return Err(usage(format!("unknown query input {name:?}")));
            }
        }
        let mut bound = BTreeMap::new();
        for (name, declaration) in &self.inputs {
            match supplied.get(name).or(declaration.default.as_ref()) {
                Some(value) if declaration.accepts(value) => {
                    bound.insert(name.clone(), value.clone());
                }
                Some(_) => return Err(usage(format!("invalid value for query input {name:?}"))),
                None if declaration.required => {
                    return Err(usage(format!("missing required query input {name:?}")));
                }
                None => {}
            }
        }
        for branch in &self.branches {
            validate_bound_predicates(&branch.where_, &bound)?;
            for step in &branch.steps {
                validate_bound_predicates(&step.filters.edge, &bound)?;
                validate_bound_predicates(&step.filters.related, &bound)?;
            }
        }
        for requirement in &self.requirements {
            let predicates = match &requirement.assert {
                Assertion::All(conditions)
                | Assertion::Any(conditions)
                | Assertion::None(conditions) => conditions,
                Assertion::Count(count) => &count.where_,
            };
            validate_bound_predicates(predicates, &bound)?;
        }
        Ok(bound)
    }
}

impl QueryLimits {
    pub fn documents(&self) -> Option<usize> {
        self.documents
    }

    pub fn edges(&self) -> Option<usize> {
        self.edges
    }

    pub fn derivations(&self) -> Option<usize> {
        self.derivations
    }

    pub fn source_bytes(&self) -> Option<usize> {
        self.source_bytes
    }

    pub fn passage_bytes(&self) -> Option<usize> {
        self.passage_bytes
    }

    pub fn trace_entries(&self) -> Option<usize> {
        self.trace_entries
    }

    fn validate(&self) -> Result<()> {
        if [
            self.documents,
            self.edges,
            self.derivations,
            self.source_bytes,
            self.passage_bytes,
            self.trace_entries,
        ]
        .contains(&Some(0))
        {
            return Err(usage("query work limits must be positive"));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Population<'a> {
    parents: Vec<&'a str>,
    links: bool,
    backlinks: bool,
}
impl<'a> Population<'a> {
    fn add_parent(&mut self, parent: &'a str, populations: &BTreeMap<&str, Self>) -> Result<()> {
        let inherited = find_population(populations, parent)?;
        self.parents.push(parent);
        self.links |= inherited.links;
        self.backlinks |= inherited.backlinks;
        Ok(())
    }

    fn descends_from(&self, ancestor: &str, populations: &BTreeMap<&str, Self>) -> bool {
        let mut pending = self.parents.clone();
        let mut visited = BTreeSet::new();
        while let Some(parent) = pending.pop() {
            if parent == ancestor {
                return true;
            }
            if visited.insert(parent) {
                pending.extend(populations[parent].parents.iter().copied());
            }
        }
        false
    }
}
fn find_population<'a, 'p>(
    populations: &'a BTreeMap<&str, Population<'p>>,
    name: &str,
) -> Result<&'a Population<'p>> {
    populations.get(name).ok_or_else(|| {
        usage(format!(
            "unknown or forward reference to query population {name:?}"
        ))
    })
}

fn check_identifier(kind: &str, id: &str) -> Result<()> {
    if id.trim().is_empty() || id.starts_with('$') {
        return Err(usage(format!("invalid {kind} ID {id:?}")));
    }
    Ok(())
}
fn unique<T: Ord>(items: &[T]) -> bool {
    items.iter().collect::<BTreeSet<_>>().len() == items.len()
}

impl QueryStep {
    fn validate(&self, inputs: &BTreeMap<String, QueryInput>) -> Result<()> {
        for qualified in self.source.iter().chain(&self.target) {
            qualified.validate()?;
        }
        if self
            .repeat
            .is_some_and(|repeat| !(1..=64).contains(&repeat.max_depth))
        {
            return Err(usage("repeat.max_depth must be in 1..=64"));
        }
        if self
            .filters
            .kind
            .iter()
            .chain(&self.filters.inverse_kind)
            .chain(&self.filters.related_type)
            .chain(&self.filters.rule)
            .any(|item| item.trim().is_empty())
        {
            return Err(usage("relationship filter values must be nonempty"));
        }
        validate_predicates(&self.filters.edge, inputs, false)?;
        validate_predicates(&self.filters.related, inputs, false)
    }
}

impl Selection {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn has_section(&self) -> bool {
        self.section.is_some()
    }

    pub(crate) fn effective_projection(&self) -> Vec<String> {
        if !self.body && self.section.is_none() && self.project.is_empty() {
            ["$id", "$bundle", "$version"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        } else {
            self.project.clone()
        }
    }

    fn validate(&self, population: &Population<'_>) -> Result<()> {
        if self.body && self.section.is_some() {
            return Err(usage(format!(
                "selection {:?} requests both body and section",
                self.id
            )));
        }
        match &self.section {
            Some(SectionSelector::FromReference) if !population.links => {
                return Err(usage(format!(
                    "selection {:?}: from_reference requires an outgoing terminal occurrence",
                    self.id
                )));
            }
            Some(SectionSelector::Path(path))
                if path.is_empty() || path.iter().any(|part| part.trim().is_empty()) =>
            {
                return Err(usage(format!(
                    "selection {:?} has an invalid section path",
                    self.id
                )));
            }
            _ => {}
        }
        let edge_fields = match (&self.purpose, &self.required) {
            (Some(Purpose::Edge(purpose)), Required::Edge(required)) => vec![purpose, required],
            (Some(Purpose::Edge(field)), _) | (_, Required::Edge(field)) => vec![field],
            _ => Vec::new(),
        };
        for field in edge_fields {
            if !population.links && !population.backlinks {
                return Err(usage(format!(
                    "selection {:?} uses edge attributes without a terminal occurrence",
                    self.id
                )));
            }
            if field.trim().is_empty() {
                return Err(usage(format!(
                    "selection {:?} has an empty edge attribute",
                    self.id
                )));
            }
        }
        for field in &self.project {
            validate_field(field, false)?;
        }
        Ok(())
    }
}

impl Count {
    fn validate(&self) -> Result<()> {
        if (self.min.is_none() && self.max.is_none())
            || self.min.zip(self.max).is_some_and(|(min, max)| min > max)
        {
            return Err(usage(
                "count requires min or max and min must not exceed max",
            ));
        }
        Ok(())
    }
}

fn validate_field(field: &str, record_local: bool) -> Result<()> {
    if record_local {
        Selector::parse(field)?;
        return Ok(());
    }
    if matches!(
        field,
        "$generated_at" | "$latest_verified_at" | "$verification_current"
    ) {
        return Ok(());
    }
    metadata::validate_projection_field(field)
}

fn scalar(value: &Value) -> bool {
    value.is_boolean() || value.is_number() || value.is_string()
}

fn validate_predicates(
    predicates: &[Predicate],
    inputs: &BTreeMap<String, QueryInput>,
    record_local: bool,
) -> Result<()> {
    for predicate in predicates {
        match predicate {
            Predicate::Compare(comparison) => comparison.validate(inputs, record_local)?,
            Predicate::Record(record) => {
                validate_field(&record.field, true)?;
                validate_predicates(&record.where_, inputs, true)?;
            }
            Predicate::Decision(decision) => {
                validate_field(&decision.field, record_local)?;
                let mut values = BTreeSet::new();
                for value in decision
                    .pass
                    .iter()
                    .chain(&decision.fail)
                    .chain(&decision.unknown)
                {
                    if !scalar(value) || !values.insert(value.to_string()) {
                        return Err(usage(format!(
                            "decision {:?} requires disjoint sets of scalar values",
                            decision.field
                        )));
                    }
                }
            }
            Predicate::Or(clauses) => {
                if !(2..=64).contains(&clauses.len()) {
                    return Err(usage("disjunction requires 2..=64 clauses"));
                }
                for clause in clauses {
                    clause.legacy_clause()?;
                }
                validate_predicates(clauses, inputs, record_local)?;
            }
        }
    }
    Ok(())
}

fn validate_bound_predicates(
    predicates: &[Predicate],
    bound: &BTreeMap<String, Value>,
) -> Result<()> {
    for predicate in predicates {
        match predicate {
            Predicate::Compare(comparison) => {
                if let Some(Operand::Input(name)) = &comparison.value {
                    let value = bound
                        .get(name)
                        .ok_or_else(|| usage(format!("unbound input {name:?}")))?;
                    comparison.validate_literal(value).map_err(|error| {
                        usage(format!(
                            "query input {name:?} cannot be used with {:?}: {error}",
                            comparison.field
                        ))
                    })?;
                }
            }
            Predicate::Record(record) => validate_bound_predicates(&record.where_, bound)?,
            Predicate::Or(clauses) => validate_bound_predicates(clauses, bound)?,
            Predicate::Decision(_) => {}
        }
    }
    Ok(())
}

impl Comparison {
    fn validate(&self, inputs: &BTreeMap<String, QueryInput>, record_local: bool) -> Result<()> {
        validate_field(&self.field, record_local)?;
        if self.op.is_ordered() != self.as_.is_some() {
            return Err(usage(format!(
                "predicate {:?}: as is required for ordered comparisons and forbidden otherwise",
                self.field
            )));
        }
        if self.op.is_presence() != self.value.is_none() {
            return Err(usage(format!(
                "predicate {:?}: presence operators omit value, other operators require it",
                self.field
            )));
        }
        match &self.value {
            Some(Operand::Literal(value)) => self.validate_literal(value),
            Some(Operand::EvaluationTime { .. }) if self.as_ != Some(ScalarKind::Timestamp) => Err(
                usage("evaluation time is only valid in an ordered timestamp predicate"),
            ),
            Some(Operand::Input(name)) => {
                let input = inputs.get(name).ok_or_else(|| {
                    usage(format!(
                        "predicate {:?} references undeclared input {name:?}",
                        self.field
                    ))
                })?;
                if !input.required && input.default.is_none() {
                    return Err(usage(format!(
                        "referenced input {name:?} requires a declared default or required: true"
                    )));
                }
                let compatible = match (self.op, self.as_) {
                    (Operator::In | Operator::NotIn, _) => input.type_ == InputType::Array,
                    (_, Some(ScalarKind::Number)) => {
                        matches!(input.type_, InputType::Integer | InputType::Number)
                    }
                    (_, Some(ScalarKind::Timestamp)) => input.type_ == InputType::String,
                    _ => matches!(
                        input.type_,
                        InputType::String
                            | InputType::Boolean
                            | InputType::Integer
                            | InputType::Number
                    ),
                };
                if !compatible {
                    return Err(usage(format!(
                        "input {name:?} has an incompatible predicate type"
                    )));
                }
                if let Some(default) = &input.default {
                    self.validate_literal(default)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn validate_literal(&self, value: &Value) -> Result<()> {
        let valid = match (self.op, self.as_) {
            (Operator::In | Operator::NotIn, _) => value
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(scalar)),
            (_, Some(ScalarKind::Number)) => value.is_number(),
            (_, Some(ScalarKind::Timestamp)) => value.as_str().and_then(parse_timestamp).is_some(),
            _ => scalar(value),
        };
        if valid {
            Ok(())
        } else {
            Err(usage(format!(
                "invalid operand for query predicate {:?}",
                self.field
            )))
        }
    }
}

impl Predicate {
    /// Adapt an unversioned Condition string into the same predicate tree as typed syntax.
    pub(crate) fn parse_legacy(raw: &str) -> Result<Self> {
        let mut clauses =
            metadata::Condition::parse_context_clauses(raw, |field| validate_field(field, false))?
                .into_iter()
                .map(|(field, operator)| {
                    use metadata::Operator as Legacy;
                    let (op, value) = match operator {
                        Legacy::Eq(value) => (Operator::Eq, Some(value)),
                        Legacy::Ne(value) => (Operator::Ne, Some(value)),
                        Legacy::In(values) => (Operator::In, Some(Value::Array(values))),
                        Legacy::NotIn(values) => (Operator::NotIn, Some(Value::Array(values))),
                        Legacy::Exists => (Operator::Exists, None),
                        Legacy::Absent => (Operator::Absent, None),
                        Legacy::IsNull => (Operator::IsNull, None),
                        Legacy::IsNotNull => (Operator::IsNotNull, None),
                    };
                    Self::Compare(Comparison {
                        field,
                        op,
                        value: value.map(Operand::Literal),
                        as_: None,
                    })
                })
                .collect::<Vec<_>>();
        if clauses.len() == 1 {
            Ok(clauses.remove(0))
        } else {
            Ok(Self::Or(clauses))
        }
    }

    fn legacy_clause(&self) -> Result<String> {
        let Self::Compare(comparison) = self else {
            return Err(usage("disjunction only supports legacy comparison clauses"));
        };
        let field = &comparison.field;
        let op = match comparison.op {
            Operator::Eq => "=",
            Operator::Ne => "!=",
            Operator::In => " in ",
            Operator::NotIn => " not in ",
            Operator::Exists => " exists",
            Operator::Absent => " absent",
            Operator::IsNull => " is null",
            Operator::IsNotNull => " is not null",
            _ => {
                return Err(usage(
                    "ordered comparisons are unavailable in legacy disjunctions",
                ));
            }
        };
        match &comparison.value {
            Some(Operand::Literal(value)) => Ok(format!("{field}{op}{value}")),
            None if comparison.op.is_presence() => Ok(format!("{field}{op}")),
            _ => Err(usage("invalid disjunction operand")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERBOSE: &str = include_str!(
        "../../../../knowledge/.okf-bundle/examples/context-compiler/task-context.yaml"
    );
    const CONCISE: &str = include_str!(
        "../../../../knowledge/.okf-bundle/examples/context-compiler/task-context-minimal.yaml"
    );
    const CONSUMERS: &str = include_str!(
        "../../../../knowledge/.okf-bundle/examples/context-compiler/procedure-consumers.yaml"
    );

    #[test]
    fn both_authored_fixtures_and_incoming_consumers_compile() {
        let verbose = QueryDefinition::parse(VERBOSE).unwrap();
        let concise = QueryDefinition::parse(CONCISE).unwrap();
        let consumers = QueryDefinition::parse(CONSUMERS).unwrap();
        assert_eq!(verbose.branches().len(), concise.branches().len());
        assert_eq!(verbose.selections().len(), concise.selections().len());
        assert_eq!(verbose.requirements().len(), concise.requirements().len());
        assert_ne!(verbose.authored_value(), concise.authored_value());
        let inputs = verbose.bind_inputs(&BTreeMap::new()).unwrap();
        assert_eq!(inputs["role_tag"], "role:technician");
        assert!(concise.bind_inputs(&BTreeMap::new()).unwrap().is_empty());
        assert_eq!(
            consumers.branches()[0].steps[0].direction,
            Direction::Backlinks
        );
        for query in [verbose, concise, consumers] {
            let serialized = serde_json::to_string(&query).unwrap();
            QueryDefinition::parse(&serialized).unwrap();
        }
    }

    #[test]
    fn condition_strings_normalize_to_typed_predicates_and_preserve_authored_syntax() {
        let shorthand = QueryDefinition::parse(
            "query_version: 2\nfrom: concept\nbranches:\n- {id: b, from: $start, where: ['title=\"A\"']}",
        )
        .unwrap();
        let typed = QueryDefinition::parse(
            "query_version: 2\nfrom: concept\nbranches:\n- {id: b, from: $start, where: [{field: title, op: eq, value: A}]}",
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&shorthand).unwrap(),
            serde_json::to_value(&typed).unwrap()
        );
        assert_ne!(shorthand.authored_value(), typed.authored_value());

        let source = r#"title="A OR B" OR $verification_current=true"#;
        let predicate = Predicate::parse_legacy(source).unwrap();
        assert!(matches!(&predicate, Predicate::Or(items) if items.len() == 2));
        let encoded = serde_json::to_string(&predicate).unwrap();
        let parsed: Predicate = serde_json::from_str(&encoded).unwrap();
        assert!(matches!(parsed, Predicate::Or(items) if items.len() == 2));
        assert!(metadata::Condition::parse("$verification_current=true").is_err());
    }

    #[test]
    fn validates_input_declarations_defaults_and_supplied_operands() {
        let definition = |declaration: &str, predicate: &str| {
            QueryDefinition::parse(&format!(
                "query_version: 2\nfrom: concept\ninputs: {{test: {declaration}}}\nbranches:\n- {{id: b, from: $start, where: [{predicate}]}}",
            ))
        };
        let timestamp = "{field: stale_after, op: gt, as: timestamp, value: {input: test}}";
        let date = "2025-01-01T00:00:00Z";
        let query = definition(&format!("{{type: string, default: '{date}'}}"), timestamp).unwrap();
        assert_eq!(query.bind_inputs(&BTreeMap::new()).unwrap()["test"], date);
        for input in [Value::Null, json!("2025-01-01"), json!(42)] {
            assert!(
                query
                    .bind_inputs(&BTreeMap::from([("test".into(), input)]))
                    .is_err()
            );
        }
        assert!(
            query
                .bind_inputs(&BTreeMap::from([("other".into(), json!(date))]))
                .is_err()
        );
        for declaration in [
            "{type: string}",
            "{type: string, default: null}",
            "{type: string, default: '2025-01-01'}",
            "{type: string, default: 'abc', values: ['def']}",
            "{type: integer, required: true}",
            "{type: boolean, values: ['true']}",
        ] {
            assert!(definition(declaration, timestamp).is_err(), "{declaration}");
        }
        let required = definition("{type: string, required: true}", timestamp).unwrap();
        assert!(required.bind_inputs(&BTreeMap::new()).is_err());
        let membership = definition(
            "{type: array, required: true}",
            "{field: 'tags[]', op: in, value: {input: test}}",
        )
        .unwrap();
        assert!(
            membership
                .bind_inputs(&BTreeMap::from([("test".into(), json!(["a"]))]))
                .is_ok()
        );
        assert!(
            membership
                .bind_inputs(&BTreeMap::from([("test".into(), json!([null]))]))
                .is_err()
        );
    }

    #[test]
    fn rejects_invalid_shapes_and_references() {
        for source in [
            "unknown: true",
            "inputs: {a: {type: executable}}",
            "inputs: {a: {type: string}, a: {type: string}}",
            "limits: {documents: 0}",
            "limits: {encoded_result_bytes: 32}",
            "branches: [{id: b, from: b}]",
            "branches: [{id: a, from: b}, {id: b, from: $start}]",
            "branches: [{id: b, from: $start}, {id: b, from: $start}]",
            "branches: [{id: b, from: []}]",
            "branches: [{id: b, from: {list: {preset: x}}}]",
            "branches: [{id: b, from: $start, steps: [{links: {}, backlinks: {}}]}]",
            "branches: [{id: b, from: $start, steps: [{links: null, backlinks: {}}]}]",
            "branches: [{id: b, from: $start, steps: [{links: {}, repeat: {max_depth: 65}}]}]",
            "branches: [{id: b, from: $start, where: [{field: title, op: exec}]}]",
            "branches: [{id: b, from: $start, where: [{field: title, op: exists, value: null}]}]",
            "branches: [{id: b, from: $start, where: [{field: title, op: eq, value: {input: a}}]}]",
            "branches: [{id: b, from: $start, where: [{field: n, op: gt, value: 1}]}]",
            "branches: [{id: b, from: $start, where: [{field: n, op: gt, as: number, value: '1'}]}]",
            "branches: [{id: b, from: $start, where: [{field: n, op: gt, as: number, value: {time: evaluation, offset_seconds: 0}}]}]",
            "branches: [{id: b, from: $start, where: [{decision: {field: n, pass: [x], fail: [x], unknown: []}}]}]",
            "select: [{id: a, from: $start, section: []}]",
            "select: [{id: a, from: $start, body: true, section: [Heading]}]",
            "select: [{id: a, from: $start, purpose: {edge: purpose}}]",
            "select: [{id: a, from: $start, section: {from_reference: true}}]",
            "requirements: [{id: a, in: $start, assert: {all: [], any: []}}]",
            "requirements: [{id: a, in: $start, assert: {count: {min: 2, max: 1}}}]",
            "requirements: [{id: a, in: $start, assert: {count: {min: 0, unit: passage}}}]",
            "requirements: [{id: a, in: $start, for_each: $start, assert: {all: []}}]",
        ] {
            assert!(
                QueryDefinition::parse(&format!("query_version: 2\nfrom: concept\n{source}"))
                    .is_err(),
                "{source}",
            );
        }
    }

    #[test]
    fn checks_authored_yaml_at_each_definition_entry_point() {
        assert!(QueryDefinition::parse("query_version: 2\nfrom: &start concept").is_err());
        let nonfinite =
            "query_version: 2\nfrom: concept\ninputs: {x: {type: object, default: {value: .inf}}}";
        let merge = "query_version: 2\nfrom: concept\ninputs: {x: {type: object, default: {<<: {value: 1}}}}";
        for source in [nonfinite, merge] {
            let raw = yaml_serde::from_str(source).unwrap();
            assert!(QueryDefinition::from_yaml_value(raw).is_err());
        }
    }

    #[test]
    fn source_target_context_tracks_last_step_and_mixed_union() {
        let prefix = "query_version: 2\nfrom: concept\nbranches:\n- {id: out, from: $start, steps: [{links: {}}]}\n- {id: in, from: out, steps: [{backlinks: {}}]}\n- {id: mixed, from: [in, out]}\n";
        let section = |from: &str| {
            format!("{prefix}select: [{{id: s, from: {from}, section: {{from_reference: true}}}}]")
        };
        assert!(QueryDefinition::parse(&section("in")).is_err());
        assert!(QueryDefinition::parse(&section("out")).is_ok());
        assert!(QueryDefinition::parse(&section("mixed")).is_ok());
    }
}
