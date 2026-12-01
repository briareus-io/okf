//! Typed v2 predicate interpretation over a concept, an edge, or one nested record.

use super::definition::{Operand, Operator, Predicate, Quantifier, ScalarKind};
use super::selector::{Selector, Step};
use crate::error::{OkfError, Result};
use crate::model::concept::Concept;
use crate::model::standard::{Timestamp, parse_timestamp};
use crate::ontology::field_types::{ResolvedField, ResolvedType, resolve_field, yaml_equal};
use crate::ontology::schema::{ConceptType, FieldType, Ontology, RelationshipRule};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value as Json;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Truth {
    #[default]
    False,
    Unknown,
    True,
}

impl Truth {
    pub(crate) fn and(self, other: Self) -> Self {
        self.min(other)
    }

    pub(crate) fn or(self, other: Self) -> Self {
        self.max(other)
    }

    pub(crate) fn not(self) -> Self {
        match self {
            Self::False => Self::True,
            Self::True => Self::False,
            Self::Unknown => Self::Unknown,
        }
    }
}

impl From<bool> for Truth {
    fn from(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
}

pub(crate) struct DocumentFields<'a> {
    pub(crate) concept: &'a Concept,
    pub(crate) bundle: &'a str,
    pub(crate) version: &'a str,
}

impl DocumentFields<'_> {
    fn computed(&self, field: &str) -> Option<Value> {
        let concept = self.concept;
        match field {
            "$id" => Some(Value::String(concept.id.0.clone())),
            "$bundle" => Some(Value::String(self.bundle.into())),
            "$version" => Some(Value::String(self.version.into())),
            "$trust_tier" => Some(Value::String(concept.trust_tier().as_str().into())),
            "$effective_status" => {
                if concept
                    .frontmatter
                    .get("status")
                    .is_some_and(|value| !value.is_string())
                {
                    return None;
                }
                Some(Value::String(concept.effective_status().into()))
            }
            "$generated_at" => concept
                .generated_at()
                .filter(|value| parse_timestamp(value).is_some())
                .map(|value| Value::String(value.into())),
            "$latest_verified_at" => concept
                .latest_verified_at()
                .map(|value| Value::String(value.into())),
            "$verification_current" => concept.verification_current().map(Value::Bool),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Fields<'a> {
    Concept(Option<(&'a Ontology, &'a ConceptType)>),
    Edge(&'a Ontology, &'a ConceptType, &'a RelationshipRule),
    Record(&'a ResolvedType),
    Unavailable,
}

fn leaf(base: FieldType) -> ResolvedType {
    ResolvedType {
        description: None,
        base,
        values: Vec::new(),
        item: None,
        fields: IndexMap::new(),
        constraints: IndexMap::new(),
    }
}

fn list(item: ResolvedType) -> ResolvedType {
    ResolvedType {
        item: Some(Box::new(item)),
        ..leaf(FieldType::List)
    }
}

fn record(fields: &[(&str, FieldType)]) -> ResolvedType {
    ResolvedType {
        fields: fields
            .iter()
            .map(|(name, base)| {
                (
                    (*name).into(),
                    ResolvedField {
                        required: false,
                        ty: leaf(*base),
                    },
                )
            })
            .collect(),
        ..leaf(FieldType::Object)
    }
}

fn with_property(mut record: ResolvedType, name: &str, ty: ResolvedType) -> ResolvedType {
    record.fields.insert(
        name.into(),
        ResolvedField {
            required: false,
            ty,
        },
    );
    record
}

fn standard(field: &str) -> Option<ResolvedType> {
    use FieldType::*;
    let window = || record(&[("from", Datetime), ("to", Datetime)]);
    Some(match field {
        "$id" | "$bundle" | "$version" | "$trust_tier" | "$effective_status" | "type" | "title"
        | "description" | "status" | "license" => leaf(String),
        "$generated_at" | "$latest_verified_at" | "stale_after" | "timestamp" => leaf(Datetime),
        "$verification_current" => leaf(Bool),
        "tags" | "aliases" => list(leaf(String)),
        "generated" => record(&[("by", String), ("at", Datetime)]),
        "verified" => list(record(&[
            ("by", String),
            ("at", Datetime),
            ("scope", String),
        ])),
        "usage_window" => window(),
        "sources" => {
            let source = record(&[
                ("resource", String),
                ("kind", String),
                ("id", String),
                ("author", String),
                ("rel", String),
                ("at", Datetime),
                ("last_modified", Datetime),
                ("usage_count", Int),
            ]);
            let fingerprint = record(&[
                ("blob_sha", String),
                ("commit_sha", String),
                ("content_sha256", String),
                ("section_sha256", String),
                ("sha256", String),
                ("etag", String),
                ("last_modified", String),
            ]);
            let mapping = with_property(
                record(&[("id", String), ("path", String)]),
                "snapshot",
                record(&[
                    ("commit", String),
                    ("ref", String),
                    ("label", String),
                    ("digest", String),
                ]),
            );
            list(with_property(
                with_property(
                    with_property(source, "fingerprint", fingerprint),
                    "bundle_ref",
                    mapping,
                ),
                "usage_window",
                window(),
            ))
        }
        _ => return None,
    })
}

impl Fields<'_> {
    fn shape(self, field: &str) -> Result<Option<ResolvedType>> {
        if field.starts_with('$') {
            return match self {
                Self::Concept(_) => standard(field)
                    .map(Some)
                    .ok_or_else(|| invalid(field, "unknown computed value")),
                Self::Unavailable => Ok(None),
                _ => Err(invalid(field, "computed values require a concept")),
            };
        }
        let selector = Selector::parse(field)?;
        let Some((Step::Key(first), tail)) = selector.steps.split_first() else {
            return Err(invalid(field, "expected a field selector"));
        };
        let first_type = match self {
            Self::Concept(declaration) => {
                if first == "tags"
                    && let Some((ontology, kind)) = declaration
                    && let Some(field) = kind.fields.get(first)
                {
                    Some(resolve_field(ontology, field)?.ty)
                } else if let Some(ty) = standard(first) {
                    Some(ty)
                } else if let Some((ontology, kind)) = declaration {
                    declared_field(ontology, kind, first, tail)?
                } else {
                    return Ok(None);
                }
            }
            Self::Edge(ontology, kind, rule) => {
                let target = rule
                    .attributes
                    .get(first)
                    .ok_or_else(|| invalid(field, "undeclared relationship attribute"))?;
                let attribute = Self::Concept(Some((ontology, kind))).shape(target)?;
                let Some(ty) = attribute else {
                    return Ok(None);
                };
                Some(ty)
            }
            Self::Record(record) => record.fields.get(first).map(|f| f.ty.clone()),
            Self::Unavailable => return Ok(None),
        };
        let mut current = first_type.ok_or_else(|| invalid(field, "undeclared field"))?;
        let singleton_record = matches!(self, Self::Concept(_))
            && first == "verified"
            && matches!(tail.first(), Some(Step::Key(_)));
        if singleton_record && let Some(item) = current.item.take() {
            current = *item;
        }
        for step in tail {
            current = match step {
                Step::Key(name) => current.fields.get(name).map(|f| f.ty.clone()),
                Step::Each => current.item.map(|ty| *ty),
            }
            .ok_or_else(|| invalid(field, "selector is incompatible with declared type"))?;
        }
        Ok(Some(current))
    }
}

fn declared_field(
    ontology: &Ontology,
    kind: &ConceptType,
    name: &str,
    _tail: &[Step],
) -> Result<Option<ResolvedType>> {
    if let Some(field) = kind.fields.get(name) {
        return Ok(Some(resolve_field(ontology, field)?.ty));
    }
    for (key, reference) in &kind.references {
        let selector =
            crate::graph::relationships::reference_selector(key, reference.selector.as_deref())?;
        let literal = Step::Key(name.into());
        if selector.steps.as_slice() == [literal.clone()]
            || selector.steps.as_slice() == [literal, Step::Each]
        {
            return Ok(Some(list(leaf(FieldType::String))));
        }
    }
    Ok(None)
}

fn scalar_reference(fields: Fields<'_>, field: &str) -> bool {
    let Fields::Concept(Some((_, kind))) = fields else {
        return false;
    };
    let Ok(selector) = Selector::parse(field) else {
        return false;
    };
    let [Step::Key(name)] = selector.steps.as_slice() else {
        return false;
    };
    !kind.fields.contains_key(name)
        && kind
            .references
            .get(name)
            .is_some_and(|reference| reference.selector.is_none())
}

fn invalid(field: &str, message: &str) -> OkfError {
    OkfError::Usage(format!("context selector {field:?}: {message}"))
}

pub(crate) fn validate_projection(fields: Fields<'_>, selector: &str) -> Result<()> {
    fields.shape(selector)?;
    Ok(())
}

pub(crate) fn validate_attribute(
    fields: Fields<'_>,
    attribute: &str,
    expected: FieldType,
) -> Result<()> {
    let field = format!("[{}]", serde_json::to_string(attribute).unwrap());
    if let Some(ty) = fields.shape(&field)?
        && ty.base != expected
        && !(expected == FieldType::String && ty.base == FieldType::Text)
    {
        return Err(invalid(attribute, "wrong relationship attribute type"));
    }
    Ok(())
}

pub(crate) fn validate(
    predicates: &[Predicate],
    fields: Fields<'_>,
    inputs: &BTreeMap<String, Json>,
) -> Result<()> {
    for predicate in predicates {
        match predicate {
            Predicate::Compare(comparison) => {
                if let Some(ty) = fields.shape(&comparison.field)? {
                    let scalar = ty.item.as_deref().unwrap_or(&ty);
                    let compatible = match comparison.as_ {
                        Some(ScalarKind::Number) => scalar.base == FieldType::Int,
                        Some(ScalarKind::Timestamp) => timestamp_type(scalar.base),
                        None if takes_value(comparison.op) => is_scalar(scalar.base),
                        None => true,
                    };
                    if !compatible {
                        return Err(invalid(&comparison.field, "incompatible comparison type"));
                    }
                    if comparison.as_.is_none()
                        && let Some(operand) = &comparison.value
                    {
                        let value = match operand {
                            Operand::Literal(value) => Some(value),
                            Operand::Input(name) => inputs.get(name),
                            Operand::EvaluationTime { .. } => None,
                        };
                        if let Some(value) = value {
                            let accepts = |value: &Json| match scalar.base {
                                FieldType::Int => value.is_number(),
                                FieldType::Bool => value.is_boolean(),
                                _ => value.is_string(),
                            };
                            let usable = value.as_array().map_or_else(
                                || accepts(value),
                                |values| values.iter().any(accepts),
                            );
                            if !usable {
                                return Err(invalid(
                                    &comparison.field,
                                    "incompatible comparison operand type",
                                ));
                            }
                        }
                    }
                }
            }
            Predicate::Record(predicate) => match fields.shape(&predicate.field)? {
                Some(ty) => {
                    let item = ty
                        .item
                        .filter(|ty| ty.base == FieldType::Object)
                        .ok_or_else(|| invalid(&predicate.field, "expected a list of records"))?;
                    validate(&predicate.where_, Fields::Record(&item), inputs)?;
                }
                None => validate(&predicate.where_, Fields::Unavailable, inputs)?,
            },
            Predicate::Decision(predicate) => {
                if let Some(ty) = fields.shape(&predicate.field)? {
                    let expected: BTreeSet<_> = ty.values.iter().map(String::as_str).collect();
                    let supplied: BTreeSet<_> = predicate
                        .pass
                        .iter()
                        .chain(&predicate.fail)
                        .chain(&predicate.unknown)
                        .filter_map(Json::as_str)
                        .collect();
                    let declared_value_count =
                        predicate.pass.len() + predicate.fail.len() + predicate.unknown.len();
                    if ty.base != FieldType::Enum
                        || expected != supplied
                        || supplied.len() != declared_value_count
                    {
                        return Err(invalid(
                            &predicate.field,
                            "decision values must cover the declared enum",
                        ));
                    }
                }
            }
            Predicate::Or(alternatives) => validate(alternatives, fields, inputs)?,
        }
    }
    Ok(())
}

fn timestamp_type(base: FieldType) -> bool {
    matches!(
        base,
        FieldType::Datetime | FieldType::String | FieldType::Text
    )
}

fn is_scalar(base: FieldType) -> bool {
    !matches!(base, FieldType::Object | FieldType::List)
}

fn takes_value(op: Operator) -> bool {
    !matches!(
        op,
        Operator::Exists | Operator::Absent | Operator::IsNull | Operator::IsNotNull
    )
}

pub(crate) fn validate_operands<'a>(
    predicates: impl IntoIterator<Item = &'a Predicate>,
    inputs: &BTreeMap<String, Json>,
    now: Timestamp,
) -> Result<()> {
    for predicate in predicates {
        match predicate {
            Predicate::Compare(comparison) => {
                let Some(operand) = &comparison.value else {
                    continue;
                };
                let resolved = resolve_operand(operand, inputs, now);
                let valid = match comparison.as_ {
                    Some(ScalarKind::Timestamp) => resolved.and_then(timestamp_operand).is_some(),
                    Some(ScalarKind::Number) => {
                        resolved.is_some_and(|v| matches!(v, BoundValue::Literal(Json::Number(_))))
                    }
                    None => resolved.is_some_and(|v| {
                        let BoundValue::Literal(value) = v else {
                            return false;
                        };
                        if matches!(comparison.op, Operator::In | Operator::NotIn) {
                            value.as_array().is_some_and(|values| {
                                !values.is_empty() && values.iter().all(json_scalar)
                            })
                        } else {
                            json_scalar(value)
                        }
                    }),
                };
                if !valid {
                    return Err(invalid(&comparison.field, "invalid comparison operand"));
                }
            }
            Predicate::Record(predicate) => validate_operands(&predicate.where_, inputs, now)?,
            Predicate::Or(predicates) => validate_operands(predicates, inputs, now)?,
            Predicate::Decision(_) => {}
        }
    }
    Ok(())
}

fn json_scalar(value: &Json) -> bool {
    matches!(value, Json::Bool(_) | Json::Number(_) | Json::String(_))
}

#[derive(Clone, Copy)]
enum BoundValue<'a> {
    Literal(&'a Json),
    Time(Timestamp),
}

fn resolve_operand<'a>(
    operand: &'a Operand,
    inputs: &'a BTreeMap<String, Json>,
    now: Timestamp,
) -> Option<BoundValue<'a>> {
    match operand {
        Operand::Literal(v) => Some(BoundValue::Literal(v)),
        Operand::Input(name) => inputs.get(name).map(BoundValue::Literal),
        Operand::EvaluationTime { offset_seconds } => Some(BoundValue::Time(Timestamp {
            seconds: now.seconds.checked_add(*offset_seconds)?,
            nanos: now.nanos,
        })),
    }
}

fn timestamp_operand(value: BoundValue<'_>) -> Option<Timestamp> {
    match value {
        BoundValue::Literal(value) => parse_timestamp(value.as_str()?),
        BoundValue::Time(value) => Some(value),
    }
}

pub(crate) struct PredicateEvaluation<'a> {
    pub(crate) inputs: &'a BTreeMap<String, Json>,
    pub(crate) now: Timestamp,
}

pub(crate) struct Evaluation {
    pub(crate) truth: Truth,
    pub(crate) reasons: BTreeSet<(&'static str, String)>,
}

impl From<Truth> for Evaluation {
    fn from(truth: Truth) -> Self {
        Self {
            truth,
            reasons: BTreeSet::new(),
        }
    }
}

impl Evaluation {
    fn unknown(code: &'static str, field: &str) -> Self {
        Self {
            truth: Truth::Unknown,
            reasons: [(code, field.to_owned())].into(),
        }
    }
}

impl PredicateEvaluation<'_> {
    pub(crate) fn document(
        &self,
        predicates: &[Predicate],
        fields: Fields<'_>,
        document: &DocumentFields<'_>,
    ) -> Evaluation {
        let root = yaml_serde::to_value(&document.concept.frontmatter.map).unwrap_or_default();
        self.evaluate(predicates, fields, &root, Some(document), Truth::True)
    }

    pub(crate) fn preset_fields(
        &self,
        conditions: &[(String, String)],
        fields: Fields<'_>,
        document: &DocumentFields<'_>,
        result: &mut Evaluation,
    ) {
        let root = yaml_serde::to_value(&document.concept.frontmatter.map).unwrap_or_default();
        for (key, wanted) in conditions {
            let truth = match fields.shape(key) {
                Ok(Some(ty)) => {
                    let selected = select(key, &root, &ty, scalar_reference(fields, key));
                    let ty = ty.item.as_deref().unwrap_or(&ty);
                    let mut matched = if selected.malformed {
                        Truth::Unknown
                    } else {
                        Truth::False
                    };
                    for value in selected.values.into_iter().flat_map(|value| {
                        value
                            .as_sequence()
                            .map_or_else(|| vec![value], |v| v.iter().collect())
                    }) {
                        let outcome = if !compatible(value, ty) {
                            Truth::Unknown
                        } else {
                            match value {
                                Value::String(value) => value == wanted,
                                Value::Bool(value) => {
                                    wanted == if *value { "true" } else { "false" }
                                }
                                Value::Number(value) => &value.to_string() == wanted,
                                _ => false,
                            }
                            .into()
                        };
                        matched = matched.or(outcome);
                    }
                    matched
                }
                _ => Truth::Unknown,
            };
            if truth == Truth::Unknown {
                result
                    .reasons
                    .insert(("preset-field-unavailable", key.clone()));
            }
            result.truth = result.truth.and(truth);
        }
    }

    pub(crate) fn edge(
        &self,
        predicates: &[Predicate],
        fields: Fields<'_>,
        attributes: &IndexMap<String, Value>,
    ) -> Evaluation {
        let root = yaml_serde::to_value(attributes).unwrap_or_default();
        self.evaluate(predicates, fields, &root, None, Truth::True)
    }

    fn evaluate(
        &self,
        predicates: &[Predicate],
        fields: Fields<'_>,
        root: &Value,
        document: Option<&DocumentFields<'_>>,
        initial: Truth,
    ) -> Evaluation {
        let mut combined = Evaluation::from(initial);
        for predicate in predicates {
            let result = self.predicate(predicate, fields, root, document);
            combined.truth = match initial {
                Truth::True => combined.truth.and(result.truth),
                _ => combined.truth.or(result.truth),
            };
            combined.reasons.extend(result.reasons);
        }
        combined
    }

    fn predicate(
        &self,
        predicate: &Predicate,
        fields: Fields<'_>,
        root: &Value,
        document: Option<&DocumentFields<'_>>,
    ) -> Evaluation {
        let field = match predicate {
            Predicate::Compare(p) => &p.field,
            Predicate::Decision(p) => &p.field,
            Predicate::Record(p) => &p.field,
            Predicate::Or(predicates) => {
                return self.evaluate(predicates, fields, root, document, Truth::False);
            }
        };
        let Ok(Some(ty)) = fields.shape(field) else {
            return Evaluation::unknown("unavailable-interpretation", field);
        };
        let computed;
        let selection = if field.starts_with('$') {
            computed = document.and_then(|document| document.computed(field));
            let Some(value) = computed.as_ref() else {
                return Evaluation::unknown("computed-value-unavailable", field);
            };
            SelectedValues {
                values: vec![value],
                empty: false,
                malformed: false,
            }
        } else {
            let singleton = scalar_reference(fields, field)
                || matches!(fields, Fields::Concept(_)) && field == "verified";
            select(field, root, &ty, singleton)
        };
        match predicate {
            Predicate::Compare(p) => {
                let operand = p
                    .value
                    .as_ref()
                    .and_then(|value| resolve_operand(value, self.inputs, self.now));
                let truth = compare(p.op, p.as_, operand, selection, &ty);
                if truth == Truth::Unknown {
                    return Evaluation::unknown(
                        if p.as_ == Some(ScalarKind::Timestamp) {
                            "timestamp-unavailable"
                        } else {
                            "predicate-value-unavailable"
                        },
                        field,
                    );
                }
                truth.into()
            }
            Predicate::Decision(p) => {
                let mut values = selection.values.into_iter();
                let (Some(value), None) = (values.next(), values.next()) else {
                    return Evaluation::unknown("decision-value-unavailable", field);
                };
                if selection.malformed {
                    return Evaluation::unknown("decision-value-unavailable", field);
                }
                let value = serde_json::to_value(value).unwrap_or(Json::Null);
                if p.pass.contains(&value) {
                    Truth::True.into()
                } else if p.fail.contains(&value) {
                    Truth::False.into()
                } else {
                    Evaluation::unknown("decision-unknown", field)
                }
            }
            Predicate::Record(p) => {
                if selection.values.is_empty() {
                    return Evaluation::unknown("record-list-unavailable", field);
                }
                let Some(item) = ty.item.as_deref() else {
                    return Evaluation::unknown("record-list-unavailable", field);
                };
                let initial = match p.quantifier {
                    Quantifier::Any | Quantifier::None => Truth::False,
                    Quantifier::All => Truth::True,
                };
                let mut combined = Evaluation::from(initial);
                let mut malformed = selection.malformed;
                for value in selection.values {
                    let records = if let Some(records) = value.as_sequence() {
                        records.as_slice()
                    } else if matches!(fields, Fields::Concept(_))
                        && field == "verified"
                        && value.is_mapping()
                    {
                        std::slice::from_ref(value)
                    } else {
                        malformed = true;
                        continue;
                    };
                    for record in records {
                        let result = if record.is_mapping() {
                            self.evaluate(
                                &p.where_,
                                Fields::Record(item),
                                record,
                                None,
                                Truth::True,
                            )
                        } else {
                            Evaluation::unknown("record-value-unavailable", field)
                        };
                        combined.truth = match p.quantifier {
                            Quantifier::Any | Quantifier::None => combined.truth.or(result.truth),
                            Quantifier::All => combined.truth.and(result.truth),
                        };
                        combined.reasons.extend(result.reasons);
                    }
                }
                if malformed {
                    combined
                        .reasons
                        .insert(("record-list-unavailable", field.clone()));
                    combined.truth = match p.quantifier {
                        Quantifier::Any | Quantifier::None => combined.truth.or(Truth::Unknown),
                        Quantifier::All => combined.truth.and(Truth::Unknown),
                    };
                }
                if matches!(p.quantifier, Quantifier::None) {
                    combined.truth = combined.truth.not();
                }
                combined
            }
            Predicate::Or(_) => unreachable!(),
        }
    }
}

struct SelectedValues<'a> {
    values: Vec<&'a Value>,
    empty: bool,
    malformed: bool,
}

fn select<'a>(
    field: &str,
    root: &'a Value,
    ty: &ResolvedType,
    singleton: bool,
) -> SelectedValues<'a> {
    let selector = Selector::parse(field).expect("validated selector");
    fn malformed_path(value: &Value, steps: &[Step], ty: &ResolvedType, singleton: bool) -> bool {
        match steps.split_first() {
            None => {
                !(compatible(value, ty)
                    || singleton && ty.item.as_ref().is_some_and(|ty| compatible(value, ty)))
            }
            Some((Step::Key(key), tail)) => value.as_mapping().is_none_or(|mapping| {
                mapping
                    .get(Value::String(key.clone()))
                    .is_some_and(|value| malformed_path(value, tail, ty, singleton))
            }),
            Some((Step::Each, tail)) => value.as_sequence().is_none_or(|values| {
                values
                    .iter()
                    .any(|value| malformed_path(value, tail, ty, singleton))
            }),
        }
    }
    let selected = selector.select(root);
    SelectedValues {
        values: selected.leaves.into_iter().map(|leaf| leaf.value).collect(),
        empty: selected.empty_lists > 0,
        malformed: malformed_path(root, &selector.steps, ty, singleton),
    }
}

fn compatible(value: &Value, ty: &ResolvedType) -> bool {
    if value.is_null() {
        return true;
    }
    match ty.base {
        FieldType::Int => value.as_i64().is_some() || value.as_u64().is_some(),
        FieldType::Bool => value.is_bool(),
        FieldType::Object => value.is_mapping(),
        // The reference convention allows a single string or a list of strings.
        FieldType::List => value.is_sequence(),
        FieldType::Enum => value
            .as_str()
            .is_some_and(|value| ty.values.iter().any(|v| v == value)),
        _ => value.is_string(),
    }
}

fn compare(
    op: Operator,
    scalar: Option<ScalarKind>,
    operand: Option<BoundValue<'_>>,
    selected: SelectedValues<'_>,
    ty: &ResolvedType,
) -> Truth {
    if let Some(scalar) = scalar {
        let Some(operand) = operand else {
            return Truth::Unknown;
        };
        return compare_ordered(op, scalar, operand, selected, ty);
    }
    if selected.malformed {
        return Truth::Unknown;
    }
    let present = !selected.values.is_empty() || selected.empty;
    match op {
        Operator::Exists => return present.into(),
        Operator::Absent => return (!present).into(),
        Operator::IsNull => return selected.values.iter().any(|v| v.is_null()).into(),
        Operator::IsNotNull => {
            return (selected.empty || selected.values.iter().any(|v| !v.is_null())).into();
        }
        _ => {}
    }

    let Some(BoundValue::Literal(operand)) = operand else {
        return Truth::Unknown;
    };
    let operands: Vec<_> = operand
        .as_array()
        .map_or_else(|| vec![operand], |values| values.iter().collect())
        .into_iter()
        .map(|value| yaml_serde::to_value(value).unwrap_or_default())
        .collect();
    let mut empty = selected.empty;
    let mut values = Vec::new();
    for value in selected.values {
        if let Some(items) = value.as_sequence() {
            empty |= items.is_empty();
            values.extend(items);
        } else {
            values.push(value);
        }
    }
    values.retain(|value| !value.is_null());
    let scalar = ty.item.as_deref().unwrap_or(ty);
    if values.iter().any(|value| {
        !compatible(value, scalar)
            || !operands
                .iter()
                .any(|operand| std::mem::discriminant(*value) == std::mem::discriminant(operand))
    }) {
        return Truth::Unknown;
    }
    if values.is_empty() && !empty {
        return Truth::False;
    }
    let matched = values
        .iter()
        .any(|value| operands.iter().any(|operand| yaml_equal(value, operand)));
    match op {
        Operator::Eq | Operator::In => matched.into(),
        Operator::Ne | Operator::NotIn => (!matched).into(),
        _ => unreachable!("validation limits unordered comparisons"),
    }
}

fn compare_ordered(
    op: Operator,
    scalar: ScalarKind,
    operand: BoundValue<'_>,
    selected: SelectedValues<'_>,
    ty: &ResolvedType,
) -> Truth {
    let mut outcome = if selected.malformed {
        Truth::Unknown
    } else {
        Truth::False
    };
    let mut saw_value = false;
    let ty = ty.item.as_deref().unwrap_or(ty);
    for value in selected.values.into_iter().flat_map(|value| {
        value
            .as_sequence()
            .map_or_else(|| vec![value], |v| v.iter().collect())
    }) {
        saw_value = true;
        let ordering = if !compatible(value, ty) {
            None
        } else {
            match (scalar, &operand) {
                (ScalarKind::Timestamp, BoundValue::Time(operand)) => value
                    .as_str()
                    .and_then(parse_timestamp)
                    .map(|value| value.cmp(operand)),
                (ScalarKind::Timestamp, BoundValue::Literal(operand)) => value
                    .as_str()
                    .and_then(parse_timestamp)
                    .zip(operand.as_str().and_then(parse_timestamp))
                    .map(|(a, b)| a.cmp(&b)),
                (ScalarKind::Number, BoundValue::Literal(operand)) => number_order(value, operand),
                _ => None,
            }
        };
        outcome = outcome.or(ordering.map_or(Truth::Unknown, |ordering| {
            match op {
                Operator::Lt => ordering == Ordering::Less,
                Operator::Lte => ordering != Ordering::Greater,
                Operator::Gt => ordering == Ordering::Greater,
                Operator::Gte => ordering != Ordering::Less,
                _ => false,
            }
            .into()
        }));
    }
    if saw_value { outcome } else { Truth::Unknown }
}

fn number_order(value: &Value, operand: &Json) -> Option<Ordering> {
    let left = value
        .as_i64()
        .map(i128::from)
        .or_else(|| value.as_u64().map(i128::from));
    let right = operand
        .as_i64()
        .map(i128::from)
        .or_else(|| operand.as_u64().map(i128::from));
    match (left, right) {
        (Some(a), Some(b)) => Some(a.cmp(&b)),
        (Some(a), None) => Some(compare_integer_to_float(a, operand.as_f64()?)),
        (None, Some(b)) => Some(compare_integer_to_float(b, value.as_f64()?).reverse()),
        (None, None) => value.as_f64()?.partial_cmp(&operand.as_f64()?),
    }
}

fn compare_integer_to_float(integer: i128, real: f64) -> Ordering {
    // JSON integral values fit in i64 or u64, strictly inside this conversion range.
    integer.cmp(&(real as i128)).then_with(|| {
        let fractional = real.fract();
        if fractional > 0.0 {
            Ordering::Less
        } else if fractional < 0.0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    })
}

pub(crate) fn projection(fields: &[String], document: &DocumentFields<'_>) -> Result<Vec<Json>> {
    super::metadata::compiler_projection_cells(document.concept, fields, |field| {
        Ok(document
            .computed(field)
            .map(|value| serde_json::json!(value)))
    })
}
