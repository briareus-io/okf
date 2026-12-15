//! Private operator-side state. Persist intent before committing a destination
//! changeset. A crash leaves enough evidence to finish or discard the ledger update.
use super::{Inputs, Plan, concept, conflict, digest, mapping};
use crate::{
    bundle::remote,
    error::{FailureReason, OkfError, Result},
    mutate::{changeset, transaction},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Ledger {
    schema_version: u8,
    name: String,
    destination: PathBuf,
    pub(super) spec_digest: String,
    pub(super) entries: BTreeMap<String, Entry>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub(super) source: String,
    pub(super) source_digest: String,
    pub(super) destination_digest: String,
}

impl Ledger {
    fn accepted(plan: &Plan) -> Result<Self> {
        let mut entries = BTreeMap::new();
        for item in &plan.items {
            let entry = Entry {
                source: item.source.clone(),
                source_digest: item.source_digest.clone(),
                destination_digest: item
                    .after_digest
                    .clone()
                    .ok_or_else(|| OkfError::usage("missing transfer after-image"))?,
            };
            entries.insert(item.destination.clone(), entry);
        }
        Ok(Self {
            schema_version: 1,
            name: plan.name.clone(),
            destination: plan.destination.clone(),
            spec_digest: plan.spec_digest.clone(),
            entries,
        })
    }
}

pub(super) struct Sidecars {
    ledger: PathBuf,
    pending: PathBuf,
}

impl Sidecars {
    pub(super) fn new(spec: &Path) -> Self {
        Self {
            ledger: spec.with_added_extension("ledger.json"),
            pending: spec.with_added_extension("pending.json"),
        }
    }

    pub(super) fn check_paths(&self, inputs: &Inputs, output: Option<&Path>) -> Result<()> {
        // Reserve the entire sidecar namespace, including on case-insensitive volumes.
        if let Some(name) = output.and_then(Path::file_name) {
            let name = name.to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".ledger.json") || name.ends_with(".pending.json") {
                return Err(OkfError::usage(
                    "plan output would collide with transfer state; .ledger.json and .pending.json are reserved",
                ));
            }
        }
        for path in [Some(self.ledger.as_path()), Some(&self.pending), output]
            .into_iter()
            .flatten()
        {
            let resolved = parent(path)?.canonicalize()?.join(
                path.file_name()
                    .ok_or_else(|| OkfError::usage("missing transfer filename"))?,
            );
            if resolved.starts_with(&inputs.destination)
                || inputs.sources.iter().any(|root| resolved.starts_with(root))
            {
                return Err(OkfError::usage(
                    "keep the specification, ledger and plan outside the participating bundles",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn ensure_idle(&self) -> Result<()> {
        if regular(&self.pending)? {
            return Err(OkfError::usage(
                "interrupted transfer; run okf transfer recover first",
            ));
        }
        Ok(())
    }

    pub(super) fn load(&self, inputs: &Inputs) -> Result<(Ledger, Option<String>)> {
        if !regular(&self.ledger)? {
            return Ok((
                Ledger {
                    schema_version: 1,
                    name: inputs.name.clone(),
                    destination: inputs.destination.clone(),
                    spec_digest: String::new(),
                    entries: BTreeMap::new(),
                },
                None,
            ));
        }
        let bytes = fs::read(&self.ledger)?;
        let ledger: Ledger = parse(&bytes, &self.ledger)?;
        if ledger.schema_version != 1
            || ledger.name != inputs.name
            || ledger.destination != inputs.destination
        {
            return Err(OkfError::usage(
                "transfer ledger identity differs from the specification",
            ));
        }
        Ok((ledger, Some(digest(&bytes))))
    }

    pub(super) fn apply(&self, plan: &Plan, set: changeset::Plan) -> Result<()> {
        remote::ensure_writable(&self.ledger)?;
        let ledger = Ledger::accepted(plan)?;
        save_new(&self.pending, plan)?;
        transaction::reset_publication_evidence();
        if let Err(error) = changeset::apply(&plan.destination, set, Some(&plan.base_digest)) {
            // A rejected baseline may already differ from both recorded images.
            // Only a possible commit or incomplete rollback needs recovery.
            if matches!(
                transaction::publication_evidence(),
                transaction::PublicationEvidence::None
                    | transaction::PublicationEvidence::NotPublished
            ) {
                self.clear()?;
            }
            return Err(error);
        }
        self.finish(plan, &ledger)
    }

    fn finish(&self, plan: &Plan, next: &Ledger) -> Result<()> {
        let current = transaction::read_optional(&self.ledger)?;
        if current.as_deref().map(digest) == plan.ledger_digest {
            save(&self.ledger, next, true)?;
        } else if read_json::<Ledger>(&self.ledger)? != *next {
            return Err(conflict("transfer ledger changed during execution"));
        }
        self.clear()
    }

    fn clear(&self) -> Result<()> {
        fs::remove_file(&self.pending)?;
        sync_parent(&self.pending)
    }

    pub(super) fn recover(&self, spec: &Path) -> Result<&'static str> {
        if !regular(&self.pending)? {
            return Ok("no-pending-transfer");
        }
        remote::ensure_writable(&self.pending)?;
        let mut plan: Plan = read_json(&self.pending)?;
        let expected = plan.digest.clone();
        plan.check(&expected)?;
        if plan.spec != spec
            || plan.destination != mapping::destination(spec)?
            || digest(&fs::read(spec)?) != plan.spec_digest
        {
            return Err(conflict(
                "restore the original transfer specification and destination before recovery",
            ));
        }
        let next = Ledger::accepted(&plan)?;
        super::changes::recover(&plan)?;
        let _guard = transaction::reader_locks(std::slice::from_ref(&plan.destination))?;
        let (mut before, mut after) = (true, true);
        for item in &plan.items {
            let current = concept(&plan.destination, &item.destination)?
                .as_deref()
                .map(digest);
            before &= current == item.before_digest;
            after &= current == item.after_digest;
        }
        if after {
            self.finish(&plan, &next)?;
            Ok("completed")
        } else if before
            && transaction::read_optional(&self.ledger)?
                .as_deref()
                .map(digest)
                == plan.ledger_digest
        {
            self.clear()?;
            Ok("rolled-back")
        } else {
            Err(conflict(
                "transfer state matches neither baseline; inspect pending plan and destination",
            ))
        }
    }
}

pub(super) fn lock(spec: &Path) -> Result<File> {
    let file = File::open(spec)?;
    file.try_lock().map_err(|e| {
        OkfError::classified(
            FailureReason::LockBusy,
            format!("cannot lock transfer specification: {e}"),
        )
    })?;
    Ok(file)
}

fn regular(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() => Ok(true),
        Ok(_) => Err(OkfError::usage(format!(
            "expected a regular file at {}",
            path.display()
        ))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    parse(&fs::read(path)?, path)
}

fn parse<T: DeserializeOwned>(bytes: &[u8], path: &Path) -> Result<T> {
    serde_json::from_slice(bytes)
        .map_err(|e| OkfError::usage(format!("invalid transfer file {}: {e}", path.display())))
}

fn parent(path: &Path) -> Result<&Path> {
    match path.parent() {
        Some(p) if p.as_os_str().is_empty() => Ok(Path::new(".")),
        Some(p) => Ok(p),
        None => Err(OkfError::usage("transfer path needs a parent directory")),
    }
}

fn sync_parent(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(parent(path)?)?.sync_all()?;
    Ok(())
}

pub(super) fn save_new(path: &Path, value: &Plan) -> Result<()> {
    save(path, value, false)
}

fn save(path: &Path, value: &impl Serialize, replace: bool) -> Result<()> {
    remote::ensure_writable(path)?;
    let mut staging = tempfile::NamedTempFile::new_in(parent(path)?)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| OkfError::Internal(e.to_string()))?;
    staging.write_all(&bytes)?;
    staging.as_file().sync_all()?;
    let result = if replace {
        staging.persist(path)
    } else {
        staging.persist_noclobber(path)
    };
    result.map_err(|e| {
        OkfError::io_with(
            format!("cannot save transfer file {}", path.display()),
            e.error,
        )
    })?;
    sync_parent(path)
}

#[cfg(test)]
mod tests {
    use super::super::prepare;
    use super::*;

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("dst")).unwrap();
        fs::write(
            root.join("src/note.md"),
            "---\ntype: Note\n---\nPublished\n",
        )
        .unwrap();
        let spec = root.join("rules.yaml");
        fs::write(&spec, "version: 1\nname: notes\nsources: [{bundle: src}]\ndestination: {bundle: dst}\nmappings: [{mode: copy}]\n").unwrap();
        (dir, spec)
    }

    #[test]
    fn plan_output_cannot_claim_current_or_neighboring_transfer_state() {
        let (_dir, spec) = fixture();
        let inputs = mapping::load(&spec, |_, _| unreachable!()).unwrap();
        let state = Sidecars::new(&spec);
        for name in [
            "RULES.YAML.LEDGER.JSON",
            "rules.yaml.Pending.Json",
            "other.yaml.pending.json",
        ] {
            let output = spec.with_file_name(name);
            assert!(state.check_paths(&inputs, Some(&output)).is_err());
            assert!(!output.exists());
        }
    }

    #[test]
    fn destination_drift_before_commit_does_not_leave_unrecoverable_intent() {
        let (_dir, spec) = fixture();
        let prepared = prepare(&spec, None, None, "transfer-plan", |_, _| unreachable!()).unwrap();
        let state = Sidecars::new(&spec);
        let target = prepared.plan.destination.join("note.md");
        fs::write(&target, "Independent edit").unwrap();

        let error = state
            .apply(&prepared.plan, prepared.changes.unwrap())
            .unwrap_err();

        assert_eq!(error.reason(), Some(FailureReason::BaselineConflict));
        assert_eq!(fs::read_to_string(target).unwrap(), "Independent edit");
        assert!(!state.pending.exists());
        assert!(!state.ledger.exists());
    }

    #[test]
    fn interrupted_ledger_write_preserves_recoverable_intent_after_commit() {
        let (_dir, spec) = fixture();
        let prepared = prepare(&spec, None, None, "transfer-plan", |_, _| unreachable!()).unwrap();
        let state = Sidecars::new(&spec);
        fs::write(&state.ledger, "Concurrent change").unwrap();

        assert!(
            state
                .apply(&prepared.plan, prepared.changes.unwrap())
                .is_err()
        );
        assert!(prepared.plan.destination.join("note.md").exists());
        assert!(state.pending.exists());
        assert_eq!(
            fs::read_to_string(&state.ledger).unwrap(),
            "Concurrent change"
        );

        fs::remove_file(&state.ledger).unwrap();
        assert_eq!(state.recover(&spec).unwrap(), "completed");
        assert!(!state.pending.exists());
        assert!(state.ledger.exists());
    }
}
