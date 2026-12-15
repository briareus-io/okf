//! Resolve operator-side configuration and turn complete source documents into destinations.
//! A saved query controls membership only. A typed mapping is an explicit metadata allowlist.
use super::{Inputs, Mapped, digest};

use crate::{
    bundle::{
        context::{Context, current_context},
        loader::load_bundle,
        remote::{ensure_writable, protect_catalog},
        settings,
        walk::is_support_path,
    },
    error::{OkfError, Result},
    model::{
        concept::{Concept, ConceptId},
        frontmatter::Frontmatter,
    },
    ontology::{ConceptType, Ontology, field_types::check_concept},
    parse::writer::write_concept,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use yaml_serde::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Specification {
    version: u32,
    name: String,
    sources: Vec<Source>,
    destination: Destination,
    mappings: Vec<Mapping>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    bundle: String,
    // Omitting a query selects every concept. An accidental null must not broaden access.
    #[serde(default, deserialize_with = "required_if_present")]
    query: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Destination {
    bundle: String,
    directory: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    mode: Option<Mode>,
    from: Option<String>,
    to: Option<String>,
    identity: Option<Identity>,
    fields: Option<BTreeMap<String, Field>>,
    #[serde(default, deserialize_with = "required_if_present")]
    body: Option<Body>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Copy,
    Map,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    field: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    from: String,
    #[serde(default, deserialize_with = "required_if_present")]
    values: Option<BTreeMap<String, Value>>,
}

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase", deny_unknown_fields)]
enum Body {
    Copy {},
    Synthesize { instructions: PathBuf },
}

fn required_if_present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

fn read_spec(path: &Path) -> Result<Specification> {
    let input = fs::read_to_string(path).map_err(|e| OkfError::from(e).at_path(path))?;
    let spec: Specification = yaml_serde::from_value(crate::ports::structured::parse_yaml(&input)?)
        .map_err(|e| OkfError::usage(format!("invalid transfer {}: {e}", path.display())))?;
    if spec.version != 1
        || spec.name.trim().is_empty()
        || spec.sources.is_empty()
        || spec.mappings.is_empty()
    {
        return Err(OkfError::usage(
            "transfer requires version 1, a name, sources and mappings",
        ));
    }
    Ok(spec)
}

fn resolve(spec: &Path, selector: &str) -> Result<Context> {
    if selector.trim().is_empty() {
        return Err(OkfError::usage("empty transfer bundle selector"));
    }
    let mut context = if let Some(id) = selector.strip_prefix('@') {
        current_context(None, Some(id))?
    } else {
        let path = spec.with_file_name(selector);
        current_context(
            Some(
                path.to_str()
                    .ok_or_else(|| OkfError::usage("invalid bundle path"))?,
            ),
            None,
        )?
    };
    let root = &context.primary.root;
    if !root.is_dir() {
        return Err(OkfError::usage(format!(
            "unavailable transfer bundle: {}",
            root.display()
        )));
    }
    context.primary.root = root.canonicalize()?;
    Ok(context)
}

fn writable_destination(spec: &Path, destination: &Destination) -> Result<Context> {
    let context = resolve(spec, &destination.bundle)?;
    let _protection = context.catalog.as_ref().map(protect_catalog).transpose()?;
    ensure_writable(&context.primary.root)?;
    Ok(context)
}

pub(super) fn destination(spec: &Path) -> Result<PathBuf> {
    Ok(writable_destination(spec, &read_spec(spec)?.destination)?
        .primary
        .root)
}

pub(super) fn sources(spec: &Path) -> Result<Vec<PathBuf>> {
    read_spec(spec)?
        .sources
        .iter()
        .map(|source| Ok(resolve(spec, &source.bundle)?.primary.root))
        .collect()
}

fn canonical_id(id: &str) -> Result<()> {
    if ConceptId::parse(id)?.as_str().trim_start_matches('/') != id
        || is_support_path(Path::new(id))
    {
        return Err(OkfError::usage(format!(
            "invalid transfer destination {id:?}"
        )));
    }
    Ok(())
}

// Standard frontmatter is valid even when a local ontology only declares custom fields.
fn check_field(declaration: &ConceptType, field: &str, side: &str) -> Result<()> {
    if matches!(
        field,
        "type"
            | "title"
            | "description"
            | "tags"
            | "resource"
            | "status"
            | "stale_after"
            | "sources"
            | "usage_window"
            | "generated"
            | "verified"
            | "runtime"
            | "parameters"
            | "computation"
            | "executor"
            | "attester"
            | "timestamp"
            | "last_modified"
            | "aliases"
            | "license"
    ) || declaration.fields.contains_key(field)
        || declaration.references.contains_key(field)
        || declaration.requires.iter().any(|f| f == field)
    {
        return Ok(());
    }
    Err(OkfError::usage(format!(
        "unknown {side} ontology field {field:?}"
    )))
}

impl Mapping {
    fn validate_source(&self, declaration: &ConceptType) -> Result<()> {
        if let Some(identity) = &self.identity {
            check_field(declaration, &identity.field, "source")?;
        }
        for (_, field) in self.fields.iter().flatten() {
            check_field(declaration, &field.from, "source")?;
        }
        Ok(())
    }

    fn validate(&self, ontology: Option<&Ontology>) -> Result<()> {
        if self
            .identity
            .as_ref()
            .is_some_and(|id| id.field.trim().is_empty())
        {
            return Err(OkfError::usage("empty transfer identity field"));
        }
        if matches!(self.mode, Some(Mode::Copy)) {
            if self.from.is_some() || self.to.is_some() || self.fields.is_some() {
                return Err(OkfError::usage(
                    "copy mappings cannot specify from, to or fields",
                ));
            }
            return Ok(());
        }
        let (Some(from), Some(to)) = (&self.from, &self.to) else {
            return Err(OkfError::usage(
                "specify mode: copy or both from and to types",
            ));
        };
        if from.trim().is_empty() || to.trim().is_empty() {
            return Err(OkfError::usage("transfer mapping types cannot be empty"));
        }
        if ontology.is_some_and(|o| !o.concepts.contains_key(to)) {
            return Err(OkfError::usage(format!(
                "unknown destination ontology type {to:?}"
            )));
        }
        for (name, field) in self.fields.iter().flatten() {
            if let Some(declaration) = ontology.and_then(|o| o.concepts.get(to)) {
                check_field(declaration, name, "destination")?;
            }
            if name.trim().is_empty()
                || field.from.trim().is_empty()
                || matches!(name.as_str(), "type" | "generated" | "verified")
            {
                return Err(OkfError::usage(format!(
                    "invalid transfer field mapping for {name:?}"
                )));
            }
        }
        Ok(())
    }

    fn metadata(&self, concept: &Concept) -> Result<Frontmatter> {
        let Some(to) = &self.to else {
            let mut copy = concept.frontmatter.clone();
            // A copied document cannot inherit attestations for a different document.
            copy.map.shift_remove("generated");
            copy.map.shift_remove("verified");
            return Ok(copy);
        };
        let mut out = Frontmatter::new();
        out.map.insert("type".into(), Value::String(to.clone()));
        for (name, field) in self.fields.iter().flatten() {
            let mut value = concept.frontmatter.get(&field.from).ok_or_else(|| {
                OkfError::usage(format!(
                    "{} missing source field {:?}",
                    concept.id, field.from
                ))
            })?;
            if let Some(values) = &field.values {
                value = value.as_str().and_then(|v| values.get(v)).ok_or_else(|| {
                    OkfError::usage(format!(
                        "{} unmapped value for {:?}",
                        concept.id, field.from
                    ))
                })?;
            }
            out.map.insert(name.clone(), value.clone());
        }
        Ok(out)
    }

    fn target(&self, concept: &Concept, prefix: &str) -> Result<String> {
        let id = if let Some(identity) = &self.identity {
            concept
                .frontmatter
                .get_str(&identity.field)
                .ok_or_else(|| {
                    OkfError::usage(format!(
                        "{} needs a string identity field {:?}",
                        concept.id, identity.field
                    ))
                })?
        } else {
            concept.id.as_str().trim_start_matches('/')
        };
        let target = format!("{prefix}{id}");
        canonical_id(&target)?;
        Ok(target)
    }
}

pub(super) fn load(spec: &Path, select: super::Select) -> Result<Inputs> {
    let definition = read_spec(spec)?;
    let context = writable_destination(spec, &definition.destination)?;
    let destination = context.primary.root.clone();
    let (_, ontology) = settings::load_in(&context, &destination)?;
    let prefix = definition
        .destination
        .directory
        .map_or_else(String::new, |p| format!("{p}/"));
    canonical_id(&format!("{prefix}placeholder"))?;

    let mut mappings = BTreeMap::new();
    for mapping in &definition.mappings {
        mapping.validate(ontology.as_ref())?;
        let instructions = match &mapping.body {
            None | Some(Body::Copy {}) => None,
            Some(Body::Synthesize { instructions }) => {
                let path = spec.with_file_name(instructions);
                let text =
                    fs::read_to_string(&path).map_err(|e| OkfError::from(e).at_path(&path))?;
                if text.trim().is_empty() {
                    return Err(OkfError::usage("empty transfer instructions"));
                }
                Some((path, digest(text.as_bytes())))
            }
        };
        if mappings
            .insert(
                mapping.from.as_deref().unwrap_or_default(),
                (mapping, instructions),
            )
            .is_some()
            || (mappings.len() > 1 && mappings.contains_key(""))
        {
            return Err(OkfError::usage("ambiguous transfer mappings"));
        }
    }

    // A rule may target a type available in just one of several source bundles.
    let mut undeclared: BTreeSet<_> = definition
        .mappings
        .iter()
        .filter_map(|m| m.from.as_deref())
        .collect();
    let mut sources = Vec::new();
    let mut items = Vec::new();
    let mut targets = BTreeSet::new();
    for source in &definition.sources {
        let context = resolve(spec, &source.bundle)?;
        let root = &context.primary.root;
        if destination.starts_with(root)
            || root.starts_with(&destination)
            || sources
                .iter()
                .any(|other: &PathBuf| root.starts_with(other) || other.starts_with(root))
        {
            return Err(OkfError::usage(
                "transfer source and destination roots must not overlap",
            ));
        }
        if let Some(ontology) = settings::load_in(&context, root)?.1 {
            for (name, declaration) in &ontology.concepts {
                if let Some((mapping, _)) = mappings.get(name.as_str()) {
                    mapping.validate_source(declaration)?;
                    undeclared.remove(name.as_str());
                }
            }
        } else {
            // In open bundles only actual values can be validated.
            undeclared.clear();
        }
        let concepts = if let Some(name) = &source.query {
            select(&context, name)?
        } else {
            load_bundle(root)?.concepts
        };
        // A path selector keeps its identity even when the caller discovers a catalog.
        let qualifier = source
            .bundle
            .strip_prefix('@')
            .or_else(|| root.to_str())
            .ok_or_else(|| OkfError::usage("invalid transfer source path"))?;
        for concept in concepts {
            let kind = concept
                .concept_type()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| OkfError::usage(format!("{} missing source type", concept.id)))?;
            let Some((mapping, instructions)) = mappings.get(kind).or_else(|| mappings.get(""))
            else {
                continue;
            };
            let target = mapping.target(&concept, &prefix)?;
            if !targets.insert(target.clone()) {
                return Err(OkfError::usage(format!(
                    "duplicate transfer destination: {target}"
                )));
            }
            let metadata = mapping.metadata(&concept)?;
            if let Some(ontology) = &ontology
                && let Some(issue) = check_concept(ontology, &metadata, |_| None).first()
            {
                return Err(OkfError::usage(format!(
                    "destination {target} violates ontology: {}",
                    issue.message
                )));
            }
            let mut source_digest = digest(write_concept(&concept)?.as_bytes());
            if let Some((_, transformation)) = instructions {
                source_digest = digest(format!("{source_digest}:{transformation}").as_bytes());
            }
            items.push(Mapped {
                source: format!("{qualifier}:{}", concept.id),
                source_digest,
                destination: target,
                metadata: metadata
                    .map
                    .into_iter()
                    .map(|(k, v)| (Value::String(k), v))
                    .collect(),
                body: instructions.is_none().then_some(concept.body),
                instructions: instructions.as_ref().map(|(path, _)| path.clone()),
            });
        }
        sources.push(context.primary.root);
    }
    if let Some(unknown) = undeclared.first() {
        return Err(OkfError::usage(format!(
            "unknown source ontology type {unknown:?}"
        )));
    }
    Ok(Inputs {
        name: definition.name,
        destination,
        sources,
        items,
    })
}
