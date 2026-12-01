//! Query-v2 requirement and traversal contracts over small independent fixtures.

use okf_core::query::{
    definition::QueryDefinition,
    engine::{
        EvaluationLimits, ExaminationScope, ExplainOptions, QueryInputs, QueryRequest, QueryStart,
        ReadSession, SelectionInput, SessionOptions,
    },
    evidence::{Coverage, QueryResult, ReadStatus, Satisfaction},
};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

const AT: &str = "2026-11-30T12:00:00Z";

fn write(root: &Path, path: &str, contents: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn session(root: &Path) -> SessionOptions {
    SessionOptions::new(
        SelectionInput::new(root.to_owned()).with_path(root.to_string_lossy().into_owned()),
    )
    .with_evaluation_time(AT.into())
}

fn run(
    options: SessionOptions,
    definition: &str,
    start: QueryStart,
) -> okf_core::error::Result<QueryResult> {
    let request = QueryRequest::inline(
        QueryDefinition::parse(definition)?,
        start,
        QueryInputs::new(),
    )
    .with_explain(ExplainOptions::default());
    ReadSession::open(options)?.evaluate(request)
}

fn concept() -> QueryStart {
    QueryStart::parse_concept("/a").unwrap()
}

fn statuses(result: &QueryResult) -> BTreeMap<&str, Satisfaction> {
    result
        .requirements()
        .iter()
        .map(|requirement| (requirement.rule(), requirement.status()))
        .collect()
}

#[test]
fn direct_session_validates_manifest_operations() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let valid = r#"
manifest_version: 1
guidance:
  rules:
  - id: inspect
    operations: [read, bundle resource list]
    instructions: Inspect the selected evidence.
"#;
    write(root, "okf-bundle.yaml", valid);
    ReadSession::open(session(root)).unwrap();

    let invalid = valid.replace("bundle resource list", "unrecognized-operation");
    write(root, "okf-bundle.yaml", &invalid);
    assert!(okf_core::bundle::manifest::parse_with_commands(&invalid, None).is_ok());
    let error = ReadSession::open(session(root)).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unknown or unsupported operation \"unrecognized-operation\"")
    );
}

#[test]
fn a_certain_route_only_settles_its_own_origins() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "okf-bundle.yaml",
        r#"
manifest_version: 2
settings:
  query_presets:
    tasks:
      operations: [list]
      query: {type: Task}
"#,
    );
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
field_types:
  Reading:
    base: object
    fields:
      to: {type: string}
      approved: {type: bool}
concepts:
  Task:
    fields:
      readings: {type: list, item: Reading}
    references:
      targets: {selector: "readings[].to", target: Procedure, cardinality: "0..n"}
    relationships:
      read: {reference: targets, kind: reads, attributes: {approved: "readings[].approved"}}
  Procedure: {}
"#,
    );
    write(
        root,
        "a.md",
        "---\ntype: Task\nreadings: [{to: p.md, approved: true}]\n---\n",
    );
    write(
        root,
        "b.md",
        "---\ntype: Task\nreadings: [{to: p.md, approved: malformed}]\n---\n",
    );
    write(
        root,
        "p.md",
        "---\ntype: Procedure\nstatus: deprecated\n---\n",
    );
    let result = run(
        session(root),
        r#"
query_version: 2
from: {list: {preset: tasks}}
branches:
- id: reviewed
  from: "$start"
  steps:
  - links: {rule: [read], edge: ["approved=true"]}
requirements:
- id: single-distinct-procedure
  in: reviewed
  assert: {count: {min: 1, max: 1}}
- id: every-task
  for_each: "$start"
  in: reviewed
  assert: {count: {min: 1}}
- id: known-counterexample
  in: reviewed
  assert: {all: ['$effective_status!="deprecated"']}
"#,
        QueryStart::Preset,
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(
        statuses(&result),
        BTreeMap::from([
            ("single-distinct-procedure", Satisfaction::Passed),
            ("every-task", Satisfaction::Unknown),
            ("known-counterexample", Satisfaction::Failed),
        ])
    );
    let each = result
        .requirements()
        .iter()
        .find(|requirement| requirement.rule() == "every-task")
        .unwrap();
    let obligations = each.evidence()["obligations"].as_array().unwrap();
    assert_eq!(obligations[0]["origin"]["source"]["id"], "/a");
    assert_eq!(obligations[0]["status"], "passed");
    assert_eq!(obligations[1]["origin"]["source"]["id"], "/b");
    assert_eq!(obligations[1]["status"], "unknown");
}

#[test]
fn independent_unavailable_preset_does_not_invent_task_correlations() {
    let tmp = tempfile::tempdir().unwrap();
    write(
        tmp.path(),
        "okf-catalog.yaml",
        r#"
catalog_version: 2
default_bundle: test.tasks
bundles:
  test.tasks: {location: {type: directory, path: tasks}}
  test.unavailable: {location: {type: directory, path: unavailable}}
"#,
    );
    write(tmp.path(), "tasks/a.md", "---\ntype: Task\n---\n");
    let options = SessionOptions::new(
        SelectionInput::new(tmp.path().to_owned()).with_bundle_id("test.tasks".into()),
    )
    .with_evaluation_time(AT.into())
    .with_scope(ExaminationScope::Catalog);
    let result = run(
        options,
        r#"
query_version: 2
from: concept
branches:
- id: independent
  from: {list: {bundle: test.unavailable, preset: unknown}}
- id: union
  from: ["$start", independent]
requirements:
- id: each-task
  for_each: "$start"
  in: union
  assert: {count: {min: 1, max: 1}}
- id: all-candidates
  in: union
  assert: {count: {min: 1, max: 1}}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(
        statuses(&result),
        BTreeMap::from([
            ("each-task", Satisfaction::Passed),
            ("all-candidates", Satisfaction::Unknown),
        ])
    );
}

#[test]
fn a_broken_reference_is_one_occurrence_and_no_concept() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Task:
    references:
      reading: {target: Task, cardinality: "0..n"}
    relationships:
      read: {reference: reading, kind: reads}
"#,
    );
    write(root, "a.md", "---\ntype: Task\nreading: missing.md\n---\n");
    let result = run(
        session(root),
        r#"
query_version: 2
from: concept
branches:
- {id: readings, from: "$start", steps: [{links: {rule: [read]}}]}
select:
- {id: reading, from: readings, body: true}
requirements:
- {id: declared, in: "$start", assert: {all: [reading exists]}}
- {id: count-occurrences, in: readings, assert: {count: {min: 1, unit: occurrence}}}
- {id: count-concepts, in: readings, assert: {count: {max: 0, unit: concept}}}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(
        statuses(&result),
        BTreeMap::from([
            ("declared", Satisfaction::Passed),
            ("count-occurrences", Satisfaction::Passed),
            ("count-concepts", Satisfaction::Passed),
            ("reading", Satisfaction::Failed),
        ])
    );
    assert_eq!(result.inclusions()[0].status(), ReadStatus::Failed);
    assert_eq!(result.inclusions()[0].source().id(), "/missing");
}

#[test]
fn bounded_repeat_retains_unexamined_cycle_and_fixed_step_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "a.md", "---\ntype: Task\n---\n[B](b.md)\n");
    write(root, "b.md", "---\ntype: Task\n---\n[A](a.md)\n");
    let definition = r#"
query_version: 2
from: concept
branches:
- id: links
  from: "$start"
  steps:
  - links: {}
REPEAT_LINE
requirements:
- {id: two-occurrences, in: links, assert: {count: {min: 2, unit: occurrence}}}
"#;
    let result = run(
        session(root),
        &definition.replace("REPEAT_LINE", "    repeat: {max_depth: 1}"),
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(statuses(&result)["two-occurrences"], Satisfaction::Unknown);
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == "repeat-depth-limit")
    );
    let result = run(
        session(root),
        &definition.replace("REPEAT_LINE", ""),
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Complete);
    assert_eq!(statuses(&result)["two-occurrences"], Satisfaction::Failed);
}

#[test]
fn unknown_relationship_interpretation_creates_selection_and_requirement_coverage_gaps() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "a.md", "---\ntype: Undeclared\n---\n");
    let result = run(
        session(root),
        r#"
query_version: 2
from: concept
branches:
- {id: readings, from: "$start", steps: [{links: {rule: [read]}}]}
select:
- {id: reads, from: readings, body: true}
requirements:
- {id: minimum, in: readings, assert: {count: {min: 1}}}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(result.outcome().acquisition(), Coverage::Partial);
    assert!(result.inclusions().is_empty());
    assert_eq!(
        statuses(&result),
        BTreeMap::from([
            ("minimum", Satisfaction::Unknown),
            ("reads", Satisfaction::Unknown),
        ])
    );
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == "unavailable-interpretation")
    );
}

#[test]
fn temporal_record_predicates_use_one_event_and_numeric_orders_keep_integer_precision() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Review:
    fields:
      observations: {type: int}
"#,
    );
    write(
        root,
        "a.md",
        r#"---
type: Review
observations: 9007199254740993
generated: {by: "process:fixture", at: "2026-11-30T10:00:00Z"}
verified:
- {by: "human:alice", at: "2026-11-30T03:00:00-08:00"}
- {by: "human:bob", at: "2026-11-30T04:00:00-08:00"}
stale_after: "2026-11-30T04:00:00-08:00"
sources: [{resource: source.md, fingerprint: {content_sha256: recorded}}]
---
"#,
    );
    let result = run(session(root), r#"
query_version: 2
from: concept
select:
- {id: dates, from: "$start", project: [$latest_verified_at, $verification_current, "sources[].fingerprint.content_sha256"]}
requirements:
- id: reviewer-at-same-time
  in: "$start"
  assert:
    all:
    - record:
        field: verified
        quantifier: any
        where:
        - 'by="human:alice"'
        - {field: at, op: gte, as: timestamp, value: {time: evaluation, offset_seconds: 0}}
- id: expiry
  in: "$start"
  assert:
    all:
    - {field: stale_after, op: gt, as: timestamp, value: {time: evaluation, offset_seconds: 0}}
- id: valid
  in: "$start"
  assert:
    all:
    - '$verification_current=true'
    - 'sources[].fingerprint exists'
    - {field: observations, op: gt, as: number, value: 9007199254740992.0}
"#, concept()).unwrap();
    assert_eq!(
        statuses(&result),
        BTreeMap::from([
            ("dates", Satisfaction::Passed),
            ("reviewer-at-same-time", Satisfaction::Failed),
            ("expiry", Satisfaction::Failed),
            ("valid", Satisfaction::Passed),
        ])
    );
    let projection = &result.projections()[0];
    assert_eq!(projection.cells()[0]["value"], "2026-11-30T04:00:00-08:00");
    assert_eq!(projection.cells()[1]["value"], true);
}

#[test]
fn completed_payload_survives_document_budget_exhaustion_in_another_branch() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "a.md", "---\ntype: Task\n---\n[B](b.md)\n");
    write(root, "b.md", "---\ntype: Task\n---\nBody.\n");
    let result = run(
        session(root).with_limits(EvaluationLimits::default().with_documents(1)),
        r#"
query_version: 2
from: concept
branches:
- {id: links, from: "$start", steps: [{links: {}}]}
select:
- {id: known, from: "$start", body: true}
- {id: unknown, from: links, body: true}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(result.outcome().acquisition(), Coverage::Partial);
    assert_eq!(result.inclusions()[0].status(), ReadStatus::Acquired);
    assert_eq!(result.inclusions()[1].status(), ReadStatus::Unknown);
    assert_eq!(result.passages().len(), 1);
    let evidence = serde_json::to_value(&result).unwrap();
    assert!(
        evidence["baseline"]["membership"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert_eq!(
        evidence["outcome"]["satisfaction"],
        Value::String("unknown".into())
    );
}

#[test]
fn mixed_directions_keep_terminal_context_and_correlate_count_predicates() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "a.md",
        "---\ntype: Task\nstatus: deprecated\n---\n[Read](b.md#review)\n",
    );
    write(
        root,
        "b.md",
        "---\ntype: Task\nstatus: stable\n---\n# Review\nEvidence.\n",
    );
    let result = run(
        session(root),
        r#"
query_version: 2
from: concept
branches:
- {id: outgoing, from: "$start", steps: [{links: {}}]}
- {id: incoming, from: outgoing, steps: [{backlinks: {}}]}
- {id: mixed, from: [outgoing, incoming]}
select:
- {id: section, from: mixed, section: {from_reference: true}, required: false}
requirements:
- id: stable-witness
  in: mixed
  assert:
    count: {min: 1, max: 1, unit: occurrence, where: ['status="stable"']}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(statuses(&result)["stable-witness"], Satisfaction::Passed);
    assert_eq!(result.outcome().acquisition(), Coverage::Partial);
    assert_eq!(result.passages().len(), 1);
    assert_eq!(result.passages()[0].source().id(), "/b");
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|record| record.code() == "selector-context-mismatch")
    );
}

#[test]
fn kind_filter_narrows_target_type_declarations_and_correlates_large_lists() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
field_types:
  Reading:
    base: object
    fields:
      to: {type: string}
      kind: {type: enum, values: [policy, note]}
      approved: {type: bool}
concepts:
  Task:
    fields:
      readings: {type: list, item: Reading}
    references:
      targets: {selector: "readings[].to", target: [Policy, Note], cardinality: "0..n"}
    relationships:
      read:
        reference: targets
        kind_selector: "readings[].kind"
        kinds:
          policy: {inverse: policy-consumer, target: Policy}
          note: {inverse: note-consumer, target: Note}
        attributes: {approved: "readings[].approved"}
  Policy:
    fields:
      enabled: {type: bool}
  Note: {}
"#,
    );
    let mut doc = String::from("---\ntype: Task\nreadings:\n");
    for _ in 0..4_096 {
        doc.push_str("- {to: n.md, kind: note, approved: true}\n");
    }
    doc.push_str("- {to: p.md, kind: policy, approved: false}\n");
    doc.push_str("- {to: p.md, kind: policy, approved: true}\n---\n");
    write(root, "a.md", &doc);
    write(root, "n.md", "---\ntype: Note\n---\n");
    write(root, "p.md", "---\ntype: Policy\nenabled: true\n---\n");
    let result = run(
        session(root),
        r#"
query_version: 2
from: concept
branches:
- id: policies
  from: "$start"
  steps:
  - links:
      kind: [policy]
      related: ["enabled=true"]
      edge: ["approved=true"]
requirements:
- id: approved
  in: policies
  assert: {count: {min: 1, max: 1, unit: occurrence}}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(statuses(&result)["approved"], Satisfaction::Passed);
    assert_eq!(result.derivations().len(), 2);
    assert_eq!(
        result.derivations()[1]["terminal"]["attributes"]["approved"],
        true
    );
}

#[test]
fn legacy_preset_field_filters_are_typed_and_decision_rejects_unmapped_scalars() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "okf-bundle.yaml",
        r#"
manifest_version: 2
settings:
  query_presets:
    policies:
      operations: [list]
      query: {type: Policy, field: [enabled=true]}
"#,
    );
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Policy:
    fields:
      enabled: {type: bool}
      applies: {type: enum, values: [yes, no]}
"#,
    );
    write(
        root,
        "a.md",
        "---\ntype: Policy\nenabled: true\napplies: yes\n---\n",
    );
    let valid = r#"
query_version: 2
from: {list: {preset: policies}}
requirements:
- id: decision
  in: "$start"
  assert:
    all:
    - decision: {field: applies, pass: [yes], fail: [no], unknown: []}
"#;
    let result = run(session(root), valid, QueryStart::Preset).unwrap();
    assert_eq!(statuses(&result)["decision"], Satisfaction::Passed);
    let invalid = valid.replace("pass: [yes]", "pass: [yes, false]");
    let error = run(session(root), &invalid, QueryStart::Preset).unwrap_err();
    assert!(error.to_string().contains("cover the declared enum"));
}

#[test]
fn standard_source_mappings_preserve_declared_targets_and_detect_git_path_disagreement() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let status = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success());
    write(
        root,
        "okf-catalog.yaml",
        r#"
catalog_version: 2
default_bundle: test.main
bundles:
  test.main: {location: {type: directory, path: main}}
"#,
    );
    write(
        root,
        "main/b.md",
        "---\ntype: Record\n---\nDeclared material.\n",
    );
    write(
        root,
        "main/c.md",
        "---\ntype: Record\n---\nOther material.\n",
    );
    let options = || {
        SessionOptions::new(SelectionInput::new(root.to_owned()).with_bundle_id("test.main".into()))
            .with_evaluation_time(AT.into())
    };
    let definition = r#"
query_version: 2
from: concept
branches:
- {id: sources, from: "$start", steps: [{links: {}}]}
select:
- {id: body, from: sources, body: true}
"#;
    write(
        root,
        "main/a.md",
        "---\ntype: Record\nsources: [{resource: 'https://example.invalid/item', kind: url, bundle_ref: {id: test.main, path: b.md}}]\n---\n",
    );
    let result = run(options(), definition, concept()).unwrap();
    assert_eq!(result.outcome().satisfaction(), Satisfaction::Passed);
    assert_eq!(result.passages()[0].source().id(), "/b");
    write(
        root,
        "main/a.md",
        "---\ntype: Record\nsources: [{resource: main/b.md, kind: git-path, bundle_ref: {id: test.main, path: c.md}}]\n---\n",
    );
    let result = run(options(), definition, concept()).unwrap();
    assert_eq!(result.outcome().satisfaction(), Satisfaction::Failed);
    assert!(result.passages().is_empty());
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|record| record.code() == "source-reference-mismatch")
    );
}

#[test]
fn authored_and_caller_limits_bound_edges_separately_from_explanation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "a.md", "---\ntype: Task\n---\n[B](b.md) [C](c.md)\n");
    write(root, "b.md", "---\ntype: Task\n---\nB.\n");
    write(root, "c.md", "---\ntype: Task\n---\nC.\n");
    let definition = r#"
query_version: 2
from: concept
limits: {edges: 2}
branches:
- {id: links, from: "$start", steps: [{links: {}}]}
select:
- {id: output, from: links, body: true}
"#;
    let result = run(
        session(root).with_limits(EvaluationLimits::default().with_edges(1)),
        definition,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(result.passages().len(), 1);
    let result = run(
        session(root).with_limits(EvaluationLimits::default().with_trace_entries(1)),
        definition,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Complete);
    assert_eq!(result.explanation().coverage(), Coverage::Partial);
    assert_eq!(result.passages().len(), 2);
}

#[test]
fn statically_known_field_types_reject_incompatible_literals_and_bound_operands() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Policy:
    fields:
      enabled: {type: bool}
"#,
    );
    write(root, "a.md", "---\ntype: Policy\nenabled: true\n---\n");
    let invalid_literal = r#"
query_version: 2
from: concept
requirements:
- id: enabled
  in: "$start"
  assert:
    all:
    - {field: enabled, op: eq, value: "true"}
"#;
    let error = run(session(root), invalid_literal, concept()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("incompatible comparison operand type")
    );
    let definition = invalid_literal
        .replace(
            "from: concept",
            "from: concept\ninputs: {flag: {type: string, required: true}}",
        )
        .replace("value: \"true\"", "value: {input: flag}");
    let request = QueryRequest::inline(
        QueryDefinition::parse(&definition).unwrap(),
        concept(),
        BTreeMap::from([("flag".into(), Value::String("true".into()))]),
    );
    let error = ReadSession::open(session(root))
        .unwrap()
        .evaluate(request)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("incompatible comparison operand type")
    );
}

#[test]
fn named_evaluation_budget_preserves_smaller_independent_delivery() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "a.md",
        &format!(
            "---\ntype: Record\n---\n[B](b.md)\n{}",
            "\"".repeat(100_000)
        ),
    );
    write(
        root,
        "b.md",
        "---\ntype: Record\n---\nSmall independent passage.\n",
    );
    write(
        root,
        "okf-bundle.yaml",
        r#"
manifest_version: 2
settings:
  saved_queries:
    packet:
      query_version: 2
      from: concept
      branches:
      - {id: links, from: "$start", steps: [{links: {}}]}
      select:
      - {id: large, from: "$start", body: true}
      - {id: small, from: links, body: true}
"#,
    );
    let max = 24 * 1024;
    let options =
        session(root).with_limits(EvaluationLimits::default().with_encoded_result_bytes(max));
    let result = ReadSession::open(options)
        .unwrap()
        .evaluate(QueryRequest::named(
            "packet".into(),
            concept(),
            QueryInputs::new(),
        ))
        .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Complete);
    assert_eq!(result.outcome().acquisition(), Coverage::Partial);
    assert_eq!(statuses(&result)["large"], Satisfaction::Unknown);
    assert_eq!(statuses(&result)["small"], Satisfaction::Passed);
    assert_eq!(result.passages().len(), 1);
    assert_eq!(result.passages()[0].source().id(), "/b");
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|record| record.code() == "resource-limit")
    );
    assert!(
        okf_core::query::evidence::encode_result(&result)
            .unwrap()
            .len()
            <= max
    );
}

#[test]
fn one_unavailable_section_has_a_finite_possible_count() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "okf-catalog.yaml",
        r#"
catalog_version: 2
default_bundle: test.main
bundles:
  test.main: {location: {type: directory, path: main}}
  test.other: {location: {type: directory, path: other}}
"#,
    );
    write(
        root,
        "main/a.md",
        "---\ntype: Record\n---\n[Read](okf://test.other/b.md)\n",
    );
    write(
        root,
        "other/b.md",
        "---\ntype: Record\n---\n# Wanted\nEvidence.\n",
    );
    let result = run(
        SessionOptions::new(
            SelectionInput::new(root.to_owned()).with_bundle_id("test.main".into()),
        ),
        r#"
query_version: 2
from: concept
branches:
- {id: readings, from: "$start", steps: [{links: {}}]}
select:
- {id: optional, from: readings, section: [Wanted], required: false}
requirements:
- {id: maximum, in: readings, assert: {count: {max: 1, unit: passage}}}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(result.outcome().examination(), Coverage::Partial);
    assert_eq!(result.outcome().acquisition(), Coverage::Partial);
    let requirement = &result.requirements()[0];
    assert_eq!(requirement.status(), Satisfaction::Passed);
    assert_eq!(requirement.evidence()["lower"], 0);
    assert_eq!(requirement.evidence()["upper"], 1);
}

#[test]
fn named_rules_attribute_inputs_and_share_the_retryable_cause_of_partial_membership() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "okf-catalog.yaml",
        r#"
catalog_version: 2
default_bundle: test.tasks
bundles:
  test.tasks: {location: {type: directory, path: tasks}}
  test.policies: {location: {type: directory, path: policies}}
"#,
    );
    write(root, "tasks/a.md", "---\ntype: Task\n---\nAssignment.\n");
    write(
        root,
        "policies/okf-bundle.yaml",
        r#"
manifest_version: 2
settings:
  query_presets:
    applicable:
      operations: [list]
      query: {type: Policy}
"#,
    );
    write(
        root,
        "policies/ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Policy:
    fields:
      applies: {type: bool}
"#,
    );
    write(
        root,
        "policies/site.md",
        "---\ntype: Policy\napplies: true\n---\nConfirm on site.\n",
    );
    let definition = QueryDefinition::parse(
        r#"
query_version: 2
from: concept
branches:
- {id: policy-candidates, from: {list: {bundle: test.policies, preset: applicable}}}
- {id: applicable-policies, from: policy-candidates, where: [applies=true]}
- {id: combined, from: ["$start", applicable-policies]}
select:
- {id: policies, from: applicable-policies, body: true}
requirements:
- {id: reviewed-policy, in: applicable-policies, assert: {all: [applies=true]}}
- {id: independent, in: "$start", assert: {all: ['type="Task"']}}
- {id: correlated, for_each: "$start", in: combined, assert: {count: {min: 1, max: 1}}}
"#,
    )
    .unwrap();
    let evaluate = || {
        let options = SessionOptions::new(
            SelectionInput::new(root.to_owned()).with_bundle_id("test.tasks".into()),
        )
        .with_scope(ExaminationScope::Catalog);
        ReadSession::open(options)
            .unwrap()
            .evaluate(QueryRequest::inline(
                definition.clone(),
                concept(),
                QueryInputs::new(),
            ))
            .unwrap()
    };

    let complete = evaluate();
    let document = complete
        .sources()
        .iter()
        .find(|observation| observation.locator() == "okf://test.policies/site")
        .unwrap();
    let ontology = complete
        .sources()
        .iter()
        .find(|observation| observation.locator() == "test.policies/ontology")
        .unwrap();
    for name in ["applicable-policies", "reviewed-policy", "policies"] {
        assert!(document.consumers().iter().any(|rule| rule == name));
        assert!(ontology.consumers().iter().any(|rule| rule == name));
        assert!(
            complete.baseline().membership()[0]
                .consumers()
                .iter()
                .any(|rule| rule == name)
        );
    }
    assert!(
        document
            .consumers()
            .iter()
            .any(|rule| rule == "policy-candidates")
    );
    assert!(
        !document
            .consumers()
            .iter()
            .any(|rule| matches!(rule.as_str(), "independent" | "correlated")
                || rule.starts_with("selection-"))
    );

    let _writer = okf_core::mutate::transaction::writer_lock(&root.join("policies")).unwrap();
    let incomplete = evaluate();
    let busy = incomplete
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code() == "lock-busy")
        .unwrap();
    assert!(busy.retryable());
    for name in ["policies", "reviewed-policy"] {
        let requirement = incomplete
            .requirements()
            .iter()
            .find(|requirement| requirement.rule() == name)
            .unwrap();
        assert_eq!(requirement.status(), Satisfaction::Unknown);
        assert!(
            requirement
                .diagnostic_ids()
                .iter()
                .any(|id| id == busy.id())
        );
    }
    for name in ["independent", "correlated"] {
        let requirement = incomplete
            .requirements()
            .iter()
            .find(|requirement| requirement.rule() == name)
            .unwrap();
        assert_eq!(requirement.status(), Satisfaction::Passed);
        assert!(requirement.diagnostic_ids().is_empty());
    }
}

#[test]
fn malformed_temporal_source_value_links_diagnostics_without_explain() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "a.md",
        "---\ntype: Record\nstale_after: untyped\n---\nA record.\n",
    );
    let definition = QueryDefinition::parse(
        r#"
query_version: 2
from: concept
branches:
- id: current
  from: "$start"
  where:
  - {field: stale_after, op: gt, as: timestamp, value: {time: evaluation, offset_seconds: 0}}
select:
- {id: optional, from: current, body: true, required: false}
requirements:
- id: current-record
  in: "$start"
  assert:
    all:
    - {field: stale_after, op: gt, as: timestamp, value: {time: evaluation, offset_seconds: 0}}
"#,
    )
    .unwrap();
    let result = ReadSession::open(session(root))
        .unwrap()
        .evaluate(QueryRequest::inline(
            definition,
            concept(),
            QueryInputs::new(),
        ))
        .unwrap();
    assert_eq!(result.explanation().coverage(), Coverage::NotRequested);
    let cause = result
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code() == "timestamp-unavailable")
        .unwrap();
    assert!(cause.message().contains("stale_after"));
    assert!(cause.affected().iter().any(|source| source == "/a"));
    assert_eq!(result.requirements()[0].status(), Satisfaction::Unknown);
    assert!(
        result.requirements()[0]
            .diagnostic_ids()
            .iter()
            .any(|id| id == cause.id())
    );
    assert!(
        result.inclusions()[0]
            .diagnostic_ids()
            .iter()
            .any(|id| id == cause.id())
    );
}

#[test]
fn unrepresentable_edge_attribute_keeps_passages_and_independent_required_peer() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
field_types:
  Reading:
    base: object
    fields:
      target: {type: string}
      needed: {type: bool}
      purpose: {type: string}
concepts:
  Record:
    fields:
      readings: {type: list, item: Reading}
    references:
      readings: {selector: "readings[].target", target: Record, cardinality: "0..n"}
    relationships:
      read:
        reference: readings
        kind: reading
        attributes: {needed: "readings[].needed", purpose: "readings[].purpose"}
"#,
    );
    write(
        root,
        "a.md",
        r#"---
type: Record
readings:
- target: b.md
  needed:
    ? [sequence, key]
    : true
  purpose: Known purpose on the malformed occurrence.
- target: c.md
  needed: true
  purpose: A separate, known required occurrence.
---
"#,
    );
    write(root, "b.md", "---\ntype: Record\n---\nFirst reading.\n");
    write(root, "c.md", "---\ntype: Record\n---\nSecond reading.\n");
    let result = run(
        session(root),
        r#"
query_version: 2
from: concept
branches:
- {id: readings, from: "$start", steps: [{links: {rule: [read]}}]}
select:
- id: include-readings
  from: readings
  body: true
  required: {edge: needed}
  purpose: {edge: purpose}
"#,
        concept(),
    )
    .unwrap();
    assert_eq!(result.passages().len(), 2);
    assert_eq!(result.outcome().acquisition(), Coverage::Complete);
    assert_eq!(
        result.inclusions()[0].purpose(),
        Some("Known purpose on the malformed occurrence.")
    );
    assert_eq!(result.requirements()[0].status(), Satisfaction::Unknown);
    assert_eq!(result.requirements()[1].status(), Satisfaction::Passed);
    let cause = result
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code() == "edge-attribute-unavailable")
        .unwrap();
    assert!(cause.message().contains("needed"));
    assert!(
        result.requirements()[0]
            .diagnostic_ids()
            .iter()
            .any(|id| id == cause.id())
    );
    assert!(result.requirements()[1].diagnostic_ids().is_empty());
    let terminal = &result.derivations()[1]["terminal"];
    assert!(terminal["attributes"].get("needed").is_none());
    assert!(terminal["unavailable_attributes"]["needed"].is_string());
    assert_eq!(
        result.derivations()[2]["terminal"]["attributes"]["needed"],
        true
    );
}

#[test]
fn terminal_attribute_depth_and_bytes_cannot_crowd_out_a_compact_result() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "ontology.yaml",
        r#"
okf_ontology: "0.1"
concepts:
  Record:
    fields:
      text: {type: string}
      notes: {type: list, item: string}
    references:
      target: {target: Record, cardinality: "0..n"}
    relationships:
      read:
        reference: target
        kind: reading
        attributes: {text: text, notes: notes, title: title}
"#,
    );
    write(root, "b.md", "---\ntype: Record\n---\nSmall passage.\n");
    let definition = r#"
query_version: 2
from: concept
branches:
- {id: readings, from: "$start", steps: [{links: {rule: [read]}}]}
select:
- {id: receive, from: readings, body: true}
"#;

    let nested = format!("{}entry{}", "[".repeat(70), "]".repeat(70));
    write(
        root,
        "a.md",
        &format!("---\ntype: Record\ntarget: b.md\ntext: Peer.\nnotes: {nested}\n---\n"),
    );
    let report = run(session(root), definition, concept()).unwrap();
    assert_eq!(report.outcome().satisfaction(), Satisfaction::Passed);
    assert_eq!(report.passages().len(), 1);
    assert_eq!(
        report.derivations()[1]["terminal"]["attributes"]["text"],
        "Peer."
    );
    assert_eq!(
        report.derivations()[1]["terminal"]["unavailable_attributes"]["notes"],
        "encoded result depth limit"
    );
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diag| diag.code() == "edge-attribute-unavailable")
    );
    okf_core::query::evidence::encode_result(&report).unwrap();

    let ceiling = 12_000;
    let large = "x".repeat(11_500);
    write(
        root,
        "a.md",
        &format!("---\ntype: Record\ntarget: b.md\ntext: {large}\nnotes: [Peer.]\n---\n"),
    );
    let report = run(
        session(root).with_limits(EvaluationLimits::default().with_encoded_result_bytes(ceiling)),
        definition,
        concept(),
    )
    .unwrap();
    assert_eq!(report.outcome().satisfaction(), Satisfaction::Passed);
    assert_eq!(report.passages().len(), 1);
    assert_eq!(
        report.derivations()[1]["terminal"]["attributes"]["notes"],
        serde_json::json!(["Peer."])
    );
    assert_eq!(
        report.derivations()[1]["terminal"]["unavailable_attributes"]["text"],
        "encoded result byte limit"
    );
    assert!(
        okf_core::query::evidence::encode_result(&report)
            .unwrap()
            .len()
            <= ceiling
    );

    let left = "l".repeat(11_500);
    let right = "r".repeat(11_500);
    write(
        root,
        "a.md",
        &format!(
            "---
type: Record
target: b.md
title: Peer.
text: {left}
notes: [{right}]
---
"
        ),
    );
    let report = run(
        session(root).with_limits(EvaluationLimits::default().with_encoded_result_bytes(ceiling)),
        definition,
        concept(),
    )
    .unwrap();
    assert_eq!(report.outcome().satisfaction(), Satisfaction::Passed);
    assert_eq!(report.passages().len(), 1);
    let terminal = &report.derivations()[1]["terminal"];
    assert_eq!(terminal["attributes"]["title"], "Peer.");
    for field in ["text", "notes"] {
        assert_eq!(
            terminal["unavailable_attributes"][field],
            "encoded result byte limit"
        );
    }
    assert!(
        okf_core::query::evidence::encode_result(&report)
            .unwrap()
            .len()
            <= ceiling
    );
}
