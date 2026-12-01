//! An external Rust consumer can inspect retained evidence without serializing it to JSON.

use std::{fs, path::Path};

use okf_core::query::{
    definition::{
        BaselineMode, InputType, QueryDefinition, QueryStart as DeclaredStart, SourceMode,
    },
    engine::{
        ExactRead, QueryInputs, QueryRequest, QueryStart, ReadSession, SelectionInput,
        SessionOptions,
    },
    evidence::{
        Coverage, DependencyKind, ObservationCheck, ObservationMethod, QueryKind, ReadStatus,
    },
};
use okf_core::render::query::{RenderFormat, RenderOptions, RenderProfile, render_query};
use serde_json::json;

#[test]
fn parsed_definition_exposes_checked_declarations_without_mutable_grammar() {
    let definition = QueryDefinition::parse(
        r#"
query_version: 2
from: {search: {preset: notes, bundle: example.docs}}
inputs:
  topic: {type: string, default: notes, values: [notes, reports], description: Topic}
  reviewed: {type: boolean, required: true}
select:
  - {id: summary, from: $start, section: [Summary]}
source: {mode: current, baseline: match}
limits: {documents: 20, passage_bytes: 256}
"#,
    )
    .unwrap();

    let DeclaredStart::Search(start) = definition.from() else {
        panic!("expected a declared search preset")
    };
    assert_eq!(start.preset(), "notes");
    assert_eq!(start.bundle(), Some("example.docs"));
    let topic = &definition.inputs()["topic"];
    assert_eq!(topic.kind(), InputType::String);
    assert_eq!(topic.default_value(), Some(&json!("notes")));
    assert_eq!(topic.values().unwrap(), &["notes", "reports"]);
    assert_eq!(topic.description(), Some("Topic"));
    assert!(!topic.is_required());
    assert!(definition.inputs()["reviewed"].is_required());
    assert_eq!(definition.selections()[0].id(), "summary");
    assert!(definition.selections()[0].has_section());
    assert_eq!(definition.source().mode(), SourceMode::Current);
    assert_eq!(definition.source().baseline(), BaselineMode::Match);
    assert_eq!(definition.limits().documents(), Some(20));
    assert_eq!(definition.limits().passage_bytes(), Some(256));
    assert_eq!(definition.limits().edges(), None);

    assert!(definition.authored_value().get("branches").is_none());
    let normalized = serde_json::to_value(&definition).unwrap();
    assert_eq!(normalized["branches"], json!([]));
    assert_eq!(normalized["select"][0]["required"], json!(true));
}

fn session(root: &Path) -> ReadSession {
    ReadSession::open(
        SessionOptions::new(
            SelectionInput::new(root.to_path_buf()).with_path(root.to_string_lossy().into_owned()),
        )
        .with_evaluation_time("2026-11-30T12:00:00Z".into()),
    )
    .unwrap()
}

#[test]
fn exact_read_exposes_requested_selectors_and_retained_provenance() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("note.md"),
        "---\ntype: Note\ntitle: Service plan\n---\n# Recovery\nVerify closure.\n",
    )
    .unwrap();
    let read = ExactRead::new("recovery".into(), "/note")
        .unwrap()
        .with_section(vec!["Recovery".into()])
        .unwrap()
        .with_project(vec!["title".into(), "$id".into()])
        .unwrap()
        .with_purpose("Check closure\nbefore proceeding".into());
    let missing = ExactRead::new("missing".into(), "/missing")
        .unwrap()
        .with_body()
        .with_required(false);
    let result = session(root.path())
        .evaluate(QueryRequest::exact(vec![read.clone(), missing]))
        .unwrap();

    let [row, missing] = result.request_outcomes() else {
        panic!("expected two keyed rows")
    };
    assert_eq!(row.body(), read.body());
    assert_eq!(row.section(), read.section());
    assert_eq!(row.project(), read.project());
    assert_eq!(row.purpose(), read.purpose());
    assert!(missing.body());
    assert_eq!(missing.section(), None);
    assert_eq!(missing.purpose(), None);
    assert_eq!(missing.status(), ReadStatus::Failed);

    let baseline = result.baseline();
    assert_eq!(result.artifact_version(), 1);
    assert_eq!(baseline.artifact_version(), 1);
    assert_eq!(baseline.query_contract(), result.query_contract());
    assert_eq!(baseline.binding_scope(), "evaluation");
    let identity = baseline.query();
    assert_eq!(identity.kind(), QueryKind::Exact);
    assert_eq!(identity.name(), None);
    assert_eq!(identity.start(), None);
    assert_eq!(
        identity.authored_definition_sha256(),
        result.query().authored_definition_sha256()
    );
    assert_eq!(
        identity.evaluation_definition_sha256(),
        result.query().evaluation_definition_sha256()
    );
    assert_eq!(identity.inputs_sha256().len(), 64);

    let scope = &baseline.scope()[0];
    assert!(scope.available());
    assert_eq!(scope.bundle(), identity.owner());
    assert_eq!(scope.requested_version(), None);
    assert!(
        scope
            .observed_version()
            .is_none_or(|version| !version.is_empty())
    );
    assert!(scope.root_binding().is_some_and(|root| !root.is_empty()));
    let selection = baseline
        .dependencies()
        .iter()
        .find(|dep| dep.kind() == DependencyKind::Selection)
        .unwrap();
    assert_eq!(selection.semantic_sha256(), scope.selection_sha256());
    assert_eq!(selection.checked_sha256(), selection.semantic_sha256());

    let passage = &result.passages()[0];
    let retained_passage = &baseline.passages()[0];
    assert_eq!(retained_passage.id(), passage.id());
    assert_eq!(retained_passage.source(), passage.source());
    assert_eq!(retained_passage.selector(), passage.selector());
    assert_eq!(retained_passage.bytes(), passage.text().len());
    assert_eq!(retained_passage.payload_sha256(), passage.payload_sha256());
    assert_eq!(
        retained_passage.source_dependency_ids(),
        passage.source_dependency_ids()
    );
    let source = baseline
        .dependencies()
        .iter()
        .find(|dep| {
            retained_passage
                .source_dependency_ids()
                .iter()
                .any(|id| id == dep.id())
        })
        .unwrap();
    assert_eq!(
        source.observation_method(),
        ObservationMethod::WorkingTreeRechecked
    );
    assert_eq!(source.check(), ObservationCheck::Unchanged);
    assert_eq!(source.checked_sha256(), source.source_sha256());
    assert_eq!(source.consumers(), &["recovery"]);

    let rendered = render_query(
        &result,
        RenderOptions::new(RenderFormat::Markdown, RenderProfile::Full).with_source_map(true),
    )
    .unwrap();
    let mapping = rendered
        .source_map()
        .unwrap()
        .iter()
        .find(|entry| entry.transformation() == "quoted-passage")
        .unwrap();
    assert_eq!(mapping.passage_id(), Some(passage.id()));
    assert!(rendered.content()[mapping.bytes()].contains("Verify closure."));
}

#[test]
fn baseline_exposes_membership_inventory_observation() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("okf-bundle.yaml"),
        "manifest_version: 2\nsettings:\n  query_presets:\n    notes:\n      operations: [list]\n      query: {type: Note}\n",
    )
    .unwrap();
    fs::write(
        root.path().join("ontology.yaml"),
        "okf_ontology: '0.1'\nconcepts:\n  Note: {}\n",
    )
    .unwrap();
    fs::write(
        root.path().join("note.md"),
        "---\ntype: Note\ntitle: Note\n---\n",
    )
    .unwrap();
    let definition =
        QueryDefinition::parse("query_version: 2\nfrom: {list: {preset: notes}}\n").unwrap();
    let result = session(root.path())
        .evaluate(QueryRequest::inline(
            definition,
            QueryStart::Preset,
            QueryInputs::new(),
        ))
        .unwrap();
    let [membership] = result.baseline().membership() else {
        panic!("expected one preset inventory")
    };
    assert!(!membership.id().is_empty());
    assert_eq!(membership.population()["branch"], "$start");
    assert_eq!(membership.bundle(), result.query().owner());
    assert_eq!(membership.selector()["preset"], "notes");
    assert_eq!(membership.coverage(), Coverage::Complete);
    assert!(membership.reasons().is_empty());
    assert_eq!(membership.inventory_sha256().unwrap().len(), 64);
}
