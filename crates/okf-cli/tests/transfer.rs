//! Exercise transfer through the public command line in independent workspaces.
mod common;

use assert_cmd::Command;
use serde_json::Value;
use std::{fs, path::Path};

const SPEC: &str = "rules/report.yaml";
const LEDGER: &str = "rules/report.yaml.ledger.json";
const SOURCE: &str = "personal/week.md";
const TARGET: &str = "portfolio/projects/atlas.md";
const NOTE: &str = "---\ntype: ProjectUpdate\nproject_id: atlas\nreported_status: green\ntags: [final]\nprivate: confidential\n---\nFirst release.\n";
const RULES: &str = "version: 1
name: reporting
sources:
  - bundle: ../personal
    query: approved
destination: {bundle: ../portfolio, directory: projects}
mappings:
  - from: ProjectUpdate
    to: ProjectStatus
    identity: {field: project_id}
    fields:
      project_status: {from: reported_status, values: {green: on-track, red: blocked}}
";

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for path in ["personal", "portfolio", "rules"] {
        fs::create_dir(root.join(path)).unwrap();
    }
    fs::write(root.join(SPEC), RULES).unwrap();
    fs::write(root.join(SOURCE), NOTE).unwrap();
    fs::write(
        root.join("personal/draft.md"),
        NOTE.replace("final", "draft").replace("atlas", "secret"),
    )
    .unwrap();
    fs::write(
        root.join("personal/okf-bundle.yaml"),
        "manifest_version: 1
settings:
  query_presets:
    finalized:
      operations: [list]
      query: {tag: final}
  saved_queries:
    approved:
      from: {list: {preset: finalized}}
",
    )
    .unwrap();
    fs::write(
        root.join("personal/ontology.yaml"),
        "okf_ontology: '0.1'
concepts:
  ProjectUpdate:
    fields:
      project_id: {type: string}
      reported_status: {type: string}
      private: {type: string}
",
    )
    .unwrap();
    fs::write(
        root.join("portfolio/ontology.yaml"),
        "okf_ontology: '0.1'
concepts:
  ProjectStatus:
    fields:
      project_status: {type: string, required: true}
",
    )
    .unwrap();
    dir
}

fn transfer(root: &Path, args: &[&str]) -> Command {
    invoke(root, "transfer", args)
}

fn invoke(root: &Path, name: &str, args: &[&str]) -> Command {
    let mut cmd = common::okf();
    cmd.current_dir(root)
        .env_remove("OKF_BUNDLE")
        .env_remove("OKF_CATALOG")
        .env_remove("OKF_CATALOG_OVERRIDES")
        .env_remove("OKF_SETTINGS_OVERRIDES")
        .arg(name)
        .args(args);
    cmd
}

fn plan(root: &Path, path: &str, extra: &[&str]) -> Value {
    transfer(root, &["plan", SPEC, "--output", path])
        .args(extra)
        .assert()
        .success();
    serde_json::from_slice(&fs::read(root.join(path)).unwrap()).unwrap()
}

fn apply(root: &Path, path: &str, reviewed: &Value) -> Command {
    transfer(
        root,
        &[
            "apply",
            path,
            "--expect",
            reviewed["digest"].as_str().unwrap(),
        ],
    )
}

fn assert_action(record: &Value, action: &str, blocked: bool) {
    let items = record["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{record}");
    assert_eq!(items[0]["destination"], "projects/atlas");
    assert_eq!(items[0]["action"], action);
    assert_eq!(record["blocked"], blocked);
}

fn first_transfer(root: &Path) {
    let reviewed = plan(root, "create.json", &[]);
    assert_action(&reviewed, "create", false);
    apply(root, "create.json", &reviewed).assert().success();
}

fn record(root: &Path, name: &str, args: &[&str]) -> Value {
    let output = invoke(root, name, args).arg("--json").assert().success();
    let records: Vec<Value> = std::str::from_utf8(&output.get_output().stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let operation = args[0];
    assert_eq!(records[0]["command"], format!("transfer {operation}"));
    assert_eq!(records[1]["kind"], format!("transfer-{operation}"));
    assert_eq!(records.last().unwrap()["kind"], "operation-complete");
    records.into_iter().nth(1).unwrap()
}

#[test]
fn aliases_share_one_reviewed_plan_ledger_and_recovery_protocol() {
    let dir = fixture();
    let root = dir.path();
    let source = root.join("personal");
    let snapshot = || {
        okf_core::bundle::walk::walk_files(&source)
            .unwrap()
            .into_iter()
            .map(|path| (fs::read(source.join(&path)).unwrap(), path))
            .collect::<Vec<_>>()
    };
    let original = snapshot();
    let canonical = plan(root, "transfer.json", &[]);
    let digest = canonical["digest"].as_str().unwrap();
    assert_action(&canonical, "create", false);
    for name in ["transfer", "push", "pull", "publish"] {
        record(root, name, &["validate", SPEC]);
        let path = format!("review-{name}.json");
        let reviewed = record(root, name, &["plan", SPEC, "--output", &path]);
        assert_eq!(reviewed, canonical, "{name}");
        assert_eq!(
            fs::read(root.join(path)).unwrap(),
            fs::read(root.join("transfer.json")).unwrap()
        );
    }

    // Pull reads the same source and writes the same destination as push.
    record(
        root,
        "pull",
        &["apply", "review-push.json", "--expect", digest],
    );
    assert!(
        fs::read_to_string(root.join(TARGET))
            .unwrap()
            .contains("First release.")
    );
    let accepted = fs::read(root.join(LEDGER)).unwrap();
    for name in ["transfer", "push", "pull", "publish"] {
        assert_action(&record(root, name, &["status", SPEC]), "unchanged", false);
    }

    // Simulate an interruption between the destination commit and ledger replacement.
    fs::rename(root.join(LEDGER), root.join("accepted.json")).unwrap();
    let pending = root.join("rules/report.yaml.pending.json");
    fs::copy(root.join("review-publish.json"), &pending).unwrap();
    record(root, "push", &["recover", SPEC]);
    assert!(!pending.exists());
    assert_eq!(fs::read(root.join(LEDGER)).unwrap(), accepted);
    assert_action(&plan(root, "after-recovery.json", &[]), "unchanged", false);
    assert_eq!(snapshot(), original);
}

#[test]
fn saved_query_maps_only_approved_content_and_reconciles_updates() {
    let dir = fixture();
    let root = dir.path();
    let record = record(root, "transfer", &["status", SPEC]);
    assert_action(&record, "create", false);
    assert!(!root.join(LEDGER).exists());
    assert!(!root.join(TARGET).exists());

    first_transfer(root);
    let transferred = fs::read_to_string(root.join(TARGET)).unwrap();
    assert!(transferred.contains("type: ProjectStatus"));
    assert!(transferred.contains("project_status: on-track"));
    assert!(transferred.contains("First release."));
    for excluded in [
        "reported_status",
        "private",
        "confidential",
        "personal",
        "tags:",
    ] {
        assert!(!transferred.contains(excluded), "{transferred}");
    }
    assert!(!root.join("portfolio/projects/secret.md").exists());
    assert_eq!(fs::read_to_string(root.join(SOURCE)).unwrap(), NOTE);
    let ledger = fs::read(root.join(LEDGER)).unwrap();

    let rerun = plan(root, "unchanged.json", &[]);
    assert_action(&rerun, "unchanged", false);
    apply(root, "unchanged.json", &rerun).assert().success();
    assert_eq!(fs::read(root.join(LEDGER)).unwrap(), ledger);
    assert_eq!(fs::read_to_string(root.join(TARGET)).unwrap(), transferred);

    fs::write(
        root.join(SOURCE),
        NOTE.replace("green", "red").replace("First", "Second"),
    )
    .unwrap();
    let changed = plan(root, "update.json", &[]);
    assert_action(&changed, "update", false);
    apply(root, "update.json", &changed).assert().success();
    let updated = fs::read_to_string(root.join(TARGET)).unwrap();
    assert!(updated.contains("project_status: blocked"));
    assert!(updated.contains("Second release."));
    assert!(!updated.contains("First release."));
    assert_action(&plan(root, "done.json", &[]), "unchanged", false);
}

#[test]
fn saved_query_uses_whole_endpoints_and_requires_complete_traversal() {
    let dir = fixture();
    let root = dir.path();
    let manifest = root.join("personal/okf-bundle.yaml");
    let query = fs::read_to_string(&manifest).unwrap();
    fs::write(
        manifest,
        format!("{query}      steps: [{{links: {{}}}}]\n      select: [project_id]\n"),
    )
    .unwrap();
    fs::write(root.join(SOURCE), format!("{NOTE}[Report](/report.md)\n")).unwrap();
    transfer(root, &["validate", SPEC]).assert().failure();

    // The display projection omits reported_status, which the transfer mapping still needs.
    fs::write(
        root.join("personal/report.md"),
        NOTE.replace("final", "report").replace("atlas", "orion"),
    )
    .unwrap();
    let selected = plan(root, "endpoints.json", &[]);
    assert_eq!(selected["items"].as_array().unwrap().len(), 1);
    assert_eq!(selected["items"][0]["destination"], "projects/orion");
    assert_eq!(selected["items"][0]["action"], "create");
}

#[test]
fn apply_rechecks_reviewed_plan_source_and_spec_before_writing() {
    let dir = fixture();
    let root = dir.path();
    let reviewed = plan(root, "plan.json", &[]);
    assert!(!root.join(TARGET).exists());
    transfer(root, &["apply", "plan.json"]).assert().failure();
    transfer(root, &["apply", "plan.json", "--expect", "wrong"])
        .assert()
        .failure();

    let plan_bytes = fs::read_to_string(root.join("plan.json")).unwrap();
    fs::write(
        root.join("plan.json"),
        plan_bytes.replace("projects/atlas", "projects/other"),
    )
    .unwrap();
    apply(root, "plan.json", &reviewed).assert().failure();
    fs::write(root.join("plan.json"), plan_bytes).unwrap();

    fs::write(root.join(SOURCE), NOTE.replace("First", "Second")).unwrap();
    apply(root, "plan.json", &reviewed).assert().failure();
    fs::write(root.join(SOURCE), NOTE).unwrap();
    fs::write(root.join(SPEC), RULES.replace("on-track", "healthy")).unwrap();
    apply(root, "plan.json", &reviewed).assert().failure();
    assert!(!root.join(TARGET).exists());
    assert!(!root.join("portfolio/projects/other.md").exists());
    assert!(!root.join(LEDGER).exists());
}

#[test]
fn changed_destination_blocks_stale_apply_and_new_transfer() {
    let dir = fixture();
    let root = dir.path();
    first_transfer(root);
    let ledger = fs::read(root.join(LEDGER)).unwrap();
    fs::write(root.join(SOURCE), NOTE.replace("First", "Second")).unwrap();
    let reviewed = plan(root, "plan.json", &[]);
    assert_action(&reviewed, "update", false);
    let manual = "---\ntype: ProjectStatus\nproject_status: delayed\n---\nManagement review.\n";
    fs::write(root.join(TARGET), manual).unwrap();

    apply(root, "plan.json", &reviewed).assert().failure();
    let conflict = plan(root, "conflict.json", &[]);
    assert_action(&conflict, "conflict", true);
    apply(root, "conflict.json", &conflict).assert().failure();
    assert_eq!(fs::read_to_string(root.join(TARGET)).unwrap(), manual);
    assert_eq!(fs::read(root.join(LEDGER)).unwrap(), ledger);
}

#[test]
fn loss_of_eligibility_requires_review_and_keeps_the_existing_transfer() {
    let dir = fixture();
    let root = dir.path();
    first_transfer(root);
    let before = fs::read(root.join(TARGET)).unwrap();
    fs::write(root.join(SOURCE), NOTE.replace("final", "draft")).unwrap();

    let review = plan(root, "review.json", &[]);
    assert_action(&review, "review", true);
    apply(root, "review.json", &review).assert().failure();
    assert_eq!(fs::read(root.join(TARGET)).unwrap(), before);
}

#[test]
fn synthesis_requires_a_candidate_only_when_inputs_change() {
    let dir = fixture();
    let root = dir.path();
    fs::write(
        root.join(SPEC),
        format!("{RULES}    body: {{mode: synthesize, instructions: ./status.md}}\n"),
    )
    .unwrap();
    fs::write(root.join("rules/status.md"), "Summarize the release.").unwrap();

    let pending = plan(root, "pending.json", &[]);
    assert_action(&pending, "synthesize", true);
    apply(root, "pending.json", &pending).assert().failure();
    assert!(!root.join(TARGET).exists());
    let candidates = root.join("candidate.json");
    let approved = r#"{"projects/atlas":"Release confirmed."}"#;
    fs::write(&candidates, approved).unwrap();
    let ready = plan(root, "ready.json", &["--candidates", "candidate.json"]);
    assert_action(&ready, "create", false);
    fs::write(&candidates, r#"{"projects/atlas":"Changed after review."}"#).unwrap();
    apply(root, "ready.json", &ready).assert().failure();
    assert!(!root.join(TARGET).exists());
    fs::write(&candidates, approved).unwrap();
    apply(root, "ready.json", &ready).assert().success();
    let transferred = fs::read_to_string(root.join(TARGET)).unwrap();
    assert!(transferred.contains("Release confirmed."));
    assert!(!transferred.contains("First release."));
    assert_action(&plan(root, "unchanged.json", &[]), "unchanged", false);

    fs::write(root.join("rules/status.md"), "Use a bulleted list.").unwrap();
    assert_action(&plan(root, "changed.json", &[]), "synthesize", true);
}

#[test]
fn preview_cannot_overwrite_existing_files_or_expose_private_plans_in_bundles() {
    let dir = fixture();
    let root = dir.path();
    for path in ["personal/plan.json", "portfolio/plan.json", SPEC] {
        transfer(root, &["plan", SPEC, "--output", path])
            .assert()
            .failure();
    }
    assert_eq!(fs::read_to_string(root.join(SPEC)).unwrap(), RULES);
    assert!(!root.join("personal/plan.json").exists());
    assert!(!root.join("portfolio/plan.json").exists());
    assert!(!root.join(LEDGER).exists());
}

#[test]
fn validation_rejects_invalid_saved_query_ontology_and_destination_paths() {
    let dir = fixture();
    let root = dir.path();
    for rules in [
        RULES.replace("approved", "unknown"),
        RULES.replace("ProjectUpdate", "ProjectTypo"),
        RULES.replace("ProjectStatus", "UnknownType"),
        RULES.replace("directory: projects", "directory: ../personal"),
        RULES.replace("query: approved", "query: &anchor approved"),
        RULES.replace("query: approved", "qurey: approved"),
        RULES.replace("query: approved", "query: null"),
        RULES.replace("query: approved", "query: approved\n    query: approved"),
        RULES.replace("reported_status", "missing_field"),
        RULES.replace("project_status", "unknown_field"),
    ] {
        fs::write(root.join(SPEC), &rules).unwrap();
        transfer(root, &["validate", SPEC]).assert().failure();
    }
    assert!(!root.join(LEDGER).exists());
    assert!(!root.join(TARGET).exists());
    assert_eq!(fs::read_to_string(root.join(SOURCE)).unwrap(), NOTE);
}

#[test]
fn path_sources_keep_their_identity_when_catalog_discovery_changes() {
    let dir = fixture();
    let root = dir.path();
    let rules = root.join("rules");
    fs::write(
        rules.join("okf-catalog.yaml"),
        "catalog_version: 2
bundles:
  test.personal: {location: {type: directory, path: ../personal}}
  test.portfolio: {location: {type: directory, path: ../portfolio}}
",
    )
    .unwrap();

    // Only the second invocation discovers the catalog. Both select the same directories.
    first_transfer(root);
    transfer(&rules, &["plan", "report.yaml", "--output", "repeat.json"])
        .assert()
        .success();
    let repeat = serde_json::from_slice(&fs::read(rules.join("repeat.json")).unwrap()).unwrap();
    assert_action(&repeat, "unchanged", false);
}

#[test]
fn nested_sources_cannot_bypass_the_inner_selection() {
    let dir = fixture();
    let root = dir.path();
    let inner = root.join("personal/internal");
    fs::create_dir(&inner).unwrap();
    fs::copy(
        root.join("personal/okf-bundle.yaml"),
        inner.join("okf-bundle.yaml"),
    )
    .unwrap();
    fs::write(
        inner.join("draft.md"),
        NOTE.replace("final", "draft").replace("atlas", "embargoed"),
    )
    .unwrap();

    // The wider unfiltered selector would otherwise transfer the nested bundle's draft.
    let outer = "  - bundle: ../personal";
    let nested = "  - bundle: ../personal/internal\n    query: approved";
    for selectors in [format!("{outer}\n{nested}"), format!("{nested}\n{outer}")] {
        fs::write(
            root.join(SPEC),
            RULES.replace("  - bundle: ../personal\n    query: approved", &selectors),
        )
        .unwrap();
        transfer(root, &["validate", SPEC]).assert().failure();
    }
}

#[test]
fn copy_preserves_selected_concept_identity_and_metadata_across_catalog_bundles() {
    let dir = fixture();
    let root = dir.path();
    fs::write(
        root.join("okf-catalog.yaml"),
        "catalog_version: 2
default_bundle: test.personal
bundles:
  test.personal: {location: {type: directory, path: personal}}
  test.portfolio: {location: {type: directory, path: portfolio}}
",
    )
    .unwrap();
    fs::copy(
        root.join("personal/ontology.yaml"),
        root.join("portfolio/ontology.yaml"),
    )
    .unwrap();
    fs::write(
        root.join(SPEC),
        "version: 1
name: archive
sources: [{bundle: '@test.personal', query: approved}]
destination: {bundle: '@test.portfolio'}
mappings: [{mode: copy}]
",
    )
    .unwrap();

    let reviewed = plan(root, "copy.json", &[]);
    assert_eq!(reviewed["items"][0]["source"], "test.personal:/week");
    apply(root, "copy.json", &reviewed).assert().success();

    let copied = fs::read_to_string(root.join("portfolio/week.md")).unwrap();
    assert!(copied.contains("type: ProjectUpdate"));
    assert!(copied.contains("project_id: atlas"));
    assert!(copied.contains("First release."));
    assert!(!root.join("portfolio/draft.md").exists());
}

#[test]
fn duplicate_transfer_identity_cannot_silently_replace_another_source() {
    let dir = fixture();
    let root = dir.path();
    fs::write(
        root.join("personal/another.md"),
        NOTE.replace("First", "Another"),
    )
    .unwrap();

    transfer(root, &["plan", SPEC, "--output", "ambiguous.json"])
        .assert()
        .failure();

    assert!(!root.join(TARGET).exists());
    assert!(!root.join(LEDGER).exists());
}

#[test]
fn an_unmanaged_destination_blocks_the_entire_batch() {
    let dir = fixture();
    let root = dir.path();
    fs::write(
        root.join("personal/second.md"),
        NOTE.replace("atlas", "orion"),
    )
    .unwrap();
    fs::create_dir(root.join("portfolio/projects")).unwrap();
    let manual = "---\ntype: ProjectStatus\nproject_status: delayed\n---\nManual report.\n";
    fs::write(root.join(TARGET), manual).unwrap();

    let batch = plan(root, "batch.json", &[]);
    assert_eq!(batch["blocked"], true);
    assert_eq!(batch["items"][0]["action"], "conflict");
    assert_eq!(batch["items"][1]["action"], "create");
    apply(root, "batch.json", &batch).assert().failure();
    assert_eq!(fs::read_to_string(root.join(TARGET)).unwrap(), manual);
    assert!(!root.join("portfolio/projects/orion.md").exists());
    assert!(!root.join(LEDGER).exists());
}

#[test]
fn recovery_reconciles_both_sides_of_the_destination_commit() {
    let dir = fixture();
    let root = dir.path();
    let reviewed = plan(root, "create.json", &[]);
    let pending = root.join("rules/report.yaml.pending.json");

    // Simulate interruption before committing any destination changes.
    fs::copy(root.join("create.json"), &pending).unwrap();
    transfer(root, &["recover", SPEC]).assert().success();
    assert!(!pending.exists());
    assert!(!root.join(TARGET).exists());
    assert!(!root.join(LEDGER).exists());

    // Simulate interruption after the destination commit but before ledger replacement.
    apply(root, "create.json", &reviewed).assert().success();
    fs::rename(root.join(LEDGER), root.join("expected.json")).unwrap();
    fs::copy(root.join("create.json"), &pending).unwrap();
    transfer(root, &["recover", SPEC]).assert().success();
    assert!(!pending.exists());
    assert_eq!(
        fs::read(root.join(LEDGER)).unwrap(),
        fs::read(root.join("expected.json")).unwrap()
    );
    assert_action(&plan(root, "recovered.json", &[]), "unchanged", false);
}
