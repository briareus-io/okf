use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::bundle::{manifest, settings, walk};
use crate::error::{FailureReason, OkfError, Result};
use crate::fingerprint::canonicalize::sha256_hex;
use crate::model::concept::{Concept, ConceptId};
use crate::parse::{parse_concept_file, writer};
use crate::query::definition::QueryLimits;
use crate::query::evidence::*;
use crate::query::metadata;
use crate::query::section::{SectionError, SectionIndex};

use super::{DocumentKey, ExactRead, ReadSession, SessionBundle, catalog_entry, root_binding};

#[derive(Debug, Clone)]
pub(crate) struct LocalFailure {
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) retryable: bool,
}
impl LocalFailure {
    pub(crate) fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable: false,
        }
    }
    pub(crate) fn from_environment(error: &OkfError, fallback: &str) -> Self {
        match error.reason() {
            Some(reason @ FailureReason::LockBusy) => Self {
                code: reason.as_str().into(),
                message: error.to_string(),
                retryable: reason.retryable(),
            },
            _ => Self::new(fallback, error.to_string()),
        }
    }
    fn cancelled() -> Self {
        Self::new("cancelled", "evaluation was cancelled")
    }
    fn limit(limit: &str) -> Self {
        Self::new("resource-limit", format!("{limit} limit reached"))
    }
}

#[derive(Debug)]
pub(crate) struct CapturedDocument {
    pub(crate) concept: Concept,
    pub(crate) source_sha256: String,
    pub(crate) version: String,
}
#[derive(Debug, Clone)]
pub(crate) enum DocumentObservation {
    Present(Arc<CapturedDocument>),
    Missing,
    Unknown(LocalFailure),
}

#[derive(Debug)]
pub(super) struct DocumentRecord {
    pub(super) observation: DocumentObservation,
    initial_sha256: Option<String>,
    initial_state: ObservationState,
    checked_sha256: Option<String>,
    check: ObservationCheck,
    method: ObservationMethod,
}

impl DocumentRecord {
    fn unavailable(failure: LocalFailure) -> Self {
        Self {
            observation: DocumentObservation::Unknown(failure),
            initial_sha256: None,
            initial_state: ObservationState::Unavailable,
            checked_sha256: None,
            check: ObservationCheck::NotPerformed,
            method: ObservationMethod::WorkingTree,
        }
    }

    fn invalidate(&mut self, failure: LocalFailure, check: ObservationCheck) {
        self.observation = DocumentObservation::Unknown(failure);
        self.check = check;
    }
}

#[derive(Debug, Clone)]
pub(super) struct BindingCheck {
    manifest: ObservationCheck,
    checked_manifest: Option<String>,
    ontology: ObservationCheck,
    checked_ontology: Option<String>,
    selection: ObservationCheck,
    failure: Option<LocalFailure>,
}

impl BindingCheck {
    fn unavailable(failure: LocalFailure) -> Self {
        Self {
            manifest: ObservationCheck::NotPerformed,
            checked_manifest: None,
            ontology: ObservationCheck::NotPerformed,
            checked_ontology: None,
            selection: ObservationCheck::Unavailable,
            failure: Some(failure),
        }
    }
}

impl ReadSession {
    pub(crate) fn apply_query_limits(&mut self, authored: &QueryLimits) {
        for (session, query) in [
            (&mut self.options.limits.documents, authored.documents),
            (&mut self.options.limits.edges, authored.edges),
            (&mut self.options.limits.derivations, authored.derivations),
            (
                &mut self.options.limits.trace_entries,
                authored.trace_entries,
            ),
            (&mut self.options.limits.source_bytes, authored.source_bytes),
            (
                &mut self.options.limits.passage_bytes,
                authored.passage_bytes,
            ),
        ] {
            if let Some(query) = query {
                *session = (*session).min(query);
            }
        }
    }

    /// Enumerate eligible concept identities in a guarded member.
    pub(crate) fn inventory(&self, bundle: Option<&str>) -> Result<Vec<ConceptId>> {
        let root = self
            .root_for(bundle)
            .ok_or_else(|| OkfError::Environment("inventory source is unavailable".into()))?;
        let members = self
            .bundle_for(bundle)
            .and_then(|member| member.immutable_files.as_ref());
        let paths = if let Some(members) = members {
            members
                .keys()
                .filter(|path| {
                    path.extension().and_then(|extension| extension.to_str()) == Some("md")
                        && !walk::is_support_path(path)
                        && !walk::is_excluded_directory_path(path)
                })
                .cloned()
                .collect()
        } else {
            walk::walk_markdown(root)?
        };
        let ids = paths
            .into_iter()
            .filter_map(|path| path.to_str().and_then(|name| ConceptId::parse(name).ok()))
            .collect();
        Ok(ids)
    }

    fn key(&self, bundle: Option<&str>, id: &ConceptId) -> DocumentKey {
        (
            bundle
                .or(self.context.primary.id.as_deref())
                .map(str::to_owned),
            id.0.clone(),
        )
    }

    pub(crate) fn read_document(
        &mut self,
        bundle: Option<&str>,
        id: &ConceptId,
    ) -> DocumentObservation {
        let key = self.key(bundle, id);
        if let Some(record) = self.documents.get(&key) {
            return record.observation.clone();
        }
        let record = self.capture_document(&key, id);
        let result = record.observation.clone();
        self.documents.insert(key, record);
        result
    }

    fn capture_document(&mut self, key: &DocumentKey, id: &ConceptId) -> DocumentRecord {
        if self.completion.is_some() {
            return DocumentRecord::unavailable(LocalFailure::new(
                "unexamined-source",
                "source was not observed before completion",
            ));
        }
        if self.cancellation().is_cancelled() {
            return DocumentRecord::unavailable(LocalFailure::cancelled());
        }
        if let Some(failure) = &self.resource_stop {
            return DocumentRecord::unavailable(failure.clone());
        }
        let Some(bundle) = self.bundle_for(key.0.as_deref()) else {
            let code = if catalog_entry(&self.context, key.0.as_deref()).is_some() {
                "unexamined-source"
            } else {
                "unknown-bundle"
            };
            return DocumentRecord::unavailable(LocalFailure::new(
                code,
                "bundle is outside the explicitly examined scope",
            ));
        };
        let Some(root) = bundle.root.clone() else {
            let failure = bundle.unavailable.as_ref().map_or_else(
                || LocalFailure::new("source-unavailable", "bundle root is unavailable"),
                |error| LocalFailure::from_environment(error, "source-unavailable"),
            );
            return DocumentRecord::unavailable(failure);
        };
        let immutable = bundle.immutable;
        let relative_path = format!("{}.md", id.as_str().trim_start_matches('/'));
        let immutable_digest = bundle
            .immutable_files
            .as_ref()
            .map(|files| files.get(Path::new(&relative_path)).cloned());
        let version = bundle
            .version
            .clone()
            .expect("available bundle has an observed version");
        if self.examined_documents >= self.limits().documents {
            let failure = LocalFailure::limit("documents");
            self.resource_stop = Some(failure.clone());
            return DocumentRecord::unavailable(failure);
        }
        self.examined_documents += 1;
        let mut record = DocumentRecord {
            observation: DocumentObservation::Missing,
            initial_sha256: None,
            initial_state: ObservationState::Absent,
            checked_sha256: None,
            check: if immutable {
                ObservationCheck::Unchanged
            } else {
                ObservationCheck::NotPerformed
            },
            method: if immutable {
                ObservationMethod::ImmutableRevision
            } else {
                ObservationMethod::WorkingTree
            },
        };
        if matches!(immutable_digest, Some(None)) {
            return record;
        }
        match read_observed(
            &root,
            &id.0,
            self.limits().source_bytes,
            &mut self.used_source_bytes,
        ) {
            Ok(Some((path, bytes))) => {
                let digest = sha256_hex(&bytes);
                if matches!(&immutable_digest, Some(Some(expected)) if *expected != digest) {
                    let failure = LocalFailure::new(
                        "source-changed",
                        format!(
                            "materialized document differs from its Git revision: {}",
                            path.display()
                        ),
                    );
                    record.invalidate(failure, ObservationCheck::Changed);
                    record.initial_sha256 = immutable_digest.flatten();
                    record.initial_state = ObservationState::Present;
                    record.checked_sha256 = Some(digest);
                    return record;
                }
                record.initial_sha256 = Some(digest.clone());
                record.initial_state = ObservationState::Present;
                let concept = std::str::from_utf8(&bytes)
                    .map_err(|error| OkfError::Yaml(format!("{}: {error}", path.display())))
                    .and_then(|text| parse_concept_file(id.clone(), text, &path));
                record.observation = match concept {
                    Ok(concept) => DocumentObservation::Present(Arc::new(CapturedDocument {
                        concept,
                        source_sha256: digest,
                        version,
                    })),
                    Err(error) => DocumentObservation::Unknown(LocalFailure::from_environment(
                        &error,
                        "source-unavailable",
                    )),
                };
            }
            Ok(None) => {
                if let Some(Some(expected)) = immutable_digest {
                    record.invalidate(
                        LocalFailure::new(
                            "source-changed",
                            format!("materialized document disappeared: {id}"),
                        ),
                        ObservationCheck::Changed,
                    );
                    record.initial_sha256 = Some(expected);
                    record.initial_state = ObservationState::Present;
                }
            }
            Err(failure) => {
                if failure.code == "resource-limit" {
                    self.resource_stop = Some(failure.clone());
                }
                return DocumentRecord::unavailable(failure);
            }
        }
        record
    }

    fn check_bindings(&self) -> Result<BTreeMap<Option<String>, BindingCheck>> {
        let current = if let Some(tree) = &self.workspace {
            self.options
                .selection
                .workspace_inputs()
                .resolve(tree, &self.cache)
        } else {
            self.options.selection.resolve(&self.cache)
        }
        .map_err(|error| {
            OkfError::Environment(format!(
                "source-changed: cannot recheck primary selection: {error}"
            ))
        })?;
        let primary = &self.context.primary;
        if current.primary.id != self.current.primary.id
            || current.primary.root != self.current.primary.root
            || current.catalog.as_ref().map(|c| &c.path)
                != self.current.catalog.as_ref().map(|c| &c.path)
        {
            return Err(OkfError::Environment(
                "source-changed: primary selection binding changed during evaluation".into(),
            ));
        }
        let observed_context;
        let interpretation_context = if self.workspace.is_some() {
            observed_context = crate::bundle::context::Context {
                primary: self.context.primary.clone(),
                catalog: self.context.catalog.clone(),
                config: current.config.clone(),
                config_path: current.config_path.clone(),
            };
            &observed_context
        } else if self.is_historical() {
            &self.context
        } else {
            &current
        };
        let mut checks = BTreeMap::new();
        for bundle in &self.bundles {
            let Some(root) = bundle.root() else {
                let failure = bundle.unavailable.as_ref().map_or_else(
                    || LocalFailure::new("source-unavailable", "bundle root is unavailable"),
                    |error| LocalFailure::from_environment(error, "source-unavailable"),
                );
                checks.insert(bundle.id.clone(), BindingCheck::unavailable(failure));
                continue;
            };
            let result = (|| {
                let binding = root_binding(root)?;
                let selected = if bundle.id == primary.id {
                    Some(&interpretation_context.primary.root)
                } else {
                    catalog_entry(interpretation_context, bundle.id())
                        .filter(|e| e.available)
                        .map(|e| &e.root)
                };
                let selection_unchanged = bundle.root_binding.as_ref() == Some(&binding)
                    && selected
                        .is_some_and(|path| path.canonicalize().as_deref().ok() == Some(root))
                    && catalog_entry(&self.current, bundle.id())
                        .map(|e| (&e.configured_root, &e.root, &e.settings))
                        == catalog_entry(&current, bundle.id())
                            .map(|e| (&e.configured_root, &e.root, &e.settings));
                if !selection_unchanged {
                    return Ok(BindingCheck {
                        manifest: ObservationCheck::NotPerformed,
                        checked_manifest: None,
                        ontology: ObservationCheck::NotPerformed,
                        checked_ontology: None,
                        selection: ObservationCheck::Changed,
                        failure: Some(LocalFailure::new(
                            "source-changed",
                            format!("bundle root binding changed: {}", root.display()),
                        )),
                    });
                }
                let acquired = bundle
                    .interpretation
                    .as_ref()
                    .expect("available bundle has an interpretation");
                let checked = settings::observe_in(
                    interpretation_context,
                    root,
                    self.settings_overrides(),
                    Some(&self.options.commands),
                )?;
                let check = |same| {
                    if same {
                        ObservationCheck::Unchanged
                    } else {
                        ObservationCheck::Changed
                    }
                };
                let manifest = check(
                    acquired.manifest_digest == checked.manifest_digest
                        && interpretation_digest(acquired)? == interpretation_digest(&checked)?,
                );
                let ontology = check(
                    acquired.interpretation.0.ontology_digest
                        == checked.interpretation.0.ontology_digest
                        && acquired.interpretation.0.ontology_path
                            == checked.interpretation.0.ontology_path,
                );
                let failure = (manifest == ObservationCheck::Changed
                    || ontology == ObservationCheck::Changed)
                    .then(|| {
                        LocalFailure::new(
                            "source-changed",
                            format!("bundle interpretation changed: {}", root.display()),
                        )
                    });
                Ok(BindingCheck {
                    manifest,
                    checked_manifest: checked.manifest_digest,
                    ontology,
                    checked_ontology: checked.interpretation.0.ontology_digest,
                    selection: ObservationCheck::Unchanged,
                    failure,
                })
            })();
            let checked = result.unwrap_or_else(|error: OkfError| {
                BindingCheck::unavailable(LocalFailure::new(
                    "source-changed",
                    format!("cannot recheck {}: {error}", root.display()),
                ))
            });
            if bundle.id == primary.id
                && let Some(failure) = &checked.failure
            {
                return Err(OkfError::Environment(format!(
                    "{}: {}",
                    failure.code, failure.message
                )));
            }
            checks.insert(bundle.id.clone(), checked);
        }
        Ok(checks)
    }

    fn check_documents(&mut self, bindings: &BTreeMap<Option<String>, BindingCheck>) {
        let roots: BTreeMap<_, _> = self
            .bundles
            .iter()
            .filter_map(|bundle| Some((bundle.id.clone(), bundle.root.clone()?)))
            .collect();
        let source_limit = self.limits().source_bytes;
        // Recheck the documents already used before testing missing lookups. A newly arrived
        // file must not exhaust the remaining byte budget ahead of retained input evidence.
        for initial in [ObservationState::Present, ObservationState::Absent] {
            for ((bundle, id), record) in &mut self.documents {
                if record.initial_state != initial {
                    continue;
                }
                if let Some(failure) = bindings
                    .get(bundle)
                    .and_then(|check| check.failure.as_ref())
                {
                    record.invalidate(failure.clone(), ObservationCheck::NotPerformed);
                    continue;
                }
                if record.method == ObservationMethod::ImmutableRevision {
                    continue;
                }
                let Some(root) = roots.get(bundle) else {
                    continue;
                };
                record.method = ObservationMethod::WorkingTreeRechecked;
                match read_observed(root, id, source_limit, &mut self.used_source_bytes) {
                    Ok(checked) => {
                        record.checked_sha256 = checked.map(|(_, bytes)| sha256_hex(&bytes));
                        if record.checked_sha256 == record.initial_sha256 {
                            record.check = ObservationCheck::Unchanged;
                        } else {
                            record.invalidate(
                                LocalFailure::new(
                                    "source-changed",
                                    format!("source document or absence changed: {id}"),
                                ),
                                ObservationCheck::Changed,
                            );
                        }
                    }
                    Err(failure) => {
                        let check = if failure.code == "resource-limit" {
                            record.method = ObservationMethod::WorkingTree;
                            ObservationCheck::NotPerformed
                        } else {
                            ObservationCheck::Unavailable
                        };
                        record.invalidate(failure, check);
                    }
                }
            }
        }
    }
}

fn read_observed(
    root: &Path,
    id: &str,
    limit: usize,
    used: &mut usize,
) -> std::result::Result<Option<(PathBuf, Vec<u8>)>, LocalFailure> {
    let rel = id.trim_start_matches('/');
    if walk::is_support_path(Path::new(rel)) || walk::is_excluded_directory_path(Path::new(rel)) {
        return Ok(None);
    }
    let unavailable = |error: &std::io::Error, path: &Path| {
        LocalFailure::new("source-unavailable", format!("{}: {error}", path.display()))
    };
    let mut path = root.to_owned();
    let file_name = format!("{rel}.md");
    let mut parts = Path::new(&file_name).components().peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if parts.peek().is_some() && meta.is_dir() => {}
            Ok(meta) if parts.peek().is_none() && meta.is_file() => {}
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(unavailable(&error, &path)),
        }
    }
    if path
        .canonicalize()
        .map_err(|error| unavailable(&error, &path))?
        != path
    {
        return Err(LocalFailure::new(
            "source-changed",
            format!("concept path was retargeted: {}", path.display()),
        ));
    }
    let mut file =
        manifest::open_regular_nofollow(&path).map_err(|error| unavailable(&error, &path))?;
    let start_size = file
        .metadata()
        .map_err(|error| unavailable(&error, &path))?
        .len();
    let remaining = limit.saturating_sub(*used) as u64;
    if start_size > remaining {
        return Err(LocalFailure::limit("source_bytes"));
    }
    let mut bytes = Vec::new();
    let read = (&mut file).take(remaining).read_to_end(&mut bytes);
    *used += bytes.len();
    read.map_err(|error| unavailable(&error, &path))?;
    let end_size = file
        .metadata()
        .map_err(|error| unavailable(&error, &path))?
        .len();
    if bytes.len() as u64 == remaining && end_size > remaining {
        return Err(LocalFailure::limit("source_bytes"));
    }
    Ok(Some((path, bytes)))
}

fn interpretation_digest(settings: &settings::ObservedSettings) -> Result<String> {
    let mut effective =
        serde_json::to_value(&settings.interpretation.0.settings).map_err(|error| {
            OkfError::Internal(format!("cannot encode effective settings: {error}"))
        })?;
    // The actual selected definition has its own semantic digest. Unrelated declarations
    // and the active definition's baseline policy are outside that interpretation binding.
    if let Some(fields) = effective.as_object_mut() {
        fields.remove("saved_queries");
    }
    semantic_sha256(
        "okf-query-interpretation:1",
        &json!({
            "settings": effective,
            "override_origins": settings.interpretation.0.override_origins,
            "ontology_path":settings.interpretation.0.ontology_path,
        }),
    )
}

fn selection_digest(bundle: &SessionBundle) -> Result<String> {
    semantic_sha256(
        "okf-query-selection:1",
        &json!({
            "bundle":bundle.id, "requested_version":bundle.requested_version,
            "root":bundle.root, "version":bundle.version, "binding":bundle.root_binding,
        }),
    )
}

pub(super) fn evaluate_exact(
    mut session: ReadSession,
    rows: Vec<ExactRead>,
    expected: Option<&QueryBaseline>,
) -> Result<QueryResult> {
    let observed = observe_rows(&mut session, rows, |_| {}, || {})?;
    fit_encoded_result(session.limits().encoded_result_bytes, |allowance| {
        exact_result(build_result(&session, &observed, allowance)?, expected)
    })
}

pub(crate) fn fit_encoded_result(
    max: usize,
    mut build: impl FnMut(Option<usize>) -> Result<QueryResult>,
) -> Result<QueryResult> {
    let max = max.min(DecodeLimits::default().max_bytes());
    let mut allowance = None;
    for retry in 0..=4 {
        let result = build(allowance)?;
        let encoded_bytes = encoded_size(&result)?;
        if encoded_bytes <= max {
            // Keep the strict external depth and integrity checks on an admitted result.
            encode_result(&result)?;
            return Ok(result);
        }
        let retained = retained_encoded_bytes(&result)?;
        if retained == 0 {
            break;
        }
        // Account for all encoded evidence, including escaping, framing, and references.
        // A compact fallback preserves observations and keyed gap outcomes even when the
        // new gap records are larger than the payloads that had to be omitted.
        allowance = Some(if retry >= 3 {
            0
        } else {
            retained.saturating_sub(encoded_bytes - max)
        });
    }
    Err(encoded_limit(max))
}

fn exact_result(mut result: QueryResult, expected: Option<&QueryBaseline>) -> Result<QueryResult> {
    let definition = exact_definition_sha256(&result.request_outcomes)?;
    let inputs = semantic_sha256("okf-query-inputs:2", &json!({"start":null,"inputs":{}}))?;
    let consumers: Vec<_> = result
        .request_outcomes
        .iter()
        .map(|row| row.key.clone())
        .collect();
    for (kind, locator, digest) in [
        (DependencyKind::QueryDefinition, "exact-request", definition),
        (DependencyKind::BoundInputs, "exact-inputs", inputs),
    ] {
        result.sources.push(Dependency {
            id: format!("dependency-{}", result.sources.len() + 1),
            kind,
            locator: locator.into(),
            state: ObservationState::Present,
            raw_sha256: None,
            semantic_sha256: Some(digest.clone()),
            checked_sha256: Some(digest),
            check: ObservationCheck::Unchanged,
            observation_method: ObservationMethod::Semantic,
            consumers: consumers.clone(),
        });
    }
    result.seal_with_expected(expected, expected.is_some())
}

fn retained_encoded_bytes(result: &QueryResult) -> Result<usize> {
    result
        .passages
        .iter()
        .map(encoded_size)
        .chain(result.projections.iter().map(encoded_size))
        .try_fold(0_usize, |total, size| Ok(total.saturating_add(size?)))
}

fn encoded_limit(max: usize) -> OkfError {
    OkfError::classified(
        FailureReason::ResourceLimit,
        format!("encoded result exceeds {max} bytes"),
    )
}

/// Read all selected components once, then complete source checks before admitting payloads.
/// Named evaluation can extend the unsealed result with its own branches and requirements.
pub(crate) fn evaluate_reads(
    session: &mut ReadSession,
    rows: Vec<ExactRead>,
) -> Result<QueryResult> {
    evaluate_with_completion(session, rows, |_| {}, || {})
}

pub(crate) fn evaluate_reads_with_allowance(
    session: &mut ReadSession,
    rows: Vec<ExactRead>,
    allowance: Option<usize>,
) -> Result<QueryResult> {
    let observed = observe_rows(session, rows, |_| {}, || {})?;
    build_result(session, &observed, allowance)
}

fn evaluate_with_completion(
    session: &mut ReadSession,
    rows: Vec<ExactRead>,
    before_row: impl FnMut(usize),
    before_completion: impl FnOnce(),
) -> Result<QueryResult> {
    let observed = observe_rows(session, rows, before_row, before_completion)?;
    build_result(session, &observed, None)
}

struct ObservedRows {
    rows: Vec<ExactRead>,
    stops: Vec<Option<LocalFailure>>,
}

fn observe_rows(
    session: &mut ReadSession,
    rows: Vec<ExactRead>,
    mut before_row: impl FnMut(usize),
    before_completion: impl FnOnce(),
) -> Result<ObservedRows> {
    let mut stops = Vec::new();
    for (index, read) in rows.iter().enumerate() {
        before_row(index);
        if read.override_failure.is_some() {
            stops.push(None);
            continue;
        }
        let cached = read.preserve_cached
            && session
                .documents
                .contains_key(&session.key(read.bundle(), read.id()));
        let failure = if cached {
            None
        } else if session.cancellation().is_cancelled() {
            Some(LocalFailure::cancelled())
        } else if let Some(failure) = &session.resource_stop {
            Some(failure.clone())
        } else {
            session.read_document(read.bundle(), read.id());
            None
        };
        stops.push(failure);
    }
    before_completion();
    if session.completion.is_none() {
        let bindings = session.check_bindings()?;
        session.check_documents(&bindings);
        session.completion = Some(bindings);
    }
    Ok(ObservedRows { rows, stops })
}

fn build_result(
    session: &ReadSession,
    observed: &ObservedRows,
    allowance: Option<usize>,
) -> Result<QueryResult> {
    let bindings = session
        .completion
        .as_ref()
        .expect("completion has recorded bindings");
    let payload_limit = session
        .limits()
        .encoded_result_bytes
        .min(DecodeLimits::default().max_bytes());
    let allowance = allowance.map_or(payload_limit, |remaining| remaining.min(payload_limit));
    let mut evidence = EvidenceBuilder::new(session, bindings, &observed.rows, allowance)?;
    for (read, stop) in observed.rows.iter().zip(&observed.stops) {
        evidence.add_read(session, read.clone(), stop.clone())?;
    }
    evidence.finish(session)
}

struct EvidenceBuilder {
    result: QueryResult,
    document_ids: BTreeMap<DocumentKey, String>,
    passages: BTreeMap<(DocumentKey, Option<(usize, usize)>), String>,
    projections: BTreeMap<(DocumentKey, Vec<String>), (String, Vec<String>)>,
    passage_bytes: usize,
    encoded_payload_allowance: usize,
}

impl EvidenceBuilder {
    fn new(
        session: &ReadSession,
        bindings: &BTreeMap<Option<String>, BindingCheck>,
        rows: &[ExactRead],
        encoded_payload_allowance: usize,
    ) -> Result<Self> {
        let identity = QueryIdentity {
            kind: QueryKind::Exact,
            owner: session.context.primary.id.clone(),
            name: None,
            start: None,
            authored_definition_sha256: String::new(),
            evaluation_definition_sha256: String::new(),
            inputs: json!({}),
        };
        let outcome = Outcome {
            execution: if session.cancellation().is_cancelled() {
                Execution::Cancelled
            } else {
                Execution::Completed
            },
            examination: Coverage::Complete,
            acquisition: Coverage::Complete,
            satisfaction: Satisfaction::NotApplicable,
        };
        let mut result = QueryResult::new(identity, session.evaluated_at.clone(), outcome);
        let consumers: BTreeMap<_, Vec<_>> = {
            let mut found = BTreeMap::<_, Vec<_>>::new();
            for row in rows {
                found
                    .entry(session.key(row.bundle(), row.id()))
                    .or_default()
                    .push(row.key.clone());
            }
            found
        };
        for bundle in &session.bundles {
            let check = bindings
                .get(&bundle.id)
                .expect("all scope bindings are observed");
            let available = bundle.root.is_some() && check.failure.is_none();
            if !available {
                result.outcome.examination = Coverage::Partial;
                if let Some(failure) = &check.failure
                    && !rows
                        .iter()
                        .any(|row| session.key(row.bundle(), row.id()).0 == bundle.id)
                {
                    result.diagnostics.push(Diagnostic {
                        id: format!("diagnostic-{}", result.diagnostics.len() + 1),
                        code: failure.code.clone(),
                        message: failure.message.clone(),
                        retryable: failure.retryable,
                        affected: vec![bundle.id.clone().unwrap_or_else(|| "primary".into())],
                    });
                }
            }
            let semantic = bundle
                .root
                .as_ref()
                .map(|_| selection_digest(bundle))
                .transpose()?;
            let locator = bundle.id.clone().unwrap_or_else(|| "primary".into());
            result.baseline.scope.push(ScopeObservation {
                bundle: bundle.id.clone(),
                requested_version: bundle.requested_version.clone(),
                observed_version: bundle.version.clone(),
                root_binding: bundle.root_binding.clone(),
                selection_sha256: semantic.clone(),
                available,
            });
            result.sources.push(Dependency {
                id: format!("dependency-{}", result.sources.len() + 1),
                kind: DependencyKind::Selection,
                locator: locator.clone(),
                state: if semantic.is_some() {
                    ObservationState::Present
                } else {
                    ObservationState::Unavailable
                },
                raw_sha256: None,
                semantic_sha256: semantic.clone(),
                checked_sha256: if check.selection == ObservationCheck::Unchanged {
                    semantic
                } else {
                    None
                },
                check: check.selection,
                observation_method: ObservationMethod::Semantic,
                consumers: Vec::new(),
            });
            if let Some(observed) = &bundle.interpretation {
                let (effective, _) = &observed.interpretation;
                result.sources.push(Dependency {
                    id: format!("dependency-{}", result.sources.len() + 1),
                    kind: DependencyKind::Manifest,
                    locator: format!("{locator}/{}", manifest::FILENAME),
                    state: ObservationState::Present,
                    raw_sha256: observed.manifest_digest.clone(),
                    semantic_sha256: Some(interpretation_digest(observed)?),
                    checked_sha256: check.checked_manifest.clone(),
                    check: check.manifest,
                    observation_method: ObservationMethod::Semantic,
                    consumers: Vec::new(),
                });
                let digest = effective.ontology_digest.clone();
                result.sources.push(Dependency {
                    id: format!("dependency-{}", result.sources.len() + 1),
                    kind: DependencyKind::Ontology,
                    locator: format!("{locator}/ontology"),
                    state: if digest.is_some() {
                        ObservationState::Present
                    } else {
                        ObservationState::Absent
                    },
                    raw_sha256: digest.clone(),
                    semantic_sha256: None,
                    checked_sha256: check.checked_ontology.clone(),
                    check: check.ontology,
                    observation_method: ObservationMethod::Semantic,
                    consumers: Vec::new(),
                });
            }
        }
        let mut document_ids = BTreeMap::new();
        for (key, record) in &session.documents {
            let source = SourceIdentity {
                bundle: key.0.clone(),
                id: key.1.clone(),
            };
            let id = format!("dependency-{}", result.sources.len() + 1);
            result.sources.push(Dependency {
                id: id.clone(),
                kind: if record.initial_state == ObservationState::Absent {
                    DependencyKind::Absence
                } else {
                    DependencyKind::Document
                },
                locator: source.locator(),
                state: record.initial_state,
                raw_sha256: record.initial_sha256.clone(),
                semantic_sha256: None,
                checked_sha256: record.checked_sha256.clone(),
                check: record.check,
                observation_method: record.method,
                consumers: consumers.get(key).cloned().unwrap_or_default(),
            });
            document_ids.insert(key.clone(), id);
        }
        Ok(Self {
            result,
            document_ids,
            passages: BTreeMap::new(),
            projections: BTreeMap::new(),
            passage_bytes: 0,
            encoded_payload_allowance,
        })
    }

    fn admit_encoded(
        &mut self,
        value: &impl serde::Serialize,
        digest_bytes: usize,
    ) -> Result<bool> {
        let bytes = encoded_size(value)?.saturating_add(digest_bytes);
        let Some(remaining) = self.encoded_payload_allowance.checked_sub(bytes) else {
            return Ok(false);
        };
        self.encoded_payload_allowance = remaining;
        Ok(true)
    }

    fn add_read(
        &mut self,
        session: &ReadSession,
        read: ExactRead,
        stop: Option<LocalFailure>,
    ) -> Result<()> {
        let key = session.key(read.bundle(), read.id());
        let source = SourceIdentity {
            bundle: key.0.clone(),
            id: key.1.clone(),
        };
        let mut status = ReadStatus::Acquired;
        let mut diagnostic_ids = Vec::new();
        let mut passage_id = None;
        let mut projection_id = None;
        let mut fail = |builder: &mut Self, failure_status, failure| {
            if status != ReadStatus::Failed {
                status = failure_status;
            }
            diagnostic_ids.push(builder.add_diagnostic(&read, &source, failure));
        };
        if let Some(failure) = stop {
            fail(self, ReadStatus::Unknown, failure);
        } else if let Some((failure_status, failure)) = read.override_failure.clone() {
            fail(self, failure_status, failure);
        } else {
            let document = &session
                .documents
                .get(&key)
                .expect("an attempted read has an observation")
                .observation;
            match document {
                DocumentObservation::Missing => {
                    let rel = Path::new(read.id().as_str().trim_start_matches('/'));
                    let failure = if walk::is_support_path(rel)
                        || walk::is_excluded_directory_path(rel)
                    {
                        LocalFailure::new(
                            "unsupported-target",
                            format!("{} selects a support or control resource", source.locator()),
                        )
                    } else {
                        LocalFailure::new(
                            "missing-document",
                            format!("concept {} does not exist", source.locator()),
                        )
                    };
                    fail(self, ReadStatus::Failed, failure);
                }
                DocumentObservation::Unknown(failure) => {
                    fail(self, ReadStatus::Unknown, failure.clone());
                }
                DocumentObservation::Present(document) => {
                    let dependencies = vec![self.document_ids[&key].clone()];
                    if read.body || read.section.is_some() || read.fragment.is_some() {
                        match self.passage(
                            &read,
                            &source,
                            &key,
                            document,
                            &dependencies,
                            session.limits().passage_bytes,
                        )? {
                            Ok(id) => passage_id = Some(id),
                            Err((failure_status, failure)) => fail(self, failure_status, failure),
                        }
                    }
                    if !read.project.is_empty() {
                        match self.projection(&read, &source, &key, document, &dependencies) {
                            Ok(Ok((id, diagnostics))) => {
                                projection_id = Some(id);
                                if !diagnostics.is_empty() && status == ReadStatus::Acquired {
                                    status = ReadStatus::Unknown;
                                }
                                diagnostic_ids.extend(diagnostics);
                            }
                            Ok(Err(failure)) => fail(self, ReadStatus::Unknown, failure),
                            Err(error @ OkfError::Usage(_)) => fail(
                                self,
                                ReadStatus::Failed,
                                LocalFailure::from_environment(
                                    &error,
                                    "projection-type-incompatible",
                                ),
                            ),
                            Err(error) => return Err(error),
                        }
                    }
                }
            }
        }
        if status != ReadStatus::Acquired {
            self.result.outcome.acquisition = Coverage::Partial;
        }
        if status == ReadStatus::Unknown {
            self.result.outcome.examination = Coverage::Partial;
        }
        let selector = json!({"body":read.body,"section":read.section,"fragment":read.fragment,"project":read.project});
        self.result.inclusions.push(Inclusion {
            id: format!("inclusion-{}", self.result.inclusions.len() + 1),
            rule: "exact".into(),
            source: source.clone(),
            selector,
            purpose: read.purpose.clone(),
            required: read.required,
            caller_key: Some(read.key.clone()),
            status,
            passage_id: passage_id.clone(),
            projection_id: projection_id.clone(),
            diagnostic_ids: diagnostic_ids.clone(),
        });
        if read.required {
            self.result.requirements.push(Requirement {
                id: format!("requirement-{}", self.result.requirements.len() + 1),
                rule: "exact-acquisition".into(), population: json!({"key":read.key}),
                status: status_satisfaction(status),
                evidence: json!({"key":read.key,"passage_id":passage_id,"projection_id":projection_id}),
                diagnostic_ids: diagnostic_ids.clone(),
            });
        }
        self.result.request_outcomes.push(ExactOutcome {
            key: read.key,
            source,
            body: read.body,
            section: read.section,
            project: read.project,
            purpose: read.purpose,
            required: read.required,
            status,
            passage_id,
            projection_id,
            diagnostic_ids,
        });
        Ok(())
    }

    fn add_diagnostic(
        &mut self,
        read: &ExactRead,
        source: &SourceIdentity,
        failure: LocalFailure,
    ) -> String {
        let id = format!("diagnostic-{}", self.result.diagnostics.len() + 1);
        self.result.diagnostics.push(Diagnostic {
            id: id.clone(),
            code: failure.code,
            message: failure.message,
            retryable: failure.retryable,
            affected: vec![read.key.clone(), source.locator()],
        });
        id
    }

    fn passage(
        &mut self,
        read: &ExactRead,
        source: &SourceIdentity,
        key: &DocumentKey,
        document: &CapturedDocument,
        dependencies: &[String],
        limit: usize,
    ) -> Result<std::result::Result<String, (ReadStatus, LocalFailure)>> {
        let body = document.concept.body.as_str();
        let (range, selector) = if read.body {
            (None, PassageSelector::Body)
        } else {
            let index = SectionIndex::new(body);
            let span = match index.by_reference(read.fragment.as_deref(), read.section.as_deref()) {
                Ok(span) => span,
                Err(error) => return Ok(Err((ReadStatus::Failed, section_failure(error, source)))),
            };
            let range = span.bytes();
            let serialized = writer::write_concept(&document.concept)?;
            let lead_lines = serialized[..serialized.len() - body.len()].lines().count();
            let selector = PassageSelector::Section {
                titles: span.titles().to_vec(),
                byte_start: range.start,
                byte_end: range.end,
                line_start: lead_lines + span.start_line(),
                line_end: lead_lines + span.end_line(),
            };
            (Some((range.start, range.end)), selector)
        };
        let cache_key = (key.clone(), range);
        if let Some(id) = self.passages.get(&cache_key) {
            return Ok(Ok(id.clone()));
        }
        let text = range.map_or(body, |(start, end)| &body[start..end]);
        if text.len() > limit.saturating_sub(self.passage_bytes) {
            return Ok(Err((
                ReadStatus::Unknown,
                LocalFailure::limit("passage_bytes"),
            )));
        }
        let id = format!("passage-{}", self.result.passages.len() + 1);
        let passage = Passage::new(
            id.clone(),
            source.clone(),
            selector,
            text.into(),
            dependencies.to_vec(),
        );
        if !self.admit_encoded(&passage, 0)? {
            return Ok(Err((
                ReadStatus::Unknown,
                LocalFailure::limit("encoded_result_bytes"),
            )));
        }
        self.passage_bytes += text.len();
        self.result.passages.push(passage);
        self.passages.insert(cache_key, id.clone());
        Ok(Ok(id))
    }

    fn projection(
        &mut self,
        read: &ExactRead,
        source: &SourceIdentity,
        key: &DocumentKey,
        document: &CapturedDocument,
        dependencies: &[String],
    ) -> Result<std::result::Result<(String, Vec<String>), LocalFailure>> {
        let cache_key = (key.clone(), read.project.clone());
        if let Some(cached) = self.projections.get(&cache_key) {
            return Ok(Ok(cached.clone()));
        }
        let mut cells = if read.context_projection {
            use crate::query::context_predicate::{DocumentFields, projection};
            projection(
                &read.project,
                &DocumentFields {
                    concept: &document.concept,
                    bundle: source.bundle().unwrap_or_default(),
                    version: &document.version,
                },
            )?
        } else {
            metadata::compiler_projection_cells(&document.concept, &read.project, |field| {
                metadata::computed_projection_value(
                    &document.concept,
                    source.bundle(),
                    &document.version,
                    field,
                )
                .map(Some)
            })?
        };
        // Four containers wrap each cell in a result: the top-level object, the
        // projections array, the projection record, and its cells array.
        let cell_depth = DecodeLimits::default().max_depth() - 4;
        if cells.iter().any(|cell| !fits_json_depth(cell, cell_depth)) {
            return Ok(Err(LocalFailure::limit("encoded_result_depth")));
        }
        let mut unknown_fields = Vec::new();
        for (field, cell) in read.project.iter().zip(&mut cells) {
            if field.starts_with('$') && cell["present"] == false {
                let next = self.result.diagnostics.len() + unknown_fields.len() + 1;
                *cell = json!({"field":field,"present":false,"availability":"unknown","diagnostic_id":format!("diagnostic-{next}")});
                unknown_fields.push(field);
            }
        }
        let id = format!("projection-{}", self.result.projections.len() + 1);
        let projection = Projection::new(
            id.clone(),
            source.clone(),
            read.project.clone(),
            cells,
            dependencies.to_vec(),
        );
        if !self.admit_encoded(&projection, 64)? {
            return Ok(Err(LocalFailure::limit("encoded_result_bytes")));
        }
        let diagnostics = unknown_fields
            .into_iter()
            .map(|field| {
                self.add_diagnostic(
                    read,
                    source,
                    LocalFailure::new(
                        "projection-unavailable",
                        format!("computed field {field} cannot be established"),
                    ),
                )
            })
            .collect::<Vec<_>>();
        self.result.projections.push(projection);
        self.projections
            .insert(cache_key, (id.clone(), diagnostics.clone()));
        Ok(Ok((id, diagnostics)))
    }

    fn finish(mut self, session: &ReadSession) -> Result<QueryResult> {
        if session.cancellation().is_cancelled() {
            self.result.outcome.execution = Execution::Cancelled;
            self.result.outcome.examination = Coverage::Partial;
        }
        let mut satisfaction = Satisfaction::NotApplicable;
        for requirement in &self.result.requirements {
            match (satisfaction, requirement.status) {
                (_, Satisfaction::Failed) => satisfaction = Satisfaction::Failed,
                (Satisfaction::NotApplicable | Satisfaction::Passed, Satisfaction::Unknown) => {
                    satisfaction = Satisfaction::Unknown;
                }
                (Satisfaction::NotApplicable, Satisfaction::Passed) => {
                    satisfaction = Satisfaction::Passed;
                }
                _ => {}
            }
        }
        self.result.outcome.satisfaction = satisfaction;
        Ok(self.result)
    }
}

fn fits_json_depth(value: &Value, remaining: usize) -> bool {
    match value {
        Value::Array(items) => remaining
            .checked_sub(1)
            .is_some_and(|next| items.iter().all(|item| fits_json_depth(item, next))),
        Value::Object(items) => remaining
            .checked_sub(1)
            .is_some_and(|next| items.values().all(|item| fits_json_depth(item, next))),
        _ => true,
    }
}

fn section_failure(error: SectionError, source: &SourceIdentity) -> LocalFailure {
    let code = match error {
        SectionError::Missing => "missing-section",
        SectionError::Ambiguous => "ambiguous-section",
        SectionError::InvalidFragment => "invalid-fragment",
        SectionError::UnsupportedSelector => "unsupported-selector",
        SectionError::Conflict => "selector-conflict",
    };
    LocalFailure::new(code, format!("{}: {error}", source.locator()))
}

fn status_satisfaction(status: ReadStatus) -> Satisfaction {
    match status {
        ReadStatus::Acquired => Satisfaction::Passed,
        ReadStatus::Failed => Satisfaction::Failed,
        ReadStatus::Unknown => Satisfaction::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::snapshot_context::{
        LocalObjects, SnapshotMaterializer, SnapshotSelection, SnapshotTree,
    };
    use crate::mutate::transaction::writer_lock;
    use crate::ports::clock::FixedClock;
    use crate::query::engine::{
        CancellationToken, EvaluationLimits, ExaminationScope, QueryRequest, SelectionInput,
        SessionOptions,
    };
    use std::fs;

    const TIME: &str = "2026-11-30T12:00:00Z";
    const CONCEPT: &str = "---\r\ntype: Procedure\r\ntitle: Ops\r\nreadings: []\r\nstatus_note: null\r\n---\r\n# Operations\r\nBefore children.\r\n## Récovery\r\nRead α.\r\n## Other\r\nOther.\r\n";

    fn standalone() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("ops.md"), CONCEPT).unwrap();
        root
    }

    fn row(key: &str, id: &str) -> ExactRead {
        ExactRead::new(key.into(), id).unwrap().with_body()
    }

    fn options(root: &Path) -> SessionOptions {
        SessionOptions::new(SelectionInput::new(root.to_path_buf()).with_path(".".into()))
    }

    fn open(options: SessionOptions) -> ReadSession {
        ReadSession::open_with(options, &FixedClock(TIME.into()), &LocalObjects).unwrap()
    }

    fn bundled_fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let checked_in = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../knowledge/.okf-bundle/examples/context-compiler");
        for path in walk::walk_files(&checked_in).unwrap() {
            let destination = root.path().join(&path);
            fs::create_dir_all(destination.parent().unwrap()).unwrap();
            fs::copy(checked_in.join(path), destination).unwrap();
        }
        root
    }

    fn scoped(root: &Path) -> SessionOptions {
        let selection = SelectionInput::new(root.to_owned()).with_bundle_id("garden.tasks".into());
        SessionOptions::new(selection)
            .with_scope(ExaminationScope::Explicit(vec!["garden.procedures".into()]))
            .with_commands(
                vec!["read", "show", "query", "links", "backlinks"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            )
    }

    #[test]
    fn four_bundle_fixture_preserves_keys_and_shares_one_section() {
        let root = bundled_fixture();
        let request_text = fs::read_to_string(root.path().join("exact-reads.yaml")).unwrap();
        let request = QueryRequest::parse_exact(&request_text).unwrap();
        let result = open(scoped(root.path())).evaluate(request).unwrap();
        assert_eq!(result.evaluated_at(), TIME);
        assert_eq!(result.passages().len(), 1);
        assert_eq!(result.outcome().satisfaction(), Satisfaction::Failed);
        assert_eq!(result.outcome().examination(), Coverage::Complete);
        assert_eq!(result.outcome().acquisition(), Coverage::Partial);
        let [a, b, absent] = result.request_outcomes() else {
            panic!("expected three outcomes")
        };
        assert_ne!(a.key, b.key);
        assert_ne!(a.purpose, b.purpose);
        assert_eq!(a.status, ReadStatus::Acquired);
        assert_eq!(b.status, ReadStatus::Acquired);
        assert_eq!(a.passage_id, b.passage_id);
        assert_eq!(absent.status, ReadStatus::Failed);
        assert!(absent.passage_id.is_none());
        assert_eq!(result.diagnostics()[0].code, "missing-section");
        assert_eq!(
            decode_result(&encode_result(&result).unwrap(), DecodeLimits::default()).unwrap(),
            result
        );

        let optional = request_text.replace("required: true", "required: false");
        let result = open(scoped(root.path()))
            .evaluate(QueryRequest::parse_exact(&optional).unwrap())
            .unwrap();
        assert_eq!(result.outcome().satisfaction(), Satisfaction::Passed);
        assert_eq!(result.outcome().acquisition(), Coverage::Partial);
        assert_eq!(result.requirements.len(), 2);
    }

    #[test]
    fn exact_selector_bytes_and_projection_share_the_captured_observation() {
        let root = standalone();
        fs::write(root.path().join("unrelated.md"), [0xff]).unwrap();
        let fields: Vec<_> = ["status_note", "absent", "readings[]", "$version"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let mut session = open(options(root.path()));
        let reads = vec![
            ExactRead::new("section".into(), "/ops")
                .unwrap()
                .with_section(vec!["Operations".into(), "Récovery".into()])
                .unwrap()
                .with_project(fields.clone())
                .unwrap(),
            ExactRead::new("metadata".into(), "/ops")
                .unwrap()
                .with_project(fields)
                .unwrap(),
            ExactRead::new("parent".into(), "/ops")
                .unwrap()
                .with_section(vec!["Operations".into()])
                .unwrap(),
            row("body", "/ops"),
            ExactRead::new("mixed".into(), "/ops")
                .unwrap()
                .with_section(vec!["Operations".into(), "Missing".into()])
                .unwrap()
                .with_project(vec!["status_note".into()])
                .unwrap(),
        ];
        let result = evaluate_reads(&mut session, reads).unwrap().seal().unwrap();
        let [section, metadata, parent, body, mixed] = result.request_outcomes() else {
            panic!("expected five outcome rows")
        };
        assert_eq!(section.projection_id, metadata.projection_id);
        assert!(metadata.passage_id.is_none());
        assert_ne!(parent.passage_id, body.passage_id);
        assert_eq!(mixed.status, ReadStatus::Failed);
        assert!(mixed.projection_id.is_some());
        let [section_payload, parent_payload, body_payload] = result.passages() else {
            panic!("expected three passages")
        };
        assert_eq!(section_payload.text, "## Récovery\r\nRead α.\r\n");
        assert_eq!(section_payload.bytes, section_payload.text.len());
        assert_eq!(
            section_payload.payload_sha256,
            sha256_hex(section_payload.text.as_bytes())
        );
        assert!(
            parent_payload
                .text
                .contains("Before children.\r\n## Récovery")
        );
        assert_eq!(parent_payload.text, body_payload.text);
        let source = result
            .sources()
            .iter()
            .find(|dep| dep.kind == DependencyKind::Document)
            .unwrap();
        assert_eq!(
            source.raw_sha256.as_deref(),
            Some(sha256_hex(CONCEPT.as_bytes()).as_str())
        );
        assert_eq!(source.raw_sha256, source.checked_sha256);
        assert_eq!(
            source.observation_method,
            ObservationMethod::WorkingTreeRechecked
        );
        assert_eq!(session.used_source_bytes, CONCEPT.len() * 2);
        assert_eq!(session.examined_documents, 1);
        assert_eq!(
            section_payload.source_dependency_ids,
            vec![source.id.clone()]
        );
        let projection = &result.projections()[0];
        assert_eq!(projection.source_dependency_ids, vec![source.id.clone()]);
        assert_eq!(projection.cells[0]["occurrences"][0]["value"], Value::Null);
        assert_eq!(projection.cells[0]["present"], true);
        assert_eq!(projection.cells[1]["present"], false);
        assert_eq!(projection.cells[2]["empty_lists"], 1);
        assert_eq!(projection.cells[3]["value"], "working-tree");
    }

    #[test]
    fn completed_checks_invalidate_edits_and_newly_present_targets_only() {
        let root = standalone();
        fs::write(root.path().join("independent.md"), "# Untouched\n").unwrap();
        let mut session = open(options(root.path()));
        let result = evaluate_with_completion(
            &mut session,
            vec![
                row("edited", "/ops"),
                row("appeared", "/new"),
                row("unaffected", "/independent"),
            ],
            |_| {},
            || {
                fs::write(
                    root.path().join("ops.md"),
                    CONCEPT.replace("Read α.", "Read different."),
                )
                .unwrap();
                fs::write(root.path().join("new.md"), "# Newly present\n").unwrap();
            },
        )
        .unwrap()
        .seal()
        .unwrap();
        let [a, b, c] = result.request_outcomes() else {
            panic!("expected three outcome rows")
        };
        assert_eq!(a.status, ReadStatus::Unknown);
        assert_eq!(b.status, ReadStatus::Unknown);
        assert_eq!(c.status, ReadStatus::Acquired);
        assert_eq!(result.passages()[0].text, "# Untouched\n");
        assert_eq!(result.outcome().satisfaction(), Satisfaction::Unknown);
        assert!(
            result
                .diagnostics()
                .iter()
                .all(|record| record.code == "source-changed")
        );
        let a = result
            .sources()
            .iter()
            .find(|dep| dep.locator == "/ops")
            .unwrap();
        assert_eq!(
            a.raw_sha256.as_deref(),
            Some(sha256_hex(CONCEPT.as_bytes()).as_str())
        );
        assert_ne!(a.raw_sha256, a.checked_sha256);
        assert_eq!(a.check, ObservationCheck::Changed);
        let b = result
            .sources()
            .iter()
            .find(|dep| dep.locator == "/new")
            .unwrap();
        assert_eq!(b.state, ObservationState::Absent);
        assert_eq!(b.check, ObservationCheck::Changed);
        assert!(b.checked_sha256.is_some());
    }

    #[test]
    fn changing_primary_interpretation_has_no_usable_result() {
        let root = standalone();
        let mut session = open(options(root.path()));
        let error = evaluate_with_completion(
            &mut session,
            vec![row("ops", "/ops")],
            |_| {},
            || {
                fs::write(
                    root.path().join(manifest::FILENAME),
                    "manifest_version: 1\n",
                )
                .unwrap();
            },
        )
        .unwrap_err();
        assert!(
            matches!(error, OkfError::Environment(message) if message.contains("source-changed"))
        );
    }

    #[test]
    fn unread_and_late_cancelled_rows_keep_their_actual_coverage() {
        let root = standalone();
        let token = CancellationToken::new();
        let mut session = open(options(root.path()).with_cancellation(token.clone()));
        let result = evaluate_with_completion(
            &mut session,
            vec![row("done", "/ops"), row("unread", "/new")],
            |i| {
                if i == 1 {
                    token.cancel();
                }
            },
            || {},
        )
        .unwrap()
        .seal()
        .unwrap();
        assert_eq!(result.outcome.execution, Execution::Cancelled);
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Acquired);
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Unknown);
        assert_eq!(result.diagnostics[0].code, "cancelled");
        assert!(result.sources.iter().all(|src| src.locator != "/new"));
        assert_eq!(result.outcome.acquisition, Coverage::Partial);

        let token = CancellationToken::new();
        let mut session = open(options(root.path()).with_cancellation(token.clone()));
        let result = evaluate_with_completion(
            &mut session,
            vec![row("done", "/ops")],
            |_| {},
            || token.cancel(),
        )
        .unwrap()
        .seal()
        .unwrap();
        assert_eq!(result.outcome.execution, Execution::Cancelled);
        assert_eq!(result.outcome.examination, Coverage::Partial);
        assert_eq!(result.outcome.acquisition, Coverage::Complete);
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Acquired);
    }

    #[test]
    fn source_and_passage_limits_preserve_complete_independent_work() {
        let root = standalone();
        let result = open(
            options(root.path())
                .with_limits(EvaluationLimits::default().with_source_bytes(CONCEPT.len())),
        )
        .evaluate(QueryRequest::exact(vec![row("unchecked", "/ops")]))
        .unwrap();
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Unknown);
        assert!(result.passages.is_empty());
        assert_eq!(
            result
                .sources
                .iter()
                .find(|dep| dep.locator == "/ops")
                .unwrap()
                .check,
            ObservationCheck::NotPerformed
        );
        assert_eq!(result.diagnostics[0].code, "resource-limit");

        let result =
            open(options(root.path()).with_limits(EvaluationLimits::default().with_documents(1)))
                .evaluate(QueryRequest::exact(vec![
                    row("done", "/ops"),
                    row("stop", "/missing"),
                    row("not-attempted", "/later"),
                ]))
                .unwrap();
        assert_eq!(
            result
                .request_outcomes
                .iter()
                .map(|r| r.status)
                .collect::<Vec<_>>(),
            [
                ReadStatus::Acquired,
                ReadStatus::Unknown,
                ReadStatus::Unknown
            ]
        );
        assert!(result.sources.iter().all(|src| src.locator != "/later"));
        assert_eq!(
            result
                .diagnostics
                .iter()
                .map(|d| d.code.as_str())
                .collect::<Vec<_>>(),
            ["resource-limit", "resource-limit"]
        );

        let section = |key| {
            ExactRead::new(key, "/ops")
                .unwrap()
                .with_section(vec!["Operations".into(), "Récovery".into()])
                .unwrap()
        };
        let bytes = "## Récovery\r\nRead α.\r\n".len();
        let result = open(
            options(root.path()).with_limits(EvaluationLimits::default().with_passage_bytes(bytes)),
        )
        .evaluate(QueryRequest::exact(vec![
            section("one".into()),
            section("two".into()),
            row("over-limit", "/ops"),
        ]))
        .unwrap();
        assert_eq!(result.passages.len(), 1);
        assert_eq!(result.passages[0].bytes, bytes);
        assert_eq!(result.request_outcomes[2].status, ReadStatus::Unknown);
        assert_eq!(result.diagnostics[0].code, "resource-limit");
    }

    #[test]
    fn busy_secondary_is_local_and_retryable() {
        let root = bundled_fixture();
        let procedures = root.path().join("procedures");
        let lock = writer_lock(&procedures).unwrap();
        let paths = vec![
            row("primary", "/replace-meter"),
            row("busy", "/operations")
                .with_bundle("garden.procedures".into())
                .unwrap(),
        ];
        let result = open(scoped(root.path()))
            .evaluate(QueryRequest::exact(paths))
            .unwrap();
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Acquired);
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Unknown);
        assert_eq!(result.diagnostics[0].code, "lock-busy");
        assert!(result.diagnostics[0].retryable);
        drop(lock);
        let lock = writer_lock(&root.path().join("tasks")).unwrap();
        let error = ReadSession::open(scoped(root.path())).unwrap_err();
        assert_eq!(error.reason(), Some(FailureReason::LockBusy));
        drop(lock);
    }

    #[test]
    fn sessions_interleave_with_distinct_roots_and_immutable_revisions() {
        let current = standalone();
        let old = standalone();
        fs::write(old.path().join("ops.md"), "# Historical\n").unwrap();
        struct ImmutableTree(SnapshotTree);
        impl SnapshotMaterializer for ImmutableTree {
            fn materialize(&self, _: &Path, _: &str) -> Result<SnapshotTree> {
                Ok(self.0.clone())
            }
        }
        let materializer = ImmutableTree(SnapshotTree {
            original_repository: current.path().canonicalize().unwrap(),
            root: old.path().to_owned(),
            commit: "a".repeat(40),
            repository_identity: "test-repo".into(),
        });
        let now = open(options(current.path()));
        let mut historical = ReadSession::open_with(
            options(current.path()).with_primary_revision("past".into()),
            &FixedClock(TIME.into()),
            &materializer,
        )
        .unwrap();
        let old_result = evaluate_reads(&mut historical, vec![row("ops", "/ops")])
            .unwrap()
            .seal()
            .unwrap();
        let current_result = now
            .evaluate(QueryRequest::exact(vec![row("ops", "/ops")]))
            .unwrap();
        assert_eq!(old_result.passages[0].text, "# Historical\n");
        assert_ne!(old_result.passages[0].text, current_result.passages[0].text);
        let obs = old_result
            .sources
            .iter()
            .find(|d| d.locator == "/ops")
            .unwrap();
        assert_eq!(obs.observation_method, ObservationMethod::ImmutableRevision);
        assert_eq!(obs.check, ObservationCheck::Unchanged);
        assert_eq!(historical.used_source_bytes, "# Historical\n".len());
        assert!(!old.path().join(".okf-transaction.lock").exists());
    }

    #[test]
    fn request_validation_and_synthetic_identity_cover_independent_operands() {
        for raw in [
            "{request_version: 1, reads: []}",
            "{request_version: 2, reads: [{key: k, id: x, body: true}]}",
            "{request_version: 1, reads: [{key: k, id: x, body: true}, {key: k, id: x, body: true}]}",
            "{request_version: 1, reads: [{key: k, id: x, body: false, project: [type]}]}",
            "{request_version: 1, reads: [{key: k, id: x, body: null, project: [type]}]}",
            "{request_version: 1, reads: [{key: k, id: x, section: [''], project: [type]}]}",
            "{request_version: 1, reads: [{key: k, id: x, body: true, section: [X]}]}",
            "{request_version: 1, reads: [{key: k, id: x, project: ['*']}]}",
            "{request_version: 1, reads: [{key: k, id: 'x#y', body: true}]}",
            "{request_version: 1, reads: [{key: k, id: x, body: true, typo: true}]}",
        ] {
            assert!(
                matches!(QueryRequest::parse_exact(raw), Err(OkfError::Usage(_))),
                "{raw}"
            );
        }
        let root = standalone();
        let evaluate = |rows| {
            open(options(root.path()))
                .evaluate(QueryRequest::exact(rows))
                .unwrap()
        };
        let prior = evaluate(vec![row("first", "/ops"), row("next", "/ops")]);
        let definition = prior.query.evaluation_definition_sha256.clone();
        for changed in [
            vec![row("renamed", "/ops"), row("next", "/ops")],
            vec![row("next", "/ops"), row("first", "/ops")],
            vec![
                row("first", "/ops").with_purpose("another purpose".into()),
                row("next", "/ops"),
            ],
            vec![
                row("first", "/ops").with_required(false),
                row("next", "/ops"),
            ],
        ] {
            let changed = evaluate(changed);
            assert_ne!(changed.query.evaluation_definition_sha256, definition);
            assert_eq!(changed.passages, prior.passages);
            assert_eq!(
                compare_baseline(prior.baseline(), changed.baseline()).status(),
                ComparisonStatus::Changed
            );
        }
    }

    #[test]
    fn named_combined_selection_keeps_known_content_with_unknown_computed_metadata() {
        use crate::query::engine::{QueryInputs, QueryStart};
        let root = standalone();
        let definition = crate::query::definition::QueryDefinition::parse(
            "query_version: 2
from: concept
select:
  - id: note
    from: $start
    body: true
    project: [$latest_verified_at]
    required: true
",
        )
        .unwrap();
        let result = open(options(root.path()))
            .evaluate(QueryRequest::inline(
                definition,
                QueryStart::parse_concept("/ops").unwrap(),
                QueryInputs::new(),
            ))
            .unwrap();
        let inclusion = &result.inclusions[0];
        assert_eq!(inclusion.status, ReadStatus::Unknown);
        assert!(inclusion.passage_id.is_some());
        assert!(inclusion.projection_id.is_some());
        assert_eq!(result.outcome.satisfaction, Satisfaction::Unknown);
        assert_eq!(result.projections[0].cells[0]["availability"], "unknown");
        assert!(inclusion.diagnostic_ids.iter().any(|id| {
            result.projections[0].cells[0]["diagnostic_id"] == id.as_str()
                && result
                    .diagnostics
                    .iter()
                    .any(|d| &d.id == id && d.code == "projection-unavailable")
        }));
        assert_eq!(
            decode_result(&encode_result(&result).unwrap(), DecodeLimits::default()).unwrap(),
            result
        );
    }

    #[test]
    fn unrepresentable_compiler_projections_keep_independent_evidence() {
        use crate::query::engine::{QueryInputs, QueryStart};

        let root = standalone();
        fs::write(
            root.path().join("note.md"),
            "---
type: Note
measure: .nan
nested: [{measure: 1.5}, {measure: -.inf}]
map: {true: first, 'true': second}
invalid_key: {? [normal, sequence] : value}
tagged: !example content
null_value: null
---
Readable passage.
",
        )
        .unwrap();
        let invalid = [
            ("measure", "measure", "non-finite YAML number"),
            ("nested[]", "nested[1]", "non-finite YAML number"),
            ("map", "map", "YAML mapping key is not a string"),
            (
                "invalid_key",
                "invalid_key",
                "YAML mapping key is not a string",
            ),
            ("tagged", "tagged", "YAML tag has no JSON representation"),
        ];
        let reads = invalid
            .iter()
            .map(|(field, _, _)| {
                row(field, "/note")
                    .with_project(vec![(*field).into()])
                    .unwrap()
            })
            .chain([row("valid", "/note")
                .with_project(vec!["null_value".into(), "map[\"true\"]".into()])
                .unwrap()])
            .collect();
        let exact = open(options(root.path()))
            .evaluate(QueryRequest::exact(reads))
            .unwrap();
        for (read, (field, occurrence, reason)) in exact.request_outcomes.iter().zip(invalid) {
            assert_eq!(read.status(), ReadStatus::Failed);
            assert!(read.passage_id().is_some());
            assert!(read.projection_id().is_none());
            let diagnostic = exact
                .diagnostics
                .iter()
                .find(|diagnostic| read.diagnostic_ids().contains(&diagnostic.id))
                .unwrap();
            assert_eq!(diagnostic.code(), "projection-type-incompatible");
            assert!(diagnostic.affected().iter().any(|item| item == field));
            assert!(diagnostic.message().contains(&format!("at {occurrence}")));
            assert!(diagnostic.message().contains(reason));
        }
        assert_eq!(
            exact.request_outcomes[invalid.len()].status(),
            ReadStatus::Acquired
        );
        assert_eq!(exact.projections[0].cells[0]["present"], true);
        assert_eq!(
            exact.projections[0].cells[0]["occurrences"][0]["value"],
            Value::Null
        );
        assert_eq!(
            exact.projections[0].cells[1]["occurrences"][0]["value"],
            "second"
        );

        let definition = crate::query::definition::QueryDefinition::parse(
            "query_version: 2
from: concept
select:
  - id: invalid
    from: $start
    body: true
    project: [map]
    required: true
  - id: valid
    from: $start
    project: [null_value]
    required: true
",
        )
        .unwrap();
        let named = open(options(root.path()))
            .evaluate(QueryRequest::inline(
                definition,
                QueryStart::parse_concept("/note").unwrap(),
                QueryInputs::new(),
            ))
            .unwrap();
        let invalid_inclusion = &named.inclusions[0];
        assert_eq!(invalid_inclusion.status, ReadStatus::Failed);
        assert!(invalid_inclusion.passage_id.is_some());
        assert!(invalid_inclusion.projection_id.is_none());
        assert_eq!(named.inclusions[1].status, ReadStatus::Acquired);
        assert!(named.inclusions[1].projection_id.is_some());
        assert!(named.diagnostics.iter().any(|diagnostic| {
            invalid_inclusion.diagnostic_ids.contains(&diagnostic.id)
                && diagnostic.code() == "projection-type-incompatible"
                && diagnostic.message().contains("map")
        }));
    }

    #[test]
    fn unrelated_saved_definition_changes_only_the_raw_manifest_observation() {
        let root = bundled_fixture();
        let file = root.path().join("tasks").join(manifest::FILENAME);
        let before = fs::read_to_string(&file).unwrap();
        let reads = || QueryRequest::exact(vec![row("task", "/replace-meter")]);
        let initial = open(scoped(root.path())).evaluate(reads()).unwrap();
        fs::write(
            &file,
            before.replace(
                "kind:\n          - contributes-to",
                "kind:\n          - addresses",
            ),
        )
        .unwrap();
        let result = open(scoped(root.path()))
            .evaluate(reads().with_expected(initial.baseline().clone()))
            .unwrap();
        assert_eq!(
            result.baseline_comparison().unwrap().status(),
            ComparisonStatus::Matched
        );
        let effective = |result: &QueryResult| {
            result
                .sources
                .iter()
                .find(|dep| dep.locator == "garden.tasks/okf-bundle.yaml")
                .cloned()
                .unwrap()
        };
        let prior = effective(&initial);
        let now = effective(&result);
        assert_ne!(prior.raw_sha256, now.raw_sha256);
        assert_eq!(prior.semantic_sha256, now.semantic_sha256);
    }

    #[test]
    fn unavailable_explicit_secondary_revision_never_reads_current_bytes() {
        let root = bundled_fixture();
        struct MissingRevision;
        impl SnapshotMaterializer for MissingRevision {
            fn materialize(&self, _: &Path, _: &str) -> Result<SnapshotTree> {
                Err(OkfError::Environment(
                    "commit is not available locally".into(),
                ))
            }
        }
        let sources =
            SnapshotSelection::parse(None, &[format!("garden.procedures={}", "a".repeat(40))])
                .unwrap();
        let options = scoped(root.path()).with_sources(sources);
        let session =
            ReadSession::open_with(options, &FixedClock(TIME.into()), &MissingRevision).unwrap();
        assert!(
            session
                .bundle_for(Some("garden.procedures"))
                .unwrap()
                .root()
                .is_none()
        );
        let result = session
            .evaluate(QueryRequest::exact(vec![
                row("current-primary", "/replace-meter"),
                row("historical-secondary", "/operations")
                    .with_bundle("garden.procedures".into())
                    .unwrap(),
            ]))
            .unwrap();
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Acquired);
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Unknown);
        assert_eq!(result.passages.len(), 1);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|dep| dep.message.contains("commit is not available locally"))
        );
    }

    #[test]
    fn encoded_result_overflow_keeps_keyed_gaps_and_smaller_payloads() {
        let root = standalone();
        fs::write(
            root.path().join("large.md"),
            "Escaped body line\n".repeat(8_000),
        )
        .unwrap();
        let max = 14_000;
        let result = open(
            options(root.path())
                .with_limits(EvaluationLimits::default().with_encoded_result_bytes(max)),
        )
        .evaluate(QueryRequest::exact(vec![
            row("exceeds", "/large"),
            row("fits", "/ops"),
        ]))
        .unwrap();
        assert!(encode_result(&result).unwrap().len() <= max);
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Unknown);
        assert!(result.request_outcomes[0].passage_id.is_none());
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Acquired);
        assert!(result.request_outcomes[1].passage_id.is_some());
        assert_eq!(result.diagnostics[0].code, "resource-limit");
        let error = open(
            options(root.path())
                .with_limits(EvaluationLimits::default().with_encoded_result_bytes(64)),
        )
        .evaluate(QueryRequest::exact(vec![row("no-room", "/ops")]))
        .unwrap_err();
        assert_eq!(error.reason(), Some(FailureReason::ResourceLimit));
    }

    #[test]
    fn escaped_projection_over_default_artifact_limit_keeps_required_passage() {
        let wire_limit = DecodeLimits::default().max_bytes();
        // One projection exceeds the artifact ceiling by itself. The other fits as a
        // payload but requires a retry once the surrounding evidence is counted.
        for field_bytes in [17 * 1024 * 1024, wire_limit / 2 - 512] {
            let root = standalone();
            let oversized = "\\".repeat(field_bytes);
            fs::write(
                root.path().join("long.md"),
                format!("---\ntype: Note\npayload: |-\n  {oversized}\n---\nLarge metadata.\n"),
            )
            .unwrap();
            drop(oversized);

            let result = open(options(root.path()))
                .evaluate(QueryRequest::exact(vec![
                    ExactRead::new("optional".into(), "/long")
                        .unwrap()
                        .with_project(vec!["payload".into()])
                        .unwrap()
                        .with_required(false),
                    row("required", "/ops"),
                ]))
                .unwrap();
            assert_eq!(result.outcome().satisfaction(), Satisfaction::Passed);
            assert_eq!(result.outcome().acquisition(), Coverage::Partial);
            assert_eq!(result.request_outcomes()[0].status(), ReadStatus::Unknown);
            assert!(result.request_outcomes()[0].projection_id().is_none());
            assert_eq!(result.request_outcomes()[1].status(), ReadStatus::Acquired);
            assert!(result.request_outcomes()[1].passage_id().is_some());
            assert!(result.diagnostics().iter().any(|diagnostic| {
                diagnostic.code() == "resource-limit"
                    && diagnostic.message().contains("encoded_result_bytes")
            }));
            let bytes = encode_result(&result).unwrap();
            assert_eq!(encoded_size(&result).unwrap(), bytes.len());
            assert_eq!(
                decode_result(&bytes, DecodeLimits::default()).unwrap(),
                result
            );
        }
    }

    #[test]
    fn selection_receipts_check_selector_and_revision_compatibility() {
        use crate::bundle::selection::SelectionReceipt;
        let root = standalone();
        let peer = standalone();
        let receipt = SelectionReceipt::issue(Some(root.path().to_str().unwrap()), None).unwrap();
        let selection = SelectionInput::new(root.path().to_owned()).with_selection_receipt(receipt);
        let conflict = selection
            .clone()
            .with_path(peer.path().to_string_lossy().into_owned());
        assert!(
            ReadSession::open(SessionOptions::new(conflict))
                .unwrap_err()
                .to_string()
                .contains("conflicts")
        );
        let historical =
            SessionOptions::new(selection.clone()).with_primary_revision("HEAD".into());
        assert!(
            ReadSession::open(historical)
                .unwrap_err()
                .to_string()
                .contains("historical")
        );
        assert!(ReadSession::open(SessionOptions::new(selection.with_path(".".into()))).is_ok());
    }

    #[test]
    fn explicit_context_receipts_must_cover_read_and_show() {
        use crate::bundle::context_receipt::ContextReceipt;
        use crate::query::engine::CheckedReceipts;
        let root = standalone();
        fs::write(
            root.path().join(manifest::FILENAME),
            "manifest_version: 1
guidance:
  instructions: These instructions are separate.
",
        )
        .unwrap();
        let commands = ["read".to_owned(), "show".to_owned()];
        let issue = open(options(root.path()).with_commands(commands.to_vec()));
        let issue_receipt = |operations| {
            let bundle = manifest::context_with(
                issue.context(),
                issue.bundles()[0].root().unwrap(),
                manifest::ContextRequest {
                    operations,
                    ..Default::default()
                },
                &commands,
                None,
            )
            .unwrap();
            ContextReceipt::parse(&ContextReceipt::issue(&bundle).unwrap()).unwrap()
        };
        let valid = issue_receipt(commands.to_vec());
        let historical = options(root.path())
            .with_receipts(
                CheckedReceipts::new().with_context_receipt(issue_receipt(commands.to_vec())),
            )
            .with_primary_revision("HEAD".into());
        assert_eq!(
            ReadSession::open(historical).unwrap_err().reason(),
            Some(FailureReason::ContextInvalid)
        );
        let show_only = issue_receipt(vec!["show".into()]);
        drop(issue);
        let request = || QueryRequest::exact(vec![row("ops", "/ops")]);
        let session_with = |receipt| {
            open(
                options(root.path())
                    .with_commands(commands.to_vec())
                    .with_receipts(CheckedReceipts::new().with_context_receipt(receipt)),
            )
        };
        assert_eq!(
            session_with(valid)
                .evaluate(request())
                .unwrap()
                .outcome
                .satisfaction,
            Satisfaction::Passed
        );
        let error = session_with(show_only).evaluate(request()).unwrap_err();
        assert_eq!(error.reason(), Some(FailureReason::ContextInvalid));
        assert!(
            error
                .to_string()
                .contains(r#"operation "read" was not covered"#)
        );
    }

    #[test]
    fn secondary_root_retarget_invalidates_only_its_reads() {
        let root = bundled_fixture();
        let catalog = root.path().join("okf-catalog.yaml");
        let prior = fs::read_to_string(&catalog).unwrap();
        let original = root.path().join("procedures");
        let alternate = root.path().join("alternative");
        for path in walk::walk_files(&original).unwrap() {
            let target = alternate.join(&path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(original.join(path), target).unwrap();
        }
        let mut session = open(scoped(root.path()));
        let result = evaluate_with_completion(
            &mut session,
            vec![
                row("stable", "/replace-meter"),
                row("retargeted", "/operations")
                    .with_bundle("garden.procedures".into())
                    .unwrap(),
            ],
            |_| {},
            || {
                fs::write(
                    &catalog,
                    prior.replace("path: procedures", "path: alternative"),
                )
                .unwrap();
            },
        )
        .unwrap()
        .seal()
        .unwrap();
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Acquired);
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Unknown);
        assert_eq!(result.passages.len(), 1);
        assert_eq!(result.diagnostics[0].code, "source-changed");
        assert_eq!(result.outcome.satisfaction, Satisfaction::Unknown);
    }

    #[test]
    fn missing_applicable_guidance_fails_direct_core_acquisition() {
        let root = standalone();
        fs::write(
            root.path().join(manifest::FILENAME),
            "manifest_version: 1\nguidance:\n  rules:\n    - id: inspect\n      description: Inspect the source.\n      operations: [show]\n      tier: mandatory\n      instructions_file: missing.md\n",
        ).unwrap();
        let session = open(options(root.path()));
        let error = session
            .evaluate(QueryRequest::exact(vec![row("ops", "/ops")]))
            .unwrap_err();
        assert!(error.to_string().contains("cannot read instruction file"));
        assert!(error.to_string().contains("missing.md"));
    }

    #[test]
    fn competing_workspace_and_bundle_revisions_fail_without_reusing_the_object_cache() {
        use std::cell::Cell;
        let current = bundled_fixture();
        let historical = bundled_fixture();
        struct WorkspaceTree {
            tree: SnapshotTree,
            calls: Cell<usize>,
        }
        impl SnapshotMaterializer for WorkspaceTree {
            fn materialize(&self, _: &Path, _: &str) -> Result<SnapshotTree> {
                self.calls.set(self.calls.get() + 1);
                Ok(self.tree.clone())
            }
        }
        let materializer = WorkspaceTree {
            tree: SnapshotTree {
                original_repository: current.path().canonicalize().unwrap(),
                root: historical.path().canonicalize().unwrap(),
                commit: "a".repeat(40),
                repository_identity: "workspace-repository".into(),
            },
            calls: Cell::new(0),
        };
        let selection = |commit| {
            SnapshotSelection::parse(
                Some("HEAD~1".into()),
                &[format!("garden.procedures={commit}")],
            )
            .unwrap()
        };
        let conflict = scoped(current.path()).with_sources(selection("b".repeat(40)));
        let error =
            ReadSession::open_with(conflict, &FixedClock(TIME.into()), &materializer).unwrap_err();
        assert!(
            matches!(error, OkfError::Usage(text) if text.contains("for one repository must agree"))
        );
        assert_eq!(materializer.calls.get(), 1);

        let coherent = scoped(current.path()).with_sources(selection("a".repeat(40)));
        let session =
            ReadSession::open_with(coherent, &FixedClock(TIME.into()), &materializer).unwrap();
        assert_eq!(materializer.calls.get(), 2);
        let bundle = session.bundle_for(Some("garden.procedures")).unwrap();
        assert_eq!(
            bundle.version(),
            Some(format!("git:{}", "a".repeat(40)).as_str())
        );
        assert!(
            bundle
                .root()
                .unwrap()
                .starts_with(historical.path().canonicalize().unwrap())
        );
    }

    #[test]
    fn completion_rechecks_used_documents_before_missing_targets() {
        let root = standalone();
        fs::rename(root.path().join("ops.md"), root.path().join("z.md")).unwrap();
        let mut session = open(
            options(root.path())
                .with_limits(EvaluationLimits::default().with_source_bytes(CONCEPT.len() * 2)),
        );
        let result = evaluate_with_completion(
            &mut session,
            vec![row("missing", "/a"), row("used", "/z")],
            |_| {},
            || {
                fs::write(root.path().join("a.md"), "# Newly present\n").unwrap();
            },
        )
        .unwrap()
        .seal()
        .unwrap();
        assert_eq!(result.request_outcomes[0].status, ReadStatus::Unknown);
        assert_eq!(result.request_outcomes[1].status, ReadStatus::Acquired);
        assert_eq!(session.used_source_bytes, CONCEPT.len() * 2);
        assert_eq!(result.passages.len(), 1);
    }

    #[test]
    fn deeply_nested_metadata_cannot_make_a_default_result_undecodable() {
        let root = standalone();
        let deep = format!(
            "---\nvalue: {}null{}\n---\n# Body\n",
            "[".repeat(64),
            "]".repeat(64)
        );
        fs::write(root.path().join("deep.md"), deep).unwrap();
        let request = QueryRequest::exact(vec![
            row("deep", "/deep")
                .with_project(vec!["value".into()])
                .unwrap(),
        ]);
        let result = open(options(root.path())).evaluate(request).unwrap();
        let outcome = &result.request_outcomes[0];
        assert_eq!(outcome.status, ReadStatus::Unknown);
        assert!(outcome.passage_id.is_some());
        assert!(outcome.projection_id.is_none());
        assert_eq!(result.diagnostics[0].code, "resource-limit");
        assert_eq!(
            decode_result(&encode_result(&result).unwrap(), DecodeLimits::default()).unwrap(),
            result
        );
    }
}
