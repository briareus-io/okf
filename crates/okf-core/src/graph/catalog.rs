//! Scoped, qualified graph over explicitly selected locally available bundles.
use crate::bundle::catalog::{CatalogEntry, absolute, canonical_existing, normalize};
use crate::bundle::context::Context;
use crate::bundle::loader::{Bundle, load_bundle};
use crate::error::{OkfError, Result};
use crate::fingerprint::canonicalize::sha256_hex;
use crate::model::concept::{Concept, ConceptId};
use crate::model::link::{LinkKind, LogicalReference, classify, is_logical_reference, raw_links};
use crate::model::source::Source;
use crate::ontology::load::try_load;
use crate::parse::parse_concept;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use yaml_serde::Value;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Node {
    pub bundle: String,
    pub id: String,
    pub version: String,
}
impl Node {
    pub fn key(&self) -> String {
        format!("{}:{}@{}", self.bundle, self.id, self.version)
    }
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SnapshotRequest {
    pub commit: Option<String>,
    #[serde(rename = "ref")]
    pub ref_: Option<String>,
    pub label: Option<String>,
    pub digest: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct BundleRef {
    pub id: String,
    pub path: String,
    pub snapshot: Option<SnapshotRequest>,
}
#[derive(Debug, Clone, Serialize)]
pub struct SnapshotResult {
    pub requested: SnapshotRequest,
    pub status: String,
    pub evidence: String,
    pub resolved: Option<Node>,
    pub candidate: Option<Node>,
}
/// Resolution status of a catalog edge; serialized as its kebab-case string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeStatus {
    Resolved,
    UncheckedEquivalence,
    InvalidBundleRef,
    MissingTarget,
    UnexaminedTarget,
    InvalidReference,
    UnknownBundleId,
    Blocked,
    ReferenceMismatch,
    UnavailableRoot,
    OutOfScope,
    UnavailableRootOrRevision,
    UnregisteredTarget,
}

impl EdgeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolved => "resolved",
            Self::UncheckedEquivalence => "unchecked-equivalence",
            Self::InvalidBundleRef => "invalid-bundle-ref",
            Self::MissingTarget => "missing-target",
            Self::UnexaminedTarget => "unexamined-target",
            Self::InvalidReference => "invalid-reference",
            Self::UnknownBundleId => "unknown-bundle-id",
            Self::Blocked => "blocked",
            Self::ReferenceMismatch => "reference-mismatch",
            Self::UnavailableRoot => "unavailable-root",
            Self::OutOfScope => "out-of-scope",
            Self::UnavailableRootOrRevision => "unavailable-root-or-revision",
            Self::UnregisteredTarget => "unregistered-target",
        }
    }
}

impl std::fmt::Display for EdgeStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Edge {
    pub source: Node,
    pub resource: String,
    pub location: String,
    pub target: Option<Node>,
    pub status: EdgeStatus,
    pub evidence: String,
    pub snapshot: Option<SnapshotResult>,
    pub fingerprint_status: Option<String>,
    pub relationship: Option<crate::graph::relationships::Relationship>,
    pub reference_rule: Option<String>,
    /// Non-concept resource classification; no concept node is invented for these files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_bundle: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ExaminedBundle {
    pub id: String,
    pub root: PathBuf,
    pub version: String,
    pub interpretation: crate::bundle::settings::EffectiveSettings,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct Scope {
    pub requested: Vec<String>,
    pub examined: Vec<ExaminedBundle>,
    pub unavailable: Vec<String>,
    pub snapshot_examined: Vec<Node>,
}
/// A local source dependency retained for impact queries without making artifacts
/// concept nodes or graph edges. Paths may name deleted or unavailable files.
#[derive(Debug, Clone)]
pub struct ResourceDependency {
    pub path: PathBuf,
    pub source: Node,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CatalogGraph {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub examination: Option<DocumentExamination>,
    pub scope: Scope,
    pub nodes: BTreeSet<Node>,
    pub edges: Vec<Edge>,
    #[serde(skip)]
    pub resource_dependencies: Vec<ResourceDependency>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct DocumentExamination {
    pub examined_documents: usize,
    pub eligible_documents: usize,
    pub scan_complete: bool,
}
/// No fetch, including Git's implicit fetching in partial clones.
fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = crate::ports::git_read::output(root, args).ok()?;
    out.status.success().then_some(out.stdout)
}
fn git_text(root: &Path, args: &[&str]) -> Option<String> {
    String::from_utf8(git(root, args)?)
        .ok()
        .map(|s| s.trim().to_string())
}
fn revision(root: &Path, requested: &str) -> Option<String> {
    if crate::bundle::remote::origin(root).ok().flatten().is_some() {
        return crate::bundle::remote::materialize_local(root, requested)
            .ok()
            .map(|snapshot| snapshot.commit);
    }
    if requested.starts_with('-') || requested.contains(['\n', '\0', ':']) {
        return None;
    }
    git_text(
        root,
        &["rev-parse", "--verify", &format!("{requested}^{{commit}}")],
    )
}
fn historical_bytes(root: &Path, path: &Path, requested: &str) -> Option<(String, Vec<u8>)> {
    if crate::bundle::remote::origin(root).ok().flatten().is_some() {
        let relative = path.strip_prefix(root).ok()?;
        let bytes = crate::bundle::remote::read_snapshot(root, requested, relative).ok()?;
        return Some((requested.to_string(), bytes));
    }
    let commit = revision(root, requested)?;
    let repo = PathBuf::from(git_text(root, &["rev-parse", "--show-toplevel"])?);
    let rel = path.strip_prefix(&repo).ok()?;
    let bytes = crate::ports::git_read::blob(&repo, &commit, rel)?;
    Some((commit, bytes))
}
/// Read exactly one concept from an available local Git revision, without a bundle walk.
pub fn read_concept_at(root: &Path, id: &str, revision: &str) -> Result<Option<Concept>> {
    let _reads = crate::ports::git_read::ReadSession::new();
    let id = ConceptId::parse(id)?;
    let root = std::fs::canonicalize(root)?;
    let path = root.join(format!("{}.md", id.0.trim_start_matches('/')));
    let Some((_, bytes)) = historical_bytes(&root, &path, revision) else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&bytes).map_err(|e| {
        OkfError::Environment(format!("historical concept is not UTF-8: {e}")).at_path(&path)
    })?;
    parse_concept(id, text)
        .map_err(|error| error.at_path(&path))
        .map(Some)
}
pub fn load_revision_limited(
    root: &Path,
    requested: &str,
    limit: Option<usize>,
) -> Result<Option<(Bundle, String, usize)>> {
    load_revision_selected(root, requested, limit, None)
}
fn load_revision_selected(
    root: &Path,
    requested: &str,
    limit: Option<usize>,
    priority: Option<&str>,
) -> Result<Option<(Bundle, String, usize)>> {
    let _reads = crate::ports::git_read::ReadSession::new();
    if crate::bundle::remote::origin(root)?.is_some() {
        let snapshot = crate::bundle::remote::materialize_local(root, requested)?;
        let bundle_root = snapshot.root.join(&snapshot.bundle_relative);
        let mut paths = crate::bundle::walk::walk_markdown(&bundle_root)?
            .into_iter()
            .filter(|path| {
                !matches!(
                    path.file_name().and_then(|s| s.to_str()),
                    Some("index.md" | "log.md")
                )
            })
            .collect::<Vec<_>>();
        let total = paths.len();
        if let Some(priority) = priority {
            let wanted = PathBuf::from(format!(
                "{}.md",
                ConceptId::parse(priority)?.0.trim_start_matches('/')
            ));
            let at = paths
                .iter()
                .position(|p| p == &wanted)
                .ok_or_else(|| OkfError::Usage(format!("concept not found: {priority}")))?;
            let path = paths.remove(at);
            paths.insert(0, path);
        }
        let mut concepts = Vec::new();
        for path in paths.into_iter().take(limit.unwrap_or(usize::MAX)) {
            let id = concept_id_from_md_path(&path);
            let bytes = std::fs::read_to_string(bundle_root.join(&path))?;
            concepts
                .push(parse_concept(id, &bytes).map_err(|e| e.at_path(&bundle_root.join(&path)))?);
        }
        concepts.sort_by(|a, b| a.id.0.cmp(&b.id.0));
        return Ok(Some((
            Bundle {
                root: root.to_path_buf(),
                concepts,
            },
            format!("git:{}", snapshot.commit),
            total,
        )));
    }
    let mut failures = Vec::new();
    let mut encoding_error = None;
    let loaded = (|| {
        let commit = revision(root, requested)?;
        let root = std::fs::canonicalize(root).ok()?;
        let repo = PathBuf::from(git_text(&root, &["rev-parse", "--show-toplevel"])?);
        let prefix = root.strip_prefix(&repo).ok()?;
        let tree = if prefix.as_os_str().is_empty() {
            git(&repo, &["ls-tree", "-rz", "--name-only", &commit])?
        } else {
            git(
                &repo,
                &[
                    "ls-tree",
                    "-rz",
                    "--name-only",
                    &commit,
                    "--",
                    &prefix.to_string_lossy(),
                ],
            )?
        };
        let mut concepts = Vec::new();
        let mut total = 0usize;
        let mut tree_paths = tree
            .split(|c| *c == 0)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if let Some(priority) = priority {
            let wanted = prefix.join(format!(
                "{}.md",
                ConceptId::from_relative(priority).0.trim_start_matches('/')
            ));
            let at = tree_paths.iter().position(|bytes| {
                std::str::from_utf8(bytes)
                    .ok()
                    .is_some_and(|p| Path::new(p) == wanted)
            })?;
            let path = tree_paths.remove(at);
            tree_paths.insert(0, path);
        }
        for path in tree_paths {
            let path = PathBuf::from(std::str::from_utf8(path).ok()?);
            let rel = path.strip_prefix(prefix).ok()?;
            if crate::bundle::walk::is_support_path(rel)
                || path.extension().and_then(|s| s.to_str()) != Some("md")
                || matches!(
                    path.file_name().and_then(|s| s.to_str()),
                    Some("index.md" | "log.md")
                )
            {
                continue;
            }
            total += 1;
            if limit.is_some_and(|limit| total > limit) {
                continue;
            }
            let bytes = crate::ports::git_read::blob(&repo, &commit, &path)?;
            let id = concept_id_from_md_path(rel);
            let text = match std::str::from_utf8(&bytes) {
                Ok(text) => text,
                Err(error) => {
                    encoding_error = Some(OkfError::Environment(format!(
                        "{} at revision {commit}: {error}",
                        repo.join(&path).display()
                    )));
                    return None;
                }
            };
            match parse_concept(id, text).map_err(|error| error.at_path(&repo.join(&path))) {
                Ok(concept) => concepts.push(concept),
                Err(OkfError::Yaml(message)) => {
                    failures.push(format!("{message} (revision {commit})"));
                }
                Err(_) => return None,
            }
        }
        concepts.sort_by(|a, b| a.id.0.cmp(&b.id.0));
        Some((Bundle { root, concepts }, format!("git:{commit}"), total))
    })();
    if let Some(error) = encoding_error {
        return Err(error);
    }
    if !failures.is_empty() {
        return Err(OkfError::yaml_files(failures));
    }
    Ok(loaded)
}
fn primary_id(context: &Context) -> String {
    context
        .primary
        .id
        .clone()
        .unwrap_or_else(|| format!("path:{}", context.primary.root.display()))
}
fn entries(context: &Context) -> BTreeMap<String, CatalogEntry> {
    let mut entries = context
        .catalog
        .as_ref()
        .map(|c| c.entries.clone())
        .unwrap_or_default();
    let id = primary_id(context);
    entries.entry(id.clone()).or_insert(CatalogEntry {
        id,
        root: context.primary.root.clone(),
        configured_root: context.primary.root.clone(),
        overridden: false,
        available: context.primary.root.is_dir(),
        settings: BTreeMap::new(),
    });
    entries
}

/// Match references against a common path namespace while preserving selection evidence and
/// availability. For an unavailable root, only its existing ancestor can be canonicalized.
pub(crate) fn resolution_entries(
    mut entries: BTreeMap<String, CatalogEntry>,
) -> BTreeMap<String, CatalogEntry> {
    for entry in entries.values_mut() {
        if let Ok(root) = canonical_existing(&entry.root) {
            entry.root = root;
        }
    }
    entries
}
pub(crate) fn validate_scope_roots(
    entries: &BTreeMap<String, CatalogEntry>,
    requested: &BTreeSet<String>,
) -> Result<()> {
    let roots = requested
        .iter()
        .filter_map(|id| entries.get(id))
        .filter(|entry| entry.available)
        .collect::<Vec<_>>();
    for (index, a) in roots.iter().enumerate() {
        for b in &roots[index + 1..] {
            if a.root.starts_with(&b.root) || b.root.starts_with(&a.root) {
                return Err(OkfError::Usage(format!(
                    "ambiguous examination roots: {} and {} overlap; select their registered root or examine the path independently",
                    a.id, b.id
                )));
            }
        }
    }
    Ok(())
}
impl CatalogGraph {
    /// Qualified targets accept `acme.finance:/policy`; unqualified IDs select the primary.
    pub fn target(&self, context: &Context, raw: &str) -> Node {
        let logical = LogicalReference::parse(raw).ok().flatten();
        let (bundle, id) = logical.as_ref().map_or_else(
            || {
                raw.split_once(":/").map_or_else(
                    || (primary_id(context), ConceptId::from_relative(raw).0),
                    |(bundle, id)| (bundle.to_string(), format!("/{id}")),
                )
            },
            |r| {
                (
                    r.bundle.clone(),
                    ConceptId::from_relative(r.path.strip_suffix(".md").unwrap_or(&r.path)).0,
                )
            },
        );
        let version = self
            .scope
            .examined
            .iter()
            .find(|e| e.id == bundle)
            .map_or_else(|| "working-tree".into(), |e| e.version.clone());
        let id = crate::model::link::resolve_link(&ConceptId("/context".into()), &id).0;
        Node {
            bundle,
            id,
            version,
        }
    }
    /// Reverse traversal is bounded by examined nodes and records cycles once.
    pub fn affected(&self, changed: &[Node], transitive: bool, depth: Option<usize>) -> Vec<Node> {
        let seeds: BTreeSet<_> = changed.iter().cloned().collect();
        let mut visited = seeds.clone();
        let mut queue: VecDeque<_> = changed.iter().cloned().map(|n| (n, 0usize)).collect();
        let mut out = BTreeSet::new();
        while let Some((node, distance)) = queue.pop_front() {
            if distance >= depth.unwrap_or(usize::MAX) || (!transitive && distance > 0) {
                continue;
            }
            for edge in self.edges.iter().filter(|e| {
                e.target.as_ref() == Some(&node)
                    && matches!(
                        e.status,
                        EdgeStatus::Resolved | EdgeStatus::UncheckedEquivalence
                    )
            }) {
                if visited.insert(edge.source.clone()) {
                    if !seeds.contains(&edge.source) {
                        out.insert(edge.source.clone());
                    }
                    queue.push_back((edge.source.clone(), distance + 1));
                }
            }
        }
        out.into_iter().collect()
    }
    /// Impact of changed concepts or local source files, retaining ordinary graph depth.
    /// Resource dependencies seed their consuming concepts at distance one and are not
    /// exposed as concept graph nodes. Qualified paths select their registered bundle.
    pub fn affected_resources(
        &self,
        context: &Context,
        changed: &[String],
        transitive: bool,
        depth: Option<usize>,
    ) -> Vec<Node> {
        let entries = resolution_entries(entries(context));
        let seeds: BTreeSet<_> = changed
            .iter()
            .map(|raw| self.target(context, raw))
            .collect();
        let mut paths = BTreeSet::new();
        for raw in changed {
            let logical = LogicalReference::parse(raw).ok().flatten();
            let (bundle, resource) = logical.as_ref().map_or_else(
                || {
                    raw.split_once(":/").map_or_else(
                        || (primary_id(context), raw.as_str()),
                        |(bundle, resource)| (bundle.to_string(), resource),
                    )
                },
                |r| (r.bundle.clone(), r.path.as_str()),
            );
            let Some(entry) = entries.get(&bundle) else {
                continue;
            };
            if classify(resource) == LinkKind::External {
                continue;
            }
            let clean = resource.split(['#', '?']).next().unwrap_or(resource);
            let path = normalize(&entry.root.join(clean.trim_start_matches('/')));
            paths.insert(std::fs::canonicalize(&path).unwrap_or(path.clone()));
            // Concept IDs conventionally omit .md; keep that interpretation alongside
            // an exact path so extensionless opaque files also remain addressable.
            if path.extension().is_none() {
                let document = path.with_extension("md");
                paths.insert(std::fs::canonicalize(&document).unwrap_or(document));
            }
        }
        let max_hops = if transitive {
            depth.unwrap_or(usize::MAX)
        } else {
            depth.unwrap_or(1).min(1)
        };
        let mut visited = seeds.clone();
        let mut queue: VecDeque<_> = seeds.iter().cloned().map(|node| (node, 0usize)).collect();
        let mut out = BTreeSet::new();
        if max_hops > 0 {
            for dependency in &self.resource_dependencies {
                if paths.contains(&dependency.path) && visited.insert(dependency.source.clone()) {
                    out.insert(dependency.source.clone());
                    queue.push_back((dependency.source.clone(), 1));
                }
            }
        }
        while let Some((node, distance)) = queue.pop_front() {
            if distance >= max_hops {
                continue;
            }
            for edge in self.edges.iter().filter(|edge| {
                edge.target.as_ref() == Some(&node)
                    && matches!(
                        edge.status,
                        EdgeStatus::Resolved | EdgeStatus::UncheckedEquivalence
                    )
            }) {
                if visited.insert(edge.source.clone()) {
                    out.insert(edge.source.clone());
                    queue.push_back((edge.source.clone(), distance + 1));
                }
            }
        }
        out.into_iter().collect()
    }

    pub fn neighborhood(
        &self,
        seed: &Node,
        direction: &str,
        depth: Option<usize>,
    ) -> BTreeSet<Node> {
        let mut visited = BTreeSet::from([seed.clone()]);
        let mut queue = VecDeque::from([(seed.clone(), 0usize)]);
        while let Some((node, distance)) = queue.pop_front() {
            if distance >= depth.unwrap_or(usize::MAX) {
                continue;
            }
            for edge in &self.edges {
                let next = if direction != "incoming" && edge.source == node {
                    edge.target.clone()
                } else if direction != "outgoing" && edge.target.as_ref() == Some(&node) {
                    Some(edge.source.clone())
                } else {
                    None
                };
                if let Some(next) = next
                    && visited.insert(next.clone())
                    && matches!(
                        edge.status,
                        EdgeStatus::Resolved | EdgeStatus::UncheckedEquivalence
                    )
                {
                    queue.push_back((next, distance + 1));
                }
            }
        }
        visited
    }
}
/// Establish selected scope without walking or parsing concept files (query scan budgets
/// must be applied before any bundle-wide materialization).
pub fn resolve_scope(context: &Context, scope_ids: &[String], all: bool) -> Result<Scope> {
    let entries = entries(context);
    let mut requested = BTreeSet::from([primary_id(context)]);
    if all {
        requested.extend(entries.keys().cloned());
    }
    for id in scope_ids {
        if !entries.contains_key(id) {
            return Err(OkfError::Usage(format!("unknown bundle ID in scope: {id}")));
        }
        requested.insert(id.clone());
    }
    validate_scope_roots(&entries, &requested)?;
    let mut scope = Scope {
        requested: requested.iter().cloned().collect(),
        ..Default::default()
    };
    for id in requested {
        let entry = &entries[&id];
        if entry.available {
            scope.examined.push(ExaminedBundle {
                id,
                root: entry.root.clone(),
                version: crate::bundle::remote::origin(&entry.root)?
                    .and_then(|o| o.commit)
                    .map_or_else(|| "working-tree".into(), |c| format!("git:{c}")),
                interpretation: crate::bundle::settings::for_context(context, &entry.root)?,
            });
        } else {
            scope.unavailable.push(id);
        }
    }
    let primary = primary_id(context);
    scope
        .examined
        .sort_by_key(|entry| (entry.id != primary, entry.id.clone()));
    Ok(scope)
}
pub fn resolve_scope_at(
    context: &Context,
    scope_ids: &[String],
    all: bool,
    requested_revision: Option<&str>,
) -> Result<Scope> {
    let _reads = crate::ports::git_read::ReadSession::new();
    let mut scope = resolve_scope(context, scope_ids, all)?;
    if let Some(requested) = requested_revision {
        let mut examined = Vec::new();
        for mut entry in scope.examined {
            let Some(commit) = revision(&entry.root, requested) else {
                scope.unavailable.push(format!("{}@{requested}", entry.id));
                continue;
            };
            entry.version = format!("git:{commit}");
            entry.interpretation =
                crate::bundle::settings::for_context_at(context, &entry.root, &commit)?.0;
            examined.push(entry);
        }
        scope.examined = examined;
    }
    Ok(scope)
}
pub fn build_catalog_graph(
    context: &Context,
    scope_ids: &[String],
    all: bool,
    requested_revision: Option<&str>,
) -> Result<CatalogGraph> {
    build_catalog_graph_impl(
        context,
        scope_ids,
        all,
        requested_revision,
        None,
        None,
        false,
    )
    .map(|(graph, _)| graph)
}
/// Bound document parsing before constructing occurrences. `source` prioritizes an explicitly
/// named outgoing anchor; the remaining budget can supply endpoint metadata.
pub fn build_catalog_graph_limited(
    context: &Context,
    scope_ids: &[String],
    all: bool,
    requested_revision: Option<&str>,
    limit: Option<usize>,
    source: Option<&str>,
) -> Result<CatalogGraph> {
    if limit == Some(0) {
        return Err(OkfError::Usage("scan limit must be positive".into()));
    }
    build_catalog_graph_impl(
        context,
        scope_ids,
        all,
        requested_revision,
        limit,
        source,
        true,
    )
    .map(|(graph, _)| graph)
}
pub type ScopedBundles = BTreeMap<String, (Bundle, String)>;
pub fn saved_query_graph(
    context: &Context,
    scope_ids: &[String],
    all: bool,
    revision: Option<&str>,
    limit: Option<usize>,
    source: Option<&str>,
) -> Result<(CatalogGraph, ScopedBundles)> {
    if limit == Some(0) {
        return Err(OkfError::Usage("scan limit must be positive".into()));
    }
    build_catalog_graph_impl(context, scope_ids, all, revision, limit, source, true)
}
fn build_catalog_graph_impl(
    context: &Context,
    scope_ids: &[String],
    all: bool,
    requested_revision: Option<&str>,
    limit: Option<usize>,
    source: Option<&str>,
    bounded: bool,
) -> Result<(CatalogGraph, ScopedBundles)> {
    let _reads = crate::ports::git_read::ReadSession::new();
    let entries = entries(context);
    let mut requested = BTreeSet::from([primary_id(context)]);
    if all {
        requested.extend(entries.keys().cloned());
    }
    for id in scope_ids {
        if !entries.contains_key(id) {
            return Err(OkfError::Usage(format!("unknown bundle ID in scope: {id}")));
        }
        requested.insert(id.clone());
    }
    validate_scope_roots(&entries, &requested)?;
    let mut graph = CatalogGraph {
        scope: Scope {
            requested: requested.iter().cloned().collect(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bundles = BTreeMap::new();
    let mut ontologies = BTreeMap::new();
    let mut verified_files = BTreeMap::new();
    let priority = source.map(|raw| CatalogGraph::default().target(context, raw));
    if let Some(target) = &priority
        && !requested.contains(&target.bundle)
    {
        return Err(OkfError::Usage(format!(
            "outgoing anchor bundle is outside scope: {}",
            target.bundle
        )));
    }
    let mut ordered = requested.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|id| {
        (
            priority.as_ref().map_or_else(
                || context.primary.id.as_deref().unwrap_or(""),
                |p| p.bundle.as_str(),
            ) != id.as_str(),
            (*id).clone(),
        )
    });
    let mut examination = DocumentExamination::default();
    for id in ordered {
        let entry = &entries[id];
        if !entry.available {
            graph.scope.unavailable.push(id.clone());
            continue;
        }
        let remaining = limit.map(|n| n.saturating_sub(examination.examined_documents));
        let selected = priority
            .as_ref()
            .filter(|p| p.bundle == *id)
            .map(|p| p.id.as_str());
        let (bundle, version, eligible) = if let Some(rev) = requested_revision {
            match load_revision_selected(&entry.root, rev, remaining, selected)? {
                Some((bundle, version, eligible)) => (bundle, version, eligible),
                None => {
                    graph.scope.unavailable.push(format!("{id}@{rev}"));
                    continue;
                }
            }
        } else {
            let (bundle, eligible) = if bounded {
                crate::graph::filter::load_bundle_limited(&entry.root, remaining, selected)?
            } else {
                let bundle = load_bundle(&entry.root)?;
                let n = bundle.concepts.len();
                (bundle, n)
            };
            let version = match crate::bundle::remote::verified_files(&entry.root)? {
                Some((commit, files)) => {
                    verified_files.insert(id.clone(), files);
                    format!("git:{commit}")
                }
                None => "working-tree".into(),
            };
            (bundle, version, eligible)
        };
        examination.examined_documents += bundle.concepts.len();
        examination.eligible_documents += eligible;
        for concept in &bundle.concepts {
            graph.nodes.insert(Node {
                bundle: id.clone(),
                id: concept.id.0.clone(),
                version: version.clone(),
            });
        }
        let (interpretation, ontology) = if let Some(rev) = version.strip_prefix("git:") {
            crate::bundle::settings::for_context_at(context, &entry.root, rev)?
        } else {
            let settings = crate::bundle::settings::for_context(context, &entry.root)?;
            let ontology = settings
                .ontology_path
                .as_ref()
                .map(|path| crate::ontology::load::load_ontology(path))
                .transpose()?;
            (settings, ontology)
        };
        ontologies.insert(id.clone(), ontology);
        graph.scope.examined.push(ExaminedBundle {
            id: id.clone(),
            root: entry.root.clone(),
            version: version.clone(),
            interpretation,
        });
        bundles.insert(id.clone(), (bundle, version));
    }
    let entries = resolution_entries(entries);
    for (id, (bundle, version)) in &bundles {
        let ontology = &ontologies[id];
        // Git-backed sources share the same worktree root. Cache failed discovery too:
        // non-Git bundles must not spawn one subprocess per source occurrence.
        let worktree_root = std::cell::OnceCell::new();
        let mut pending_git_fingerprints = Vec::new();
        for concept in &bundle.concepts {
            let source = Node {
                bundle: id.clone(),
                id: concept.id.0.clone(),
                version: version.clone(),
            };
            collect_document_edges(
                context,
                ResolutionContext {
                    entries: &entries,
                    scope: &requested,
                    bundles: &bundles,
                    verified_files: &verified_files,
                },
                &entries[id].root,
                &source,
                concept,
                ontology.as_ref(),
                &worktree_root,
                &mut graph,
                &mut pending_git_fingerprints,
            )?;
        }
        if !pending_git_fingerprints.is_empty() {
            let engine = crate::fingerprint::Engine::new(
                &bundle.root,
                &crate::ports::fs::RealFs,
                &crate::ports::git::RealGit,
                None,
            );
            let sources: Vec<_> = pending_git_fingerprints
                .iter()
                .map(|(_, source)| source.clone())
                .collect();
            for ((index, source), current) in pending_git_fingerprints
                .into_iter()
                .zip(engine.fingerprint_many(&sources))
            {
                graph.edges[index].fingerprint_status = Some(
                    match current {
                        Ok(current)
                            if source
                                .fingerprint
                                .fields
                                .iter()
                                .all(|(key, value)| current.get(key) == Some(value)) =>
                        {
                            "unchanged"
                        }
                        Ok(_) => "changed",
                        Err(_) => "unavailable",
                    }
                    .into(),
                );
            }
        }
    }
    let mut snapshot_seen: BTreeSet<Node> = graph.scope.snapshot_examined.iter().cloned().collect();
    for edge in &graph.edges {
        if let Some(snapshot) = &edge.snapshot
            && let Some(node) = &snapshot.resolved
        {
            graph.nodes.insert(node.clone());
            if snapshot_seen.insert(node.clone()) {
                graph.scope.snapshot_examined.push(node.clone());
            }
        }
    }
    if bounded {
        examination.scan_complete = examination.examined_documents
            == examination.eligible_documents
            && graph.scope.unavailable.is_empty();
        if !examination.scan_complete {
            for edge in &mut graph.edges {
                if edge.status == EdgeStatus::MissingTarget
                    && edge
                        .target
                        .as_ref()
                        .is_some_and(|t| !graph.nodes.contains(t))
                {
                    edge.status = EdgeStatus::UnexaminedTarget;
                    edge.evidence = "target metadata not examined within document budget".into();
                }
            }
        }
        graph.examination = Some(examination);
    }
    // Semantic extraction knows the authored occurrence, but only catalog resolution
    // knows its bundle-relative endpoint and scope/snapshot status. Keep both layers
    // consistent without replacing the authored reference or masking unknown kinds.
    for edge in &mut graph.edges {
        if let Some(relationship) = &mut edge.relationship {
            if let Some(target) = &edge.target {
                relationship.target = target.id.clone();
            } else if is_logical_reference(&relationship.raw_reference) {
                relationship.target = relationship.raw_reference.clone();
            }
            if relationship.status != "unknown-kind" {
                relationship.status = edge.status.to_string();
            }
        }
    }
    Ok((graph, bundles))
}
/// Extract occurrences using the same path bases, selectors, and relationship rules for
/// full graph scans and on-demand outbound reads.
#[expect(
    clippy::too_many_arguments,
    reason = "shared by full scans and on-demand reads, which hold these inputs in different places"
)]
fn collect_document_edges(
    context: &Context,
    resolution: ResolutionContext<'_>,
    root: &Path,
    source: &Node,
    concept: &Concept,
    ontology: Option<&crate::ontology::schema::Ontology>,
    worktree_root: &std::cell::OnceCell<Option<PathBuf>>,
    graph: &mut CatalogGraph,
    pending_git_fingerprints: &mut Vec<(usize, Source)>,
) -> Result<()> {
    let sources = concept
        .frontmatter
        .get("sources")
        .and_then(Value::as_sequence)
        .map_or(&[][..], Vec::as_slice);
    // Preserve each provenance occurrence, including URL declared mappings.
    for (index, value) in sources.iter().enumerate() {
        let Some(resource) = value.get("resource").and_then(Value::as_str) else {
            continue;
        };
        let kind = value.get("kind").and_then(Value::as_str);
        let git_kind = matches!(kind, Some("git-path" | "git-commit"));
        let git_root = if git_kind
            && (classify(resource) != LinkKind::External || value.get("bundle_ref").is_some())
        {
            worktree_root
                .get_or_init(|| {
                    git_text(root, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
                })
                .as_deref()
        } else {
            None
        };
        if let Some(path) =
            source_dependency_path_with_git_root(root, &source.id, resource, kind, git_root)
        {
            graph.resource_dependencies.push(ResourceDependency {
                path,
                source: source.clone(),
            });
        }
        if let Ok(Some(reference)) = LogicalReference::parse(resource)
            && let Some(entry) = resolution
                .entries
                .get(&reference.bundle)
                .filter(|_| resolution.scope.contains(&reference.bundle))
        {
            let path = entry.root.join(&reference.path);
            let path = std::fs::canonicalize(&path).unwrap_or(path);
            if path.starts_with(&entry.root) {
                graph.resource_dependencies.push(ResourceDependency {
                    path,
                    source: source.clone(),
                });
            }
        }
        // Producer-defined Git sources use repository-relative paths. Retain
        // them above as resource dependencies, but do not turn a .md suffix
        // into a concept assertion unless the author supplies a bundle mapping
        // or a logical reference. Otherwise catalog discovery would invent
        // missing-target warnings for ordinary repository documentation.
        if git_kind && value.get("bundle_ref").is_none() && !is_logical_reference(resource) {
            continue;
        }
        if classify(resource) == LinkKind::External
            && !is_logical_reference(resource)
            && value.get("bundle_ref").is_none()
        {
            continue;
        }
        if !resource
            .split(['#', '?'])
            .next()
            .is_some_and(|s| s.ends_with(".md"))
            && value.get("bundle_ref").is_none()
        {
            continue;
        }
        let declared = value
            .get("bundle_ref")
            .map(|v| yaml_serde::from_value::<BundleRef>(v.clone()));
        let bundle_file_kind = matches!(kind, Some("file" | "line-range" | "markdown-heading"));
        let path_source = if git_kind || bundle_file_kind {
            Node {
                id: "/context".into(),
                ..source.clone()
            }
        } else {
            source.clone()
        };
        let mut edge = resolve_edge(
            resolution,
            &path_source,
            if bundle_file_kind && Path::new(resource).is_absolute() {
                Path::new("/")
            } else {
                git_root.unwrap_or(root)
            },
            resource,
            &format!("sources[{index}].resource"),
            declared.as_ref().and_then(|r| r.as_ref().ok()),
        );
        edge.source = source.clone();
        if declared.as_ref().is_some_and(std::result::Result::is_err) {
            edge.status = EdgeStatus::InvalidBundleRef;
            edge.evidence =
                "bundle_ref requires string id/path and correctly typed optional snapshot".into();
        }
        if edge.status == EdgeStatus::Resolved
            && let Some(source_value) = Source::from_value(value)
        {
            if !source_value.fingerprint.is_empty()
                && matches!(
                    source_value.kind,
                    crate::model::source::SourceKind::GitPath
                        | crate::model::source::SourceKind::GitCommit
                )
            {
                pending_git_fingerprints.push((graph.edges.len(), source_value));
            } else {
                edge.fingerprint_status =
                    fingerprint_status(&source_value, root, context, resolution.scope);
            }
        }
        graph.edges.push(edge);
    }
    if let Some(ct) = concept
        .concept_type()
        .and_then(|name| ontology.as_ref().and_then(|o| o.concepts.get(name)))
    {
        let yaml = yaml_serde::to_value(&concept.frontmatter.map).unwrap_or_default();
        for (key, rule) in &ct.references {
            let selector =
                crate::graph::relationships::reference_selector(key, rule.selector.as_deref())?;
            for occurrence in selector.select(&yaml).leaves {
                let values: Vec<_> = if rule.selector.is_none() {
                    match occurrence.value.as_sequence() {
                        Some(seq) => seq
                            .iter()
                            .enumerate()
                            .map(|(i, v)| (v, format!("{}[{i}]", occurrence.path)))
                            .collect(),
                        None => vec![(occurrence.value, occurrence.path.clone())],
                    }
                } else {
                    vec![(occurrence.value, occurrence.path.clone())]
                };
                for (value, location) in values {
                    if let Some(resource) = value.as_str()
                        && (classify(resource) != LinkKind::External
                            || is_logical_reference(resource))
                    {
                        let mut edge =
                            resolve_edge(resolution, source, root, resource, &location, None);
                        edge.reference_rule = Some(key.clone());
                        graph.edges.push(edge);
                    }
                }
            }
        }
    }
    for (event, range) in pulldown_cmark::Parser::new(&concept.body).into_offset_iter() {
        if let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Link { dest_url, .. }) = event
            && (classify(&dest_url) != LinkKind::External || is_logical_reference(&dest_url))
        {
            let line = concept.body[..range.start]
                .bytes()
                .filter(|c| *c == b'\n')
                .count()
                + 1;
            graph.edges.push(resolve_edge(
                resolution,
                source,
                root,
                &dest_url,
                &format!("body:line:{line}"),
                None,
            ));
        }
    }
    if let Some(ontology) = ontology {
        for relationship in crate::graph::relationships::relationships(concept, ontology) {
            if classify(&relationship.raw_reference) == LinkKind::External
                && !is_logical_reference(&relationship.raw_reference)
            {
                continue;
            }
            let mut edge = resolve_edge(
                resolution,
                source,
                root,
                &relationship.raw_reference,
                &relationship.field_path,
                None,
            );
            edge.reference_rule = concept
                .concept_type()
                .and_then(|name| ontology.concepts.get(name))
                .and_then(|ct| ct.relationships.get(&relationship.rule))
                .map(|rule| rule.reference.clone());
            if let Some(existing) = graph.edges.iter_mut().find(|e| {
                &e.source == source
                    && e.resource == relationship.raw_reference
                    && e.location == relationship.field_path
                    && e.relationship.is_none()
            }) {
                existing.relationship = Some(relationship);
            } else {
                edge.relationship = Some(relationship);
                graph.edges.push(edge);
            }
        }
    }
    Ok(())
}

/// Resolve the outgoing occurrences of one working-tree document without enumerating
/// its bundle. Local targets have a provisional missing status until the caller reads them.
pub struct LocalOutgoing<'a> {
    context: &'a Context,
    entries: BTreeMap<String, CatalogEntry>,
    scope: BTreeSet<String>,
    bundles: ScopedBundles,
    ontology: Option<crate::ontology::schema::Ontology>,
    worktree_root: std::cell::OnceCell<Option<PathBuf>>,
}
impl<'a> LocalOutgoing<'a> {
    pub fn new(context: &'a Context, primary: &ExaminedBundle) -> Result<Self> {
        let ontology = primary
            .interpretation
            .ontology_path
            .as_ref()
            .map(|p| crate::ontology::load::load_ontology(p))
            .transpose()?;
        let empty = Bundle {
            root: primary
                .root
                .canonicalize()
                .unwrap_or_else(|_| primary.root.clone()),
            concepts: Vec::new(),
        };
        Ok(Self {
            context,
            entries: resolution_entries(entries(context)),
            scope: BTreeSet::from([primary.id.clone()]),
            bundles: BTreeMap::from([(primary.id.clone(), (empty, primary.version.clone()))]),
            ontology,
            worktree_root: Default::default(),
        })
    }
    pub fn edges(&self, node: &Node, concept: &Concept) -> Result<Vec<Edge>> {
        let mut graph = CatalogGraph::default();
        collect_document_edges(
            self.context,
            ResolutionContext {
                entries: &self.entries,
                scope: &self.scope,
                bundles: &self.bundles,
                verified_files: &BTreeMap::new(),
            },
            &self.bundles.values().next().expect("primary bundle").0.root,
            node,
            concept,
            self.ontology.as_ref(),
            &self.worktree_root,
            &mut graph,
            &mut Vec::new(),
        )?;
        Ok(graph.edges)
    }
}
pub(crate) fn source_dependency_path(
    root: &Path,
    id: &str,
    resource: &str,
    kind: Option<&str>,
) -> Option<PathBuf> {
    let git_root = if matches!(kind, Some("git-path" | "git-commit"))
        && classify(resource) != LinkKind::External
    {
        git_text(root, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
    } else {
        None
    };
    source_dependency_path_with_git_root(root, id, resource, kind, git_root.as_deref())
}

fn source_dependency_path_with_git_root(
    root: &Path,
    id: &str,
    resource: &str,
    kind: Option<&str>,
    git_root: Option<&Path>,
) -> Option<PathBuf> {
    if classify(resource) == LinkKind::External {
        return None;
    }
    if !matches!(
        kind,
        Some("file" | "line-range" | "markdown-heading" | "git-path" | "git-commit")
    ) && resource.chars().any(char::is_whitespace)
    {
        return None;
    }
    let clean = resource.split('#').next().unwrap_or(resource);
    let path = match kind {
        Some("url") => return None,
        Some("file" | "line-range" | "markdown-heading") => root.join(clean),
        Some("git-path" | "git-commit") => git_root?.join(clean),
        _ if clean.starts_with('/') => root.join(clean.trim_start_matches('/')),
        _ => root.join(id.trim_start_matches('/')).parent()?.join(clean),
    };
    let path = normalize(&path);
    Some(std::fs::canonicalize(&path).unwrap_or(path))
}

fn fingerprint_status(
    source: &Source,
    root: &Path,
    context: &Context,
    scope: &BTreeSet<String>,
) -> Option<String> {
    if source.fingerprint.is_empty() {
        return None;
    }
    let engine = crate::fingerprint::Engine::new(
        root,
        &crate::ports::fs::RealFs,
        &crate::ports::git::RealGit,
        None,
    )
    .with_bundle_context(context, &scope.iter().cloned().collect::<Vec<_>>());
    use crate::fingerprint::Fingerprinter;
    match engine.fingerprint(source) {
        Ok(current) => Some(
            if source
                .fingerprint
                .fields
                .iter()
                .all(|(k, v)| current.get(k) == Some(v))
            {
                "unchanged"
            } else {
                "changed"
            }
            .into(),
        ),
        Err(_) => Some("unavailable".into()),
    }
}
/// Resolve an ordinary document reference without clamping traversal to a bundle boundary.
pub fn ordinary_path(root: &Path, id: &str, resource: &str) -> Option<PathBuf> {
    if resource.trim().starts_with('#') {
        let path = root.join(format!("{}.md", id.trim_start_matches('/')));
        return Some(std::fs::canonicalize(&path).unwrap_or(path));
    }
    if classify(resource) == LinkKind::External {
        return None;
    }
    let clean = resource.split(['#', '?']).next().unwrap_or(resource);
    let mut path = if clean.starts_with('/') {
        root.join(clean.trim_start_matches('/'))
    } else {
        root.join(id.trim_start_matches('/')).parent()?.join(clean)
    };
    if path.extension().is_none() {
        path.set_extension("md");
    }
    let path = normalize(&path);
    Some(std::fs::canonicalize(&path).unwrap_or(path))
}
/// Identify available material by its effective root; unavailable lexical locations are
/// candidates only when exactly one registration contains the path.
pub fn entry_for_path<'a>(
    entries: &'a BTreeMap<String, CatalogEntry>,
    path: &Path,
) -> Option<&'a CatalogEntry> {
    entry_with_rel(entries, path).map(|(entry, _)| entry)
}
/// Owning catalog entry for `path`, together with the entry-root-relative path.
pub(crate) fn entry_with_rel<'a, 'p>(
    entries: &'a BTreeMap<String, CatalogEntry>,
    path: &'p Path,
) -> Option<(&'a CatalogEntry, &'p Path)> {
    let entry = if let Some(entry) = entries
        .values()
        .filter(|e| e.available && path.starts_with(&e.root))
        .max_by_key(|entry| entry.root.components().count())
    {
        entry
    } else {
        let candidates = entries
            .values()
            .filter(|e| !e.available && path.starts_with(&e.root))
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            return None;
        }
        candidates[0]
    };
    let rel = path.strip_prefix(&entry.root).ok()?;
    Some((entry, rel))
}
fn concept_id_from_md_path(path: &Path) -> ConceptId {
    let text = path.to_string_lossy();
    ConceptId::from_relative(text.strip_suffix(".md").unwrap_or(&text))
}
fn target_for_path(
    entries: &BTreeMap<String, CatalogEntry>,
    path: &Path,
    bundles: &BTreeMap<String, (Bundle, String)>,
) -> Option<Node> {
    let (entry, rel) = entry_with_rel(entries, path)?;
    if crate::bundle::walk::is_support_path(rel)
        || rel.extension().and_then(|s| s.to_str()) != Some("md")
        || matches!(
            rel.file_name().and_then(|s| s.to_str()),
            Some("index.md" | "log.md")
        )
    {
        return None;
    }
    Some(Node {
        bundle: entry.id.clone(),
        id: concept_id_from_md_path(rel).0,
        version: bundles
            .get(&entry.id)
            .map_or_else(|| "working-tree".into(), |(_, v)| v.clone()),
    })
}
#[derive(Clone, Copy)]
struct ResolutionContext<'a> {
    verified_files: &'a BTreeMap<String, BTreeSet<PathBuf>>,
    entries: &'a BTreeMap<String, CatalogEntry>,
    scope: &'a BTreeSet<String>,
    bundles: &'a BTreeMap<String, (Bundle, String)>,
}
fn resolve_edge(
    context: ResolutionContext<'_>,
    source: &Node,
    root: &Path,
    resource: &str,
    location: &str,
    declared: Option<&BundleRef>,
) -> Edge {
    let ResolutionContext {
        verified_files,
        entries,
        scope,
        bundles,
    } = context;
    let logical = LogicalReference::parse(resource);
    let path = match &logical {
        Ok(Some(reference)) => entries.get(&reference.bundle).map(|entry| {
            let mut path = entry.root.join(&reference.path);
            if path.extension().is_none() {
                path.set_extension("md");
            }
            std::fs::canonicalize(&path).unwrap_or(path)
        }),
        _ => ordinary_path(root, &source.id, resource),
    };
    let ordinary = path
        .as_ref()
        .and_then(|p| target_for_path(entries, p, bundles));
    let mut edge = Edge {
        source: source.clone(),
        resource: resource.into(),
        location: location.into(),
        target: ordinary,
        status: EdgeStatus::MissingTarget,
        evidence: "ordinary-path".into(),
        snapshot: None,
        fingerprint_status: None,
        relationship: None,
        reference_rule: None,
        resource_kind: None,
        resource_bundle: None,
    };
    match &logical {
        Err(error) => {
            edge.status = EdgeStatus::InvalidReference;
            edge.evidence = error.to_string();
            return edge;
        }
        Ok(Some(reference)) => {
            let Some(entry) = entries.get(&reference.bundle) else {
                edge.status = EdgeStatus::UnknownBundleId;
                edge.evidence = "logical-reference".into();
                return edge;
            };
            if path.as_ref().is_some_and(|p| !p.starts_with(&entry.root)) {
                edge.status = EdgeStatus::Blocked;
                edge.evidence = "logical reference escapes registered root".into();
                return edge;
            }
            if let Some(declared) = declared
                && (declared.id != reference.bundle || declared.path != reference.path)
            {
                edge.status = EdgeStatus::ReferenceMismatch;
                edge.evidence = "logical URI and bundle_ref disagree".into();
                return edge;
            }
            edge.evidence = "logical-reference".into();
        }
        _ => {}
    }
    if let Some(declared) = declared {
        let Some(entry) = entries.get(&declared.id) else {
            edge.status = EdgeStatus::UnknownBundleId;
            return edge;
        };
        if Path::new(&declared.path).is_absolute()
            || Path::new(&declared.path)
                .components()
                .any(|p| matches!(p, std::path::Component::ParentDir))
        {
            edge.status = EdgeStatus::ReferenceMismatch;
            edge.evidence = "bundle_ref.path must stay relative to target bundle root".into();
            return edge;
        }
        if !entry.available {
            edge.status = EdgeStatus::UnavailableRoot;
            return edge;
        }
        let declared_path = normalize(&entry.root.join(&declared.path));
        let declared_path = std::fs::canonicalize(&declared_path).unwrap_or(declared_path);
        if !declared_path.starts_with(&entry.root) {
            edge.status = EdgeStatus::ReferenceMismatch;
            edge.evidence = "bundle_ref target escapes registered root".into();
            return edge;
        }
        let declared_target = target_for_path(entries, &declared_path, bundles);
        if let Some(path) = &path {
            if path != &declared_path {
                edge.status = EdgeStatus::ReferenceMismatch;
                edge.evidence =
                    "ordinary resource and bundle_ref address different local paths".into();
                return edge;
            }
            edge.evidence = "same-local-file".into();
        } else {
            edge.target = declared_target;
            edge.evidence = "declared-mapping; equivalence-unchecked".into();
        }
        if let Some(snapshot) = &declared.snapshot {
            // Never inspect snapshots outside explicitly authorized examination scope.
            if scope.contains(&declared.id) {
                edge.snapshot = Some(resolve_snapshot(
                    snapshot,
                    &entry.root,
                    &declared_path,
                    edge.target.as_ref(),
                    path.is_some(),
                ));
                if logical.as_ref().ok().and_then(Option::as_ref).is_some()
                    && let (Some(expected), Some(selected)) = (
                        snapshot.commit.as_deref(),
                        edge.target
                            .as_ref()
                            .and_then(|n| n.version.strip_prefix("git:")),
                    )
                    && expected != selected
                    && let Some(result) = &mut edge.snapshot
                {
                    result.status = "mismatched".into();
                    result.evidence = "source snapshot differs from selected catalog snapshot; historical evidence is not a substitute".into();
                    result.candidate = edge.target.clone();
                }
            } else {
                edge.snapshot = Some(SnapshotResult {
                    requested: snapshot.clone(),
                    status: "out-of-scope".into(),
                    evidence: "not-examined".into(),
                    resolved: None,
                    candidate: None,
                });
            }
        }
    }
    // Body/provenance links can address structural documents and opaque artifacts.
    // Resolve their existence separately from concept identity; ontology references
    // still require concept targets and must not become satisfied by arbitrary files.
    if edge.target.is_none()
        && (location.starts_with("body:")
            || location.starts_with("sources[")
            || location == "argument")
        && let Some(path) = &path
        && let Some((entry, rel)) = entry_with_rel(entries, path)
    {
        let kind = if crate::bundle::walk::is_support_path(rel) {
            Some("support")
        } else if matches!(
            rel.file_name().and_then(|s| s.to_str()),
            Some("index.md" | "log.md")
        ) {
            Some("reserved")
        } else if rel.extension().and_then(|s| s.to_str()) != Some("md") {
            Some("artifact")
        } else {
            None
        };
        if let Some(kind) = kind {
            edge.resource_kind = Some(kind.into());
            edge.resource_bundle = Some(entry.id.clone());
            edge.evidence = format!("{kind}-resource");
            edge.status = if !entry.available {
                EdgeStatus::UnavailableRoot
            } else if !scope.contains(&entry.id) {
                EdgeStatus::OutOfScope
            } else if let Some((_, version)) = bundles.get(&entry.id) {
                let exists = version.strip_prefix("git:").map_or_else(
                    || path.is_file(),
                    |rev| {
                        // The graph already verified these files at this bundle version.
                        // Keep Git semantics for other revisions and non-materialized entries.
                        verified_files
                            .get(&entry.id)
                            .is_some_and(|files| files.contains(rel))
                            || historical_bytes(&entry.root, path, rev).is_some()
                    },
                );
                if exists {
                    EdgeStatus::Resolved
                } else {
                    EdgeStatus::MissingTarget
                }
            } else {
                EdgeStatus::UnavailableRootOrRevision
            };
            return edge;
        }
    }
    if let Some(target) = &edge.target {
        if entries
            .get(&target.bundle)
            .is_some_and(|entry| !entry.available)
        {
            edge.status = EdgeStatus::UnavailableRoot;
            edge.evidence =
                "registered lexical location; root unavailable and canonical equivalence unchecked"
                    .into();
        } else if !scope.contains(&target.bundle) {
            edge.status = EdgeStatus::OutOfScope;
        } else if let Some((bundle, _)) = bundles.get(&target.bundle) {
            if bundle.get(&target.id).is_some() {
                edge.status = if path.is_some() {
                    EdgeStatus::Resolved
                } else {
                    EdgeStatus::UncheckedEquivalence
                };
            }
        } else {
            edge.status = EdgeStatus::UnavailableRootOrRevision;
        }
    } else if path.as_ref().is_some_and(|p| !p.starts_with(root)) {
        edge.status = EdgeStatus::UnregisteredTarget;
    }
    edge
}
pub(crate) fn resolve_snapshot(
    request: &SnapshotRequest,
    root: &Path,
    path: &Path,
    target: Option<&Node>,
    ordinary_local: bool,
) -> SnapshotResult {
    let current = match target.and_then(|n| n.version.strip_prefix("git:")) {
        Some(rev) => historical_bytes(root, path, rev).map(|(_, bytes)| bytes),
        None => std::fs::read(path).ok(),
    };
    let mut result = SnapshotResult {
        requested: request.clone(),
        status: "unverified".into(),
        evidence: "label-or-unspecified-expectation".into(),
        resolved: None,
        candidate: target.cloned().filter(|_| current.is_some()),
    };
    let digest = request
        .digest
        .as_deref()
        .map(|s| s.strip_prefix("sha256:").unwrap_or(s));
    if let Some(digest) = digest
        && (digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()))
    {
        result.status = "mismatched".into();
        result.evidence = "invalid SHA-256 file digest".into();
        return result;
    }
    if let Some(requested) = request.commit.as_deref().or(request.ref_.as_deref()) {
        // A commit is an exact immutable object ID; ref names belong in the ref field.
        if request.commit.is_some()
            && (!(requested.len() == 40 || requested.len() == 64)
                || !requested.chars().all(|c| c.is_ascii_hexdigit()))
        {
            result.status = "mismatched".into();
            result.evidence = "commit must be a full immutable object ID".into();
            return result;
        }
        let Some((commit, bytes)) = historical_bytes(root, path, requested) else {
            result.status = "unavailable".into();
            result.evidence = "requested local Git object unavailable (no fetch)".into();
            return result;
        };
        if request
            .commit
            .as_ref()
            .is_some_and(|expected| expected.to_lowercase() != commit)
        {
            result.status = "mismatched".into();
            result.evidence =
                "exact commit identifier resolves to a different commit object".into();
            return result;
        }
        if let Some(digest) = digest
            && sha256_hex(&bytes) != digest.to_lowercase()
        {
            result.status = "mismatched".into();
            result.evidence = "historical file digest differs".into();
            return result;
        }
        result.resolved = target.cloned().map(|mut n| {
            n.version = format!("git:{commit}");
            n
        });
        if ordinary_local && current.as_ref().is_some_and(|current| current != &bytes) {
            result.status = "mismatched".into();
            result.evidence =
                "requested Git bytes found; ordinary live resource has different bytes".into();
        } else {
            result.status = "matched".into();
            result.evidence = if ordinary_local {
                "same-repository-commit-path-and-bytes"
            } else {
                "declared-mapping; equivalence-unchecked"
            }
            .into();
            result.candidate = None;
        }
    } else if let Some(digest) = digest {
        match current {
            Some(bytes) if sha256_hex(&bytes) == digest.to_lowercase() => {
                result.status = "matched".into();
                result.evidence = "raw-file-sha256".into();
                result.resolved = target.cloned().map(|mut node| {
                    node.version = format!("sha256:{}", digest.to_lowercase());
                    node
                });
                result.candidate = None;
            }
            Some(_) => {
                result.status = "mismatched".into();
                result.evidence = "raw-file-sha256 differs".into();
            }
            None => {
                result.status = "unavailable".into();
                result.evidence = "local file unavailable".into();
            }
        }
    }
    result
}
/// Resolve a standalone ordinary reference without loading content outside scope.
pub fn resolve_reference(
    context: &Context,
    graph: &CatalogGraph,
    from: &str,
    resource: &str,
) -> Edge {
    let entries = resolution_entries(entries(context));
    let requested = graph.scope.requested.iter().cloned().collect();
    let bundles = graph
        .scope
        .examined
        .iter()
        .map(|e| {
            (
                e.id.clone(),
                (
                    Bundle {
                        root: e.root.clone(),
                        concepts: Vec::new(),
                    },
                    e.version.clone(),
                ),
            )
        })
        .collect();
    let _reads = crate::ports::git_read::ReadSession::new();
    let source = graph.target(context, from);
    let source_root = entries
        .get(&source.bundle)
        .map(|entry| entry.root.as_path());
    let mut edge = resolve_edge(
        ResolutionContext {
            entries: &entries,
            scope: &requested,
            bundles: &bundles,
            verified_files: &BTreeMap::new(),
        },
        &source,
        source_root.unwrap_or(&context.primary.root),
        resource,
        "argument",
        None,
    );
    let Some(source_root) = source_root else {
        edge.status = EdgeStatus::UnknownBundleId;
        edge.evidence = "source bundle is not registered".into();
        return edge;
    };
    // Structural Markdown files are resolvable documents, but remain excluded from
    // the concept graph. Resolve them only for this explicit reference query.
    if let Some(path) = ordinary_path(source_root, &source.id, resource)
        && matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("index.md" | "log.md")
        )
        && let Some((entry, rel)) = entry_with_rel(&entries, &path)
    {
        let id = ConceptId::from_relative(&rel.with_extension("").to_string_lossy()).0;
        let examined = graph.scope.examined.iter().find(|e| e.id == entry.id);
        let version = examined.map_or_else(|| "working-tree".into(), |e| e.version.clone());
        let exists = entry.available
            && graph.scope.requested.contains(&entry.id)
            && examined.is_some()
            && version.strip_prefix("git:").map_or_else(
                || path.is_file(),
                |rev| historical_bytes(&entry.root, &path, rev).is_some(),
            );
        edge.target = Some(Node {
            bundle: entry.id.clone(),
            id,
            version,
        });
        edge.status = if !entry.available {
            EdgeStatus::UnavailableRoot
        } else if !graph.scope.requested.contains(&entry.id) {
            EdgeStatus::OutOfScope
        } else if examined.is_none() {
            EdgeStatus::UnavailableRootOrRevision
        } else if exists {
            EdgeStatus::Resolved
        } else {
            EdgeStatus::MissingTarget
        };
    }
    if edge
        .target
        .as_ref()
        .is_some_and(|n| graph.nodes.contains(n))
        && edge.status == EdgeStatus::MissingTarget
    {
        edge.status = EdgeStatus::Resolved;
    }
    edge
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for path in ["a/metrics", "b/policies"] {
            std::fs::create_dir_all(dir.path().join(path)).unwrap();
        }
        std::fs::write(
            dir.path().join("okf.toml"),
            "catalog='catalog.yaml'\ndefault_bundle={id='acme.a'}\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("catalog.yaml"),"catalog_version: 1\nbundles:\n  acme.a: {location: {type: directory, path: a}}\n  acme.b: {location: {type: directory, path: b}}\n").unwrap();
        std::fs::write(
            dir.path().join("b/policies/margin.md"),
            "---\ntype: Policy\n---\napproved\n",
        )
        .unwrap();
        dir
    }
    fn context(dir: &tempfile::TempDir) -> Context {
        crate::bundle::context::resolve_context(None, None, None, dir.path()).unwrap()
    }
    fn write_source(dir: &tempfile::TempDir, snapshot: &str, body: &str) {
        std::fs::write(dir.path().join("a/metrics/revenue.md"),format!("---\ntype: Metric\nsources:\n- resource: ../b/policies/margin.md\n  kind: file\n  bundle_ref:\n    id: acme.b\n    path: policies/margin.md\n{snapshot}---\n{body}\n")).unwrap();
    }
    fn git_ok(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().into()
    }
    #[test]
    fn catalog_keeps_repository_relative_git_concept_sources_and_body_occurrences() {
        let dir = fixture();
        git_ok(dir.path(), &["init", "-q"]);
        write_source(&dir, "", "[Missing](/missing.md)");
        let path = dir.path().join("a/metrics/revenue.md");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("../b/policies/margin.md", "b/policies/margin.md")
            .replace("kind: file", "kind: git-path");
        std::fs::write(&path, text).unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        assert_eq!(graph.edges.len(), 2);
        assert_eq!(graph.edges[0].status, EdgeStatus::Resolved);
        assert_eq!(graph.edges[0].target.as_ref().unwrap().bundle, "acme.b");
        assert_eq!(
            graph.edges[0].target.as_ref().unwrap().id,
            "/policies/margin"
        );
        assert_eq!(graph.edges[1].status, EdgeStatus::MissingTarget);
        assert_eq!(graph.edges[1].target.as_ref().unwrap().id, "/missing");
    }

    #[test]
    fn external_sources_need_explicit_mapping_and_fragments_preserve_resource_meaning() {
        let dir = fixture();
        std::fs::write(
            dir.path().join("a/metrics/revenue.md"),
            "---\ntype: Metric\nsources:\n- resource: https://example.invalid/policy.md\n---\n",
        )
        .unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        assert!(graph.edges.is_empty());
        write_source(&dir, "", "");
        let path = dir.path().join("a/metrics/revenue.md");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("../b/policies/margin.md", "\"#section\"");
        std::fs::write(&path, text).unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        assert_eq!(graph.edges[0].status, EdgeStatus::ReferenceMismatch);
    }
    #[test]
    fn standalone_subdirectory_keeps_its_boundary_and_rejects_ambiguous_scope() {
        let dir = fixture();
        write_source(&dir, "", "[sibling](sibling.md)");
        std::fs::write(
            dir.path().join("a/metrics/sibling.md"),
            "---\ntype: Note\n---\n",
        )
        .unwrap();
        let ctx =
            crate::bundle::context::resolve_context(Some("a/metrics"), None, None, dir.path())
                .unwrap();
        let graph = build_catalog_graph(&ctx, &[], false, None).unwrap();
        let edge = graph
            .edges
            .iter()
            .find(|edge| edge.resource == "sibling.md")
            .unwrap();
        assert_eq!(edge.status, EdgeStatus::Resolved);
        assert_eq!(edge.target.as_ref().unwrap().bundle, edge.source.bundle);
        assert_eq!(edge.target.as_ref().unwrap().id, "/sibling");
        assert!(build_catalog_graph(&ctx, &[], true, None).is_err());
        assert!(resolve_scope(&ctx, &[], true).is_err());
    }
    #[test]
    fn cross_bundle_paths_are_qualified_without_above_root_clamping() {
        let dir = fixture();
        write_source(&dir, "", "[policy](../../b/policies/margin.md)");
        let ctx = context(&dir);
        let default = build_catalog_graph(&ctx, &[], false, None).unwrap();
        assert_eq!(default.scope.examined.len(), 1);
        assert!(
            default
                .edges
                .iter()
                .all(|e| e.status == EdgeStatus::OutOfScope)
        );
        assert_eq!(
            default.edges[0].target.as_ref().unwrap().id,
            "/policies/margin"
        );
        let graph = build_catalog_graph(&ctx, &[], true, None).unwrap();
        assert_eq!(graph.scope.examined.len(), 2);
        assert!(graph.edges.iter().all(|e| e.status == EdgeStatus::Resolved));
        assert_eq!(graph.edges[0].target.as_ref().unwrap().bundle, "acme.b");
        let edge = resolve_reference(&ctx, &graph, "/metrics/revenue", "../../../outside.md");
        assert_eq!(edge.status, EdgeStatus::UnregisteredTarget);
        assert!(edge.target.is_none());
    }
    #[test]
    fn out_of_scope_content_is_not_loaded() {
        let dir = fixture();
        write_source(&dir, "", "[policy](../../b/policies/margin.md)");
        std::fs::write(
            dir.path().join("b/policies/margin.md"),
            "---\ntype: [\n---\n",
        )
        .unwrap();
        assert!(build_catalog_graph(&context(&dir), &[], false, None).is_ok());
        assert!(build_catalog_graph(&context(&dir), &[], true, None).is_err());
    }
    #[test]
    fn declaration_never_redirects_a_known_mismatch() {
        let dir = fixture();
        write_source(&dir, "", "");
        let p = dir.path().join("a/metrics/revenue.md");
        let text = std::fs::read_to_string(&p)
            .unwrap()
            .replace("path: policies/margin.md", "path: policies/other.md");
        std::fs::write(&p, text).unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        let edge = &graph.edges[0];
        assert_eq!(edge.status, EdgeStatus::ReferenceMismatch);
        assert_eq!(edge.target.as_ref().unwrap().id, "/policies/margin");
    }
    #[test]
    fn snapshot_candidates_are_separate_and_body_links_do_not_inherit_expectations() {
        let dir = fixture();
        write_source(
            &dir,
            "    snapshot: {label: FY2026}\n",
            "[policy](../../b/policies/margin.md)",
        );
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        let snapshot = graph.edges[0].snapshot.as_ref().unwrap();
        assert_eq!(snapshot.status, "unverified");
        assert!(snapshot.candidate.is_some());
        assert!(snapshot.resolved.is_none());
        assert!(graph.edges[1].snapshot.is_none());
    }
    #[test]
    fn raw_digest_matches_bytes_and_not_canonicalized_text() {
        let dir = fixture();
        let p = dir.path().join("b/policies/margin.md");
        let digest = sha256_hex(&std::fs::read(&p).unwrap());
        write_source(
            &dir,
            &format!("    snapshot: {{digest: 'sha256:{digest}'}}\n"),
            "",
        );
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        assert_eq!(graph.edges[0].snapshot.as_ref().unwrap().status, "matched");
        std::fs::write(&p, "---\r\ntype: Policy\r\n---\r\napproved\r\n").unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        assert_eq!(
            graph.edges[0].snapshot.as_ref().unwrap().status,
            "mismatched"
        );
    }
    #[test]
    fn local_git_history_remains_separate_from_live_mismatch() {
        let dir = fixture();
        git_ok(dir.path(), &["init", "-q"]);
        git_ok(dir.path(), &["config", "user.name", "Test"]);
        git_ok(
            dir.path(),
            &["config", "user.email", "test@example.invalid"],
        );
        write_source(&dir, "", "");
        git_ok(dir.path(), &["add", "."]);
        git_ok(dir.path(), &["commit", "-qm", "initial"]);
        let commit = git_ok(dir.path(), &["rev-parse", "HEAD"]);
        write_source(&dir, &format!("    snapshot: {{commit: '{commit}'}}\n"), "");
        std::fs::write(
            dir.path().join("b/policies/margin.md"),
            "---\ntype: Policy\n---\nchanged\n",
        )
        .unwrap();
        let graph = build_catalog_graph(&context(&dir), &[], true, None).unwrap();
        let edge = &graph.edges[0];
        let snapshot = edge.snapshot.as_ref().unwrap();
        assert_eq!(edge.status, EdgeStatus::Resolved);
        assert_eq!(edge.target.as_ref().unwrap().version, "working-tree");
        assert_eq!(snapshot.status, "mismatched");
        assert_eq!(
            snapshot.resolved.as_ref().unwrap().version,
            format!("git:{commit}")
        );
        assert_eq!(snapshot.candidate.as_ref().unwrap().version, "working-tree");
        let historical = build_catalog_graph(&context(&dir), &[], true, Some(&commit)).unwrap();
        assert!(
            historical
                .nodes
                .iter()
                .all(|n| n.version == format!("git:{commit}"))
        );
        assert!(
            build_catalog_graph(&context(&dir), &[], true, Some("missing-revision"))
                .unwrap()
                .scope
                .unavailable
                .len()
                == 2
        );
    }
    #[test]
    fn cross_bundle_cycles_are_bounded_and_report_only_examined_consumers() {
        let dir = fixture();
        write_source(&dir, "", "");
        std::fs::write(
            dir.path().join("b/policies/margin.md"),
            "---\ntype: Policy\n---\n[revenue](../../a/metrics/revenue.md)\n",
        )
        .unwrap();
        let ctx = context(&dir);
        let graph = build_catalog_graph(&ctx, &[], true, None).unwrap();
        let changed = graph.target(&ctx, "acme.b:/policies/margin");
        let affected = graph.affected(std::slice::from_ref(&changed), true, None);
        assert_eq!(affected.len(), 1);
        assert_eq!(affected[0].bundle, "acme.a");
        assert_eq!(graph.neighborhood(&changed, "both", None).len(), 2);
        let scoped = build_catalog_graph(&ctx, &[], false, None).unwrap();
        assert_eq!(scoped.scope.examined.len(), 1);
    }
    #[test]
    fn qualified_from_resolves_in_its_registered_bundle() {
        let dir = fixture();
        let ctx = context(&dir);
        let graph = build_catalog_graph(&ctx, &[], true, None).unwrap();
        let edge = resolve_reference(&ctx, &graph, "acme.b:/policies/context", "margin.md");
        assert_eq!(edge.status, EdgeStatus::Resolved);
        let target = edge.target.unwrap();
        assert_eq!(target.bundle, "acme.b");
        assert_eq!(target.id, "/policies/margin");
    }

    #[test]
    fn standalone_reference_resolves_structural_documents_without_graph_nodes() {
        let dir = fixture();
        std::fs::write(dir.path().join("a/index.md"), "# Bundle\n").unwrap();
        let ctx = context(&dir);
        let graph = build_catalog_graph(&ctx, &[], false, None).unwrap();
        let edge = resolve_reference(&ctx, &graph, "/context", "/index.md");
        assert_eq!(edge.status, EdgeStatus::Resolved);
        let target = edge.target.unwrap();
        assert_eq!(target.id, "/index");
        assert!(!graph.nodes.contains(&target));
        assert_eq!(
            resolve_reference(&ctx, &graph, "/context", "/log.md").status,
            EdgeStatus::MissingTarget
        );
    }
    #[test]
    fn structural_resolution_uses_examined_revision_and_respects_scope() {
        let dir = fixture();
        std::fs::write(dir.path().join("b/index.md"), "# Bundle\n").unwrap();
        git_ok(dir.path(), &["init", "-q"]);
        git_ok(dir.path(), &["config", "user.name", "Test"]);
        git_ok(
            dir.path(),
            &["config", "user.email", "test@example.invalid"],
        );
        git_ok(dir.path(), &["add", "."]);
        git_ok(dir.path(), &["commit", "-qm", "initial"]);
        std::fs::remove_file(dir.path().join("b/index.md")).unwrap();
        std::fs::write(dir.path().join("b/log.md"), "current log\n").unwrap();
        let ctx = context(&dir);
        let historical = build_catalog_graph(&ctx, &[], true, Some("HEAD")).unwrap();
        assert_eq!(
            resolve_reference(&ctx, &historical, "acme.b:/context", "/index.md").status,
            EdgeStatus::Resolved
        );
        assert_eq!(
            resolve_reference(&ctx, &historical, "acme.b:/context", "/log.md").status,
            EdgeStatus::MissingTarget
        );
        let scoped = build_catalog_graph(&ctx, &[], false, None).unwrap();
        assert_eq!(
            resolve_reference(&ctx, &scoped, "acme.b:/context", "/log.md").status,
            EdgeStatus::OutOfScope
        );
        let unavailable = build_catalog_graph(&ctx, &[], true, Some("missing-revision")).unwrap();
        assert_eq!(
            resolve_reference(&ctx, &unavailable, "acme.b:/context", "/log.md").status,
            EdgeStatus::UnavailableRootOrRevision
        );
    }
    #[test]
    fn resource_impact_seeds_consumers_and_preserves_depth_and_concept_graph() {
        let dir = fixture();
        std::fs::write(dir.path().join("a/data.csv"), "1\n").unwrap();
        std::fs::write(dir.path().join("a/metrics/consumer.md"),
            "---\ntype: Metric\nsources:\n- {resource: data.csv, kind: file}\n- {resource: 'data.csv#L1', kind: line-range}\n- {resource: 'data.csv#heading', kind: markdown-heading}\n- {resource: '../data.csv'}\n---\n").unwrap();
        std::fs::write(
            dir.path().join("b/policies/consumer.md"),
            "---\ntype: Policy\nsources:\n- {resource: '../a/data.csv', kind: file}\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("a/metrics/dependent.md"),
            "---\ntype: Metric\n---\n[Consumer](consumer.md)\n",
        )
        .unwrap();
        let ctx = context(&dir);
        let graph = build_catalog_graph(&ctx, &[], true, None).unwrap();
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.nodes.len(), 4);
        let changed = vec!["acme.a:/data.csv".into()];
        let ids = |nodes: Vec<Node>| {
            nodes
                .into_iter()
                .map(|node| format!("{}:{}", node.bundle, node.id))
                .collect::<Vec<_>>()
        };
        let direct = vec!["acme.a:/metrics/consumer", "acme.b:/policies/consumer"];
        assert_eq!(
            ids(graph.affected_resources(&ctx, &changed, false, None)),
            direct
        );
        assert_eq!(
            ids(graph.affected_resources(&ctx, &changed, true, Some(1))),
            direct
        );
        assert!(
            graph
                .affected_resources(&ctx, &changed, true, Some(0))
                .is_empty()
        );
        assert_eq!(
            ids(graph.affected_resources(&ctx, &changed, true, Some(2))),
            vec![
                "acme.a:/metrics/consumer",
                "acme.a:/metrics/dependent",
                "acme.b:/policies/consumer"
            ]
        );
        let mixed = vec![
            "acme.a:/data.csv".into(),
            "acme.a:/metrics/consumer.md".into(),
        ];
        assert_eq!(
            ids(graph.affected_resources(&ctx, &mixed, true, None)),
            vec!["acme.a:/metrics/dependent", "acme.b:/policies/consumer"]
        );
        assert!(
            serde_json::to_value(&graph)
                .unwrap()
                .get("resource_dependencies")
                .is_none()
        );
    }
}
