use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};
use std::path::Path;

const READS: &str = "request_version: 1\nreads:\n  - {key: parent, id: /note, section: [Operations]}\n  - {key: recover, id: /note, section: [Operations, Recovery], purpose: Recover service}\n  - {key: verify, id: /note, section: [Operations, Recovery], purpose: Review independently}\n  - {key: metadata, id: /note, project: [title]}\n  - {key: combined, id: /note, section: [Operations, Recovery], project: [title]}\n  - {key: missing, id: /note, section: [Operations, Absent], required: true}\n";

fn okf(root: &Path) -> Command {
    let mut command = Command::cargo_bin("okf").unwrap();
    command.current_dir(root);
    for name in [
        "OKF_BUNDLE",
        "OKF_CATALOG",
        "OKF_CATALOG_OVERRIDES",
        "OKF_SETTINGS_OVERRIDES",
    ] {
        command.env_remove(name);
    }
    command
}

fn fixture() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("note.md"),
        "---\ntype: Note\ntitle: Service plan\n---\n# Operations\nCheck eligibility first.\n\n## Recovery\nRestart the service.\n\n# Outside\nUnrelated content.\n",
    )
    .unwrap();
    root
}

fn rows(bytes: &[u8]) -> Vec<Value> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn record<'a>(rows: &'a [Value], kind: &str) -> &'a Value {
    let mut matches = rows.iter().filter(|row| row["kind"] == kind);
    let result = matches.next().unwrap_or_else(|| panic!("missing {kind}"));
    assert!(matches.next().is_none(), "duplicate {kind}");
    result
}

#[test]
fn exact_file_and_stdin_keep_keyed_outcomes_and_independent_coverage() {
    let root = fixture();
    std::fs::write(root.path().join("reads.yaml"), READS).unwrap();
    let bytes = okf(root.path())
        .args(["read", ".", "--from", "@reads.yaml", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let acquired = rows(&bytes);
    assert_eq!(
        acquired[0],
        json!({"kind":"operation-start","schema_version":1,"command":"read","stream_version":2})
    );
    let result = &record(&acquired, "query-result")["result"];
    assert_eq!(result["artifact"], "okf-query-result");
    assert_eq!(result["query_contract"], 2);
    assert_eq!(result["query"]["kind"], "exact");
    let outcomes = result["request_outcomes"].as_array().unwrap();
    assert_eq!(
        outcomes
            .iter()
            .map(|row| row["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "parent", "recover", "verify", "metadata", "combined", "missing"
        ]
    );
    assert_eq!(result["passages"].as_array().unwrap().len(), 2);
    assert_eq!(outcomes[1]["status"], "acquired");
    assert!(outcomes[1]["passage_id"].is_string());
    assert_eq!(outcomes[1]["passage_id"], outcomes[2]["passage_id"]);
    assert_eq!(outcomes[1]["purpose"], "Recover service");
    assert_eq!(outcomes[2]["purpose"], "Review independently");
    assert!(outcomes[3]["passage_id"].is_null());
    assert!(outcomes[3]["projection_id"].is_string());
    assert!(outcomes[4]["passage_id"].is_string());
    assert!(outcomes[4]["projection_id"].is_string());
    assert_eq!(outcomes[5]["status"], "failed");
    assert!(outcomes[5]["passage_id"].is_null());
    let trailer = acquired.last().unwrap();
    assert_eq!(trailer["kind"], "operation-complete");
    assert_eq!(trailer["outcome"], "failed");
    assert_eq!(trailer["completeness"]["delivery"], "complete");
    assert_eq!(trailer["completeness"]["expansion"], "partial");
    assert!(
        trailer["reasons"]
            .as_array()
            .unwrap()
            .contains(&json!("query-requirements-failed"))
    );

    let bytes = okf(root.path())
        .args(["read", "--from", "-", "--json"])
        .write_stdin(READS.replace("required: true", "required: false"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let acquired = rows(&bytes);
    assert_eq!(
        record(&acquired, "query-result")["result"]["request_outcomes"][5]["status"],
        "failed"
    );
    assert_eq!(acquired.last().unwrap()["outcome"], "partial");
}

#[test]
fn exact_validates_input_and_does_not_expand_a_requested_section() {
    let root = fixture();
    let section = r#"{"request_version":1,"reads":[{"key":"child","id":"/note","section":["Operations","Recovery"]}]}"#;
    okf(root.path())
        .args(["read", "--from", section])
        .assert()
        .success()
        .stdout(predicates::str::contains("Restart the service."))
        .stdout(predicates::str::contains("Check eligibility first.").not());
    let output = okf(root.path())
        .args(["read", "--from", section, "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        rows(&output).last().unwrap()["completeness"]["content"],
        "complete"
    );

    for bad in [
        "{request_version: 1, request_version: 2, reads: []}",
        "{request_version: 2, reads: [{key: one, id: /note, body: true}]}",
        "{request_version: 1, reads: [{key: a, id: /note, body: true}, {key: a, id: /note, body: true}]}",
        "{request_version: 1, reads: [{key: a, id: /note, body: false}]}",
        "{request_version: 1, reads: [{key: &key a, id: /note, body: true}]}",
    ] {
        let output = okf(root.path())
            .args(["read", "--from", bad, "--json"])
            .assert()
            .code(2)
            .get_output()
            .stdout
            .clone();
        let stream = rows(&output);
        assert_eq!(stream.len(), 2);
        assert_eq!(stream[0]["stream_version"], 2);
        assert_eq!(stream[1]["reasons"], json!(["usage-error"]));
    }

    okf(root.path())
        .args(["read", "--from", "@absent.yaml"])
        .assert()
        .code(3);
    okf(root.path())
        .args(["read", "--from", section, "--passage-bytes", "0"])
        .assert()
        .code(2);
}

#[test]
fn exact_guidance_and_receipts_cover_read_and_show_with_display_off() {
    let root = fixture();
    std::fs::write(
        root.path().join("okf-bundle.yaml"),
        "manifest_version: 1\nguidance:\n  rules:\n  - {id: reading, operations: [read], instructions: Verify the request.}\n  - {id: showing, operations: [show], instructions: Check the passage.}\n",
    )
    .unwrap();
    let request = "{request_version: 1, reads: [{key: note, id: /note, body: true}]}";
    let bytes = okf(root.path())
        .args(["read", "--from", request, "--guidance", "full", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stream = rows(&bytes);
    let guidance = stream
        .iter()
        .filter(|row| row["kind"] == "guidance")
        .collect::<Vec<_>>();
    assert_eq!(guidance.len(), 2);
    assert_eq!(guidance[0]["id"], "reading");
    assert_eq!(guidance[1]["id"], "showing");

    let token = |operations: &[&str]| {
        let mut command = okf(root.path());
        command.args(["bundle", "context", "--token", "--json"]);
        for operation in operations {
            command.args(["--operation", operation]);
        }
        let bytes = command.assert().success().get_output().stdout.clone();
        record(&rows(&bytes), "context-token")["token"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    okf(root.path())
        .args([
            "read",
            "--from",
            request,
            "--guidance",
            "off",
            "--context",
            &token(&["read"]),
        ])
        .assert()
        .code(2)
        .stderr(predicates::str::contains(
            "operation \"show\" was not covered",
        ));
    okf(root.path())
        .args([
            "read",
            "--from",
            request,
            "--guidance",
            "off",
            "--context",
            &token(&["show", "read"]),
        ])
        .assert()
        .success();
}

#[test]
fn saved_query_stream_version_precedes_version_specific_validation() {
    let root = fixture();
    std::fs::write(
        root.path().join("okf-bundle.yaml"),
        "manifest_version: 2\nsettings:\n  saved_queries:\n    old: {from: concept}\n    modern: {query_version: 2, from: concept}\n    current: {query_version: 2, from: concept, source: {mode: current}}\n",
    )
    .unwrap();
    let legacy = okf(root.path())
        .args(["query", "old", "/note", "--match", "phrase", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let legacy = rows(&legacy);
    assert_eq!(legacy[0]["stream_version"], 1);
    assert_eq!(record(&legacy, "saved-query-summary")["name"], "old");

    let modern = okf(root.path())
        .args([
            "query",
            "modern",
            "/note",
            "--at",
            "2026-04-05T12:00:00-07:00",
            "--explain",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let modern = rows(&modern);
    assert_eq!(modern[0]["stream_version"], 2);
    let result = &record(&modern, "query-result")["result"];
    assert_eq!(result["query"]["kind"], "named");
    assert_eq!(result["query"]["name"], "modern");
    assert_ne!(result["explanation"]["coverage"], "not-requested");

    for (name, options, expected_version, message) in [
        (
            "old",
            vec!["--explain"],
            1,
            "require a query_version: 2 definition",
        ),
        (
            "modern",
            vec!["--match", "phrase"],
            2,
            "cannot override a version 2 query",
        ),
        ("modern", vec!["--at", "yesterday"], 2, "RFC3339"),
        (
            "modern",
            vec!["--inputs", "-", "--expect", "-"],
            2,
            "only one input may consume stdin",
        ),
        (
            "current",
            vec!["--at", "2026-04-05T12:00:00Z"],
            2,
            "source.mode: selected",
        ),
    ] {
        let output = okf(root.path())
            .args(["query", name, "/note", "--json"])
            .args(options)
            .assert()
            .code(2)
            .stderr(predicates::str::contains(message))
            .get_output()
            .stdout
            .clone();
        let stream = rows(&output);
        assert_eq!(stream[0]["stream_version"], expected_version);
        assert_eq!(stream.last().unwrap()["outcome"], "failed");
        assert!(stream.iter().all(|row| row["kind"] != "query-result"));
    }
}

#[test]
fn legacy_saved_query_keeps_scoped_revision_while_v2_requires_explicit_revisions() {
    let root = tempfile::tempdir().unwrap();
    let primary = root.path().join("primary");
    let secondary = root.path().join("secondary");
    for bundle in [&primary, &secondary] {
        std::fs::create_dir(bundle).unwrap();
        std::fs::write(
            bundle.join("note.md"),
            "---\ntype: Note\n---\nHistorical body\n",
        )
        .unwrap();
    }
    std::fs::write(
        root.path().join("okf-catalog.yaml"),
        "catalog_version: 2\ndefault_bundle: demo.primary\nbundles:\n  demo.primary: {location: {type: directory, path: primary}}\n  demo.secondary: {location: {type: directory, path: secondary}}\n",
    )
    .unwrap();
    std::fs::write(
        primary.join("okf-bundle.yaml"),
        "manifest_version: 2\nsettings:\n  saved_queries:\n    old: {from: concept}\n    modern: {query_version: 2, from: concept}\n",
    )
    .unwrap();
    for bundle in [&primary, &secondary] {
        for args in [
            vec!["init", "-q"],
            vec!["add", "."],
            vec![
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
        ] {
            let git = std::process::Command::new("git")
                .current_dir(bundle)
                .args(args)
                .output()
                .unwrap();
            assert!(git.status.success(), "{git:?}");
        }
    }
    for (name, exit, version) in [("old", 0, 1), ("modern", 2, 2)] {
        let output = okf(root.path())
            .args([
                "query",
                name,
                "/note",
                "--scope-bundle",
                "demo.secondary",
                "--revision",
                "HEAD",
                "--json",
            ])
            .assert()
            .code(exit)
            .get_output()
            .stdout
            .clone();
        let output = rows(&output);
        assert_eq!(output[0]["stream_version"], version);
        if name == "old" {
            assert_eq!(record(&output, "saved-query-summary")["name"], "old");
        } else {
            assert_eq!(output.last().unwrap()["reasons"], json!(["usage-error"]));
        }
    }
    let output = okf(root.path())
        .args([
            "query",
            "old",
            "/note",
            "--revision",
            "missing-test-revision",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("primary bundle unavailable"))
        .get_output()
        .stdout
        .clone();
    let output = rows(&output);
    assert_eq!(output[0]["stream_version"], 1);
    assert_eq!(output.last().unwrap()["reasons"], json!(["usage-error"]));
}

#[test]
fn render_accepts_failed_exact_result_and_rejects_incomplete_or_contradictory_streams() {
    let root = fixture();
    let data = okf(root.path())
        .args(["read", "--from", READS, "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let input = rows(&data);
    let digest = record(&input, "query-result")["result"]["result_sha256"].clone();
    let recipient = tempfile::tempdir().unwrap();
    root.close().unwrap();
    std::fs::write(recipient.path().join("okf.toml"), "[").unwrap();
    let output = okf(recipient.path())
        .env("OKF_BUNDLE", "bad")
        .env("OKF_CATALOG", "bad.yaml")
        .args(["render", "--from", "-", "--format", "md", "--json"])
        .write_stdin(data.clone())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rendered = rows(&output);
    assert_eq!(rendered[0]["stream_version"], 2);
    let artifact = record(&rendered, "query-render");
    assert_eq!(artifact["source_result_sha256"], digest);
    assert_eq!(artifact["source_outcome"]["satisfaction"], "failed");
    assert_eq!(artifact["format"], "md");
    assert!(
        artifact["content"]
            .as_str()
            .unwrap()
            .contains("Restart the service.")
    );
    assert_eq!(rendered.last().unwrap()["exit_code"], 0);
    assert_eq!(rendered.last().unwrap()["outcome"], "partial");

    for options in [
        vec!["--bundle-id", "test.notes"],
        vec!["--guidance", "off"],
        vec!["--revision", "HEAD"],
        vec!["--scope-bundle", "test.notes"],
    ] {
        okf(recipient.path())
            .args(["render", "--from", "@missing.ndjson", "--json"])
            .args(options)
            .assert()
            .code(2)
            .stderr(predicates::str::contains(
                "render accepts only the --json global option",
            ));
    }

    let mut contradicts = input.clone();
    contradicts.last_mut().unwrap()["exit_code"] = json!(0);
    let mut wrong_kind = input.clone();
    wrong_kind[0]["command"] = json!("query");
    let mut wrong_consistency = input.clone();
    wrong_consistency.last_mut().unwrap()["completeness"]["consistency"] =
        json!("immutable-revision");
    let mut false_contention = input.clone();
    false_contention.last_mut().unwrap()["reasons"]
        .as_array_mut()
        .unwrap()
        .push(json!("lock-busy"));
    let mut duplicate_explanation = input.clone();
    duplicate_explanation.insert(1, json!({"kind":"query-explain"}));
    let mut duplicate_result = input.clone();
    duplicate_result.insert(1, record(&input, "query-result").clone());
    let mut corrupt_digest = input.clone();
    corrupt_digest
        .iter_mut()
        .find(|row| row["kind"] == "query-result")
        .unwrap()["result"]["result_sha256"] = json!("0".repeat(64));
    let render_input = |mut source: Command, data: Vec<u8>| {
        source
            .args(["render", "--from", "-", "--json"])
            .write_stdin(data)
            .assert()
            .code(2);
    };
    for invalid in [
        input[..input.len() - 1].to_vec(),
        contradicts,
        wrong_kind,
        wrong_consistency,
        false_contention,
        duplicate_explanation,
        duplicate_result,
        corrupt_digest,
    ] {
        let malformed = invalid
            .iter()
            .fold(String::new(), |stream, row| stream + &format!("{row}\n"));
        render_input(okf(recipient.path()), malformed.into_bytes());
    }
    let duplicate_header = String::from_utf8(data.clone()).unwrap().replacen(
        "\"command\":\"read\"",
        "\"command\":\"read\",\"command\":\"read\"",
        1,
    );
    render_input(okf(recipient.path()), duplicate_header.into_bytes());
    render_input(okf(recipient.path()), data[..data.len() - 1].to_vec());
}

#[test]
fn exact_expect_matches_complete_same_sources_and_fails_when_content_changes() {
    let root = fixture();
    let request = "{request_version: 1, reads: [{key: note, id: /note, body: true}]}";
    let saved = okf(root.path())
        .args(["read", "--from", request, "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    std::fs::write(root.path().join("saved.ndjson"), saved).unwrap();
    for (expected_exit, status) in [(0, "matched"), (1, "changed")] {
        if expected_exit == 1 {
            let path = root.path().join("note.md");
            let content = std::fs::read_to_string(&path)
                .unwrap()
                .replace("Restart", "Restore");
            std::fs::write(&path, content).unwrap();
        }
        let data = okf(root.path())
            .args([
                "read",
                "--from",
                request,
                "--expect",
                "@saved.ndjson",
                "--json",
            ])
            .assert()
            .code(expected_exit)
            .get_output()
            .stdout
            .clone();
        assert_eq!(
            record(&rows(&data), "query-result")["result"]["baseline_comparison"]["status"],
            status
        );
    }
}

#[test]
fn exact_byte_budget_and_stream_ceiling_preserve_failure_classes() {
    let root = fixture();
    let request = "{request_version: 1, reads: [{key: note, id: /note, body: true}]}";
    let result = okf(root.path())
        .args(["read", "--from", request, "--passage-bytes", "1", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let result = rows(&result);
    assert_eq!(
        record(&result, "query-result")["result"]["request_outcomes"][0]["status"],
        "unknown"
    );
    assert!(
        result.last().unwrap()["reasons"]
            .as_array()
            .unwrap()
            .contains(&json!("resource-limit"))
    );

    std::fs::File::create(root.path().join("oversize.ndjson"))
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    okf(root.path())
        .args(["render", "--from", "@oversize.ndjson", "--json"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains(
            "saved result stream exceeds 67108864 bytes",
        ));
}

#[test]
fn version_and_schema_discover_compiler_formats_and_effects() {
    let root = fixture();
    let version = okf(root.path())
        .args(["version", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let schema = okf(root.path())
        .args(["schema"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let version = rows(&version);
    let schema = rows(&schema);
    assert_eq!(version[0]["manifest_versions"], json!([1, 2]));
    assert_eq!(version[0]["operation_stream_versions"], json!([1, 2]));
    assert_eq!(
        version[0]["context_compiler"],
        schema[0]["context_compiler"]
    );
    assert_eq!(
        version[0]["context_compiler"]["exact_request_versions"],
        json!([1])
    );
    assert_eq!(
        version[0]["context_compiler"]["saved_query_versions"],
        json!([1, 2])
    );
    assert_eq!(version[0]["context_compiler"]["baseline_comparison"], true);
    let command = |name| schema.iter().find(|row| row["name"] == name).unwrap();
    assert_eq!(
        command("query")["stream_contract"]["versions"],
        json!([1, 2])
    );
    assert_eq!(command("read")["stream_contract"]["version"], 2);
    assert_eq!(
        command("read")["effects"]["coordination_metadata_writes"],
        true
    );
    assert_eq!(command("render")["stream_contract"]["version"], 2);
    assert_eq!(
        command("render")["effects"]["authored_bundle_writes"],
        false
    );
    assert_eq!(command("render")["effects"]["bundle_reads"], false);
    assert_eq!(command("render")["supported_globals"]["catalog"], false);
}

#[test]
fn exact_contention_keeps_scope_local_evidence_and_retries_global_errors() {
    use okf_core::mutate::transaction::writer_lock;

    let root = tempfile::tempdir().unwrap();
    let primary = root.path().join("primary");
    let secondary = root.path().join("secondary");
    for bundle in [&primary, &secondary] {
        std::fs::create_dir(bundle).unwrap();
        std::fs::write(bundle.join("note.md"), "---\ntype: Note\n---\nBody\n").unwrap();
    }
    std::fs::write(
        root.path().join("okf-catalog.yaml"),
        "catalog_version: 2\ndefault_bundle: demo.primary\nbundles:\n  demo.primary: {location: {type: directory, path: primary}}\n  demo.secondary: {location: {type: directory, path: secondary}}\n",
    )
    .unwrap();
    let request = "{request_version: 1, reads: [{key: primary, id: /note, body: true}, {key: secondary, bundle: demo.secondary, id: /note, body: true, required: OPTIONAL}]}";
    let guard = writer_lock(&secondary).unwrap();
    for (required, exit) in [("true", 1), ("false", 0)] {
        let data = okf(root.path())
            .args([
                "read",
                "--from",
                &request.replace("OPTIONAL", required),
                "--scope-bundle",
                "demo.secondary",
                "--json",
            ])
            .assert()
            .code(exit)
            .get_output()
            .stdout
            .clone();
        let data = rows(&data);
        let result = &record(&data, "query-result")["result"];
        assert_eq!(result["request_outcomes"][0]["status"], "acquired");
        assert_eq!(result["request_outcomes"][1]["status"], "unknown");
        assert!(
            result["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|diagnostic| diagnostic["code"] == "lock-busy"
                    && diagnostic["retryable"] == true)
        );
        let trailer = data.last().unwrap();
        assert!(
            trailer["reasons"]
                .as_array()
                .unwrap()
                .contains(&json!("lock-busy"))
        );
        assert!(trailer["retryable"].is_null());
    }
    drop(guard);

    let _guard = writer_lock(&primary).unwrap();
    let data = okf(root.path())
        .args([
            "read",
            "--from",
            &request.replace("OPTIONAL", "false"),
            "--scope-bundle",
            "demo.secondary",
            "--json",
        ])
        .assert()
        .code(3)
        .get_output()
        .stdout
        .clone();
    let data = rows(&data);
    assert_eq!(data.len(), 2);
    assert_eq!(data[1]["reasons"], json!(["lock-busy"]));
    assert_eq!(data[1]["retryable"], true);
}
