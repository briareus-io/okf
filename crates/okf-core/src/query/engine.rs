//! Explicit, one-use sessions for acquisition with owned source evidence.
//!
//! A standalone bundle can supply exact sections before its author adopts a versioned manifest.
//! Open a new session for each evaluation. Keep the returned result to render or compare later.
//!
//! ```
//! use okf_core::query::engine::{ExactRead, QueryRequest, ReadSession, SelectionInput, SessionOptions};
//! use okf_core::query::evidence::{ReadStatus, Satisfaction};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let bundle = tempfile::tempdir()?;
//! std::fs::write(
//!     bundle.path().join("meter.md"),
//!     "---\ntype: Note\n---\n# Meter\n## Calibration\nRecord the reading.\n",
//! )?;
//! let selection = SelectionInput::new(bundle.path().canonicalize()?).with_path(".".into());
//! let session = ReadSession::open(SessionOptions::new(selection))?;
//! let read = ExactRead::new("calibration".into(), "/meter")?
//!     .with_section(vec!["Meter".into(), "Calibration".into()])?;
//! let result = session.evaluate(QueryRequest::exact(vec![read]))?;
//! assert_eq!(result.outcome().satisfaction(), Satisfaction::Passed);
//! assert_eq!(result.request_outcomes()[0].status(), ReadStatus::Acquired);
//! assert_eq!(result.passages()[0].text(), "## Calibration\nRecord the reading.\n");
//! # Ok(())
//! # }
//! ```
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::bundle::{
    catalog, context,
    context_receipt::ContextReceipt,
    manifest::{self, BundleContext, ContextRequest, DisplaySettings},
    remote::{self, CacheLocation},
    selection::SelectionReceipt,
    settings::{self, EffectiveSettings, ObservedSettings},
    snapshot_context::{
        self, CachedMaterializer, LocalObjects, SnapshotEvidence, SnapshotMaterializer,
        SnapshotSelection,
    },
};
use crate::error::{OkfError, Result};
use crate::fingerprint::canonicalize::sha256_hex;
use crate::model::{concept::ConceptId, standard::parse_timestamp};
use crate::mutate::transaction::{ReaderGuard, reader_lock_explicit};
use crate::ontology::schema::Ontology;
use crate::ports::clock::{Clock, SystemClock};

use super::context_eval::{self, ContextQueryRequest};
pub use super::context_eval::{
    ExplainOptions, QueryContract, QueryInputs, QueryPreview, QueryStart,
};
use super::evidence::{QueryBaseline, QueryResult};

mod acquisition;
mod request;

pub(crate) use acquisition::{
    CapturedDocument, DocumentObservation, LocalFailure, evaluate_reads,
    evaluate_reads_with_allowance, fit_encoded_result,
};
pub use request::{ExactRead, QueryRequest};

/// Selection operands captured for a session, without ambient rediscovery.
#[derive(Debug, Clone)]
pub struct SelectionInput {
    cwd: PathBuf,
    path: Option<String>,
    id: Option<String>,
    env_bundle: Option<String>,
    env_catalog: Option<String>,
    env_catalog_overrides: Option<String>,
    settings_overrides: Option<PathBuf>,
    cache_root: Option<PathBuf>,
    receipt: Option<SelectionReceipt>,
    context: Option<context::Context>,
}

impl SelectionInput {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            cwd,
            path: None,
            id: None,
            env_bundle: None,
            env_catalog: None,
            env_catalog_overrides: None,
            settings_overrides: None,
            cache_root: None,
            receipt: None,
            context: None,
        }
    }
    pub fn with_path(mut self, path: String) -> Self {
        self.path = Some(path);
        self
    }
    pub fn with_bundle_id(mut self, id: String) -> Self {
        self.id = Some(id);
        self
    }
    pub fn with_environment(
        mut self,
        bundle: Option<String>,
        catalog: Option<String>,
        catalog_overrides: Option<String>,
        settings_overrides: Option<PathBuf>,
    ) -> Self {
        self.env_bundle = bundle;
        self.env_catalog = catalog;
        self.env_catalog_overrides = catalog_overrides;
        self.settings_overrides = settings_overrides.map(|path| self.cwd.join(path));
        self
    }
    /// Bind the remote cache to a path resolved relative to the captured working directory.
    pub fn with_cache_root(mut self, path: PathBuf) -> Self {
        self.cache_root = Some(path);
        self
    }
    fn cache_location(&self) -> CacheLocation {
        self.cache_root.as_deref().map_or_else(
            || CacheLocation::capture(&self.cwd),
            |path| CacheLocation::from_path(&self.cwd, path),
        )
    }
    pub fn with_selection_receipt(mut self, receipt: SelectionReceipt) -> Self {
        self.receipt = Some(receipt);
        self
    }
    /// Use an already resolved selection and keep it throughout the evaluation.
    pub fn with_context(mut self, context: context::Context) -> Self {
        self.context = Some(context);
        self
    }
    fn workspace_inputs(&self) -> snapshot_context::WorkspaceInputs<'_> {
        snapshot_context::WorkspaceInputs {
            cwd: &self.cwd,
            path: self.path.as_deref(),
            id: self.id.as_deref(),
            env_bundle: self.env_bundle.as_deref(),
            catalog: self.env_catalog.as_deref(),
            overrides: self.env_catalog_overrides.as_deref(),
            resolved: self.context.as_ref(),
        }
    }
    fn resolve(&self, cache: &CacheLocation) -> Result<context::Context> {
        if let Some(receipt) = &self.receipt {
            if self.context.is_some() {
                return Err(OkfError::usage(
                    "selection receipt conflicts with an explicit context",
                ));
            }
            let bound = receipt.check_with_cache(cache)?;
            if self.path.is_some() && self.id.is_some() {
                return Err(OkfError::usage(
                    "bundle path and bundle ID are conflicting selectors",
                ));
            }
            if self
                .id
                .as_ref()
                .is_some_and(|id| bound.primary.id.as_ref() != Some(id))
            {
                return Err(OkfError::usage(
                    "bundle ID conflicts with the selection receipt",
                ));
            }
            if let Some(path) = &self.path
                && self.cwd.join(path).canonicalize()? != bound.primary.root
            {
                return Err(OkfError::usage(
                    "bundle path conflicts with the selection receipt",
                ));
            }
            return Ok(bound);
        }
        if let Some(context) = &self.context {
            return Ok(context.clone());
        }
        context::resolve_selection_context_with_cache(
            self.path.as_deref(),
            self.id.as_deref(),
            self.env_bundle.as_deref(),
            &self.cwd,
            self.env_catalog.as_deref(),
            self.env_catalog_overrides.as_deref(),
            cache,
        )
    }
}

/// The authorized examination boundary. Catalog registration alone leaves scope unchanged.
#[derive(Debug, Clone, Default)]
pub enum ExaminationScope {
    #[default]
    Primary,
    Explicit(Vec<String>),
    Catalog,
}

/// Explicit historical selectors use only locally available Git objects.
pub type SourceSelection = SnapshotSelection;

/// Cooperative cancellation checked at session work boundaries.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Limits apply independently to reads, retained content, and encoded result evidence.
#[derive(Debug, Clone)]
pub struct EvaluationLimits {
    pub(crate) documents: usize,
    pub(crate) edges: usize,
    pub(crate) derivations: usize,
    pub(crate) trace_entries: usize,
    pub(crate) source_bytes: usize,
    pub(crate) passage_bytes: usize,
    pub(crate) encoded_result_bytes: usize,
}
impl Default for EvaluationLimits {
    fn default() -> Self {
        Self {
            documents: 1_000,
            edges: 10_000,
            derivations: 20_000,
            trace_entries: 1_000,
            source_bytes: 64 * 1024 * 1024,
            passage_bytes: 8 * 1024 * 1024,
            encoded_result_bytes: 32 * 1024 * 1024,
        }
    }
}
impl EvaluationLimits {
    pub fn with_documents(mut self, value: usize) -> Self {
        self.documents = value;
        self
    }
    pub fn with_edges(mut self, value: usize) -> Self {
        self.edges = value;
        self
    }
    pub fn with_derivations(mut self, value: usize) -> Self {
        self.derivations = value;
        self
    }
    pub fn with_trace_entries(mut self, value: usize) -> Self {
        self.trace_entries = value;
        self
    }
    pub fn with_source_bytes(mut self, value: usize) -> Self {
        self.source_bytes = value;
        self
    }
    pub fn with_passage_bytes(mut self, value: usize) -> Self {
        self.passage_bytes = value;
        self
    }
    pub fn with_encoded_result_bytes(mut self, value: usize) -> Self {
        self.encoded_result_bytes = value;
        self
    }
    pub fn documents(&self) -> usize {
        self.documents
    }
    pub fn edges(&self) -> usize {
        self.edges
    }
    pub fn derivations(&self) -> usize {
        self.derivations
    }
    pub fn trace_entries(&self) -> usize {
        self.trace_entries
    }
    pub fn source_bytes(&self) -> usize {
        self.source_bytes
    }
    pub fn passage_bytes(&self) -> usize {
        self.passage_bytes
    }
    pub fn encoded_result_bytes(&self) -> usize {
        self.encoded_result_bytes
    }

    fn validate(&self) -> Result<()> {
        if [
            self.documents,
            self.edges,
            self.derivations,
            self.trace_entries,
            self.source_bytes,
            self.passage_bytes,
            self.encoded_result_bytes,
        ]
        .contains(&0)
        {
            return Err(OkfError::usage(
                "evaluation limits must be positive integers",
            ));
        }
        Ok(())
    }
}

/// Preloaded guidance receipts to verify under the session's selected roots.
#[derive(Debug, Clone, Default)]
pub struct CheckedReceipts {
    contexts: Vec<ContextReceipt>,
}
impl CheckedReceipts {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_context_receipt(mut self, receipt: ContextReceipt) -> Self {
        self.contexts.push(receipt);
        self
    }
    pub fn is_empty(&self) -> bool {
        self.contexts.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct SessionOptions {
    selection: SelectionInput,
    scope: ExaminationScope,
    sources: SourceSelection,
    primary_revision: Option<String>,
    evaluated_at: Option<String>,
    limits: EvaluationLimits,
    cancellation: CancellationToken,
    commands: Vec<String>,
    receipts: CheckedReceipts,
}
impl SessionOptions {
    pub fn new(selection: SelectionInput) -> Self {
        Self {
            selection,
            scope: ExaminationScope::Primary,
            sources: SourceSelection::default(),
            primary_revision: None,
            evaluated_at: None,
            limits: EvaluationLimits::default(),
            cancellation: CancellationToken::default(),
            commands: crate::operation::names(),
            receipts: CheckedReceipts::new(),
        }
    }
    pub fn with_scope(mut self, scope: ExaminationScope) -> Self {
        self.scope = scope;
        self
    }
    pub fn with_sources(mut self, sources: SourceSelection) -> Self {
        self.sources = sources;
        self
    }
    pub fn with_primary_revision(mut self, revision: String) -> Self {
        self.primary_revision = Some(revision);
        self
    }
    pub fn with_evaluation_time(mut self, instant: String) -> Self {
        self.evaluated_at = Some(instant);
        self
    }
    pub fn with_limits(mut self, limits: EvaluationLimits) -> Self {
        self.limits = limits;
        self
    }
    pub fn with_cancellation(mut self, cancellation: CancellationToken) -> Self {
        self.cancellation = cancellation;
        self
    }
    /// Override the standard operation vocabulary when loading bundle interpretations.
    pub fn with_commands(mut self, commands: Vec<String>) -> Self {
        self.commands = commands;
        self
    }
    pub fn with_receipts(mut self, receipts: CheckedReceipts) -> Self {
        self.receipts = receipts;
        self
    }
}

/// A scope member whose root is exposed only while its applicable barrier is held.
#[derive(Debug)]
pub struct SessionBundle {
    pub(crate) id: Option<String>,
    pub(crate) requested_root: Option<PathBuf>,
    pub(crate) root: Option<PathBuf>,
    pub(crate) version: Option<String>,
    pub(crate) requested_version: Option<String>,
    pub(crate) immutable: bool,
    immutable_files: Option<BTreeMap<PathBuf, String>>,
    pub(crate) root_binding: Option<String>,
    pub(crate) unavailable: Option<OkfError>,
    pub(crate) interpretation: Option<ObservedSettings>,
}
impl SessionBundle {
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
    pub fn guidance_display(&self) -> Option<&DisplaySettings> {
        self.interpretation.as_ref()?.guidance_display.as_ref()
    }
    pub fn unavailable(&self) -> Option<&OkfError> {
        self.unavailable.as_ref()
    }
}

pub(crate) type DocumentKey = (Option<String>, String);

/// Owns selection, observations, and reader guards for a single evaluation.
#[derive(Debug)]
pub struct ReadSession {
    options: SessionOptions,
    current: context::Context,
    workspace: Option<snapshot_context::SnapshotTree>,
    cache: CacheLocation,
    context: context::Context,
    bundles: Vec<SessionBundle>,
    snapshot_evidence: Vec<SnapshotEvidence>,
    guidance: RefCell<BTreeMap<Vec<String>, Vec<BundleContext>>>,
    _guards: Vec<ReaderGuard>,
    pub(crate) evaluated_at: String,
    documents: BTreeMap<DocumentKey, acquisition::DocumentRecord>,
    pub(crate) used_source_bytes: usize,
    examined_documents: usize,
    completion: Option<BTreeMap<Option<String>, acquisition::BindingCheck>>,
    pub(crate) resource_stop: Option<LocalFailure>,
}

impl ReadSession {
    pub fn open(options: SessionOptions) -> Result<Self> {
        Self::open_with(options, &SystemClock, &LocalObjects)
    }

    pub fn open_with(
        options: SessionOptions,
        clock: &dyn Clock,
        snapshots: &dyn SnapshotMaterializer,
    ) -> Result<Self> {
        let cache = options.selection.cache_location();
        Self::open_impl(
            options,
            clock,
            &CachedMaterializer(snapshots, &cache),
            &cache,
        )
    }

    fn open_impl(
        options: SessionOptions,
        clock: &dyn Clock,
        snapshots: &dyn SnapshotMaterializer,
        cache: &CacheLocation,
    ) -> Result<Self> {
        options.limits.validate()?;
        if !options.selection.cwd.is_absolute() {
            return Err(OkfError::usage(
                "session working directory must be absolute",
            ));
        }
        let evaluated_at = options
            .evaluated_at
            .clone()
            .unwrap_or_else(|| clock.now_rfc3339());
        if parse_timestamp(&evaluated_at).is_none() {
            return Err(OkfError::usage(
                "evaluation time must be an RFC3339 instant",
            ));
        }
        let historical = options.primary_revision.is_some() || !options.sources.is_empty();
        if historical && options.selection.receipt.is_some() {
            return Err(OkfError::usage(
                "a selection receipt cannot be used for historical inspection",
            ));
        }
        if historical && !options.receipts.is_empty() {
            return Err(OkfError::classified(
                crate::error::FailureReason::ContextInvalid,
                "execution tokens cannot be used for historical inspection",
            ));
        }
        if options.primary_revision.is_some()
            && (!options.sources.is_empty() || !matches!(&options.scope, ExaminationScope::Primary))
        {
            return Err(OkfError::usage(
                "a primary revision requires a single primary with no other revision selectors",
            ));
        }
        let workspace_inputs = options.selection.workspace_inputs();
        let workspace = options
            .sources
            .workspace_revision
            .as_deref()
            .map(|revision| workspace_inputs.materialize(revision, snapshots))
            .transpose()?;
        let current = if let Some(tree) = &workspace {
            workspace_inputs.resolve(tree, cache)?
        } else {
            options.selection.resolve(cache)?
        };
        let ids = scope_ids(&options.scope, &current)?;
        let mut context = current.clone();
        let mut snapshot_evidence = Vec::new();
        let mut snapshot_failures = BTreeMap::new();
        if let Some(revision) = &options.primary_revision {
            let snapshot =
                snapshot_context::prepare_primary_revision_with(&current, revision, snapshots)?;
            context = snapshot.context;
            snapshot_evidence = snapshot.evidence;
        } else if !options.sources.is_empty() {
            let (snapshot, failures) = snapshot_context::prepare_scoped_with(
                &current,
                &options.sources,
                &ids,
                snapshots,
                workspace.as_ref(),
            )?;
            context = snapshot.context;
            snapshot_evidence = snapshot.evidence;
            snapshot_failures = failures;
        }
        let primary = context.primary.id.clone();
        let mut members: Vec<_> = ids
            .into_iter()
            .filter(|id| Some(id) != primary.as_ref())
            .map(Some)
            .collect();
        members.insert(0, primary.clone());
        let mut bundles: Vec<_> = members
            .into_iter()
            .map(|id| {
                let entry = catalog_entry(&context, id.as_deref());
                let root = if id == primary {
                    Some(context.primary.root.clone())
                } else {
                    entry
                        .map(|entry| entry.root.clone())
                        .filter(|root| !root.as_os_str().is_empty())
                };
                let revision = id
                    .as_ref()
                    .and_then(|id| options.sources.bundle_revisions.get(id))
                    .cloned()
                    .or_else(|| options.sources.workspace_revision.clone())
                    .or_else(|| options.primary_revision.clone());
                let actual = snapshot_evidence
                    .iter()
                    .rev()
                    .find(|evidence| evidence.bundle == id)
                    .and_then(|evidence| evidence.commit.clone());
                let unavailable = id
                    .as_ref()
                    .and_then(|id| snapshot_failures.remove(id))
                    .or_else(|| {
                        entry.filter(|entry| !entry.available).map(|entry| {
                            OkfError::Environment(format!("bundle {} is unavailable", entry.id))
                        })
                    });
                SessionBundle {
                    id,
                    requested_root: root,
                    root: None,
                    requested_version: revision,
                    version: actual,
                    immutable: false,
                    immutable_files: None,
                    root_binding: None,
                    unavailable,
                    interpretation: None,
                }
            })
            .collect();

        let mut roots = BTreeMap::<PathBuf, Vec<usize>>::new();
        for (index, bundle) in bundles.iter_mut().enumerate() {
            if bundle.unavailable.is_some() {
                continue;
            }
            let canonical = bundle
                .requested_root
                .as_ref()
                .ok_or_else(|| {
                    OkfError::Environment(
                        "scope member is not registered at the selected revision".into(),
                    )
                })
                .and_then(|root| {
                    root.canonicalize()
                        .map_err(|e| OkfError::from(e).at_path(root))
                });
            match canonical {
                Ok(root) => roots.entry(root).or_default().push(index),
                Err(error) => bundle.unavailable = Some(error),
            }
        }
        let mut entries = BTreeMap::new();
        for (root, indices) in &roots {
            for &index in indices {
                let id = bundles[index]
                    .id
                    .clone()
                    .unwrap_or_else(|| "(primary path)".into());
                entries.insert(
                    id.clone(),
                    catalog::CatalogEntry {
                        id,
                        configured_root: root.clone(),
                        root: root.clone(),
                        overridden: false,
                        available: true,
                        settings: BTreeMap::new(),
                    },
                );
            }
        }
        crate::graph::catalog::validate_scope_roots(&entries, &entries.keys().cloned().collect())?;
        let mut guards = Vec::new();
        for (root, indices) in roots {
            let known_immutable = indices
                .iter()
                .any(|&index| bundles[index].version.is_some());
            let registered_read_only = indices.iter().any(|&index| {
                catalog_entry(&context, bundles[index].id())
                    .is_some_and(|e| e.settings.contains_key("remote"))
            });
            let authorization =
                reader_lock_explicit(&root, known_immutable || registered_read_only);
            match authorization {
                Ok(guard) => guards.extend(guard),
                Err(error) => {
                    let error = unusable_primary(error);
                    for index in indices {
                        bundles[index].unavailable = Some(error.clone());
                    }
                    continue;
                }
            }
            for index in indices {
                let bundle = &mut bundles[index];
                let result = (|| {
                    if let Some(entry) = catalog_entry(&context, bundle.id())
                        && let Some(catalog) = &context.catalog
                        && entry.settings.contains_key("remote")
                        && bundle.version.is_none()
                    {
                        if entry.overridden {
                            remote::validate_override(&catalog.path, &entry.id, &root)?;
                        } else {
                            let resolved = remote::resolve_registration_with_cache(
                                &catalog.path,
                                &entry.id,
                                cache,
                            )?;
                            if !resolved.available || resolved.root.canonicalize()? != root {
                                return Err(OkfError::Environment(format!(
                                    "remote bundle {} is unavailable",
                                    entry.id
                                )));
                            }
                        }
                    }
                    let snapshot = remote::immutable_file_digests(&root, cache)?;
                    let version = match (&bundle.version, &snapshot) {
                        (Some(expected), Some((actual, _))) if expected != actual => {
                            return Err(OkfError::Environment(format!(
                                "source-changed: materialized revision differs for {}",
                                root.display()
                            )));
                        }
                        (Some(_), None) if snapshots.uses_verified_managed_trees() => {
                            return Err(OkfError::Environment(format!(
                                "source-changed: managed revision evidence is missing for {}",
                                root.display()
                            )));
                        }
                        (Some(version), _) | (None, Some((version, _))) => Some(version.clone()),
                        (None, None) => None,
                    };
                    let binding = root_binding(&root)?;
                    let interpretation = settings::observe_in(
                        &context,
                        &root,
                        options.selection.settings_overrides.as_deref(),
                        Some(&options.commands),
                    )?;
                    let immutable_files = snapshot.map(|(_, files)| files);
                    if let Some(files) = &immutable_files {
                        verify_immutable_interpretation(&root, files, &interpretation)?;
                    }
                    Ok((binding, version, interpretation, immutable_files))
                })();
                match result {
                    Ok((binding, version, interpretation, immutable_files)) => {
                        bundle.root = Some(root.clone());
                        bundle.root_binding = Some(binding);
                        bundle.immutable = version.is_some();
                        bundle.immutable_files = immutable_files;
                        bundle.version = Some(version.map_or_else(
                            || "working-tree".into(),
                            |commit| format!("git:{commit}"),
                        ));
                        bundle.interpretation = Some(interpretation);
                    }
                    Err(error) => bundle.unavailable = Some(error),
                }
            }
        }
        if let Some(error) = bundles[0].unavailable.take() {
            return Err(error);
        }
        Ok(Self {
            options,
            current,
            workspace,
            cache: cache.clone(),
            context,
            bundles,
            snapshot_evidence,
            guidance: RefCell::new(BTreeMap::new()),
            _guards: guards,
            evaluated_at,
            documents: BTreeMap::new(),
            used_source_bytes: 0,
            examined_documents: 0,
            completion: None,
            resource_stop: None,
        })
    }

    pub fn context(&self) -> &context::Context {
        &self.context
    }
    pub fn bundles(&self) -> &[SessionBundle] {
        &self.bundles
    }
    pub fn snapshot_evidence(&self) -> &[SnapshotEvidence] {
        &self.snapshot_evidence
    }
    pub fn settings_overrides(&self) -> Option<&Path> {
        self.options.selection.settings_overrides.as_deref()
    }
    pub fn is_historical(&self) -> bool {
        self.options.primary_revision.is_some() || !self.options.sources.is_empty()
    }
    pub fn query_contract(&self, name: &str) -> Result<QueryContract> {
        context_eval::query_contract(self, name)
    }
    pub fn preview(self, request: QueryRequest) -> Result<QueryPreview> {
        match request.kind {
            request::RequestKind::Context(request) => context_eval::preview_context(self, *request),
            request::RequestKind::Exact(_) => {
                Err(OkfError::usage("exact request preview is unavailable"))
            }
        }
    }
    /// Check receipts for every examined member using its held barrier and captured inputs.
    pub fn check_context_receipts(
        &self,
        receipts: &CheckedReceipts,
        operations: &[String],
    ) -> Result<Vec<BundleContext>> {
        if receipts.is_empty() {
            return Ok(Vec::new());
        }
        let invalid =
            |message| OkfError::classified(crate::error::FailureReason::ContextInvalid, message);
        if self.is_historical() {
            return Err(invalid(
                "execution tokens cannot be used for historical inspection".to_owned(),
            ));
        }
        let mut tokens = BTreeMap::new();
        for receipt in &receipts.contexts {
            if tokens.insert(receipt.root.clone(), receipt).is_some() {
                return Err(invalid("duplicate bundle token".to_owned()));
            }
        }
        let checked = self
            .bundles
            .iter()
            .map(|bundle| {
                let root = bundle.root().ok_or_else(|| {
                    invalid(format!(
                        "unavailable bundle {}",
                        bundle.id().unwrap_or("primary")
                    ))
                })?;
                let token = tokens.remove(root).ok_or_else(|| {
                    invalid(format!(
                        "missing token for {}; reload bundle context for the requested scope",
                        root.display()
                    ))
                })?;
                self.check_context_receipt(token, root, operations)
            })
            .collect::<Result<Vec<_>>>()?;
        if !tokens.is_empty() {
            return Err(invalid(
                "token bundle is outside requested scope".to_owned(),
            ));
        }
        Ok(checked)
    }

    /// Check one receipt using the effective context captured by this session.
    pub fn check_context_receipt(
        &self,
        receipt: &ContextReceipt,
        root: &Path,
        operations: &[String],
    ) -> Result<BundleContext> {
        let invalid =
            |message| OkfError::classified(crate::error::FailureReason::ContextInvalid, message);
        if self.is_historical() {
            return Err(invalid(
                "execution token cannot be used for historical inspection".to_owned(),
            ));
        }
        if !self
            .bundles
            .iter()
            .any(|bundle| bundle.root() == Some(root))
        {
            return Err(invalid(
                "token bundle is outside the available scope".to_owned(),
            ));
        }
        receipt.check_in_cache(
            self.context(),
            root,
            operations,
            &self.options.commands,
            self.settings_overrides(),
            &self.cache,
        )
    }

    /// Load applicable guidance separately from query evidence using the same held session
    /// and interpretation. Members without a manifest or available root have no context here.
    pub fn load_guidance(&self, operations: &[String]) -> Result<Vec<BundleContext>> {
        let key = self.prepare_guidance(operations)?;
        Ok(self.guidance.borrow()[&key].clone())
    }

    fn prepare_guidance(&self, operations: &[String]) -> Result<Vec<String>> {
        let mut key = operations.to_vec();
        key.sort();
        key.dedup();
        if self.guidance.borrow().contains_key(&key) {
            return Ok(key);
        }
        let mut acquired = Vec::new();
        for member in self.bundles() {
            if let Some(root) = member.root()
                && member.guidance_display().is_some()
            {
                let request = ContextRequest {
                    operations: key.clone(),
                    inspection: self.is_historical(),
                    ..Default::default()
                };
                acquired.push(manifest::context_with_capabilities_in_cache(
                    self.context(),
                    root,
                    request,
                    Some(&self.options.commands),
                    self.settings_overrides(),
                    &self.cache,
                )?);
            }
        }
        self.guidance.borrow_mut().insert(key.clone(), acquired);
        Ok(key)
    }

    pub(crate) fn check_operation_guidance(&self, operations: &[&str]) -> Result<()> {
        let operations: Vec<String> = operations.iter().map(|op| (*op).into()).collect();
        self.check_context_receipts(&self.options.receipts, &operations)?;
        self.prepare_guidance(&operations)?;
        Ok(())
    }

    pub fn evaluate(self, request: QueryRequest) -> Result<QueryResult> {
        match &request.kind {
            request::RequestKind::Context(_) => {}
            request::RequestKind::Exact(reads) => {
                request::validate_reads(reads)?;
                self.check_operation_guidance(&["read", "show"])?;
            }
        }
        match request.kind {
            request::RequestKind::Context(request) => {
                context_eval::evaluate_context(self, *request)
            }
            request::RequestKind::Exact(reads) => {
                acquisition::evaluate_exact(self, reads, request.expected.as_ref())
            }
        }
    }
    pub(crate) fn scope_ids(&self) -> Vec<String> {
        self.bundles
            .iter()
            .filter_map(|bundle| bundle.id.clone())
            .collect()
    }
    pub(crate) fn bundle_for(&self, id: Option<&str>) -> Option<&SessionBundle> {
        let id = id.or(self.context.primary.id.as_deref());
        self.bundles.iter().find(|bundle| bundle.id() == id)
    }
    pub(crate) fn root_for(&self, id: Option<&str>) -> Option<&Path> {
        self.bundle_for(id)?.root()
    }
    pub(crate) fn interpretation(
        &self,
        id: Option<&str>,
    ) -> Option<&(EffectiveSettings, Option<Ontology>)> {
        Some(&self.bundle_for(id)?.interpretation.as_ref()?.interpretation)
    }
    pub(crate) fn limits(&self) -> &EvaluationLimits {
        &self.options.limits
    }
    pub(crate) fn limits_mut(&mut self) -> &mut EvaluationLimits {
        &mut self.options.limits
    }
    pub(crate) fn cancellation(&self) -> &CancellationToken {
        &self.options.cancellation
    }
    pub(crate) fn has_explicit_evaluation_time(&self) -> bool {
        self.options.evaluated_at.is_some()
    }
}

fn catalog_entry<'a>(
    context: &'a context::Context,
    id: Option<&str>,
) -> Option<&'a catalog::CatalogEntry> {
    context.catalog.as_ref()?.entries.get(id?)
}
fn scope_ids(scope: &ExaminationScope, context: &context::Context) -> Result<Vec<String>> {
    let ids = match scope {
        ExaminationScope::Primary => return Ok(Vec::new()),
        ExaminationScope::Explicit(ids) => ids.clone(),
        ExaminationScope::Catalog => context
            .catalog
            .as_ref()
            .ok_or_else(|| OkfError::usage("catalog examination requires a valid catalog"))?
            .entries
            .keys()
            .cloned()
            .collect(),
    };
    let catalog = context
        .catalog
        .as_ref()
        .ok_or_else(|| OkfError::usage("explicit examination requires a valid catalog"))?;
    for id in &ids {
        catalog.entry(id)?;
    }
    Ok(ids
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}
fn unusable_primary(error: OkfError) -> OkfError {
    if matches!(error, OkfError::Usage(_) | OkfError::Policy(_)) && error.reason().is_none() {
        OkfError::Environment(format!("unusable primary bundle: {error}"))
    } else {
        error
    }
}
fn verify_immutable_interpretation(
    root: &Path,
    files: &BTreeMap<PathBuf, String>,
    observed: &ObservedSettings,
) -> Result<()> {
    let effective = &observed.interpretation.0;
    let ontology = effective
        .ontology_path
        .as_deref()
        .unwrap_or_else(|| Path::new(crate::ontology::load::ONTOLOGY_FILENAME));
    let ontology_member = if ontology.is_relative() {
        Some(ontology)
    } else {
        ontology.strip_prefix(root).ok()
    };
    let manifest_matches =
        files.get(Path::new(manifest::FILENAME)) == observed.manifest_digest.as_ref();
    let ontology_matches = ontology_member
        .is_none_or(|relative| files.get(relative) == effective.ontology_digest.as_ref());
    if !manifest_matches || !ontology_matches {
        return Err(OkfError::Environment(format!(
            "source-changed: materialized interpretation does not match its Git revision: {}",
            root.display()
        )));
    }
    Ok(())
}

fn root_binding(root: &Path) -> Result<String> {
    let metadata = std::fs::metadata(root)?;
    if !metadata.is_dir() {
        return Err(OkfError::Environment(format!(
            "bundle is not a directory: {}",
            root.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!(
            "{}:{}:{}",
            root.display(),
            metadata.dev(),
            metadata.ino()
        ))
    }
    #[cfg(not(unix))]
    {
        Ok(format!("{}:{:?}", root.display(), metadata.created().ok()))
    }
}
