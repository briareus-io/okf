//! Stage whole-concept transfer through the same guarded changesets used by ordinary writes.
use super::{Item, Write, conflict, digest};
use crate::bundle::settings;
use crate::error::{FailureReason, OkfError, Result};
use crate::model::concept::ConceptId;
use crate::mutate::changeset::{self, ChangeSet, Operation, Plan};
use crate::mutate::transaction;
use crate::parse::writer::assemble;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Check destination preimages against the guarded snapshot used for apply.
pub(super) fn prepare(root: &Path, writes: &[Write]) -> Result<Plan> {
    let mut expected = BTreeMap::new();
    let mut operations = Vec::with_capacity(writes.len());
    for write in writes {
        let path = &write.destination;
        let id = ConceptId::parse(path)?;
        if id.as_str().trim_start_matches('/') != path {
            return Err(OkfError::Usage(format!("noncanonical destination: {path}")));
        }
        let relative = PathBuf::from(format!("{path}.md"));
        if expected.insert(relative, write.before.as_deref()).is_some() {
            return Err(OkfError::Usage(format!("duplicate destination: {path}")));
        }
        // Verification applies to a specific document. Generated timestamps would also
        // change between preview and apply because the edit writer refreshes them.
        if write.metadata.contains_key("verified") || write.metadata.contains_key("generated") {
            return Err(OkfError::Usage(format!(
                "transfer cannot supply verified or generated metadata for {path}"
            )));
        }
        let yaml = yaml_serde::to_string(&write.metadata)
            .map_err(|e| OkfError::Yaml(format!("cannot serialize {path}: {e}")))?;
        let content = assemble(&yaml, &write.body);
        operations.push(if write.before.is_some() {
            Operation::Replace {
                path: path.clone(),
                content,
            }
        } else {
            Operation::Create {
                path: path.clone(),
                content,
            }
        });
    }

    let _gate = settings::load_for(root)?
        .1
        .is_some()
        .then(transaction::strengthen_ontology_gate);
    let plan = changeset::prepare(
        root,
        &ChangeSet {
            version: 1,
            operations,
        },
    )?;
    // Compare every intended write, even if the staged edit happened to be a no-op.
    for (path, before) in expected {
        if plan.baseline_bytes(&path) != before.map(str::as_bytes) {
            return Err(OkfError::classified(
                FailureReason::BaselineConflict,
                format!(
                    "destination {} changed during transfer planning",
                    path.display()
                ),
            ));
        }
    }
    Ok(plan)
}

/// Roll back only a journal matching this transfer's exact file images.
pub(super) fn recover(plan: &super::Plan) -> Result<()> {
    recover_items(&plan.destination, &plan.items)
}

fn recover_items(root: &Path, items: &[Item]) -> Result<()> {
    transaction::recover_with_check(root, |changes, external| {
        let expected: BTreeMap<_, _> = items
            .iter()
            .filter(|item| item.before_digest != item.after_digest)
            .map(|item| (PathBuf::from(format!("{}.md", item.destination)), item))
            .collect();
        if external.is_some()
            || expected.len() != changes.len()
            || !changes.iter().all(|change| {
                expected.get(&change.path).is_some_and(|item| {
                    change.before.as_deref().map(digest) == item.before_digest
                        && change.after.as_deref().map(digest) == item.after_digest
                })
            })
        {
            return Err(conflict(
                "destination journal differs from pending transfer; inspect it before changeset recovery",
            ));
        }
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_leaves_unrelated_transaction_intact_even_with_same_destination() {
        let root = tempfile::tempdir().unwrap();
        let journal = root.path().join(transaction::JOURNAL);
        let path = root.path().join("note.md");
        std::fs::create_dir(&journal).unwrap();
        std::fs::write(&path, "other").unwrap();
        let changes = [transaction::FileChange {
            path: "note.md".into(),
            before: None,
            after: Some(b"other".to_vec()),
        }];
        std::fs::write(
            journal.join("manifest.json"),
            serde_json::to_vec(&changes).unwrap(),
        )
        .unwrap();
        let mut item = Item {
            action: super::super::Action::Create,
            source: "personal:note".into(),
            source_digest: digest(b"source"),
            destination: "note".into(),
            instructions: None,
            before_digest: None,
            after_digest: Some(digest(b"planned")),
            diff: None,
        };
        let error = recover_items(root.path(), std::slice::from_ref(&item)).unwrap_err();
        assert_eq!(error.reason(), Some(FailureReason::BaselineConflict));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "other");
        assert!(journal.exists());

        item.after_digest = Some(digest(b"other"));
        recover_items(root.path(), &[item]).unwrap();
        assert!(!path.exists());
        assert!(!journal.exists());
    }

    #[test]
    fn detects_stale_destination_even_when_replacement_would_be_a_noop() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("note.md");
        let current = "---\ntype: Note\n---\nHello\n";
        std::fs::write(&path, current).unwrap();
        let mut write = Write {
            destination: "note".into(),
            metadata: yaml_serde::from_str("type: Note").unwrap(),
            body: "Hello\n".into(),
            before: Some(current.to_owned()),
        };
        let plan = prepare(root.path(), std::slice::from_ref(&write)).unwrap();
        assert!(plan.changes.is_empty());

        write.before = Some(current.replace("Hello", "Old"));
        let error = prepare(root.path(), &[write]).err().unwrap();
        assert_eq!(error.reason(), Some(FailureReason::BaselineConflict));
        assert_eq!(std::fs::read_to_string(path).unwrap(), current);
    }
}
