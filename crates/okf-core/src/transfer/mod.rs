//! Reconcile a named transfer against its last accepted whole-concept baseline.
//! Only a newly reconstructed changeset can mutate the destination.

mod changes;
mod mapping;
mod state;

use crate::{
    error::{FailureReason, OkfError, Result},
    fingerprint::canonicalize::sha256_hex as digest,
    mutate::{changeset, transaction},
    query::evidence::{DecodeLimits, decode_json},
};
use serde::{Deserialize, Serialize};

use state::{Ledger, Sidecars};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Resolve a named saved query to complete endpoint documents in the given source.
pub type Select =
    fn(&crate::bundle::context::Context, &str) -> Result<Vec<crate::model::concept::Concept>>;

struct Inputs {
    name: String,
    destination: PathBuf,
    sources: Vec<PathBuf>,
    items: Vec<Mapped>,
}

struct Mapped {
    source: String,
    source_digest: String,
    destination: String,
    metadata: yaml_serde::Mapping,
    body: Option<String>,
    instructions: Option<PathBuf>,
}

struct Write {
    destination: String,
    metadata: yaml_serde::Mapping,
    body: String,
    before: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Create,
    Update,
    Unchanged,
    Conflict,
    Review,
    Synthesize,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub action: Action,
    pub source: String,
    pub source_digest: String,
    pub destination: String,
    pub instructions: Option<PathBuf>,
    pub before_digest: Option<String>,
    pub after_digest: Option<String>,
    pub diff: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub kind: String,
    pub schema_version: u8,
    pub spec: PathBuf,
    pub spec_digest: String,
    pub name: String,
    pub destination: PathBuf,
    pub candidates: Option<PathBuf>,
    pub candidates_digest: Option<String>,
    pub ledger_digest: Option<String>,
    pub base_digest: String,
    pub blocked: bool,
    pub items: Vec<Item>,
    pub digest: String,
}

impl Plan {
    fn seal(&mut self) -> Result<()> {
        self.digest.clear();
        self.digest =
            digest(&serde_json::to_vec(self).map_err(|e| OkfError::Internal(e.to_string()))?);
        Ok(())
    }

    fn check(&mut self, expected: &str) -> Result<()> {
        let saved = std::mem::take(&mut self.digest);
        self.seal()?;
        if self.digest != saved || self.digest != expected {
            return Err(conflict(
                "transfer digest differs from reviewed plan or --expect",
            ));
        }
        if self.kind != "transfer-plan" || self.schema_version != 1 || self.blocked {
            return Err(OkfError::usage(
                "expected an unblocked transfer plan version 1",
            ));
        }
        Ok(())
    }
}

fn conflict(message: &str) -> OkfError {
    OkfError::classified(FailureReason::BaselineConflict, message)
}

fn concept(root: &Path, id: &str) -> Result<Option<Vec<u8>>> {
    let path = transaction::checked_path(root, Path::new(&format!("{id}.md")))?;
    transaction::read_optional(&path)
}

fn reconcile(
    inputs: Vec<Mapped>,
    root: &Path,
    ledger: &Ledger,
    spec_digest: &str,
    mut candidates: BTreeMap<String, String>,
) -> Result<(Vec<Item>, Vec<Write>)> {
    let mut items = BTreeMap::new();
    let mut writes = Vec::new();
    for mapped in inputs {
        let id = mapped.destination;
        let before = concept(root, &id)?;
        let before_digest = before.as_deref().map(digest);
        let old = ledger.entries.get(&id);
        let mut action = match (old, before_digest.as_ref()) {
            (None, None) => Action::Create,
            (None, Some(_)) => Action::Conflict,
            (Some(_), None) => Action::Review,
            (Some(entry), Some(current))
                if entry.destination_digest != *current || entry.source != mapped.source =>
            {
                Action::Conflict
            }
            (Some(entry), Some(_))
                if entry.source_digest == mapped.source_digest
                    && ledger.spec_digest == spec_digest =>
            {
                Action::Unchanged
            }
            (Some(_), Some(_)) => Action::Update,
        };
        if matches!(action, Action::Create | Action::Update) {
            if let Some(body) = mapped.body.or_else(|| candidates.remove(&id)) {
                writes.push(Write {
                    destination: id.clone(),
                    metadata: mapped.metadata,
                    body,
                    before: before.map(String::from_utf8).transpose().map_err(|e| {
                        OkfError::usage(format!("destination {id} is not UTF-8: {e}"))
                    })?,
                });
            } else {
                action = Action::Synthesize;
            }
        }
        let item = Item {
            action,
            source: mapped.source,
            source_digest: mapped.source_digest,
            destination: id.clone(),
            instructions: mapped.instructions,
            after_digest: before_digest.clone(),
            before_digest,
            diff: None,
        };
        if items.insert(id.clone(), item).is_some() {
            return Err(OkfError::usage(format!(
                "multiple transfer inputs target {id}"
            )));
        }
    }
    if let Some(id) = candidates.keys().next() {
        return Err(OkfError::usage(format!("unexpected candidate for {id}")));
    }
    for (id, entry) in &ledger.entries {
        if !items.contains_key(id) {
            items.insert(
                id.clone(),
                Item {
                    action: Action::Review,
                    destination: id.clone(),
                    source: entry.source.clone(),
                    source_digest: entry.source_digest.clone(),
                    instructions: None,
                    before_digest: concept(root, id)?.as_deref().map(digest),
                    after_digest: None,
                    diff: None,
                },
            );
        }
    }
    Ok((items.into_values().collect(), writes))
}

fn attach_changes(items: &mut [Item], prepared: &changeset::Plan) -> Result<()> {
    for change in &prepared.changes {
        let id = change
            .path
            .to_str()
            .and_then(|p| p.strip_suffix(".md"))
            .ok_or_else(|| OkfError::usage("unexpected non-concept transfer change"))?;
        let index = items
            .binary_search_by(|item| item.destination.as_str().cmp(id))
            .map_err(|_| OkfError::usage(format!("unexpected transfer change to {id}")))?;
        let item = &mut items[index];
        if !matches!(item.action, Action::Create | Action::Update)
            || item.before_digest != change.before.as_deref().map(digest)
        {
            return Err(conflict("destination changed during transfer planning"));
        }
        let after = change
            .after
            .as_deref()
            .ok_or_else(|| OkfError::usage("transfer cannot remove concepts"))?;
        item.after_digest = Some(digest(after));
        item.diff = Some(crate::render::diff::preview_diff(
            &change.path,
            &String::from_utf8_lossy(change.before.as_deref().unwrap_or_default()),
            &String::from_utf8_lossy(after),
        ));
    }
    Ok(())
}

struct Prepared {
    plan: Plan,
    changes: Option<changeset::Plan>,
    // Exclude cooperating writers through the last destination and ledger write.
    _sources: Vec<transaction::ReaderGuard>,
}

fn prepare(
    spec: &Path,
    candidates: Option<&Path>,
    output_path: Option<&Path>,
    kind: &str,
    select: Select,
) -> Result<Prepared> {
    let spec = spec.canonicalize()?;
    let state = Sidecars::new(&spec);
    state.ensure_idle()?;
    let spec_digest = digest(&fs::read(&spec)?);
    let sources = mapping::sources(&spec)?;
    let readers = transaction::reader_locks(&sources)?;
    let inputs = mapping::load(&spec, select)?;
    if inputs.sources != sources || digest(&fs::read(&spec)?) != spec_digest {
        return Err(conflict("transfer sources changed during selection"));
    }
    state.check_paths(&inputs, output_path)?;
    let guards = transaction::reader_locks(std::slice::from_ref(&inputs.destination))?;
    let (ledger, ledger_digest) = state.load(&inputs)?;
    let candidates = candidates.map(Path::canonicalize).transpose()?;
    let raw = candidates.as_ref().map(fs::read).transpose()?;
    let bodies = raw
        .as_deref()
        .map(|bytes| {
            decode_json(bytes, DecodeLimits::default()).and_then(|value| {
                serde_json::from_value(value).map_err(|e| OkfError::usage(e.to_string()))
            })
        })
        .transpose()
        .map_err(|e| OkfError::usage(format!("invalid transfer candidates: {e}")))?
        .unwrap_or_default();
    let (mut items, writes) = reconcile(
        inputs.items,
        &inputs.destination,
        &ledger,
        &spec_digest,
        bodies,
    )?;
    drop(guards);
    let blocked = items.iter().any(|item| {
        matches!(
            item.action,
            Action::Review | Action::Conflict | Action::Synthesize
        )
    });
    let prepared = if blocked || writes.is_empty() {
        None
    } else {
        let set = changes::prepare(&inputs.destination, &writes)?;
        attach_changes(&mut items, &set)?;
        Some(set)
    };
    let base_digest = match &prepared {
        Some(set) => set.base_digest.clone(),
        None => changeset::digest_read_only(&inputs.destination)?,
    };
    let mut plan = Plan {
        kind: kind.into(),
        schema_version: 1,
        spec,
        spec_digest,
        name: inputs.name,
        destination: inputs.destination,
        candidates,
        candidates_digest: raw.as_deref().map(digest),
        ledger_digest,
        base_digest,
        blocked,
        items,
        digest: String::new(),
    };
    plan.seal()?;
    Ok(Prepared {
        plan,
        changes: prepared,
        _sources: readers,
    })
}

/// Validate the specification and current mappings. Conflicts remain visible in status.
pub fn validate(spec: &Path, select: Select) -> Result<()> {
    prepare(spec, None, None, "transfer-validate", select)?;
    Ok(())
}

/// Inspect transfer drift without writing a plan.
pub fn status(spec: &Path, select: Select) -> Result<Plan> {
    Ok(prepare(spec, None, None, "transfer-status", select)?.plan)
}

/// Save a reviewable plan without replacing an existing file.
pub fn plan(spec: &Path, candidates: Option<&Path>, output: &Path, select: Select) -> Result<Plan> {
    let prepared = prepare(spec, candidates, Some(output), "transfer-plan", select)?;
    state::save_new(output, &prepared.plan)?;
    Ok(prepared.plan)
}

/// Rebuild a reviewed plan before applying its destination changes and accepting the baseline.
pub fn apply(plan: &Path, expect: &str, select: Select) -> Result<(PathBuf, &'static str)> {
    let mut saved: Plan = state::read_json(plan)?;
    saved.check(expect)?;
    let _lock = state::lock(&saved.spec)?;
    let prepared = prepare(
        &saved.spec,
        saved.candidates.as_deref(),
        None,
        "transfer-plan",
        select,
    )?;
    let current = &prepared.plan;
    if current != &saved {
        return Err(conflict(
            "transfer inputs changed since review; generate a fresh plan",
        ));
    }
    let outcome = match prepared.changes {
        None => "unchanged",
        Some(set) => {
            Sidecars::new(&current.spec).apply(current, set)?;
            "applied"
        }
    };

    Ok((saved.spec, outcome))
}

/// Reconcile interrupted writes against both recorded destination images.
pub fn recover(spec: &Path) -> Result<(PathBuf, &'static str)> {
    let spec = spec.canonicalize()?;
    let _lock = state::lock(&spec)?;
    let outcome = Sidecars::new(&spec).recover(&spec)?;
    Ok((spec, outcome))
}
