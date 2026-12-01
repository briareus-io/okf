use super::super::context_predicate::{self, Fields};
use super::super::definition::{
    Assertion, BranchStart, Direction, Predicate, Purpose, QualifiedType, QueryDefinition,
    QueryStep, Required, SectionSelector,
};
use super::super::engine::ReadSession;
use crate::bundle::settings::PrimaryQueryPreset;
use crate::error::{OkfError, Result};
use crate::ontology::field_types::concept_is_a;
use crate::ontology::schema::{ConceptType, FieldType, Ontology, RelationshipRule};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct TypeKey {
    pub bundle: Option<String>,
    pub name: String,
}

impl From<&QualifiedType> for TypeKey {
    fn from(value: &QualifiedType) -> Self {
        Self {
            bundle: Some(value.bundle.clone()),
            name: value.concept.clone(),
        }
    }
}

pub(super) fn reference_target(owner: &TypeKey, target_type: &str) -> TypeKey {
    if let Some((bundle, name)) = target_type.split_once(':')
        && crate::bundle::catalog::valid_id(bundle)
        && !name.is_empty()
    {
        TypeKey {
            bundle: Some(bundle.to_owned()),
            name: name.to_owned(),
        }
    } else {
        TypeKey {
            bundle: owner.bundle.clone(),
            name: target_type.to_owned(),
        }
    }
}

pub(super) fn ontology<'a>(session: &'a ReadSession, bundle: Option<&str>) -> Option<&'a Ontology> {
    session.interpretation(bundle)?.1.as_ref()
}

pub(super) fn declaration<'a>(
    session: &'a ReadSession,
    ty: &TypeKey,
) -> Option<(&'a Ontology, &'a ConceptType)> {
    let ontology = ontology(session, ty.bundle.as_deref())?;
    Some((ontology, ontology.concepts.get(&ty.name)?))
}

pub(super) fn declared_targets(
    session: &ReadSession,
    owner: &TypeKey,
    rule_name: &str,
) -> Vec<TypeKey> {
    let Some((_, kind)) = declaration(session, owner) else {
        return Vec::new();
    };
    let ref_name = kind
        .relationships
        .get(rule_name)
        .map_or(rule_name, |rule| rule.reference.as_str());
    reference_targets(session, owner, ref_name)
}

pub(super) fn reference_targets(
    session: &ReadSession,
    owner: &TypeKey,
    reference: &str,
) -> Vec<TypeKey> {
    let Some((_, kind)) = declaration(session, owner) else {
        return Vec::new();
    };
    kind.references
        .get(reference)
        .into_iter()
        .flat_map(|rule| rule.target.types())
        .map(|name| reference_target(owner, name))
        .collect()
}

pub(super) fn target_compatibility(
    session: &ReadSession,
    actual: &TypeKey,
    declared: &[TypeKey],
) -> Option<bool> {
    let ontology = ontology(session, actual.bundle.as_deref())?;
    if !ontology.concepts.contains_key(&actual.name) {
        return None;
    }
    let mut unavailable = false;
    for expected in declared {
        if expected.bundle != actual.bundle {
            continue;
        }
        if !ontology.concepts.contains_key(&expected.name) {
            unavailable = true;
        } else if concept_is_a(ontology, &actual.name, &expected.name) {
            return Some(true);
        }
    }
    (!unavailable).then_some(false)
}

#[derive(Clone, Default)]
pub(super) struct Types {
    known: BTreeSet<TypeKey>,
    unknown: bool,
}

impl Types {
    pub(super) fn unavailable() -> Self {
        Self {
            known: BTreeSet::new(),
            unknown: true,
        }
    }

    pub(super) fn for_type(key: TypeKey) -> Self {
        Self {
            known: [key].into(),
            unknown: false,
        }
    }

    pub(super) fn for_bundle(session: &ReadSession, bundle: Option<&str>) -> Self {
        let Some(ontology) = ontology(session, bundle) else {
            return Self::unavailable();
        };
        Self {
            known: ontology
                .concepts
                .keys()
                .map(|name| TypeKey {
                    bundle: bundle.map(str::to_owned),
                    name: name.clone(),
                })
                .collect(),
            unknown: true,
        }
    }

    fn extend(&mut self, other: &Self) {
        self.known.extend(other.known.iter().cloned());
        self.unknown |= other.unknown;
    }

    fn validate(
        &self,
        session: &ReadSession,
        mut validate: impl FnMut(Fields<'_>) -> Result<()>,
    ) -> Result<()> {
        if self.known.is_empty() || self.unknown {
            validate(Fields::Concept(None))?;
        }
        for ty in &self.known {
            validate(Fields::Concept(declaration(session, ty)))?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeType {
    direction: EdgeDirection,
    source: TypeKey,
    rule: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EdgeDirection {
    In,
    Out,
}

impl From<Direction> for EdgeDirection {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Links => Self::Out,
            Direction::Backlinks => Self::In,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct PopulationType {
    pub types: Types,
    edges: BTreeSet<EdgeType>,
    seed: bool,
    unknown_edge: bool,
}

impl PopulationType {
    pub(super) fn seed(types: Types) -> Self {
        Self {
            types,
            seed: true,
            ..Self::default()
        }
    }

    fn extend(&mut self, other: &Self) {
        self.types.extend(&other.types);
        self.edges.extend(other.edges.iter().cloned());
        self.seed |= other.seed;
        self.unknown_edge |= other.unknown_edge;
    }
}

pub(super) struct Preset {
    pub bundle: Option<String>,
    pub name: String,
    pub search: bool,
    pub query: PrimaryQueryPreset,
    pub predicates: Vec<Predicate>,
    pub field_filters: Vec<(String, String)>,
}

pub(super) fn preset(
    session: &ReadSession,
    start: &super::super::definition::PresetStart,
    search: bool,
) -> Result<(PopulationType, Option<Preset>)> {
    let bundle = start
        .bundle
        .clone()
        .or_else(|| session.context().primary.id.clone());
    let Some((settings, _)) = session.interpretation(bundle.as_deref()) else {
        return Ok((PopulationType::seed(Types::unavailable()), None));
    };
    let operation = if search { "search" } else { "list" };
    let query = settings
        .settings
        .query_presets
        .get(&start.preset)
        .filter(|preset| preset.operations.iter().any(|op| op == operation))
        .and_then(|preset| preset.query.clone())
        .ok_or_else(|| {
            invalid(format!(
                "unknown {operation} preset {:?} in {:?}",
                start.preset, bundle
            ))
        })?;
    let types = query.type_.as_ref().map_or_else(
        || Types::for_bundle(session, bundle.as_deref()),
        |name| {
            Types::for_type(TypeKey {
                bundle: bundle.clone(),
                name: name.clone(),
            })
        },
    );
    let predicates = query
        .facet_filter
        .iter()
        .map(|filter| Predicate::parse_legacy(filter))
        .collect::<Result<Vec<_>>>()?;
    let field_filters = query
        .field
        .iter()
        .map(|filter| {
            let (key, value) = filter
                .split_once('=')
                .ok_or_else(|| invalid("preset field filter requires key=value"))?;
            Ok((
                format!("[{}]", serde_json::to_string(key).unwrap()),
                value.to_owned(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    types.validate(session, |fields| {
        context_predicate::validate(&predicates, fields, &BTreeMap::new())?;
        for (field, _) in &field_filters {
            context_predicate::validate_projection(fields, field)?;
        }
        Ok(())
    })?;
    Ok((
        PopulationType::seed(types),
        Some(Preset {
            bundle,
            name: start.preset.clone(),
            search,
            query,
            predicates,
            field_filters,
        }),
    ))
}

pub(super) struct Plan {
    pub branch_presets: BTreeMap<String, Option<Preset>>,
}

pub(super) fn compile(
    session: &ReadSession,
    definition: &QueryDefinition,
    start: PopulationType,
    inputs: &BTreeMap<String, Value>,
) -> Result<Plan> {
    let mut populations = BTreeMap::from([("$start".to_owned(), start)]);
    let mut branch_presets = BTreeMap::new();
    for branch in definition.branches() {
        let mut population = match &branch.from {
            BranchStart::Ref(id) => populations[id].clone(),
            BranchStart::Union(ids) => {
                let mut union = PopulationType::default();
                for id in ids {
                    union.extend(&populations[id]);
                }
                union
            }
            BranchStart::List(start) | BranchStart::Search(start) => {
                let search = matches!(branch.from, BranchStart::Search(_));
                let (population, preset) = preset(session, start, search)?;
                branch_presets.insert(branch.id.clone(), preset);
                population
            }
        };
        if let Some(ty) = &branch.type_ {
            validate_qualifier(session, ty)?;
            population.types = Types::for_type(ty.into());
        }
        for step in &branch.steps {
            population = compile_step(session, step, &population.types, inputs)?;
        }
        population.types.validate(session, |fields| {
            context_predicate::validate(&branch.where_, fields, inputs)
        })?;
        populations.insert(branch.id.clone(), population);
    }
    for selection in definition.selections() {
        let population = &populations[&selection.from];
        population.types.validate(session, |fields| {
            for selector in &selection.project {
                context_predicate::validate_projection(fields, selector)?;
            }
            Ok(())
        })?;
        let from_reference = matches!(selection.section, Some(SectionSelector::FromReference));
        let edge_purpose = match &selection.purpose {
            Some(Purpose::Edge(attribute)) => Some(attribute),
            _ => None,
        };
        let edge_required = match &selection.required {
            Required::Edge(attribute) => Some(attribute),
            _ => None,
        };
        if (from_reference || edge_purpose.is_some() || edge_required.is_some())
            && population.edges.is_empty()
            && !population.unknown_edge
        {
            return Err(invalid(format!(
                "selection {:?} requires a terminal edge",
                selection.id
            )));
        }
        if from_reference
            && !population.unknown_edge
            && population
                .edges
                .iter()
                .all(|edge| edge.direction == EdgeDirection::In)
        {
            return Err(invalid(format!(
                "selection {:?} uses a target section after incoming traversal",
                selection.id,
            )));
        }
        for edge in &population.edges {
            if let Some((ontology, ty)) = declaration(session, &edge.source)
                && let Some(rule) = ty.relationships.get(&edge.rule)
            {
                let fields = Fields::Edge(ontology, ty, rule);
                if let Some(attribute) = edge_purpose {
                    context_predicate::validate_attribute(fields, attribute, FieldType::String)?;
                }
                if let Some(attribute) = edge_required {
                    context_predicate::validate_attribute(fields, attribute, FieldType::Bool)?;
                }
            } else if edge_purpose.is_some() || edge_required.is_some() {
                return Err(invalid(format!(
                    "selection {:?} uses an undeclared edge attribute",
                    selection.id,
                )));
            }
        }
    }
    for requirement in definition.requirements() {
        let predicates = assertion_predicates(&requirement.assert);
        populations[&requirement.in_]
            .types
            .validate(session, |fields| {
                context_predicate::validate(predicates, fields, inputs)
            })?;
    }
    Ok(Plan { branch_presets })
}

pub(super) fn assertion_predicates(assertion: &Assertion) -> &[Predicate] {
    match assertion {
        Assertion::All(predicates) | Assertion::Any(predicates) | Assertion::None(predicates) => {
            predicates
        }
        Assertion::Count(count) => &count.where_,
    }
}

pub(super) fn relationship_matches(step: &QueryStep, name: &str, rule: &RelationshipRule) -> bool {
    let filter = &step.filters;
    let accepts = |values: &[String], value: Option<&str>| {
        values.is_empty() || value.is_some_and(|value| values.iter().any(|wanted| wanted == value))
    };
    accepts(&filter.rule, Some(name))
        && if rule.kind_selector.is_some() {
            rule.kinds.iter().any(|(kind, declaration)| {
                accepts(&filter.kind, Some(kind))
                    && accepts(&filter.inverse_kind, Some(&declaration.inverse))
            })
        } else {
            accepts(&filter.kind, rule.kind.as_deref())
                && accepts(&filter.inverse_kind, rule.inverse.as_deref())
        }
}

fn rule_targets(
    session: &ReadSession,
    source: &TypeKey,
    name: &str,
    rule: Option<&RelationshipRule>,
    step: &QueryStep,
) -> Vec<TypeKey> {
    let declared = declared_targets(session, source, name);
    let Some(rule) = rule.filter(|rule| rule.kind_selector.is_some()) else {
        return declared;
    };
    let accepts = |values: &[String], value: &str| {
        values.is_empty() || values.iter().any(|wanted| wanted == value)
    };
    rule.kinds
        .iter()
        .filter(|(kind, variant)| {
            accepts(&step.filters.kind, kind)
                && accepts(&step.filters.inverse_kind, &variant.inverse)
        })
        .flat_map(|(_, variant)| {
            variant.target.as_ref().map_or_else(
                || declared.clone(),
                |target| {
                    target
                        .types()
                        .into_iter()
                        .map(|name| reference_target(source, name))
                        .collect()
                },
            )
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub(super) fn needs_relationship(step: &QueryStep) -> bool {
    let filters = &step.filters;
    !filters.kind.is_empty()
        || !filters.inverse_kind.is_empty()
        || !filters.rule.is_empty()
        || !filters.edge.is_empty()
}

fn compile_step(
    session: &ReadSession,
    step: &QueryStep,
    input: &Types,
    inputs: &BTreeMap<String, Value>,
) -> Result<PopulationType> {
    for qualifier in step.source.iter().chain(&step.target) {
        validate_qualifier(session, qualifier)?;
    }
    let direction = EdgeDirection::from(step.direction);
    let mut sources = if let Some(source) = &step.source {
        Types::for_type(source.into())
    } else if direction == EdgeDirection::Out {
        input.clone()
    } else {
        let mut types = Types::default();
        for bundle in session.scope_ids() {
            types.extend(&Types::for_bundle(session, Some(&bundle)));
        }
        if session.context().primary.id.is_none() {
            types.extend(&Types::for_bundle(session, None));
        }
        types
    };

    let mut output = PopulationType::default();
    let mut available_sources = false;
    let mut missing_interpretation = false;
    let mut any_rule = false;
    let mut qualifier_overlap = false;
    let mut compatible_endpoint = false;
    let mut related_types = Types::default();
    let mut pending = std::mem::take(&mut sources.known);
    let mut visited = BTreeSet::new();
    while let Some(source) = pending.pop_first() {
        if !visited.insert(source.clone()) {
            continue;
        }
        let Some((ontology, kind)) = declaration(session, &source) else {
            missing_interpretation = true;
            continue;
        };
        available_sources = true;
        let mut rules: BTreeMap<_, _> = kind
            .relationships
            .iter()
            .filter(|(name, rule)| relationship_matches(step, name, rule))
            .map(|(name, rule)| (name.as_str(), Some(rule)))
            .collect();
        if !needs_relationship(step) {
            for name in kind.references.keys() {
                rules.entry(name).or_insert(None);
            }
        }
        for (name, rule) in rules {
            any_rule = true;
            let expected = rule_targets(session, &source, name, rule, step);
            let mut targets = Types::default();
            for expected in &expected {
                if let Some(ontology) = super::plan::ontology(session, expected.bundle.as_deref())
                    && ontology.concepts.contains_key(&expected.name)
                {
                    targets.known.extend(
                        ontology
                            .concepts
                            .keys()
                            .filter(|actual| concept_is_a(ontology, actual, &expected.name))
                            .map(|actual| TypeKey {
                                bundle: expected.bundle.clone(),
                                name: actual.clone(),
                            }),
                    );
                } else {
                    targets.unknown = true;
                }
            }
            if let Some(qualifier) = &step.target {
                let target = TypeKey::from(qualifier);
                match target_compatibility(session, &target, &expected) {
                    Some(false) => continue,
                    Some(true) | None => {
                        qualifier_overlap = true;
                        targets.known.retain(|known| known == &target);
                        if targets.unknown {
                            targets.known.insert(target);
                        }
                    }
                }
            } else {
                qualifier_overlap = true;
            }
            if direction == EdgeDirection::In
                && !input.unknown
                && !targets.unknown
                && input.known.is_disjoint(&targets.known)
            {
                continue;
            }
            compatible_endpoint = true;
            if let Some(rule) = rule {
                context_predicate::validate(
                    &step.filters.edge,
                    Fields::Edge(ontology, kind, rule),
                    inputs,
                )?;
            }
            output.edges.insert(EdgeType {
                direction,
                source: source.clone(),
                rule: name.into(),
            });
            let result_types = if direction == EdgeDirection::Out {
                targets
            } else {
                Types::for_type(source.clone())
            };
            if direction == EdgeDirection::Out && step.repeat.is_some() && step.source.is_none() {
                pending.extend(result_types.known.iter().cloned());
            }
            related_types.extend(&result_types);
        }
    }
    if needs_relationship(step)
        && !any_rule
        && available_sources
        && !missing_interpretation
        && (!sources.unknown || direction == EdgeDirection::In)
    {
        return Err(invalid("no declared relationship matches a traversal step"));
    }
    if needs_relationship(step) && any_rule && !qualifier_overlap && step.target.is_some() {
        return Err(invalid(
            "target qualifier does not overlap the declared reference target types",
        ));
    }
    if !needs_relationship(step) {
        // Body and standard source links have no ontology-declared target type.
        output.unknown_edge = true;
        let fallback = if direction == EdgeDirection::In {
            &sources
        } else {
            input
        };
        if let Some(qualifier) = if direction == EdgeDirection::Out {
            &step.target
        } else {
            &step.source
        } {
            related_types.extend(&Types::for_type(qualifier.into()));
        } else {
            related_types.unknown = true;
            if direction == EdgeDirection::In {
                related_types.extend(fallback);
            }
        }
    }
    output.unknown_edge |= missing_interpretation || sources.unknown && !compatible_endpoint;
    related_types.unknown |= output.unknown_edge;
    if !step.filters.related_type.is_empty() {
        related_types
            .known
            .retain(|ty| step.filters.related_type.contains(&ty.name));
    }
    related_types.validate(session, |fields| {
        context_predicate::validate(&step.filters.related, fields, inputs)
    })?;
    output.types = related_types;
    Ok(output)
}

fn validate_qualifier(session: &ReadSession, qualifier: &QualifiedType) -> Result<()> {
    if let Some(ontology) = ontology(session, Some(&qualifier.bundle))
        && !ontology.concepts.contains_key(&qualifier.concept)
    {
        return Err(invalid(format!(
            "unknown qualified concept type {:?}:{:?}",
            qualifier.bundle, qualifier.concept,
        )));
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> OkfError {
    OkfError::Usage(message.into())
}
