//! Frozen consumer context for offline historical reads.
//!
//! Workspace history selects the consumer's catalog/lock, while explicit bundle history
//! is an inspection override. Installed contexts prevent rediscovery of upstream settings.
use super::catalog::{absolute, canonical_existing, load_catalog, normalize};
use super::context::Context;
use super::remote::CacheLocation;
use crate::error::{OkfError, Result};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotSelection {
    pub workspace_revision: Option<String>,
    #[serde(default)]
    pub bundle_revisions: BTreeMap<String, String>,
}
impl SnapshotSelection {
    pub fn parse(workspace_revision: Option<String>, values: &[String]) -> Result<Self> {
        let mut bundle_revisions = BTreeMap::new();
        for value in values {
            let (id, commit) = value.split_once('=').ok_or_else(|| {
                OkfError::Usage("bundle revision must be <bundle-id>=<full-commit>".into())
            })?;
            if !super::catalog::valid_id(id) || !full_commit(commit) {
                return Err(OkfError::Usage(format!(
                    "invalid bundle revision {value:?}; expected namespaced ID and full hexadecimal commit"
                )));
            }
            if bundle_revisions
                .insert(id.to_owned(), commit.to_ascii_lowercase())
                .is_some()
            {
                return Err(OkfError::Usage(format!(
                    "duplicate bundle revision selector for {id}"
                )));
            }
        }
        if workspace_revision
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.starts_with('-') || s.contains('\0'))
        {
            return Err(OkfError::Usage("invalid workspace revision".into()));
        }
        Ok(Self {
            workspace_revision,
            bundle_revisions,
        })
    }
    pub fn is_empty(&self) -> bool {
        self.workspace_revision.is_none() && self.bundle_revisions.is_empty()
    }
}
fn full_commit(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A complete ordinary-file tree materialized exclusively from available local objects.
#[derive(Debug, Clone)]
pub struct SnapshotTree {
    /// Original repository root (or managed repository snapshot root) containing the input.
    pub original_repository: PathBuf,
    pub root: PathBuf,
    pub commit: String,
    /// Stable repository identity for rejecting conflicting per-repository selectors.
    pub repository_identity: String,
}
/// The backend must never fetch or execute checkout filters/hooks.
pub trait SnapshotMaterializer {
    fn materialize(&self, root: &Path, revision: &str) -> Result<SnapshotTree>;

    /// Materialize with the cache location captured by the session, when relevant to the backend.
    fn materialize_in(
        &self,
        root: &Path,
        revision: &str,
        _cache: Option<&Path>,
    ) -> Result<SnapshotTree> {
        self.materialize(root, revision)
    }

    /// Production managed trees expose verified Git membership and blob digests.
    /// Other materializers are responsible for supplying immutable bytes themselves.
    fn uses_verified_managed_trees(&self) -> bool {
        false
    }
}
/// Production adapter uses the shared managed object-store reader, never checkout/fetch.
pub struct LocalObjects;
impl SnapshotMaterializer for LocalObjects {
    fn materialize(&self, root: &Path, revision: &str) -> Result<SnapshotTree> {
        local_tree(root, |source| {
            super::remote::materialize_local(source, revision)
        })
    }
    fn materialize_in(
        &self,
        root: &Path,
        revision: &str,
        cache: Option<&Path>,
    ) -> Result<SnapshotTree> {
        local_tree(root, |source| {
            super::remote::materialize_local_with_cache(source, revision, cache)
        })
    }
    fn uses_verified_managed_trees(&self) -> bool {
        true
    }
}

fn local_tree(
    root: &Path,
    materialize: impl FnOnce(&Path) -> Result<super::remote::LocalSnapshot>,
) -> Result<SnapshotTree> {
    let source = std::fs::canonicalize(root)?;
    let snapshot = materialize(&source)?;
    let mut original_repository = source;
    for _ in snapshot.bundle_relative.components() {
        original_repository.pop();
    }
    Ok(SnapshotTree {
        original_repository,
        root: snapshot.root,
        commit: snapshot.commit,
        repository_identity: snapshot.repository.to_string_lossy().into_owned(),
    })
}

pub(crate) struct CachedMaterializer<'a>(pub &'a dyn SnapshotMaterializer, pub &'a CacheLocation);

impl SnapshotMaterializer for CachedMaterializer<'_> {
    fn materialize(&self, root: &Path, revision: &str) -> Result<SnapshotTree> {
        self.0.materialize_in(root, revision, self.1.as_path())
    }

    fn uses_verified_managed_trees(&self) -> bool {
        self.0.uses_verified_managed_trees()
    }
}

/// Prepare offline snapshot context using locally available repository objects.
pub fn prepare(
    current: &Context,
    selection: SnapshotSelection,
    examined_ids: &[String],
) -> Result<SnapshotContext> {
    prepare_with(current, selection, examined_ids, &LocalObjects)
}
#[derive(Debug, Clone, Serialize)]
pub struct SnapshotEvidence {
    pub bundle: Option<String>,
    pub source_root: PathBuf,
    pub root: PathBuf,
    pub commit: Option<String>,
    pub selection: String,
    pub lock_divergence: bool,
}
#[derive(Debug, Clone)]
pub struct SnapshotContext {
    pub workspace_commit: Option<String>,
    pub context: Context,
    pub selection: SnapshotSelection,
    pub evidence: Vec<SnapshotEvidence>,
    mappings: BTreeMap<PathBuf, PathBuf>,
}

fn source_path(path: &Path) -> Result<PathBuf> {
    let absolute = absolute(path)?;
    Ok(std::fs::canonicalize(&absolute).unwrap_or(absolute))
}

fn mapped(path: &Path, tree: &SnapshotTree) -> PathBuf {
    path.strip_prefix(&tree.original_repository)
        .map_or_else(|_| path.to_path_buf(), |rel| tree.root.join(rel))
}

fn historical_config(
    path: &Path,
    original: &Path,
    tree: &SnapshotTree,
) -> Result<super::config::Config> {
    let mut config = super::config::load_config(path)?;
    let base = original.parent().unwrap_or(Path::new("."));
    let rebase = |value: &mut String| {
        let authored = normalize(&base.join(&*value));
        *value = mapped(&authored, tree).to_string_lossy().into_owned();
    };
    if let Some(value) = &mut config.bundle {
        rebase(value);
    }
    if let Some(super::config::BundleSelector::Path(value)) = &mut config.default_bundle {
        rebase(value);
    }
    if let Some(value) = &mut config.catalog {
        rebase(value);
    }
    if let Some(value) = &mut config.catalog_overrides {
        rebase(value);
    }
    if let Some(groups) = config
        .settings
        .get_mut("bundle_settings")
        .and_then(toml::Value::as_table_mut)
    {
        for (_, group) in groups.iter_mut() {
            if let Some(value) = group.as_table_mut().and_then(|t| t.get_mut("ontology"))
                && let Some(text) = value.as_str()
            {
                let mut text = text.to_owned();
                rebase(&mut text);
                *value = toml::Value::String(text);
            }
        }
    }
    Ok(config)
}

/// Captured selectors used to choose a primary in the historical workspace.
pub(crate) struct WorkspaceInputs<'a> {
    pub(crate) cwd: &'a Path,
    pub(crate) path: Option<&'a str>,
    pub(crate) id: Option<&'a str>,
    pub(crate) env_bundle: Option<&'a str>,
    pub(crate) catalog: Option<&'a str>,
    pub(crate) overrides: Option<&'a str>,
    pub(crate) resolved: Option<&'a Context>,
}

impl WorkspaceInputs<'_> {
    pub(crate) fn materialize(
        &self,
        revision: &str,
        backend: &dyn SnapshotMaterializer,
    ) -> Result<SnapshotTree> {
        if self.resolved.is_none() && self.path.is_some() && self.id.is_some() {
            return Err(OkfError::usage(
                "bundle path and --bundle-id are conflicting selectors",
            ));
        }
        let anchor = if let Some(resolved) = self.resolved {
            resolved
                .catalog
                .as_ref()
                .map(|catalog| &catalog.path)
                .or(resolved.config_path.as_ref())
                .map_or_else(
                    || resolved.primary.root.clone(),
                    |path| path.parent().unwrap_or(self.cwd).to_owned(),
                )
        } else {
            let current_config = super::config::find_config(self.cwd);
            let catalog = self
                .catalog
                .filter(|path| !path.is_empty())
                .map(|path| self.cwd.join(path))
                .or_else(|| super::catalog::discover(self.cwd))
                .or_else(|| {
                    let path = current_config.as_ref()?;
                    let config = super::config::load_config(path).ok()?;
                    config
                        .catalog
                        .map(|catalog| path.parent().unwrap_or(self.cwd).join(catalog))
                });
            catalog
                .as_ref()
                .or(current_config.as_ref())
                .map(|path| path.parent().unwrap_or(self.cwd).to_owned())
                .or_else(|| {
                    self.path
                        .or(self.env_bundle.filter(|path| !path.is_empty()))
                        .map(|path| self.cwd.join(path))
                })
                .unwrap_or_else(|| self.cwd.to_owned())
        };
        let existing = anchor
            .ancestors()
            .find(|path| path.is_dir())
            .ok_or_else(|| {
                OkfError::Environment(format!(
                    "workspace repository is unavailable: {}",
                    anchor.display()
                ))
            })?;
        let mut tree = backend.materialize(existing, revision)?;
        tree.original_repository = tree.original_repository.canonicalize()?;
        Ok(tree)
    }

    pub(crate) fn resolve(&self, tree: &SnapshotTree, cache: &CacheLocation) -> Result<Context> {
        let tree = &SnapshotTree {
            root: tree.root.canonicalize()?,
            ..tree.clone()
        };
        let cwd = canonical_existing(self.cwd)?;
        let historical_cwd = mapped(&cwd, tree);
        let discover = |name: &str| {
            historical_cwd
                .ancestors()
                .take_while(|path| {
                    !historical_cwd.starts_with(&tree.root) || path.starts_with(&tree.root)
                })
                .map(|path| path.join(name))
                .find(|path| path.is_file())
        };
        let rebase = |base: &Path, path: &str| {
            let original_base = original_workspace_path(base, tree);
            let original = normalize(&original_base.join(path));
            if original.starts_with(&tree.root) || original.starts_with(&tree.original_repository) {
                mapped(&original, tree)
            } else {
                let canonical = canonical_existing(&original).unwrap_or(original);
                mapped(&canonical, tree)
            }
        };
        let captured_config = self
            .resolved
            .and_then(|context| context.config_path.as_deref())
            .map(|path| rebase(&cwd, &path.to_string_lossy()))
            .filter(|path| path.is_file());
        let config_path = captured_config.or_else(|| discover(super::config::CONFIG_FILENAME));
        let config = config_path
            .as_ref()
            .map(|path| historical_config(path, &original_workspace_path(path, tree), tree))
            .transpose()?
            .unwrap_or_default();
        let config_base = config_path
            .as_ref()
            .and_then(|path| path.parent())
            .unwrap_or(&historical_cwd);
        let overrides = self
            .overrides
            .filter(|path| !path.is_empty())
            .map(|path| rebase(&cwd, path))
            .or_else(|| {
                config
                    .catalog_overrides
                    .as_ref()
                    .map(|path| config_base.join(path))
            });
        let explicit_catalog = self
            .resolved
            .and_then(|context| context.catalog.as_ref())
            .map(|catalog| rebase(&cwd, &catalog.path.to_string_lossy()))
            .or_else(|| {
                self.catalog
                    .filter(|path| !path.is_empty())
                    .map(|path| rebase(&cwd, path))
            });
        let legacy_catalog = config.catalog.as_ref().map(|path| config_base.join(path));
        let catalog_path = explicit_catalog
            .clone()
            .or_else(|| discover("okf-catalog.yaml"))
            .or_else(|| legacy_catalog.clone());
        if explicit_catalog.is_none()
            && let (Some(path), Some(legacy)) = (&catalog_path, legacy_catalog)
            && absolute(path)? != absolute(&legacy)?
        {
            return Err(OkfError::usage(
                "legacy and discovered catalog locations conflict",
            ));
        }
        let catalog = catalog_path
            .as_ref()
            .map(|path| {
                if !path.starts_with(&tree.root) {
                    return Err(OkfError::usage(
                        "workspace catalog is outside the selected repository",
                    ));
                }
                super::catalog::load_workspace_catalog(path, overrides.as_deref(), cache, rebase)
            })
            .transpose()?;
        let (path, id) = if let Some(resolved) = self.resolved {
            (
                resolved
                    .primary
                    .id
                    .is_none()
                    .then(|| rebase(&cwd, &resolved.primary.root.to_string_lossy())),
                resolved.primary.id.as_deref(),
            )
        } else {
            (self.path.map(|path| rebase(&cwd, path)), self.id)
        };
        super::context::select_context(
            path,
            id,
            self.env_bundle
                .filter(|path| !path.is_empty())
                .map(|path| rebase(&cwd, path)),
            &historical_cwd,
            catalog,
            config,
            config_path,
        )
    }
}

fn original_workspace_path(path: &Path, tree: &SnapshotTree) -> PathBuf {
    path.strip_prefix(&tree.root).map_or_else(
        |_| path.to_path_buf(),
        |relative| tree.original_repository.join(relative),
    )
}

/// Legacy single-primary historical reads use a fixed local commit without applying the
/// revision to unrelated catalog registrations. The caller must reject ambiguous multi-scope use.
pub fn prepare_primary_revision(current: &Context, revision: &str) -> Result<SnapshotContext> {
    prepare_primary_revision_with(current, revision, &LocalObjects)
}

pub(crate) fn prepare_primary_revision_with(
    current: &Context,
    revision: &str,
    materializer: &dyn SnapshotMaterializer,
) -> Result<SnapshotContext> {
    let tree = materializer.materialize(&current.primary.root, revision)?;
    let source = source_path(&current.primary.root)?;
    if !source.starts_with(&tree.original_repository) {
        return Err(OkfError::Environment(
            "requested primary bundle is outside its materialized revision".into(),
        ));
    }
    if let Some(id) = &current.primary.id {
        struct PreparedTree(SnapshotTree);
        impl SnapshotMaterializer for PreparedTree {
            fn materialize(&self, _: &Path, _: &str) -> Result<SnapshotTree> {
                Ok(self.0.clone())
            }
        }
        return prepare_with(
            current,
            SnapshotSelection {
                workspace_revision: None,
                bundle_revisions: BTreeMap::from([(id.clone(), tree.commit.clone())]),
            },
            &[],
            &PreparedTree(tree),
        );
    }
    let root = mapped(&source, &tree);
    let mut context = current.clone();
    context.primary.root = root.clone();
    if let Some(path) = &current.config_path {
        let historical = mapped(&source_path(path)?, &tree);
        if historical != *path {
            context.config = if historical.is_file() {
                historical_config(&historical, &source_path(path)?, &tree)?
            } else {
                Default::default()
            };
            context.config_path = historical.is_file().then_some(historical);
        }
    }
    Ok(SnapshotContext {
        workspace_commit: Some(tree.commit.clone()),
        context,
        selection: SnapshotSelection {
            workspace_revision: Some(tree.commit.clone()),
            bundle_revisions: BTreeMap::new(),
        },
        evidence: vec![SnapshotEvidence {
            bundle: None,
            source_root: source.clone(),
            root: root.clone(),
            commit: Some(tree.commit),
            selection: "primary-revision-inspection".into(),
            lock_divergence: false,
        }],
        mappings: BTreeMap::from([(source, root)]),
    })
}

/// Resolve selected snapshots without consulting a cached upstream repository's config.
/// `examined_ids` is the explicit consumer scope, not all registered bundles.
#[expect(
    clippy::needless_pass_by_value,
    reason = "public API takes the selection by value"
)]
pub fn prepare_with(
    current: &Context,
    selection: SnapshotSelection,
    examined_ids: &[String],
    backend: &dyn SnapshotMaterializer,
) -> Result<SnapshotContext> {
    prepare_impl(current, &selection, examined_ids, backend, false, None)
        .map(|(snapshot, _)| snapshot)
}

/// Prepare an explicit scope, retaining independently unavailable bundle revisions.
pub(crate) fn prepare_scoped_with(
    current: &Context,
    selection: &SnapshotSelection,
    examined_ids: &[String],
    backend: &dyn SnapshotMaterializer,
    workspace: Option<&SnapshotTree>,
) -> Result<(SnapshotContext, BTreeMap<String, OkfError>)> {
    prepare_impl(current, selection, examined_ids, backend, true, workspace)
}

fn prepare_impl(
    current: &Context,
    selection: &SnapshotSelection,
    examined_ids: &[String],
    backend: &dyn SnapshotMaterializer,
    partial: bool,
    workspace: Option<&SnapshotTree>,
) -> Result<(SnapshotContext, BTreeMap<String, OkfError>)> {
    let normalized = SnapshotSelection::parse(
        selection.workspace_revision.clone(),
        &selection
            .bundle_revisions
            .iter()
            .map(|(id, commit)| format!("{id}={commit}"))
            .collect::<Vec<_>>(),
    )?;
    let selection = normalized;
    let mut context = current.clone();
    let mut workspace_commit = workspace.map(|tree| tree.commit.clone());
    let workspace_tree = workspace
        .map(|tree| {
            tree.root.canonicalize().map(|root| SnapshotTree {
                root,
                ..tree.clone()
            })
        })
        .transpose()?;
    let mut mappings = BTreeMap::new();
    let mut evidence = Vec::new();
    let mut scope: BTreeSet<String> = examined_ids.iter().cloned().collect();
    if let Some(id) = &current.primary.id {
        scope.insert(id.clone());
    }
    if let (Some(workspace), Some(tree)) = (workspace, &workspace_tree) {
        let lexical_root = &workspace.root;
        let mut members = vec![(current.primary.id.clone(), current.primary.root.clone())];
        if let Some(catalog) = &current.catalog {
            members.extend(
                scope
                    .iter()
                    .filter(|id| Some(*id) != current.primary.id.as_ref())
                    .filter_map(|id| {
                        catalog
                            .entries
                            .get(id)
                            .map(|entry| (Some(id.clone()), entry.root.clone()))
                    }),
            );
        }
        for (bundle, root) in members {
            let source_root = original_workspace_path(&root, tree);
            let workspace_member = root.starts_with(&tree.root);
            let commit = if workspace_member {
                Some(tree.commit.clone())
            } else {
                bundle
                    .as_ref()
                    .and_then(|id| current.catalog.as_ref()?.entries.get(id))
                    .filter(|entry| !entry.overridden)
                    .and_then(|entry| entry.settings.get("remote")?.get("commit")?.as_str())
                    .map(str::to_owned)
            };
            if workspace_member {
                mappings.insert(source_root.clone(), root.clone());
            }
            let evidence_root = root
                .strip_prefix(&tree.root)
                .map_or_else(|_| root.clone(), |relative| lexical_root.join(relative));
            let selection = if workspace_member {
                "workspace-revision"
            } else if commit.is_some() {
                "workspace-lock"
            } else {
                "external-working-tree"
            };
            evidence.push(SnapshotEvidence {
                bundle,
                source_root,
                root: evidence_root,
                commit,
                selection: selection.into(),
                lock_divergence: false,
            });
        }
    } else if let Some(revision) = &selection.workspace_revision {
        let anchor = current
            .catalog
            .as_ref()
            .map(|c| c.path.as_path())
            .or(current.config_path.as_deref())
            .unwrap_or(&current.primary.root);
        let base = if anchor.is_file()
            && let Some(parent) = anchor.parent()
        {
            parent
        } else {
            anchor
        };
        let tree = backend.materialize(base, revision)?;
        workspace_commit = Some(tree.commit.clone());
        let old_primary = source_path(&current.primary.root)?;
        context.primary.root = mapped(&old_primary, &tree);
        mappings.insert(old_primary.clone(), context.primary.root.clone());
        if let Some(old_catalog) = &current.catalog {
            let catalog_source = source_path(&old_catalog.path)?;
            let historical_path = mapped(&catalog_source, &tree);
            if historical_path == old_catalog.path
                && !old_catalog.path.starts_with(&tree.original_repository)
            {
                return Err(OkfError::Usage(
                    "workspace catalog is outside the selected repository".into(),
                ));
            }
            let mut catalog = load_catalog(&historical_path, None)?;
            // Relative locations escaping the workspace remain external working-tree context.
            let authored: super::catalog::CatalogFile =
                yaml_serde::from_str(&std::fs::read_to_string(&historical_path)?)
                    .map_err(|e| OkfError::Usage(format!("invalid historical catalog: {e}")))?;
            for (id, declaration) in &authored.bundles {
                if declaration.location.type_ == "directory" {
                    let original = source_path(&normalize(
                        &old_catalog
                            .path
                            .parent()
                            .unwrap_or(Path::new("."))
                            .join(&declaration.location.path),
                    ))?;
                    let target = mapped(&original, &tree);
                    if let Some(entry) = catalog.entries.get_mut(id) {
                        entry.root = target.clone();
                        entry.configured_root = target.clone();
                        entry.available = target.is_dir();
                        entry.overridden = false;
                        mappings.insert(original, target);
                    }
                }
            }
            // Historical default/registrations are authoritative; never silently use a current ID.
            if let Some(id) = &current.primary.id {
                context.primary.root = catalog.entry(id)?.root.clone();
                mappings.insert(old_primary.clone(), context.primary.root.clone());
            }
            context.catalog = Some(catalog);
        }
        if let Some(old_config) = &current.config_path {
            let config_path = mapped(&source_path(old_config)?, &tree);
            if !config_path.is_file() {
                // A newer workspace can have no legacy config at the selected revision.
                context.config = super::config::Config::default();
                context.config_path = None;
            } else {
                context.config = historical_config(&config_path, &source_path(old_config)?, &tree)?;
                context.config_path = Some(config_path);
            }
        }
        let (commit, selection_name) = if context.primary.root.starts_with(&tree.root) {
            (Some(tree.commit), "workspace-revision")
        } else if let Some(origin) = super::remote::origin(&context.primary.root)? {
            (origin.commit, "workspace-lock")
        } else {
            (None, "external-working-tree")
        };
        evidence.push(SnapshotEvidence {
            bundle: current.primary.id.clone(),
            source_root: old_primary,
            root: context.primary.root.clone(),
            commit,
            selection: selection_name.into(),
            lock_divergence: false,
        });
    }
    let repository_keys = if partial && !selection.bundle_revisions.is_empty() {
        let mut keys = BTreeMap::new();
        let mut revisions = BTreeMap::new();
        if let Some(catalog) = &context.catalog {
            for id in &scope {
                let Some(entry) = catalog.entries.get(id) else {
                    continue;
                };
                let key = workspace_tree
                    .as_ref()
                    .filter(|workspace| entry.root.starts_with(&workspace.root))
                    .map(|workspace| (RepositoryKey::Workspace, Some(workspace.commit.as_str())))
                    .or_else(|| repository_key(entry).map(|key| (key, None)));
                if let Some((key, workspace_commit)) = key {
                    if let Some(requested) = selection.bundle_revisions.get(id)
                        && (workspace_commit.is_some_and(|commit| commit != requested)
                            || revisions
                                .insert(key.clone(), requested)
                                .is_some_and(|prior| prior != requested))
                    {
                        return Err(OkfError::usage(
                            "revision selectors for one repository must agree",
                        ));
                    }
                    keys.insert(id.clone(), key);
                }
            }
        }
        keys
    } else {
        BTreeMap::new()
    };
    let mut unavailable = BTreeMap::new();
    let source_catalog = context.catalog.clone();
    let mut repositories = BTreeMap::<String, String>::new();
    if partial && let Some(workspace) = &workspace_tree {
        repositories.insert(
            workspace.repository_identity.clone(),
            workspace.commit.clone(),
        );
    }
    for (id, commit) in &selection.bundle_revisions {
        if !scope.contains(id) {
            return Err(OkfError::Usage(format!(
                "bundle revision {id} is outside the explicitly examined scope"
            )));
        }
        let catalog = context
            .catalog
            .as_mut()
            .ok_or_else(|| OkfError::Usage("bundle revisions require a consumer catalog".into()))?;
        let entry = if partial {
            source_catalog
                .as_ref()
                .expect("catalog checked")
                .entry(id)?
        } else {
            catalog.entry(id)?
        };
        if partial
            && let Some(workspace) = &workspace_tree
            && entry.root.starts_with(&workspace.root)
        {
            // The matching bundle commit is already present in the selected workspace tree.
            continue;
        }
        let selected = backend.materialize(&entry.root, commit).and_then(|tree| {
            let observed = source_path(&entry.root)?;
            if partial && tree.commit != *commit {
                return Err(OkfError::Environment(format!(
                    "requested revision for bundle {id} did not resolve to that commit"
                )));
            }
            if !observed.starts_with(&tree.original_repository) {
                return Err(OkfError::Environment(format!(
                    "bundle {id} is outside its materialized revision"
                )));
            }
            Ok(tree)
        });
        let tree = match selected {
            Ok(tree) => tree,
            Err(error) if partial && current.primary.id.as_ref() != Some(id) => {
                unavailable.insert(id.clone(), error);
                continue;
            }
            Err(error) => return Err(error),
        };
        if let Some(previous) =
            repositories.insert(tree.repository_identity.clone(), tree.commit.clone())
            && previous != tree.commit
        {
            return Err(OkfError::Usage(
                "bundle revision selectors for one repository must agree".into(),
            ));
        }
        // One inspection commit per repository: remap already-authorized siblings,
        // without widening the examination scope to other registrations.
        let members: Vec<_> = catalog
            .entries
            .iter()
            .filter(|(member_id, member)| {
                scope.contains(*member_id)
                    && member.root.starts_with(&tree.original_repository)
                    && repository_keys
                        .get(id)
                        .is_none_or(|key| repository_keys.get(*member_id) == Some(key))
            })
            .map(|(member_id, member)| (member_id.clone(), member.root.clone()))
            .collect();
        for (member_id, source_root) in members {
            let root = mapped(&source_root, &tree);
            mappings.insert(source_root.clone(), root.clone());
            if let Some(old) = current
                .catalog
                .as_ref()
                .and_then(|c| c.entries.get(&member_id))
            {
                mappings.insert(old.root.clone(), root.clone());
            }
            let changed = catalog.entries.get_mut(&member_id).unwrap();
            let lock_divergence = changed
                .settings
                .get("remote")
                .and_then(|origin| origin.get("commit"))
                .and_then(yaml_serde::Value::as_str)
                .is_some_and(|accepted| accepted != tree.commit);
            changed.root = root.clone();
            changed.available = root.is_dir();
            if context.primary.id.as_deref() == Some(&member_id) {
                context.primary.root = root.clone();
            }
            evidence.push(SnapshotEvidence {
                bundle: Some(member_id),
                source_root,
                root,
                commit: Some(tree.commit.clone()),
                selection: "bundle-revision-inspection".into(),
                lock_divergence,
            });
        }
    }
    Ok((
        SnapshotContext {
            workspace_commit,
            context,
            selection,
            evidence,
            mappings,
        },
        unavailable,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum RepositoryKey {
    Workspace,
    Worktree(PathBuf),
    Managed(String),
}

fn repository_key(entry: &super::catalog::CatalogEntry) -> Option<RepositoryKey> {
    if !entry.overridden
        && let Some(url) = entry
            .settings
            .get("remote")
            .and_then(|origin| origin.get("url"))
            .and_then(yaml_serde::Value::as_str)
    {
        return Some(RepositoryKey::Managed(url.into()));
    }
    use crate::ports::git::{Git, RealGit};
    let anchor = entry.root.ancestors().find(|path| path.is_dir())?;
    if !anchor.ancestors().any(|path| path.join(".git").exists()) {
        return None;
    }
    let root = RealGit.worktree_root(anchor).ok()?.canonicalize().ok()?;
    Some(RepositoryKey::Worktree(root))
}

thread_local! { static ACTIVE: RefCell<Option<SnapshotContext>> = const { RefCell::new(None) }; }
/// Whether the current operation explicitly inspects a historical snapshot.
pub fn is_inspection_active() -> bool {
    ACTIVE.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|ctx| !ctx.selection.is_empty())
    })
}
pub fn active_evidence() -> Vec<SnapshotEvidence> {
    ACTIVE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|ctx| ctx.evidence.clone())
            .unwrap_or_default()
    })
}
pub struct SnapshotContextGuard {
    previous: Option<SnapshotContext>,
}
impl Drop for SnapshotContextGuard {
    fn drop(&mut self) {
        ACTIVE.with(|slot| *slot.borrow_mut() = self.previous.take());
    }
}
impl SnapshotContext {
    pub fn install(&self) -> SnapshotContextGuard {
        SnapshotContextGuard {
            previous: ACTIVE.with(|slot| slot.borrow_mut().replace(self.clone())),
        }
    }
}
/// Used by normal context resolution while a CLI read retains its snapshot guard.
pub fn active_context(path: Option<&str>, id: Option<&str>) -> Result<Option<Context>> {
    ACTIVE.with(|slot| {
        let borrowed = slot.borrow();
        let Some(snapshot) = borrowed.as_ref() else {
            return Ok(None);
        };
        if path.is_some() && id.is_some() {
            return Err(OkfError::Usage("bundle path and ID conflict".into()));
        }
        let mut context = snapshot.context.clone();
        if let Some(id) = id {
            let entry = context
                .catalog
                .as_ref()
                .ok_or_else(|| OkfError::Usage("bundle ID requires a catalog".into()))?
                .entry(id)?;
            context.primary = super::context::SelectedBundle {
                id: Some(id.into()),
                root: entry.root.clone(),
            };
        } else if let Some(path) = path {
            let original = source_path(Path::new(path))?;
            let root = snapshot
                .mappings
                .get(&original)
                .cloned()
                .unwrap_or(original);
            if context.primary.root == root
                || canonical_existing(&context.primary.root).is_ok_and(|primary| {
                    canonical_existing(&root).is_ok_and(|requested| primary == requested)
                })
            {
                return Ok(Some(context));
            }
            let entry = context
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.entry_for_root(&root));
            context.primary = super::context::SelectedBundle {
                id: entry.map(|entry| entry.id.clone()),
                root: entry.map_or(root, |entry| entry.root.clone()),
            };
        }
        Ok(Some(context))
    })
}

#[cfg(test)]
mod tests {
    use super::super::catalog::{Catalog, CatalogEntry};
    use super::super::context::SelectedBundle;
    use super::*;
    use std::cell::Cell;

    struct FakeBackend {
        from: PathBuf,
        to: PathBuf,
        calls: Cell<usize>,
    }
    impl SnapshotMaterializer for FakeBackend {
        fn materialize(&self, _root: &Path, revision: &str) -> Result<SnapshotTree> {
            self.calls.set(self.calls.get() + 1);
            Ok(SnapshotTree {
                original_repository: self.from.clone(),
                root: self.to.clone(),
                commit: revision.into(),
                repository_identity: "repo".into(),
            })
        }
    }
    fn context(root: &Path) -> Context {
        let entry = CatalogEntry {
            id: "acme.docs".into(),
            configured_root: root.join("docs"),
            root: root.join("docs"),
            overridden: false,
            available: true,
            settings: BTreeMap::new(),
        };
        Context {
            primary: SelectedBundle {
                id: Some("acme.docs".into()),
                root: root.join("docs"),
            },
            catalog: Some(Catalog {
                path: root.join("okf-catalog.yaml"),
                default_bundle: Some("acme.docs".into()),
                entries: BTreeMap::from([("acme.docs".into(), entry)]),
            }),
            config: Default::default(),
            config_path: None,
        }
    }
    fn concept_read(key: &str, bundle: Option<&str>) -> crate::query::engine::ExactRead {
        let read = crate::query::engine::ExactRead::new(key.into(), "/note")
            .unwrap()
            .with_body();
        if let Some(bundle) = bundle {
            read.with_bundle(bundle.into()).unwrap()
        } else {
            read
        }
    }

    #[test]
    fn scoped_workspace_selection_uses_historical_registration_default_and_containment() {
        use crate::ports::clock::FixedClock;
        use crate::query::engine::{
            ExaminationScope, QueryRequest, ReadSession, SelectionInput, SessionOptions,
        };
        let current = tempfile::tempdir().unwrap();
        let history = tempfile::tempdir().unwrap();
        for root in [current.path(), history.path()] {
            for dir in ["main", "archived", "another"] {
                std::fs::create_dir(root.join(dir)).unwrap();
            }
        }
        std::fs::write(
            current.path().join("okf-catalog.yaml"),
            "catalog_version: 2
default_bundle: live.missing
bundles:
  live.main: {location: {type: directory, path: main}}
",
        )
        .unwrap();
        std::fs::write(
            history.path().join("okf-catalog.yaml"),
            "catalog_version: 2
default_bundle: archive.old
bundles:
  archive.old: {location: {type: directory, path: archived}}
  archive.other: {location: {type: directory, path: another}}
",
        )
        .unwrap();
        std::fs::write(
            history.path().join("archived/note.md"),
            "# Historical default
",
        )
        .unwrap();
        std::fs::write(
            history.path().join("another/note.md"),
            "# Historical other
",
        )
        .unwrap();
        let backend = FakeBackend {
            from: current.path().canonicalize().unwrap(),
            to: history.path().canonicalize().unwrap(),
            calls: Cell::new(0),
        };
        let commit = "a".repeat(40);
        let options = |selection, scope| {
            SessionOptions::new(selection)
                .with_scope(scope)
                .with_sources(SnapshotSelection::parse(Some(commit.clone()), &[]).unwrap())
        };
        let open = |options| {
            ReadSession::open_with(
                options,
                &FixedClock("2026-11-30T12:00:00Z".into()),
                &backend,
            )
            .unwrap()
        };

        let session = open(options(
            SelectionInput::new(current.path().to_owned()),
            ExaminationScope::Catalog,
        ));
        assert_eq!(session.context().primary.id.as_deref(), Some("archive.old"));
        assert_eq!(session.snapshot_evidence().len(), 2);
        assert!(
            session
                .snapshot_evidence()
                .iter()
                .all(|source| source.commit.as_ref() == Some(&commit))
        );
        assert!(
            session
                .snapshot_evidence()
                .iter()
                .any(|source| source.bundle.as_deref() == Some("archive.other")
                    && source.source_root == backend.from.join("another"))
        );
        let result = session
            .evaluate(QueryRequest::exact(vec![
                concept_read("default", None),
                concept_read("other", Some("archive.other")),
            ]))
            .unwrap();
        assert_eq!(
            result.passages()[0].text(),
            "# Historical default
"
        );
        assert_eq!(
            result.passages()[1].text(),
            "# Historical other
"
        );

        let session = open(options(
            SelectionInput::new(current.path().to_owned()).with_bundle_id("archive.other".into()),
            ExaminationScope::Explicit(vec!["archive.old".into()]),
        ));
        assert_eq!(
            session.context().primary.id.as_deref(),
            Some("archive.other")
        );
        let result = session
            .evaluate(QueryRequest::exact(vec![
                concept_read("explicit", None),
                concept_read("scoped", Some("archive.old")),
            ]))
            .unwrap();
        assert_eq!(
            result.passages()[0].text(),
            "# Historical other
"
        );
        assert_eq!(
            result.passages()[1].text(),
            "# Historical default
"
        );

        let session = open(options(
            SelectionInput::new(current.path().join("another")),
            ExaminationScope::Primary,
        ));
        assert_eq!(
            session.context().primary.id.as_deref(),
            Some("archive.other")
        );
        let session = open(options(
            SelectionInput::new(current.path().to_owned()).with_path("another".into()),
            ExaminationScope::Primary,
        ));
        assert_eq!(
            session.context().primary.id.as_deref(),
            Some("archive.other")
        );
        std::fs::write(
            current.path().join("okf-catalog.yaml"),
            "not: [currently valid",
        )
        .unwrap();
        let result = session
            .evaluate(QueryRequest::exact(vec![concept_read("path", None)]))
            .unwrap();
        assert_eq!(
            result.passages()[0].text(),
            "# Historical other
"
        );
    }

    fn git(root: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(root: &Path) -> String {
        git(
            root,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
        );
        git(root, &["rev-parse", "HEAD"])
    }

    #[test]
    fn same_worktree_conflicts_are_invalid_even_when_a_requested_commit_is_missing() {
        use crate::query::engine::{ExaminationScope, ReadSession, SelectionInput, SessionOptions};
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join("left")).unwrap();
        std::fs::create_dir(repo.join("right")).unwrap();
        std::fs::write(
            repo.join("left/note.md"),
            "# Left
",
        )
        .unwrap();
        std::fs::write(
            repo.join("right/note.md"),
            "# Right
",
        )
        .unwrap();
        std::fs::write(
            repo.join("okf-catalog.yaml"),
            "catalog_version: 2
default_bundle: demo.left
bundles:
  demo.left: {location: {type: directory, path: left}}
  demo.right: {location: {type: directory, path: right}}
",
        )
        .unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "."]);
        let available = commit(&repo);
        let absent = "f".repeat(available.len());
        for (first, second) in [(&available, &absent), (&absent, &available)] {
            let sources = SnapshotSelection::parse(
                None,
                &[format!("demo.left={first}"), format!("demo.right={second}")],
            )
            .unwrap();
            let options = SessionOptions::new(
                SelectionInput::new(repo.clone()).with_cache_root(dir.path().join("cache")),
            )
            .with_sources(sources)
            .with_scope(ExaminationScope::Catalog);
            let error = ReadSession::open(options).unwrap_err();
            assert!(
                matches!(error, OkfError::Usage(message) if message.contains("for one repository must agree"))
            );
            assert!(!dir.path().join("cache").exists());
        }
    }

    #[test]
    fn scoped_bundle_revision_retains_an_independently_versioned_nested_worktree() {
        use crate::query::engine::{
            ExaminationScope, QueryRequest, ReadSession, SelectionInput, SessionOptions,
        };
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let nested = repo.join("nested");
        std::fs::create_dir_all(repo.join("main")).unwrap();
        std::fs::create_dir_all(nested.join("notes")).unwrap();
        std::fs::write(
            repo.join("main/note.md"),
            "# Old primary
",
        )
        .unwrap();
        std::fs::write(
            nested.join("notes/note.md"),
            "# Independent nested
",
        )
        .unwrap();
        std::fs::write(
            repo.join("okf-catalog.yaml"),
            "catalog_version: 2
default_bundle: demo.main
bundles:
  demo.main: {location: {type: directory, path: main}}
  demo.nested: {location: {type: directory, path: nested/notes}}
",
        )
        .unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "okf-catalog.yaml", "main"]);
        let old = commit(&repo);
        git(&nested, &["init", "-q"]);
        git(&nested, &["add", "notes"]);
        commit(&nested);
        std::fs::write(
            repo.join("main/note.md"),
            "# New primary
",
        )
        .unwrap();

        let sources = SnapshotSelection::parse(None, &[format!("demo.main={old}")]).unwrap();
        let options = SessionOptions::new(
            SelectionInput::new(repo).with_cache_root(dir.path().join("cache")),
        )
        .with_scope(ExaminationScope::Catalog)
        .with_sources(sources);
        struct Forwarding;
        impl SnapshotMaterializer for Forwarding {
            fn materialize(&self, root: &Path, revision: &str) -> Result<SnapshotTree> {
                LocalObjects.materialize(root, revision)
            }
            fn materialize_in(
                &self,
                root: &Path,
                revision: &str,
                cache: Option<&Path>,
            ) -> Result<SnapshotTree> {
                LocalObjects.materialize_in(root, revision, cache)
            }
        }
        let session = ReadSession::open_with(
            options,
            &crate::ports::clock::FixedClock("2026-11-30T12:00:00Z".into()),
            &Forwarding,
        )
        .unwrap();
        let nested_member = session
            .bundles()
            .iter()
            .find(|member| member.id() == Some("demo.nested"))
            .unwrap();
        assert_eq!(nested_member.version(), Some("working-tree"));
        let result = session
            .evaluate(QueryRequest::exact(vec![
                concept_read("old", None),
                concept_read("nested", Some("demo.nested")),
            ]))
            .unwrap();
        assert_eq!(
            result.passages()[0].text(),
            "# Old primary
"
        );
        assert_eq!(
            result.passages()[1].text(),
            "# Independent nested
"
        );
    }

    #[test]
    fn selectors_require_full_commit_and_unique_names() {
        assert!(SnapshotSelection::parse(None, &["acme.docs=main".into()]).is_err());
        assert!(SnapshotSelection::parse(None, &[format!("plain={}", "a".repeat(40))]).is_err());
        assert!(
            SnapshotSelection::parse(
                None,
                &[
                    format!("acme.docs={}", "a".repeat(40)),
                    format!("acme.docs={}", "b".repeat(40))
                ]
            )
            .is_err()
        );
        assert!(SnapshotSelection::parse(Some("-bad".into()), &[]).is_err());
        assert!(SnapshotSelection::parse(None, &[format!("acme.docs={}", "a".repeat(40))]).is_ok());
    }
    #[test]
    fn explicit_revision_requires_examination_scope() {
        let dir = tempfile::tempdir().unwrap();
        let backend = FakeBackend {
            from: dir.path().into(),
            to: dir.path().join("old"),
            calls: Cell::new(0),
        };
        let request =
            SnapshotSelection::parse(None, &[format!("other.docs={}", "a".repeat(40))]).unwrap();
        assert!(prepare_with(&context(dir.path()), request, &[], &backend).is_err());
        assert_eq!(backend.calls.get(), 0);
    }
    #[test]
    fn installed_context_remaps_original_paths_and_restores_after_drop() {
        let dir = tempfile::tempdir().unwrap();
        let old = tempfile::tempdir().unwrap();
        std::fs::create_dir(old.path().join("docs")).unwrap();
        let ctx = context(dir.path());
        let backend = FakeBackend {
            from: dir.path().into(),
            to: old.path().into(),
            calls: Cell::new(0),
        };
        let request =
            SnapshotSelection::parse(None, &[format!("acme.docs={}", "a".repeat(40))]).unwrap();
        let resolved = prepare_with(&ctx, request, &[], &backend).unwrap();
        assert_eq!(resolved.context.primary.root, old.path().join("docs"));
        {
            let _guard = resolved.install();
            let active = active_context(Some(ctx.primary.root.to_str().unwrap()), None)
                .unwrap()
                .unwrap();
            assert_eq!(active.primary.root, old.path().join("docs"));
            assert_eq!(active.catalog.unwrap().path, ctx.catalog.unwrap().path);
            assert!(!resolved.evidence[0].lock_divergence);
        }
        assert!(active_context(None, None).unwrap().is_none());
    }
    #[test]
    fn workspace_uses_historical_registration_without_upstream_discovery() {
        let current = tempfile::tempdir().unwrap();
        let history = tempfile::tempdir().unwrap();
        std::fs::create_dir(history.path().join("old-docs")).unwrap();
        std::fs::write(history.path().join("okf-catalog.yaml"),"catalog_version: 2\ndefault_bundle: acme.docs\nbundles:\n  acme.docs:\n    location: {type: directory, path: old-docs}\n").unwrap();
        let ctx = context(current.path());
        let backend = FakeBackend {
            from: current.path().into(),
            to: history.path().into(),
            calls: Cell::new(0),
        };
        let result = prepare_with(
            &ctx,
            SnapshotSelection {
                workspace_revision: Some("a".repeat(40)),
                bundle_revisions: BTreeMap::new(),
            },
            &[],
            &backend,
        )
        .unwrap();
        assert_eq!(result.context.primary.root, history.path().join("old-docs"));
        assert_eq!(
            result.context.catalog.unwrap().path,
            history.path().join("okf-catalog.yaml")
        );
    }
}
