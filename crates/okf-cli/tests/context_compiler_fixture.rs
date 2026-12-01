//! Cross-bundle acceptance through the executable and the committed synthetic fixture.
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path, process::Command};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../knowledge/.okf-bundle/examples/context-compiler"
);
const BUNDLES: [&str; 4] = ["tasks", "specifications", "procedures", "policies"];
const AT: &str = "2026-11-30T12:00:00Z";

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

fn install_task_query(work: &Path, definition: &str) {
    let manifest = Path::new(FIXTURE).join("tasks/okf-bundle.yaml");
    let mut manifest: yaml_serde::Value =
        yaml_serde::from_slice(&fs::read(manifest).unwrap()).unwrap();
    manifest["manifest_version"] = 2.into();
    manifest["settings"]["saved_queries"]["task-context"] =
        yaml_serde::from_slice(&fs::read(Path::new(FIXTURE).join(definition)).unwrap()).unwrap();
    fs::write(
        work.join("tasks/okf-bundle.yaml"),
        yaml_serde::to_string(&manifest).unwrap(),
    )
    .unwrap();
}

fn binary(cwd: &Path) -> Command {
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("okf"));
    command.current_dir(cwd);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("OKF_") {
            command.env_remove(name);
        }
    }
    command
}

fn query(cwd: &Path, start: &str, at: &str, exit: i32) -> (Value, Vec<u8>) {
    let mut command = binary(cwd);
    command.args(["--bundle-id", "garden.tasks"]);
    for id in &BUNDLES[1..] {
        command.args(["--scope-bundle", &format!("garden.{id}")]);
    }
    let output = command
        .args(["query", "task-context", start, "--at", at, "--json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let stream: Vec<Value> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(stream.first().unwrap()["kind"], "operation-start");
    assert_eq!(stream.last().unwrap()["kind"], "operation-complete");
    let mut artifacts = stream.iter().filter(|r| r["kind"] == "query-result");
    let result = artifacts.next().unwrap()["result"].clone();
    assert!(artifacts.next().is_none());
    (result, output.stdout)
}

fn passages(result: &Value) -> BTreeSet<String> {
    result["passages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["text"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn both_authored_queries_deliver_governing_sections_and_retain_distinct_purposes() {
    let work = tempfile::tempdir().unwrap();
    copy_tree(Path::new(FIXTURE), work.path());
    // The guide runs the installed concise query without rewriting the task manifest.
    let shipped: yaml_serde::Value =
        yaml_serde::from_slice(&fs::read(work.path().join("tasks/okf-bundle.yaml")).unwrap())
            .unwrap();
    let concise: yaml_serde::Value =
        yaml_serde::from_slice(&fs::read(work.path().join("task-context-minimal.yaml")).unwrap())
            .unwrap();
    assert_eq!(
        shipped["settings"]["saved_queries"]["task-context"],
        concise
    );
    let mut variants = Vec::new();
    for file in ["task-context-minimal.yaml", "task-context.yaml"] {
        install_task_query(work.path(), file);
        let (result, _) = query(work.path(), "/replace-meter", AT, 0);
        let texts = passages(&result);
        assert!(
            texts
                .iter()
                .any(|p| p.contains("All steps below require the upstream valve to be closed"))
        );
        let recovered: Vec<_> = result["passages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["text"].as_str().unwrap().starts_with("## Recovery"))
            .collect();
        assert_eq!(recovered.len(), 1);
        let purposes: BTreeSet<_> = result["inclusions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["passage_id"] == recovered[0]["id"])
            .map(|i| i["purpose"].as_str().unwrap())
            .collect();
        assert!(purposes.len() >= 2);
        let preference = result["inclusions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| {
                entry["rule"] == "policy-applicability"
                    && entry["source"]["id"] == "/site-confirmation"
            })
            .expect("the unknown preference remains inspectable");
        assert_eq!(preference["required"], false);
        assert!(preference["passage_id"].is_null());
        let projection = result["projections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == preference["projection_id"])
            .unwrap();
        let cells = projection["cells"].as_array().unwrap();
        assert!(cells.iter().any(
            |cell| cell["field"] == "effect" && cell["occurrences"][0]["value"] == "preference"
        ));
        assert!(
            cells.iter().any(|cell| cell["field"] == "applicability"
                && cell["occurrences"][0]["value"] == "unknown")
        );
        variants.push((texts, result["outcome"]["satisfaction"].clone()));
    }
    assert_eq!(variants[0], variants[1]);
}

#[test]
fn saved_delivery_survives_expiry_source_removal_and_hostile_configuration() {
    let work = tempfile::tempdir().unwrap();
    copy_tree(Path::new(FIXTURE), work.path());
    install_task_query(work.path(), "task-context-minimal.yaml");
    let (_, stream) = query(work.path(), "/replace-meter", AT, 0);
    query(work.path(), "/replace-meter", "2027-12-01T00:00:00Z", 1);
    let recipient = tempfile::tempdir().unwrap();
    fs::write(recipient.path().join("saved.ndjson"), stream).unwrap();
    work.close().unwrap();
    fs::write(recipient.path().join("okf.toml"), "[").unwrap();
    let rendered = binary(recipient.path())
        .env("OKF_CATALOG", "absent.yaml")
        .env("OKF_BUNDLE", "/missing")
        .args(["render", "--from", "@saved.ndjson", "--format", "agent"])
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = String::from_utf8(rendered.stdout).unwrap();
    assert!(text.contains("Record the failed calibration result"));
    assert!(text.contains("All steps below require the upstream valve to be closed"));
    assert!(!text.contains("Tasks declare assignments and their required knowledge"));
}

#[test]
fn missing_and_explicitly_empty_readings_have_different_obligations() {
    let work = tempfile::tempdir().unwrap();
    copy_tree(Path::new(FIXTURE), work.path());
    install_task_query(work.path(), "task-context-minimal.yaml");
    for (start, declaration) in [
        ("/isolate-water", "passed"),
        ("/unassessed-meter", "failed"),
    ] {
        let (result, _) = query(work.path(), start, AT, 1);
        let requirements = result["requirements"].as_array().unwrap();
        for (rule, expected) in [
            ("readings-declared", declaration),
            ("readings-present", "failed"),
        ] {
            let records: Vec<_> = requirements.iter().filter(|r| r["rule"] == rule).collect();
            assert!(!records.is_empty(), "missing {rule} for {start}");
            assert!(
                records.iter().all(|r| r["status"] == expected),
                "{records:?}"
            );
        }
    }
}

#[test]
fn identical_passages_from_two_bundles_keep_their_source_authority() {
    let work = tempfile::tempdir().unwrap();
    copy_tree(Path::new(FIXTURE), work.path());
    let contents = "---\ntype: Note\ntitle: Instructions\n---\n# Instructions\nThe same words.\n";
    for bundle in ["tasks", "procedures"] {
        fs::write(work.path().join(bundle).join("identical.md"), contents).unwrap();
    }
    let request = serde_json::json!({"request_version":1,"reads":[
        {"key":"task","bundle":"garden.tasks","id":"/identical","body":true},
        {"key":"procedure","bundle":"garden.procedures","id":"/identical","body":true}
    ]});
    let output = binary(work.path())
        .args([
            "--bundle-id",
            "garden.tasks",
            "--scope-bundle",
            "garden.procedures",
            "read",
            "--from",
            &request.to_string(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["kind"] == "query-result")
        .unwrap()["result"]
        .clone();
    let rows = result["passages"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["payload_sha256"], rows[1]["payload_sha256"]);
    assert_ne!(rows[0]["id"], rows[1]["id"]);
    assert_ne!(rows[0]["source"]["bundle"], rows[1]["source"]["bundle"]);
    assert_ne!(
        rows[0]["source_dependency_ids"],
        rows[1]["source_dependency_ids"]
    );
}
