//! Executable checks for skill examples and scenario evidence, not agent-performance claims.
use serde_json::Value;
use std::fs;
use std::path::{Component, Path};
use std::process::Command;

fn run(root: &Path, args: &[&str]) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_okf"))
        .current_dir(root)
        .env_remove("OKF_BUNDLE")
        .env_remove("OKF_CATALOG_OVERRIDES")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if args.contains(&"--json") {
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .filter(|record: &Value| {
                !matches!(
                    record["kind"].as_str(),
                    Some("operation-start" | "operation-complete")
                )
            })
            .collect()
    } else {
        Vec::new()
    }
}

fn record<'a>(rows: &'a [Value], kind: &str) -> &'a Value {
    rows.iter()
        .find(|row| row["kind"] == kind)
        .unwrap_or_else(|| panic!("missing {kind}: {rows:?}"))
}

// File examples are the fenced block immediately after a ## `relative/path` heading.
// Read the actual shipped reference, so example edits are checked against the CLI.
fn example_files(doc: &str) -> Vec<(&str, &str)> {
    doc.split("\n## `")
        .skip(1)
        .map(|section| {
            let (name, rest) = section.split_once("`\n").unwrap();
            assert!(
                Path::new(name)
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
            );
            let (_, fence) = rest.split_once("```").unwrap();
            let (_, contents) = fence.split_once('\n').unwrap();
            (name, contents.split_once("\n```").unwrap().0)
        })
        .collect()
}

fn materialize(root: &Path, doc: &str) {
    let files = example_files(doc);
    assert!(!files.is_empty());
    for (name, contents) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("{contents}\n")).unwrap();
    }
}

// Examples allow double-quoted literal command paths, but no shell operators,
// substitutions or escapes. Execute argv directly rather than invoking a shell.
fn example_commands(doc: &str) -> Vec<Vec<&str>> {
    doc.split("```sh\n")
        .skip(1)
        .flat_map(|block| block.split_once("```").unwrap().0.lines())
        .map(|line| {
            assert!(!line.contains(['\'', ';', '|', '&', '\\', '$', '`']));
            let pieces: Vec<_> = line.split('"').collect();
            assert_eq!(pieces.len() % 2, 1, "unclosed literal argument: {line}");
            let words: Vec<_> = pieces
                .iter()
                .enumerate()
                .flat_map(|(index, piece)| {
                    if index % 2 == 0 {
                        piece.split_whitespace().collect::<Vec<_>>()
                    } else {
                        vec![*piece]
                    }
                })
                .collect();
            assert_eq!(words.first(), Some(&"okf"));
            words[1..].to_vec()
        })
        .collect()
}

fn incomplete_inventory() {
    let root = tempfile::tempdir().unwrap();
    for n in 0..1001 {
        let tags = if n == 1000 { "[exception]" } else { "[]" };
        fs::write(
            root.path().join(format!("{n:04}.md")),
            format!("---\ntype: Note\ntags: {tags}\n---\nNote {n}.\n"),
        )
        .unwrap();
    }
    let query = [
        "search",
        ".",
        "--facet-filter",
        "tags[]=\"exception\"",
        "--limit",
        "1",
        "--offset",
        "0",
        "--json",
    ];
    let partial = run(root.path(), &query);
    let summary = record(&partial, "query-summary");
    assert_eq!(summary["scan_complete"], false);
    assert_eq!(summary["examined_documents"], 1000);
    assert_eq!(summary["observed_matches"], 0);
    assert!(summary["total_matches"].is_null());
    assert!(summary["next_offset"].is_null());
    record(&partial, "warning");

    for recovery in [vec!["--scan-limit", "1001"], vec!["--full-scan"]] {
        let mut args = query.to_vec();
        args.extend(recovery);
        let complete = run(root.path(), &args);
        let summary = record(&complete, "query-summary");
        assert_eq!(summary["scan_complete"], true);
        assert_eq!(summary["total_matches"], 1);
        assert!(complete.iter().any(|row| row["id"] == "/1000"));
    }
    let inventory = run(root.path(), &["list", ".", "--full-scan", "--json"]);
    assert_eq!(record(&inventory, "query-summary")["total_matches"], 1001);
    assert_eq!(
        inventory
            .iter()
            .filter(|row| row.get("trust_tier").is_some())
            .count(),
        1001
    );
}

fn cross_record_conditions(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    materialize(root.path(), doc);
    let rows = run(
        root.path(),
        &[
            "search",
            ".",
            "--facet-filter",
            "norms[].bearer=\"/teams/platform.md\"",
            "--facet-filter",
            "norms[].deadline.within=24",
            "--project",
            "norms",
            "--expand",
            "obligations",
            "--full-scan",
            "--json",
        ],
    );
    assert_eq!(record(&rows, "query-summary")["total_matches"], 1);
    let projection = record(&rows, "projection");
    let norms = &projection["fields"][0]["occurrences"][0]["value"];
    assert_eq!(norms[0]["bearer"], "/teams/platform.md");
    assert_eq!(norms[0]["deadline"]["within"], 72);
    assert_eq!(norms[1]["deadline"]["within"], 24);
    let platform = rows
        .iter()
        .find(|row| row["kind"] == "relationship" && row["edge"]["target"] == "/teams/platform")
        .unwrap();
    assert_eq!(platform["edge"]["field_path"], "norms[0].bearer");
    assert_eq!(platform["edge"]["attributes"]["deadline"]["within"], 72);
}

fn nested_authoring(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("knowledge/product");
    materialize(&bundle, doc);
    // Merge the documented model into a sidecar with an unrelated producer extension.
    let ontology = bundle.join("ontology.yaml");
    let model = fs::read_to_string(&ontology).unwrap();
    fs::write(
        &ontology,
        "# Preserve this producer extension.\nx-owner: keep-me\nokf_ontology: '0.1'\nconcepts: {Team: {}, Procedure: {}}\n",
    )
    .unwrap();
    let mut changes: yaml_serde::Value = yaml_serde::from_str(&model).unwrap();
    changes
        .as_mapping_mut()
        .unwrap()
        .remove(yaml_serde::Value::String("okf_ontology".into()));
    fs::write(
        root.path().join("changes.yaml"),
        yaml_serde::to_string(&changes).unwrap(),
    )
    .unwrap();
    let baseline = fs::read(&ontology).unwrap();
    run(
        root.path(),
        &[
            "ontology",
            "apply",
            "knowledge/product",
            "--from",
            "changes.yaml",
            "--dry-run",
        ],
    );
    assert_eq!(fs::read(&ontology).unwrap(), baseline);
    run(
        root.path(),
        &[
            "ontology",
            "apply",
            "knowledge/product",
            "--from",
            "changes.yaml",
        ],
    );
    let before: Vec<_> = example_files(doc)
        .into_iter()
        .filter(|(name, _)| name.ends_with(".md"))
        .map(|(name, _)| (name, fs::read(bundle.join(name)).unwrap()))
        .collect();
    let checks = doc.split_once("## Check the modeled behavior").unwrap().1;
    let outputs: Vec<_> = example_commands(checks)
        .into_iter()
        .map(|args| run(root.path(), &args))
        .collect();
    let effective = record(&outputs[0], "ontology_type");
    let fields = &effective["fields"][0]["effective"]["ty"]["item"]["fields"];
    assert_eq!(fields["bearer"]["required"], true);
    assert_eq!(
        fields["deadline"]["ty"]["fields"]["within"]["ty"]["constraints"]["min"],
        1
    );
    assert!(
        !outputs[2]
            .iter()
            .any(|row| row["rule"] == "ontology-violation"),
        "{:?}",
        outputs[2]
    );
    let incoming = outputs
        .last()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "relationship")
        .expect("semantic inverse");
    // Detailed backlinks may wrap the occurrence in edge; the assertion preserves its conditions.
    let edge = incoming.get("edge").unwrap_or(incoming);
    assert_eq!(edge["inverse"], "obligated-by");
    assert_eq!(edge["attributes"]["deadline"]["within"], 72);
    assert!(
        fs::read_to_string(&ontology)
            .unwrap()
            .contains("x-owner: keep-me")
    );
    for (name, bytes) in before {
        assert_eq!(fs::read(bundle.join(name)).unwrap(), bytes);
    }
}

fn scoped_cross_bundle(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    let commands = example_commands(doc.split("## Separate repositories").next().unwrap());
    for args in commands.iter().take(2) {
        run(root.path(), args);
    }
    materialize(root.path(), doc);
    let catalog = root.path().join("okf-catalog.yaml");
    let mut content = fs::read_to_string(&catalog).unwrap();
    content.push_str("  acme.unrelated:\n    location: {type: directory, path: unavailable}\n");
    fs::write(catalog, content).unwrap();
    for args in commands.iter().skip(2) {
        run(root.path(), args);
    }
    let unscoped = run(
        root.path(),
        &[
            "links",
            "metrics/revenue",
            "--bundle-id",
            "acme.product",
            "--json",
        ],
    );
    assert_eq!(record(&unscoped, "bundle-edge")["status"], "out-of-scope");
    let scoped = run(
        root.path(),
        &[
            "links",
            "metrics/revenue",
            "--bundle-id",
            "acme.product",
            "--scope-bundle",
            "acme.finance",
            "--json",
        ],
    );
    let source = scoped
        .iter()
        .find(|row| row["location"] == "sources[0].resource")
        .unwrap();
    assert_eq!(source["status"], "resolved");
    assert_eq!(source["evidence"], "same-local-file");
    assert_eq!(source["target"]["bundle"], "acme.finance");
    assert_eq!(source["target"]["id"], "/policies/margin-standard");
    let scope = record(&scoped, "scope");
    assert_eq!(scope["examined"].as_array().unwrap().len(), 2);
    assert!(
        scope["requested"]
            .as_array()
            .unwrap()
            .iter()
            .all(|id| id != "acme.unrelated")
    );
    assert!(scope["unavailable"].as_array().unwrap().is_empty());
}

fn separate_repository_references(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    let product = root.path().join("product-repo");
    let finance = root.path().join("finance-repo/knowledge/policies");
    materialize(&product, doc);
    fs::create_dir_all(&finance).unwrap();
    fs::rename(
        product.join("knowledge/finance/policies/margin-standard.md"),
        finance.join("margin-standard.md"),
    )
    .unwrap();
    fs::rename(
        product.join("knowledge/product/metrics"),
        product.join("knowledge/metrics"),
    )
    .unwrap();
    let section = doc
        .split_once("## Separate repositories")
        .unwrap()
        .1
        .split("## Optional machine-local override")
        .next()
        .unwrap();
    let yaml: Vec<_> = section
        .split("```yaml\n")
        .skip(1)
        .map(|block| block.split_once("```").unwrap().0)
        .collect();
    fs::write(product.join("okf-catalog.yaml"), yaml[0]).unwrap();
    let body = section
        .split_once("```markdown\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    fs::write(
        product.join("knowledge/metrics/revenue.md"),
        format!(
            "---\ntype: Metric\ntitle: Revenue reporting\ndescription: Uses margin.\n{}---\n{}",
            yaml[1], body
        ),
    )
    .unwrap();
    for args in example_commands(section) {
        let rows = run(&product, &args);
        if args[0] == "resolve" || args[0] == "backlinks" {
            let edge = record(&rows, "bundle-edge");
            assert_eq!(edge["status"], "resolved");
            assert_eq!(edge["target"]["bundle"], "acme.finance");
            assert_eq!(edge["target"]["id"], "/policies/margin-standard");
            assert_eq!(edge["source"]["id"], "/metrics/revenue");
        }
    }
}

fn expansion_and_pagination_cost(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    materialize(root.path(), doc);
    let base = [
        "search",
        ".",
        "--type",
        "Procedure",
        "--expand",
        "obligations",
        "--target-field",
        "title",
        "--full-scan",
        "--limit",
        "1",
        "--offset",
        "0",
        "--json",
    ];
    let mut bounded = base.to_vec();
    bounded.extend(["--expansion-targets", "1"]);
    let rows = run(root.path(), &bounded);
    assert_eq!(record(&rows, "query-summary")["scan_complete"], true);
    assert_eq!(record(&rows, "expansion-summary")["truncated"], true);
    assert!(
        rows.iter()
            .any(|row| row["kind"] == "warning" && row["reason"] == "target-limit")
    );
    let complete = run(root.path(), &base);
    assert_eq!(record(&complete, "expansion-summary")["truncated"], false);
    assert_eq!(
        complete
            .iter()
            .filter(|row| row["kind"] == "related-concept")
            .count(),
        2
    );
    for offset in ["0", "1"] {
        let page = run(
            root.path(),
            &[
                "list",
                ".",
                "--full-scan",
                "--limit",
                "1",
                "--offset",
                offset,
                "--json",
            ],
        );
        let summary = record(&page, "query-summary");
        assert_eq!(summary["returned"], 1);
        assert_eq!(summary["examined_documents"], 3);
        assert_eq!(summary["total_matches"], 3);
    }
}

fn migrate_example_document(root: &Path, bundle: &str, source_name: &str) {
    let original = fs::read_to_string(root.join(format!("legacy/{source_name}.md"))).unwrap();
    let (_, rest) = original.split_once("---\n").unwrap();
    let (metadata, body) = rest.split_once("---\n").unwrap();
    let metadata: yaml_serde::Value = yaml_serde::from_str(metadata).unwrap();
    let body_file = root.join("migration-body.md");
    fs::write(
        &body_file,
        body.replace(
            "(finance.md#review)",
            "(../../finance/notes/shared.md#review)",
        ),
    )
    .unwrap();
    let body_arg = format!("@{}", body_file.display());
    run(
        root,
        &[
            "add",
            "notes/shared",
            "--bundle-id",
            bundle,
            "--type",
            metadata["type"].as_str().unwrap(),
            "--title",
            metadata["title"].as_str().unwrap(),
            "--body",
            &body_arg,
        ],
    );
    let destination = root.join(format!("knowledge/{source_name}/notes/shared.md"));
    if source_name == "product" {
        // Narrow insertion into a newly created document: retain the exact authored extension
        // bytes, and rewrite only the declared target fields and the renamed list key.
        let custom = original
            .split_once("requirements:\n")
            .unwrap()
            .1
            .split_once("---\n")
            .unwrap()
            .0;
        let custom = format!(
            "relations:\n{}",
            custom.replace(
                "target: finance.md",
                "target: ../../finance/notes/shared.md"
            )
        );
        let created = fs::read_to_string(&destination).unwrap();
        let (front, body) = created
            .strip_prefix("---\n")
            .unwrap()
            .split_once("---\n")
            .unwrap();
        fs::write(&destination, format!("---\n{front}{custom}---\n{body}")).unwrap();
    }
    let source = serde_json::json!({"id":"original", "resource":format!("../../../legacy/{source_name}.md")});
    let source_file = root.join("original-source.json");
    fs::write(&source_file, source.to_string()).unwrap();
    let source_arg = format!("@{}", source_file.display());
    run(
        root,
        &[
            "edit",
            "notes/shared",
            "--bundle-id",
            bundle,
            "--add-source-json",
            &source_arg,
        ],
    );
}

fn resumable_structured_migration(doc: &str) {
    let root = tempfile::tempdir().unwrap();
    materialize(root.path(), doc);
    let product = root.path().join("knowledge/product/notes/shared.md");
    let finance = root.path().join("knowledge/finance/notes/shared.md");
    let sources: Vec<_> = ["product", "finance"]
        .into_iter()
        .map(|name| {
            (
                name,
                fs::read(root.path().join(format!("legacy/{name}.md"))).unwrap(),
            )
        })
        .collect();
    let mut ledger = serde_json::json!([
        {"source":"legacy/product.md", "bundle":"acme.product", "id":"notes/shared", "state":"planned"},
        {"source":"legacy/finance.md", "bundle":"acme.finance", "id":"notes/shared", "state":"planned"}
    ]);
    migrate_example_document(root.path(), "acme.product", "product");
    ledger[0]["state"] = "content-written".into();
    ledger[0]["result"] = fs::read_to_string(&product).unwrap().into();
    ledger[0]["source_bytes"] = fs::read_to_string(root.path().join("legacy/product.md"))
        .unwrap()
        .into();
    let ledger_file = root.path().join("migration-ledger.json");
    fs::write(&ledger_file, ledger.to_string()).unwrap();

    // A failed second creation must not leave a skeleton. Resume using the persisted ledger.
    let failed = Command::new(env!("CARGO_BIN_EXE_okf"))
        .current_dir(root.path())
        .env_remove("OKF_BUNDLE")
        .env_remove("OKF_CATALOG_OVERRIDES")
        .args([
            "add",
            "notes/shared",
            "--bundle-id",
            "acme.finance",
            "--type",
            "Policy",
            "--body",
            "@missing-body.md",
        ])
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(!finance.exists());
    let mut resumed: Value =
        serde_json::from_str(&fs::read_to_string(&ledger_file).unwrap()).unwrap();
    assert_eq!(
        fs::read_to_string(&product).unwrap(),
        resumed[0]["result"].as_str().unwrap()
    );
    assert_eq!(
        fs::read_to_string(root.path().join("legacy/product.md")).unwrap(),
        resumed[0]["source_bytes"].as_str().unwrap()
    );
    let completed_bytes = fs::read(&product).unwrap();
    migrate_example_document(root.path(), "acme.finance", "finance");
    resumed[1]["state"] = "content-written".into();
    assert_eq!(fs::read(&product).unwrap(), completed_bytes);

    let outputs: Vec<_> = example_commands(doc)
        .into_iter()
        .map(|args| run(root.path(), &args))
        .collect();
    assert!(
        !outputs[2]
            .iter()
            .any(|row| row["severity"] == "error" || row["rule"] == "ontology-violation"),
        "{:?}",
        outputs[2]
    );
    assert_eq!(record(&outputs[3], "query-summary")["total_matches"], 2);
    let identities: Vec<_> = outputs[3]
        .iter()
        .filter(|row| row["kind"] == "concept-identity")
        .collect();
    assert_eq!(identities.len(), 2);
    assert_ne!(identities[0]["bundle"], identities[1]["bundle"]);
    assert!(identities.iter().all(|row| row["id"] == "/notes/shared"));
    let edges: Vec<_> = outputs[6]
        .iter()
        .filter(|row| row["kind"] == "relationship")
        .collect();
    assert_eq!(edges.len(), 2);
    assert_eq!(edges[0]["edge"]["attributes"]["deadline"], 24);
    assert_eq!(edges[1]["edge"]["attributes"]["deadline"], 72);
    assert!(edges.iter().all(|row| row["edge"]["status"] == "resolved"));
    assert!(outputs[4].iter().any(
        |row| row["resource"] == "../../finance/notes/shared.md#review"
            && row["target"]["bundle"] == "acme.finance"
    ));
    let incoming: Vec<_> = outputs[5]
        .iter()
        .filter(|row| row["relationship"].is_object())
        .collect();
    assert_eq!(incoming.len(), 2);
    for name in ["product", "finance"] {
        let rows = run(
            root.path(),
            &[
                "show",
                "notes/shared",
                "--bundle-id",
                &format!("acme.{name}"),
                "--json",
            ],
        );
        let row = &rows[0];
        assert_eq!(row["sources"].as_array().unwrap().len(), 1);
        assert_eq!(
            row["sources"][0]["resource"],
            format!("../../../legacy/{name}.md")
        );
        if name == "product" {
            assert_eq!(row["x-import"]["enabled"], false);
            assert_eq!(row["x-import"]["code"], "001");
            assert!(row["x-import"]["nullable"].is_null());
            assert_eq!(row["x-import"]["empty"], serde_json::json!([]));
            assert_eq!(row["x-import"]["attachment"], "finance.md");
            assert!(row.get("requirements").is_none());
        }
    }
    for (name, bytes) in sources {
        assert_eq!(
            fs::read(root.path().join(format!("legacy/{name}.md"))).unwrap(),
            bytes
        );
    }
    for row in resumed.as_array_mut().unwrap() {
        row["state"] = "accepted".into();
    }
    fs::write(&ledger_file, resumed.to_string()).unwrap();
    // A completed rerun inspects destinations; it does not append sources or replay writes.
    assert_eq!(fs::read(&product).unwrap(), completed_bytes);
}

fn structured_mutation() {
    let root = tempfile::tempdir().unwrap();
    run(
        root.path(),
        &[
            "add",
            "procedures/onboarding",
            ".",
            "--type",
            "Procedure",
            "--body",
            "Keep this body.",
            "--set-yaml",
            "norms=[{bearer: /teams/platform.md, deadline: {within: 72}}]",
            "--set-yaml",
            "opaque={preserve: false}",
        ],
    );
    let concept = root.path().join("procedures/onboarding.md");
    let baseline = fs::read(&concept).unwrap();
    run(
        root.path(),
        &[
            "edit",
            "procedures/onboarding",
            ".",
            "--set-path",
            "deadline.within=48",
            "--dry-run",
        ],
    );
    assert_eq!(fs::read(&concept).unwrap(), baseline);
    run(
        root.path(),
        &[
            "edit",
            "procedures/onboarding",
            ".",
            "--set-path",
            "deadline.within=48",
        ],
    );
    fs::write(
        root.path().join("patch.yaml"),
        r#"
- op: test
  path: /norms/0/bearer
  value: /teams/platform.md
- op: replace
  path: /norms/0/deadline/within
  value: 48
- op: add
  path: /norms/-
  value: {bearer: /teams/security.md, deadline: {within: 24}}
"#,
    )
    .unwrap();
    run(
        root.path(),
        &[
            "edit",
            "procedures/onboarding",
            ".",
            "--patch",
            "@patch.yaml",
        ],
    );
    let content = fs::read_to_string(&concept).unwrap();
    let metadata: yaml_serde::Value =
        yaml_serde::from_str(content.split("---").nth(1).unwrap()).unwrap();
    assert_eq!(metadata["deadline"]["within"].as_i64(), Some(48));
    assert_eq!(
        metadata["norms"][0]["deadline"]["within"].as_i64(),
        Some(48)
    );
    assert_eq!(metadata["norms"].as_sequence().unwrap().len(), 2);
    assert_eq!(metadata["opaque"]["preserve"].as_bool(), Some(false));
    assert!(content.contains("Keep this body."));
    let failed = Command::new(env!("CARGO_BIN_EXE_okf"))
        .current_dir(root.path()).env_remove("OKF_BUNDLE").env_remove("OKF_CATALOG_OVERRIDES")
        .args(["edit", "procedures/onboarding", ".", "--patch",
            "[{op: replace, path: /deadline/within, value: 1}, {op: test, path: /deadline/within, value: 999}]"])
        .output().unwrap();
    assert!(!failed.status.success());
    assert_eq!(fs::read_to_string(&concept).unwrap(), content);
}

fn formal_transfer(doc: &str) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    materialize(root, doc);

    let outputs: Vec<_> = example_commands(doc)
        .iter()
        .map(|args| run(root, args))
        .collect();
    let rule = record(&outputs[1], "guidance");
    assert_eq!(rule["id"], "portfolio-privacy");
    assert_eq!(rule["instruction_role"], "task-guidance");
    let first = record(&outputs[4], "transfer-plan");
    assert_eq!(first["blocked"], true);
    assert_eq!(first["items"][0]["action"], "synthesize");
    let target = root.join("portfolio/projects/atlas.md");
    assert!(!target.exists());

    let candidate = doc
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    fs::write(root.join("transfers/candidates.json"), candidate).unwrap();
    let rows = run(
        root,
        &[
            "transfer",
            "plan",
            "transfers/report.yaml",
            "--candidates",
            "transfers/candidates.json",
            "--output",
            "transfers/ready.json",
            "--json",
        ],
    );
    let plan = record(&rows, "transfer-plan");
    assert_eq!(plan["blocked"], false);
    assert_eq!(plan["items"][0]["action"], "create");
    assert_ne!(first["digest"], plan["digest"]);
    for (bundle, rows) in [("personal", &outputs[0]), ("portfolio", &outputs[1])] {
        let token = record(rows, "context-token")["token"].as_str().unwrap();
        let checked = run(
            root,
            &[
                "bundle",
                "context",
                bundle,
                "--check-token",
                token,
                "--operation",
                "transfer apply",
                "--json",
            ],
        );
        assert_eq!(record(&checked, "context-check")["valid"], true);
    }

    run(
        root,
        &[
            "pull",
            "apply",
            "transfers/ready.json",
            "--expect",
            plan["digest"].as_str().unwrap(),
        ],
    );
    let metadata = run(root, &["show", "projects/atlas", "portfolio", "--json"]);
    assert!(
        metadata
            .iter()
            .any(|row| row["type"] == "ProjectStatus" && row["project_status"] == "on-track")
    );
    let body = run(
        root,
        &["show", "projects/atlas", "portfolio", "--body", "--json"],
    );
    assert_eq!(
        record(&body, "body")["body"],
        "The pilot started on schedule.\n"
    );
    assert!(root.join("transfers/report.yaml.ledger.json").is_file());
    for command in ["transfer", "push", "publish", "pull"] {
        let rows = run(
            root,
            &[command, "status", "transfers/report.yaml", "--json"],
        );
        assert_eq!(
            record(&rows, "transfer-status")["items"][0]["action"],
            "unchanged"
        );
    }
    assert_source_intact(root, doc);
}

fn guidance_driven_transfer(doc: &str, pull: bool) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    materialize(root, doc);
    let target = root.join("portfolio/projects/atlas.md");
    let original = fs::read_to_string(&target).unwrap();

    let mut commands = example_commands(doc);
    if pull {
        commands[1].extend(["--workflow", "pull-project-updates"]);
        commands.swap(0, 1);
    }
    let mut outputs: Vec<_> = commands.iter().map(|args| run(root, args)).collect();
    if pull {
        let workflow = record(&outputs[0], "workflow");
        assert_eq!(workflow["id"], "pull-project-updates");
        assert_eq!(workflow["selected"], true);
        outputs.swap(0, 1);
    }
    assert_eq!(record(&outputs[0], "workflow")["selected"], true);
    assert_eq!(
        record(&outputs[1], "guidance")["instruction_role"],
        "task-guidance"
    );
    for output in &outputs[2..4] {
        let summary = record(output, "query-summary");
        assert_eq!(summary["scan_complete"], true);
        assert_eq!(summary["total_matches"], 1);
    }
    assert!(
        outputs[2]
            .iter()
            .any(|row| row["id"] == "/report" && row["reported_status"] == "green")
    );
    assert!(outputs[3].iter().any(|row| row["id"] == "/projects/atlas"));
    assert_eq!(fs::read_to_string(&target).unwrap(), original);

    let source_token = record(&outputs[0], "context-token")["token"]
        .as_str()
        .unwrap();
    let check = run(
        root,
        &[
            "bundle",
            "context",
            "personal",
            "--check-token",
            source_token,
            "--operation",
            "list",
            "--json",
        ],
    );
    assert_eq!(record(&check, "context-check")["valid"], true);
    let context = record(&outputs[1], "context-token")["token"]
        .as_str()
        .unwrap();
    run(
        root,
        &[
            "edit",
            "projects/atlas",
            "portfolio",
            "--set",
            "project_status=on-track",
            "--context",
            context,
        ],
    );
    run(root, &["bundle", "validate", "portfolio"]);
    run(root, &["validate", "portfolio", "--profile", "bundle"]);
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        original.replace("at-risk", "on-track")
    );
    assert_source_intact(root, doc);
}

fn assert_source_intact(root: &Path, doc: &str) {
    for (path, content) in example_files(doc) {
        if path.starts_with("personal/") {
            assert_eq!(
                fs::read_to_string(root.join(path)).unwrap(),
                format!("{content}\n")
            );
        }
    }
}

fn manifest_pre_action_guidance() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("okf-bundle.yaml"), "manifest_version: 1\nguidance:\n  instructions: Preserve URL data; do not fetch targets without explicit authorization.\n  rules:\n    - id: writing\n      operations: [add]\n      instructions: Preserve source provenance.\n").unwrap();
    let context = run(
        root.path(),
        &["bundle", "context", ".", "--operation", "add", "--json"],
    );
    assert!(record(&context, "bundle-context")["context_digest"].is_string());
    assert!(context.iter().any(|r| {
        r["kind"] == "guidance"
            && r["instructions"]
                .as_str()
                .is_some_and(|s| s.contains("do not fetch"))
    }));
    assert!(
        context
            .iter()
            .any(|r| r["id"] == "writing" && r["content"] == "full")
    );
    fs::write(
        root.path().join("source.md"),
        "---\ntype: Note\nurl: https://example.invalid/live\n---\nURL is data.\n",
    )
    .unwrap();
    let rows = run(root.path(), &["show", "source", ".", "--json"]);
    assert!(
        rows.iter()
            .any(|r| r["url"] == "https://example.invalid/live")
    );
}

fn instruction_file_context_change() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(".okf-bundle")).unwrap();
    fs::write(
        root.path().join("okf-bundle.yaml"),
        "manifest_version: 1\nguidance:\n  instructions_file: .okf-bundle/instructions.md\n",
    )
    .unwrap();
    let instructions = root.path().join(".okf-bundle/instructions.md");
    fs::write(&instructions, "Preserve supplied URLs.\n").unwrap();
    let before = run(root.path(), &["bundle", "context", ".", "--json"]);
    fs::write(
        &instructions,
        "Preserve supplied URLs and source timestamps.\n",
    )
    .unwrap();
    let after = run(root.path(), &["bundle", "context", ".", "--json"]);
    assert_ne!(
        record(&before, "bundle-context")["context_digest"],
        record(&after, "bundle-context")["context_digest"]
    );
    let inspected = run(root.path(), &["bundle", "context", ".", "--all", "--json"]);
    assert!(
        inspected
            .iter()
            .filter(|r| r["kind"] == "guidance")
            .all(|r| r["instruction_role"] == "inspected")
    );
}

fn compiled_handoff_keeps_guidance_and_acquired_text_independent() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../knowledge/.okf-bundle/examples/context-compiler");
    fs::copy(
        fixture.join("okf-catalog.yaml"),
        root.join("okf-catalog.yaml"),
    )
    .unwrap();
    for bundle in ["tasks", "specifications", "procedures", "policies"] {
        fs::create_dir(root.join(bundle)).unwrap();
        for file in fs::read_dir(fixture.join(bundle)).unwrap() {
            let file = file.unwrap();
            if file.file_type().unwrap().is_file() {
                fs::copy(file.path(), root.join(bundle).join(file.file_name())).unwrap();
            }
        }
    }
    let scope = [
        "--catalog",
        "okf-catalog.yaml",
        "--bundle-id",
        "garden.tasks",
        "--scope-bundle",
        "garden.specifications",
        "--scope-bundle",
        "garden.procedures",
        "--scope-bundle",
        "garden.policies",
    ];
    let context_command = [
        "bundle",
        "context",
        "--operation",
        "read",
        "--operation",
        "show",
        "--token",
        "--json",
    ];
    let context = run(root, &[scope.as_slice(), &context_command].concat());
    assert_eq!(record(&context, "context-scope")["complete"], true);
    for (bundle, id) in [
        ("garden.tasks", "interpret-task-context"),
        ("garden.specifications", "interpret-specification-evidence"),
        ("garden.procedures", "read-governing-procedure-sections"),
        ("garden.policies", "interpret-policy-applicability"),
    ] {
        assert!(context.iter().any(|row| {
            row["bundle"] == bundle
                && row["id"] == id
                && row["instruction_role"] == "task-guidance"
                && row["instructions"].is_string()
        }));
    }

    fs::write(
        root.join("reads.yaml"),
        r#"request_version: 1
reads:
  - {key: qualification, bundle: garden.procedures, id: /operations, section: [Operations, Applicability]}
  - {key: recovery, bundle: garden.procedures, id: /operations, section: [Operations, Recovery]}
  - {key: review, bundle: garden.procedures, id: /operations, section: [Operations, Recovery]}
  - {key: optional, bundle: garden.policies, id: /safe-recovery, body: true, required: false}
"#,
    )
    .unwrap();
    let acquire = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_okf"))
            .current_dir(root)
            .env_remove("OKF_BUNDLE")
            .env_remove("OKF_CATALOG_OVERRIDES")
            .args(args)
            .output()
            .unwrap()
    };
    let mut read = [
        scope.as_slice(),
        &[
            "read",
            "--from",
            "@reads.yaml",
            "--guidance",
            "off",
            "--json",
        ],
    ]
    .concat();
    let mut receipts = Vec::new();
    for row in context.iter().filter(|row| row["kind"] == "context-token") {
        let file = format!("{}.receipt", row["bundle"].as_str().unwrap());
        fs::write(root.join(&file), row["token"].as_str().unwrap()).unwrap();
        receipts.push(format!("@{file}"));
    }
    assert_eq!(receipts.len(), 4);
    for receipt in &receipts {
        read.extend(["--context", receipt]);
    }
    let acquired = acquire(&read);
    assert!(
        acquired.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&acquired.stdout),
        String::from_utf8_lossy(&acquired.stderr)
    );
    let rows: Vec<Value> = std::str::from_utf8(&acquired.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.first().unwrap()["kind"], "operation-start");
    assert_eq!(rows.last().unwrap()["kind"], "operation-complete");
    assert!(!rows.iter().any(|row| row["kind"] == "guidance"));
    let result = &record(&rows, "query-result")["result"];
    let requests = result["request_outcomes"].as_array().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[1]["passage_id"], requests[2]["passage_id"]);
    assert!(requests[1]["passage_id"].is_string());
    fs::write(root.join("result.ndjson"), acquired.stdout).unwrap();

    let manifest = root.join("procedures/okf-bundle.yaml");
    let original = fs::read_to_string(&manifest).unwrap();
    let added_rule = "Read both passages together before deciding.";
    let changed = original.replace(
        "Read Operations/Applicability alongside Operations/Recovery;",
        &format!("{added_rule} Read Operations/Applicability alongside Operations/Recovery;"),
    );
    fs::write(&manifest, &changed).unwrap();
    assert!(!acquire(&read).status.success(), "stale receipt accepted");
    let current = run(root, &[scope.as_slice(), &context_command].concat());
    assert!(current.iter().any(|row| {
        row["bundle"] == "garden.procedures"
            && row["instructions"]
                .as_str()
                .is_some_and(|text| text.contains(added_rule))
    }));
    let rendered = acquire(&["render", "--from", "@result.ndjson", "--format", "agent"]);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = std::str::from_utf8(&rendered.stdout).unwrap();
    assert!(!text.contains(added_rule));
    assert!(text.contains(
        "All steps below require the upstream valve to be closed unless a section explicitly permits flow."
    ));
    assert!(text.contains(
        "If the meter has never been disconnected, recording the result is sufficient; do not remove it."
    ));

    let (before_rule, rule) = changed.rsplit_once("    instructions: |-\n").unwrap();
    let (_, settings) = rule.split_once("\nsettings:\n").unwrap();
    fs::write(
        &manifest,
        format!("{before_rule}    instructions_file: missing-guidance.md\nsettings:\n{settings}"),
    )
    .unwrap();
    let blocked_context = acquire(&[scope.as_slice(), &context_command].concat());
    assert!(!blocked_context.status.success());
    assert!(String::from_utf8_lossy(&blocked_context.stderr).contains("missing-guidance.md"));
    fs::write(&manifest, changed).unwrap();

    fs::rename(root.join("policies"), root.join("unavailable-policies")).unwrap();
    let partial = run(
        root,
        &[
            scope.as_slice(),
            &["read", "--from", "@reads.yaml", "--json"],
        ]
        .concat(),
    );
    let requests = record(&partial, "query-result")["result"]["request_outcomes"]
        .as_array()
        .unwrap();
    assert_eq!(requests[0]["status"], "acquired");
    assert_eq!(requests[1]["status"], "acquired");
    assert_eq!(requests[3]["key"], "optional");
    assert_eq!(requests[3]["status"], "unknown");
    assert_eq!(requests[3]["required"], false);
}

fn support_profile_boundary() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(".okf-bundle")).unwrap();
    fs::write(root.path().join("okf-bundle.yaml"), "manifest_version: 1\n").unwrap();
    fs::write(
        root.path().join("visible.md"),
        "---\ntype: Note\n---\n# Visible\n",
    )
    .unwrap();
    fs::write(
        root.path().join(".okf-bundle/template.md"),
        "Unstructured template\n",
    )
    .unwrap();
    let visible = run(root.path(), &["list", ".", "--json"]);
    assert!(visible.iter().any(|r| r["id"] == "/visible"));
    assert!(!visible.iter().any(|r| {
        r["id"]
            .as_str()
            .is_some_and(|id| id.contains(".okf-bundle"))
    }));
    run(root.path(), &["validate", ".", "--profile", "bundle"]);
    let core = Command::new(env!("CARGO_BIN_EXE_okf"))
        .current_dir(root.path())
        .env_remove("OKF_BUNDLE")
        .env_remove("OKF_CATALOG")
        .env_remove("OKF_CATALOG_OVERRIDES")
        .args(["validate", ".", "--profile", "core"])
        .output()
        .unwrap();
    assert!(!core.status.success());
}

#[cfg(unix)]
fn remote_review_does_not_accept() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let upstream = root.path().join("upstream");
    fs::create_dir_all(upstream.join("bundle")).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&upstream)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "user.name", "Test"]);
    fs::write(
        upstream.join("bundle/index.md"),
        "---\nokf_version: '0.2'\n---\n# Bundle\n",
    )
    .unwrap();
    fs::write(
        upstream.join("bundle/a.md"),
        "---\ntype: Note\n---\nBefore\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "initial"]);
    // Trusted local transport fixture: no network, credentials, or global Git configuration.
    let ssh = root.path().join("ssh-fixture.sh");
    fs::write(
        &ssh,
        "#!/bin/sh\nexec git-upload-pack \"$OKF_TEST_UPSTREAM\"\n",
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.path().join("okf-catalog.yaml"), "catalog_version: 2\nbundles:\n  test.remote:\n    location:\n      type: git\n      url: ssh://fixture.invalid/repository\n      ref: refs/heads/main\n      path: bundle\n").unwrap();
    let invoke = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_okf"))
            .current_dir(root.path())
            .env_remove("OKF_BUNDLE")
            .env_remove("OKF_CATALOG")
            .env_remove("OKF_CATALOG_OVERRIDES")
            .env("OKF_CACHE_DIR", root.path().join("cache"))
            .env("GIT_SSH_COMMAND", &ssh)
            .env("GIT_SSH_VARIANT", "ssh")
            .env("OKF_TEST_UPSTREAM", &upstream)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    let initial = invoke(&["catalog", "update", "--plan", "initial.yaml", "--json"]);
    let initial_rows: Vec<Value> = String::from_utf8(initial.stdout)
        .unwrap()
        .lines()
        .map(|v| serde_json::from_str(v).unwrap())
        .collect();
    assert_eq!(
        record(&initial_rows, "catalog-update-plan")["plan_kind"],
        "initial"
    );
    assert!(!root.path().join("okf-catalog.lock").exists());
    invoke(&[
        "catalog",
        "update",
        "--apply",
        "initial.yaml",
        "--allow-incomplete-impact",
    ]);
    let accepted = fs::read(root.path().join("okf-catalog.lock")).unwrap();
    fs::write(
        upstream.join("bundle/a.md"),
        "---\ntype: Note\n---\nAfter\n",
    )
    .unwrap();
    fs::write(
        upstream.join("bundle/okf-bundle.yaml"),
        "manifest_version: 1\nguidance:\n  instructions: Preserve observations.\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "candidate"]);
    let candidate = invoke(&["catalog", "update", "--plan", "candidate.yaml", "--json"]);
    let candidate_rows: Vec<Value> = String::from_utf8(candidate.stdout)
        .unwrap()
        .lines()
        .map(|v| serde_json::from_str(v).unwrap())
        .collect();
    assert_eq!(
        record(&candidate_rows, "catalog-update-plan")["plan_kind"],
        "update"
    );
    assert_eq!(
        fs::read(root.path().join("okf-catalog.lock")).unwrap(),
        accepted
    );
    let plan = fs::read_to_string(root.path().join("candidate.yaml")).unwrap();
    assert!(plan.contains("bundle/a.md"));
    assert!(plan.contains("bundle/okf-bundle.yaml"));
    assert!(plan.contains("impact_complete: false"));
}

#[cfg(not(unix))]
fn remote_review_does_not_accept() {
    // The executable transport fixture needs a POSIX ssh-command shim.
    // Preserve a non-network assertion on other hosts rather than invoking real upstreams.
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("okf-bundle.yaml"), "manifest_version: 1\n").unwrap();
    run(root.path(), &["bundle", "context", ".", "--json"]);
    assert!(!root.path().join("okf-catalog.lock").exists());
}

#[test]
fn skill_behavior_scenarios() {
    let scenarios: Value =
        serde_json::from_str(include_str!("../../../xtask/skill-behaviors.json")).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut seen = std::collections::HashSet::new();
    for case in scenarios.as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        assert!(seen.insert(id), "duplicate scenario {id}");
        assert!(!case["prompt"].as_str().unwrap().is_empty());
        assert!(!case["setup"].as_str().unwrap().is_empty());
        for key in ["skills", "pass", "fail"] {
            assert!(!case[key].as_array().unwrap().is_empty(), "{id}: {key}");
        }
        for skill in case["skills"].as_array().unwrap() {
            assert!(
                repo.join("plugins/okf/skills")
                    .join(skill.as_str().unwrap())
                    .join("SKILL.md")
                    .is_file()
            );
        }
        let doc = case["fixture"]
            .as_str()
            .map(|path| fs::read_to_string(repo.join(path)).unwrap())
            .unwrap_or_default();
        match id {
            "incomplete-inventory" => incomplete_inventory(),
            "cross-record-conditions" => cross_record_conditions(&doc),
            "nested-authoring" => nested_authoring(&doc),
            "structured-mutation" => structured_mutation(),
            "scoped-cross-bundle" => {
                scoped_cross_bundle(&doc);
                separate_repository_references(&doc);
            }
            "expansion-and-pagination-cost" => expansion_and_pagination_cost(&doc),
            "resumable-structured-migration" => resumable_structured_migration(&doc),
            "formal-transfer" => formal_transfer(&doc),
            "guidance-driven-publication" => guidance_driven_transfer(&doc, false),
            "guidance-driven-pull" => guidance_driven_transfer(&doc, true),
            "manifest-pre-action-guidance" => manifest_pre_action_guidance(),
            "instruction-file-context-change" => instruction_file_context_change(),
            "compiled-context-handoff" => {
                compiled_handoff_keeps_guidance_and_acquired_text_independent();
            }
            "remote-review-does-not-accept" => remote_review_does_not_accept(),
            "support-profile-boundary" => support_profile_boundary(),
            _ => panic!("scenario {id} has no executable workflow"),
        }
        println!("skill workflow passed: {id}");
    }
    assert_eq!(seen.len(), 15);
}

#[test]
fn generated_examples_match_show_and_ontology_runtime_contracts() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    fs::create_dir_all(root.join("knowledge/policies")).unwrap();
    let ontology = "okf_ontology: '0.1'\nconcepts: {}\n";
    fs::write(root.join("knowledge/ontology.yaml"), ontology).unwrap();
    fs::write(
        root.join("knowledge/policies/review.md"),
        "---\ntype: Policy\ntitle: Review\n---\nHello\n",
    )
    .unwrap();

    for (page, expected) in [
        (
            include_str!("../../../plugins/okf/references/commands/ontology-apply.md"),
            "min: 0",
        ),
        (
            include_str!("../../../plugins/okf/references/commands/ontology-field-type-add.md"),
            "min: 0",
        ),
        (
            include_str!("../../../plugins/okf/references/commands/ontology-add.md"),
            "type: enum",
        ),
        (
            include_str!("../../../plugins/okf/references/commands/show.md"),
            "\"kind\":\"line-range\"",
        ),
    ] {
        let command = page
            .split_once("```sh\n")
            .unwrap()
            .1
            .lines()
            .next()
            .unwrap();
        let args = shlex::split(command).unwrap();
        assert_eq!(args[0], "okf");
        let output = Command::new(env!("CARGO_BIN_EXE_okf"))
            .current_dir(root)
            .args(&args[1..])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains(expected));
    }
    assert_eq!(
        fs::read_to_string(root.join("knowledge/ontology.yaml")).unwrap(),
        ontology
    );

    let schema = run(root, &["schema", "--json"]);
    let show = schema.iter().find(|r| r["name"] == "show").unwrap();
    for (flag, value) in [
        ("--body", None),
        ("--lines", Some("1:2")),
        ("--numbered", None),
        ("--outline", None),
        ("--project", Some("$id")),
    ] {
        let mut args = vec!["show", "policies/review", "knowledge", "--json", flag];
        args.extend(value);
        let rows = run(root, &args);
        assert_eq!(rows[0]["kind"], show["output"]["stream_when"][flag]);
    }
}
