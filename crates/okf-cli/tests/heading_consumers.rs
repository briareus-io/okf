//! Exact heading checks and reverse section consumers.
use assert_cmd::prelude::*;
use serde_json::Value;
use std::{
    path::Path,
    process::{Command, Output},
};

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn command(root: &Path) -> Command {
    let mut command = Command::cargo_bin("okf").unwrap();
    command
        .current_dir(root)
        .env_remove("OKF_BUNDLE")
        .env_remove("OKF_CATALOG")
        .env_remove("OKF_CATALOG_OVERRIDES")
        .env_remove("OKF_SETTINGS_OVERRIDES");
    command
}

fn run(root: &Path, args: &[&str]) -> Output {
    command(root).args(args).output().unwrap()
}

fn rows(output: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn headings(root: &Path, prefix: &str) {
    write(
        root,
        &format!("{prefix}manual.md"),
        "---\ntype: Note\ntitle: Manual\ndescription: Maintenance steps.\n---\n# Operations\n\n## Café\n\nDetails.\n\n### Child\n\nMore details.\n\n## Other\n\n# Appendix\n\n## Repeated\n\n# Annex\n\n## Repeated\n\nSetext only\n===========\n\n```md\n## Fenced\n```\n",
    );
}

fn lint_manifest(root: &Path, version: u32, severity: Option<&str>) {
    let settings = severity.map_or_else(String::new, |severity| {
        format!("settings:\n  lint:\n    heading_reference: {severity}\n")
    });
    write(
        root,
        "okf-bundle.yaml",
        &format!("manifest_version: {version}\n{settings}"),
    );
}

#[test]
fn heading_lint_is_opt_in_and_old_baselines_treat_it_as_new() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    headings(root, "");
    write(
        root,
        "consumer.md",
        "---\ntype: Note\ntitle: Consumer\ndescription: Assigned readings.\n---\n# Local heading\n\n[cafe](/manual.md#caf%C3%A9) [missing](/manual.md#gone) [duplicate occurrence](/manual.md#gone)\n\n[ambiguous](/manual.md#repeated) [Setext](/manual.md#setext-only) [fenced](/manual.md#fenced)\n\n[invalid](/manual.md#%ZZ) [in page](#local-heading) [missing local](#gone) [line](/manual.md#L1-L2)\n",
    );
    lint_manifest(root, 1, None);
    let output = run(
        root,
        &["lint", "--json", "--write-baseline", "baseline.json"],
    );
    assert!(output.status.success(), "{output:?}");
    assert!(
        !rows(&output)
            .iter()
            .any(|r| r["rule"] == "heading-reference")
    );

    lint_manifest(root, 2, Some("warn"));
    let output = run(root, &["lint", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let report = rows(&output);
    let checks = report
        .iter()
        .find(|r| r["kind"] == "heading-reference-examination")
        .unwrap();
    assert_eq!(checks["resolved"], 2);
    assert_eq!(checks["invalid"], 8);
    assert_eq!(checks["complete"], true);
    let findings: Vec<_> = report
        .iter()
        .filter(|r| r["kind"] == "finding" && r["rule"] == "heading-reference")
        .collect();
    assert_eq!(
        findings
            .iter()
            .filter(|r| r["code"] == "missing-heading")
            .count(),
        4
    );
    assert_eq!(
        findings
            .iter()
            .filter(|r| r["code"] == "unsupported-selector")
            .count(),
        2
    );
    assert!(findings.iter().any(|r| r["code"] == "ambiguous-heading"));
    assert!(findings.iter().any(|r| r["code"] == "invalid-selector"));
    let repeated = findings
        .iter()
        .filter(|r| r["reference"] == "/manual.md#gone")
        .collect::<Vec<_>>();
    assert_eq!(repeated.len(), 2);
    assert_eq!(repeated[0]["field_path"], repeated[1]["field_path"]);
    assert_ne!(repeated[0]["occurrence"], repeated[1]["occurrence"]);

    let output = run(
        root,
        &[
            "lint",
            "--json",
            "--baseline",
            "baseline.json",
            "--fail-on",
            "warn",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(rows(&output).iter().any(|row| {
        row["kind"] == "lint-comparison"
            && row["classification"] == "introduced"
            && row["identity"]["rule"] == "heading-reference"
    }));
}

#[test]
fn an_unexamined_target_and_an_absent_concept_are_not_missing_headings() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    headings(root, "manuals/");
    write(
        root,
        "catalog.yaml",
        "catalog_version: 1\nbundles:\n  demo.notes: {location: {type: directory, path: notes}}\n  demo.manuals: {location: {type: directory, path: manuals}}\n",
    );
    write(
        root,
        "okf.toml",
        "catalog='catalog.yaml'\ndefault_bundle={id='demo.notes'}\n",
    );
    write(
        root,
        "notes/okf-bundle.yaml",
        "manifest_version: 2\nsettings:\n  lint:\n    heading_reference: error\n",
    );
    write(
        root,
        "notes/consumer.md",
        "---\ntype: Note\ntitle: Consumer\ndescription: Assigned readings.\n---\n[missing heading](okf://demo.manuals/manual.md#gone)\n\n[missing concept](/no-document.md#heading)\n",
    );
    let output = run(root, &["lint", "--json", "--fail-on", "never"]);
    assert!(output.status.success(), "{output:?}");
    let scoped = rows(&output);
    assert!(
        scoped
            .iter()
            .any(|r| r["kind"] == "heading-reference-unchecked" && r["status"] == "out-of-scope")
    );
    assert!(
        scoped
            .iter()
            .any(|r| r["rule"] == "broken-link" && r["code"] == "missing-target")
    );
    assert!(!scoped.iter().any(|r| r["code"] == "missing-heading"));

    let output = run(
        root,
        &["lint", "--json", "--catalog-scope", "--fail-on", "never"],
    );
    assert!(output.status.success(), "{output:?}");
    let scoped = rows(&output);
    assert!(scoped.iter().any(|r| r["rule"] == "heading-reference"
        && r["code"] == "missing-heading"
        && r["target"]["bundle"] == "demo.manuals"));
    std::fs::rename(root.join("manuals"), root.join("offline")).unwrap();
    let output = run(
        root,
        &["lint", "--json", "--catalog-scope", "--fail-on", "never"],
    );
    assert!(output.status.success(), "{output:?}");
    let scoped = rows(&output);
    assert!(
        scoped.iter().any(
            |r| r["kind"] == "heading-reference-unchecked" && r["status"] == "unavailable-root"
        )
    );
    assert!(!scoped.iter().any(|r| r["code"] == "missing-heading"));
}

#[test]
fn reverse_heading_consumers_retain_occurrence_and_saved_query_evidence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    headings(root, "");
    write(root, "unused.md", "---\ntype: Note\ntitle: Unused\n---\n");
    write(
        root,
        "plain-reader.md",
        "---\ntype: Note\ntitle: Plain Reader\n---\n[whole document](/manual.md)\n",
    );
    write(
        root,
        "reader.md",
        "---\ntype: Note\ntitle: Reader\ndescription: Assigned readings.\n---\n[chapter](/manual.md#operations) [other](/manual.md#other) [child](/manual.md#child)\n",
    );
    write(
        root,
        "okf-bundle.yaml",
        "manifest_version: 2\nsettings:\n  saved_queries:\n    cafe-passage:\n      query_version: 2\n      from: concept\n      select:\n      - id: cafe\n        from: $start\n        section: [Operations, Café]\n    cafe-linked:\n      query_version: 2\n      from: concept\n      branches:\n      - id: linked\n        from: $start\n        steps: [{links: {}}]\n      select:\n      - id: cafe\n        from: linked\n        section: [Operations, Café]\n",
    );
    let legacy = run(
        root,
        &["affected", "--changed", "/manual.md#caf%C3%A9", "--json"],
    );
    assert!(legacy.status.success(), "{legacy:?}");
    assert!(
        rows(&legacy)
            .iter()
            .any(|r| r["kind"] == "affected" && r["concept"] == "/reader")
    );
    assert!(!rows(&legacy).iter().any(|r| {
        r["kind"]
            .as_str()
            .is_some_and(|k| k.starts_with("affected-"))
    }));

    let output = run(
        root,
        &[
            "affected",
            "--heading-consumers",
            "--consumer-start",
            "/manual",
            "--changed",
            "/manual.md#caf%C3%A9",
            "--json",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let reported = rows(&output);
    let references: Vec<_> = reported
        .iter()
        .filter(|r| r["kind"] == "affected-heading-reference")
        .collect();
    assert_eq!(references.len(), 2, "{reported:?}");
    assert!(references.iter().all(|r| r["source"]["id"] == "/reader"
        && r["target"]["id"] == "/manual"
        && r["basis"] == "section-overlap"));
    assert!(
        references
            .iter()
            .any(|r| r["selector"]["fragment"] == "operations")
    );
    assert!(
        references
            .iter()
            .any(|r| r["selector"]["fragment"] == "child")
    );
    let saved = reported
        .iter()
        .find(|r| r["kind"] == "affected-saved-query")
        .unwrap_or_else(|| panic!("{reported:?}"));
    assert_eq!(saved["query"], "cafe-passage");
    assert_eq!(saved["selection"], "cafe");
    assert_eq!(saved["start"]["id"], "/manual");
    assert_eq!(
        saved["resolved_section"]["titles"],
        serde_json::json!(["Operations", "Café"])
    );
    assert_eq!(saved["definition_sha256"].as_str().unwrap().len(), 64);

    let output = run(
        root,
        &[
            "affected",
            "--heading-consumers",
            "--changed",
            "/manual.md#old-heading",
            "--json",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let reported = rows(&output);
    assert!(
        reported
            .iter()
            .any(|r| r["kind"] == "affected-heading-gap"
                && r["code"] == "changed-selector-unresolved")
    );
    assert!(reported.iter().any(|row| {
        row["kind"] == "affected-saved-query"
            && row["query"] == "cafe-linked"
            && row["start"]["id"] == "/plain-reader"
    }));
    assert!(
        reported
            .iter()
            .any(|r| r["kind"] == "affected-heading-gap"
                && r["code"] == "saved-query-start-coverage")
    );
    assert!(
        reported
            .iter()
            .any(|r| r["kind"] == "affected-heading-reference"
                && r["basis"] == "unresolved-section-overlap")
    );
}

#[test]
fn heading_lint_uses_the_target_and_attributes_of_each_authored_occurrence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    headings(root, "");
    lint_manifest(root, 2, Some("error"));
    write(
        root,
        "ontology.yaml",
        "okf_ontology: '0.1'\nconcepts:\n  Note:\n    references:\n      readings:\n        selector: readings[].target\n        target: Note\n        cardinality: 0..n\n    relationships:\n      reading:\n        reference: readings\n        kind: reads\n        attributes:\n          section: readings[].section\n",
    );
    write(
        root,
        "reader.md",
        "---\ntype: Note\ntitle: Reader\ndescription: Assigned readings.\nreadings:\n- target: /manual.md\n  section: [Annex, Repeated]\n- target: /manual.md#caf%C3%A9\n  section: [Operations, Other]\n- target: /manual.md\n  section: [Operations, Unwritten]\n- target: /manual.md#caf%C3%A9\n  section: [Operations, Café]\nunchecked_text: /manual.md#never-read\n---\n",
    );
    let output = run(root, &["lint", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let reported = rows(&output);
    let findings: Vec<_> = reported
        .iter()
        .filter(|row| row["rule"] == "heading-reference" && row["kind"] == "finding")
        .collect();
    assert_eq!(findings.len(), 2, "{reported:?}");
    assert!(findings.iter().any(|row| {
        row["code"] == "selector-conflict"
            && row["field_path"] == "readings[1].target"
            && row["target"]["id"] == "/manual"
    }));
    assert!(findings.iter().any(|row| {
        row["code"] == "missing-heading" && row["field_path"] == "readings[2].target"
    }));
}

#[cfg(unix)]
#[test]
fn historical_graph_preserves_registered_identity_under_a_cache_alias() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("workspace");
    let cache = tmp.path().join("physical-cache");
    let alias = tmp.path().join("cache-alias");
    std::fs::create_dir(&cache).unwrap();
    std::os::unix::fs::symlink(&cache, &alias).unwrap();
    write(
        &root,
        "okf-catalog.yaml",
        "catalog_version: 2\ndefault_bundle: demo.primary\nbundles:\n  demo.primary: {location: {type: directory, path: primary}}\n  demo.absent: {location: {type: directory, path: absent}}\n  demo.secondary: {location: {type: directory, path: secondary}}\n",
    );
    write(
        &root,
        "primary/okf-bundle.yaml",
        "manifest_version: 2\nsettings:\n  saved_queries:\n    cross:\n      query_version: 2\n      from: concept\n      branches:\n      - id: linked\n        from: $start\n        steps: [{links: {}}]\n      select:\n      - id: material\n        from: linked\n        section: [Anchor]\n",
    );
    write(
        &root,
        "primary/note.md",
        "---\ntype: Note\n---\n[ordinary](../absent/manual.md#anchor) [qualified](okf://demo.absent/manual.md#anchor) [out of scope](../secondary/manual.md#anchor)\n",
    );
    write(
        &root,
        "primary/cross.md",
        "---\ntype: Note\n---\n[relative](../secondary/manual.md#anchor)\n",
    );
    write(
        &root,
        "secondary/manual.md",
        "---\ntype: Note\n---\n# Anchor\nRetained section.\n",
    );
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec!["commit", "-qm", "fixture"],
    ] {
        let output = Command::new("git")
            .current_dir(&root)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let historical = |args: &[&str]| {
        let output = command(&root)
            .env("OKF_CACHE_DIR", &alias)
            .args(args)
            .args(["--workspace-revision", "HEAD", "--json"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        rows(&output)
    };
    let links = historical(&["links", "/note", "--scope-bundle", "demo.absent"]);
    let snapshot = links
        .iter()
        .find(|row| row["kind"] == "snapshot-context")
        .unwrap();
    assert!(Path::new(snapshot["evidence"][0]["root"].as_str().unwrap()).starts_with(&alias));
    let scope = links.iter().find(|row| row["kind"] == "scope").unwrap();
    assert_eq!(scope["examined"][0]["id"], "demo.primary");
    assert_eq!(
        scope["examined"][0]["interpretation"]["bundle"],
        "demo.primary"
    );
    assert_eq!(scope["examined"].as_array().unwrap().len(), 1);
    assert_eq!(scope["unavailable"], serde_json::json!(["demo.absent"]));
    let edges: Vec<_> = links
        .iter()
        .filter(|row| row["kind"] == "bundle-edge")
        .collect();
    assert_eq!(edges.len(), 3, "{links:?}");
    assert!(
        edges
            .iter()
            .all(|edge| edge["source"]["bundle"] == "demo.primary")
    );
    assert_eq!(
        edges
            .iter()
            .filter(|edge| {
                edge["target"]["bundle"] == "demo.absent" && edge["status"] == "unavailable-root"
            })
            .count(),
        2
    );
    assert!(edges.iter().any(|edge| {
        edge["target"]["bundle"] == "demo.secondary" && edge["status"] == "out-of-scope"
    }));

    let query = historical(&[
        "query",
        "cross",
        "/cross",
        "--scope-bundle",
        "demo.secondary",
    ]);
    let result = query
        .iter()
        .find(|row| row["kind"] == "query-result")
        .unwrap();
    let passage = &result["result"]["passages"][0];
    assert_eq!(passage["source"]["bundle"], "demo.secondary");
    assert_eq!(passage["text"], "# Anchor\nRetained section.\n");

    let affected = historical(&[
        "affected",
        "--heading-consumers",
        "--consumer-start",
        "/cross",
        "--scope-bundle",
        "demo.secondary",
        "--changed",
        "okf://demo.secondary/manual.md#anchor",
    ]);
    assert!(affected.iter().any(|row| {
        row["kind"] == "affected-heading-reference" && row["source"]["bundle"] == "demo.primary"
    }));
    assert!(
        affected.iter().any(|row| {
            row["kind"] == "affected-saved-query" && row["bundle"] == "demo.primary"
        })
    );
}
