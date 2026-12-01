//! Inspect exact-section selectors on authored graph occurrences.

use crate::{
    bundle::loader::load_concept,
    check::lint::Severity,
    graph::catalog::{CatalogGraph, Edge, EdgeStatus, Node, read_concept_at},
    model::{
        concept::Concept,
        link::{LinkKind, classify, is_logical_reference},
    },
    ontology::schema::Ontology,
    query::section::{SectionError, SectionIndex, SectionSpan},
};
use serde::Serialize;
use std::collections::BTreeMap;

pub const RULE: &str = "heading-reference";
pub const POLICY: &str = "ATX headings, exact full title paths, or once-decoded OKF heading slugs";

#[derive(Debug, Clone, Serialize)]
pub struct Selector {
    pub fragment: Option<String>,
    // Retain invalid authored values so evidence identifies the reference to fix.
    pub section: Option<serde_json::Value>,
}

impl Selector {
    pub fn from_edge(edge: &Edge) -> Option<Self> {
        let fragment = edge
            .resource
            .trim()
            .split_once('#')
            .map(|(_, fragment)| fragment.to_owned());
        let section = edge
            .relationship
            .as_ref()
            .and_then(|r| r.attributes.get("section"))
            .map(|value| {
                serde_json::to_value(value).unwrap_or_else(|_| {
                    serde_json::Value::String(yaml_serde::to_string(value).unwrap_or_default())
                })
            });
        (fragment.is_some() || section.is_some()).then_some(Self { fragment, section })
    }

    fn resolve(&self, index: &SectionIndex<'_>) -> Result<SectionSpan, SectionError> {
        let path = self
            .section
            .as_ref()
            .map(|section| {
                section
                    .as_array()
                    .filter(|path| !path.is_empty())
                    .and_then(|path| {
                        path.iter()
                            .map(|v| {
                                v.as_str()
                                    .filter(|title| !title.trim().is_empty())
                                    .map(str::to_owned)
                            })
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or(SectionError::UnsupportedSelector)
            })
            .transpose()?;
        index.by_reference(self.fragment.as_deref(), path.as_deref())
    }
}

#[derive(Debug)]
pub enum Status {
    Resolved(SectionSpan),
    Invalid(SectionError),
    MissingTarget,
    Unchecked(String),
}

impl Status {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Resolved(_) => "resolved",
            Self::Invalid(SectionError::Missing) => "missing-heading",
            Self::Invalid(SectionError::Ambiguous) => "ambiguous-heading",
            Self::Invalid(SectionError::Conflict) => "selector-conflict",
            Self::Invalid(SectionError::InvalidFragment) => "invalid-selector",
            Self::Invalid(_) => "unsupported-selector",
            Self::MissingTarget => "missing-target",
            Self::Unchecked(_) => "unchecked",
        }
    }

    pub fn evidence(&self) -> String {
        match self {
            Self::Resolved(span) => format!(
                "exact section {:?} at body lines {}–{}",
                span.titles(),
                span.start_line(),
                span.end_line()
            ),
            Self::Invalid(e) => format!("{e}. Supported selectors use {POLICY}"),
            Self::MissingTarget => "concept target is missing".into(),
            Self::Unchecked(evidence) => evidence.clone(),
        }
    }
}

#[derive(Debug)]
pub struct Check<'a> {
    pub occurrence: usize,
    pub edge: &'a Edge,
    pub selector: Selector,
    pub status: Status,
}

impl Check<'_> {
    pub fn target(&self) -> Option<&Node> {
        selector_target(self.edge)
    }
}

pub fn severity(value: Option<&str>) -> Option<Severity> {
    match value {
        Some("warn") => Some(Severity::Warn),
        Some("error") => Some(Severity::Error),
        _ => None,
    }
}

/// In-page links and external URIs have no edge in the legacy concept graph.
/// Collect those occurrences only for opt-in section inspection.
pub fn additional_occurrences<'a>(
    concepts: impl IntoIterator<Item = &'a Concept>,
    identity: &str,
    version: &str,
    ontology: Option<&Ontology>,
) -> Vec<Edge> {
    use crate::graph::relationships::{reference_selector, relationships};
    use pulldown_cmark::{Event, Parser, Tag};

    let mut edges = Vec::new();
    for concept in concepts {
        let first = edges.len();
        let source = Node {
            bundle: identity.into(),
            id: concept.id.0.clone(),
            version: version.into(),
        };
        let mut add = |resource: &str, location: String, rule: Option<String>| {
            if let Some(mut edge) = fragment_edge(&source, resource, location) {
                edge.reference_rule = rule;
                edges.push(edge);
            }
        };
        if let Some(ontology) = ontology
            && let Some(rules) = concept
                .concept_type()
                .and_then(|name| ontology.concepts.get(name))
        {
            let yaml = yaml_serde::to_value(&concept.frontmatter.map).unwrap_or_default();
            for (key, rule) in &rules.references {
                let Ok(selector) = reference_selector(key, rule.selector.as_deref()) else {
                    continue;
                };
                for occurrence in selector.select(&yaml).leaves {
                    if rule.selector.is_none()
                        && let Some(values) = occurrence.value.as_sequence()
                    {
                        for (i, value) in values.iter().enumerate() {
                            if let Some(raw) = value.as_str() {
                                add(raw, format!("{}[{i}]", occurrence.path), Some(key.clone()));
                            }
                        }
                    } else if let Some(raw) = occurrence.value.as_str() {
                        add(raw, occurrence.path, Some(key.clone()));
                    }
                }
            }
            for relationship in relationships(concept, ontology) {
                let Some(mut edge) = fragment_edge(
                    &source,
                    &relationship.raw_reference,
                    relationship.field_path.clone(),
                ) else {
                    continue;
                };
                edge.reference_rule = rules
                    .relationships
                    .get(&relationship.rule)
                    .map(|rule| rule.reference.clone());
                let prev = edges[first..].iter_mut().find(|e| {
                    e.resource == edge.resource
                        && e.location == edge.location
                        && e.reference_rule == edge.reference_rule
                        && e.relationship.is_none()
                });
                if let Some(prev) = prev {
                    prev.relationship = Some(relationship);
                } else {
                    edge.relationship = Some(relationship);
                    edges.push(edge);
                }
            }
        }
        for (event, range) in Parser::new(&concept.body).into_offset_iter() {
            if let Event::Start(Tag::Link { dest_url, .. }) = event
                && dest_url.contains('#')
                && classify(&dest_url) == LinkKind::External
                && !is_logical_reference(&dest_url)
            {
                let line = concept.body[..range.start]
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count()
                    + 1;
                if let Some(edge) = fragment_edge(&source, &dest_url, format!("body:line:{line}")) {
                    edges.push(edge);
                }
            }
        }
    }
    edges
}

fn fragment_edge(source: &Node, resource: &str, location: String) -> Option<Edge> {
    let trimmed = resource.trim();
    if !trimmed.contains('#')
        || classify(trimmed) != LinkKind::External
        || is_logical_reference(trimmed)
    {
        return None;
    }
    let in_page = trimmed.starts_with('#');
    Some(Edge {
        source: source.clone(),
        resource: resource.into(),
        location,
        target: in_page.then(|| source.clone()),
        status: if in_page {
            EdgeStatus::Resolved
        } else {
            EdgeStatus::InvalidReference
        },
        evidence: if in_page {
            "in-page-fragment"
        } else {
            "external-uri-fragment"
        }
        .into(),
        snapshot: None,
        fingerprint_status: None,
        relationship: None,
        reference_rule: None,
        resource_kind: None,
        resource_bundle: None,
    })
}

/// Cache only bodies of selector targets that were authorized by the supplied graph.
pub struct Bodies<'a> {
    graph: &'a CatalogGraph,
    concepts: BTreeMap<Node, Result<Concept, String>>,
}

impl<'a> Bodies<'a> {
    pub fn new(graph: &'a CatalogGraph) -> Self {
        Self {
            graph,
            concepts: BTreeMap::new(),
        }
    }

    pub fn get(&mut self, target: &Node) -> Result<&str, &str> {
        self.concept(target).map(|concept| concept.body.as_str())
    }

    pub fn concept(&mut self, target: &Node) -> Result<&Concept, &str> {
        self.concepts
            .entry(target.clone())
            .or_insert_with(|| {
                let bundle = self
                    .graph
                    .scope
                    .examined
                    .iter()
                    .find(|b| b.id == target.bundle)
                    .ok_or_else(|| "target bundle was outside examined scope".to_owned())?;
                let result = if let Some(commit) = target.version.strip_prefix("git:") {
                    read_concept_at(&bundle.root, &target.id, commit)
                } else {
                    load_concept(&bundle.root, &target.id)
                };
                result
                    .map_err(|error| format!("cannot read qualified target: {error}"))?
                    .ok_or_else(|| {
                        "qualified target bytes unavailable after graph examination".into()
                    })
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

pub fn inspect<'a>(
    edges: impl Iterator<Item = (usize, &'a Edge)>,
    bodies: &mut Bodies<'_>,
) -> Vec<Check<'a>> {
    edges
        .filter_map(|(occurrence, edge)| {
            let selector = Selector::from_edge(edge)?;
            let status = check(edge, &selector, bodies);
            Some(Check {
                occurrence,
                edge,
                selector,
                status,
            })
        })
        .collect()
}

fn check(edge: &Edge, selector: &Selector, bodies: &mut Bodies<'_>) -> Status {
    // An external URI does not select a passage of a local concept even when lineage
    // supplies a mapped local candidate. A pure fragment selects the authoring concept.
    let resource = edge.resource.trim();
    if !resource.starts_with('#')
        && classify(resource) == LinkKind::External
        && !is_logical_reference(resource)
    {
        return Status::Invalid(SectionError::UnsupportedSelector);
    }
    match edge.status {
        EdgeStatus::Resolved => {}
        EdgeStatus::MissingTarget => return Status::MissingTarget,
        status => return Status::Unchecked(format!("{status}: {}", edge.evidence)),
    }
    let Some(target) = selector_target(edge) else {
        return Status::Invalid(SectionError::UnsupportedSelector);
    };
    if let Some(snapshot) = &edge.snapshot
        && snapshot.status != "matched"
    {
        return Status::Unchecked(format!(
            "snapshot {}: {}",
            snapshot.status, snapshot.evidence
        ));
    }
    match bodies.get(target) {
        Ok(body) => match selector.resolve(&SectionIndex::new(body)) {
            Ok(span) => Status::Resolved(span),
            Err(error) => Status::Invalid(error),
        },
        Err(evidence) => Status::Unchecked(evidence.to_owned()),
    }
}

fn selector_target(edge: &Edge) -> Option<&Node> {
    edge.snapshot
        .as_ref()
        .filter(|snapshot| snapshot.status == "matched")
        .and_then(|snapshot| snapshot.resolved.as_ref())
        .filter(|target| target.version.starts_with("git:"))
        .or(edge.target.as_ref())
}
