use super::*;
use crate::render::query::{
    RenderFormat, RenderLimits, RenderOptions, RenderProfile, render_query,
};

const TEXT: &str = "## Recovery\n<iframe>café</iframe>\n[relative](next.md#heading)\n";
const WHEN: &str = "2026-11-30T12:00:00Z";

fn fixture(source_bytes: &[u8], instant: &str, missing_required: bool) -> QueryResult {
    let source = SourceIdentity {
        bundle: Some("garden.procedures".into()),
        id: "/operations".into(),
    };
    let mut result = QueryResult::new(
        QueryIdentity {
            kind: QueryKind::Exact,
            owner: source.bundle.clone(),
            name: None,
            start: None,
            authored_definition_sha256: String::new(),
            evaluation_definition_sha256: String::new(),
            inputs: json!({}),
        },
        instant.into(),
        Outcome {
            execution: Execution::Completed,
            examination: Coverage::Complete,
            acquisition: Coverage::Partial,
            satisfaction: if missing_required {
                Satisfaction::Failed
            } else {
                Satisfaction::Passed
            },
        },
    );
    result.baseline.scope.push(ScopeObservation {
        bundle: source.bundle.clone(),
        requested_version: Some("stable".into()),
        observed_version: Some("fixed-snapshot".into()),
        root_binding: Some("/sources-removed/procedures".into()),
        selection_sha256: Some(sha256_hex(b"selection")),
        available: true,
    });
    result.sources.push(Dependency {
        id: "s1".into(),
        kind: DependencyKind::Document,
        locator: source.locator(),
        state: ObservationState::Present,
        raw_sha256: Some(sha256_hex(source_bytes)),
        semantic_sha256: None,
        checked_sha256: None,
        check: ObservationCheck::Unchanged,
        observation_method: ObservationMethod::ImmutableRevision,
        consumers: vec!["maintenance".into(), "review".into(), "missing".into()],
    });
    result.passages.push(Passage::new(
        "p1".into(),
        source.clone(),
        PassageSelector::Section {
            titles: vec!["Recovery".into()],
            byte_start: 12,
            byte_end: 12 + TEXT.len(),
            line_start: 4,
            line_end: 6,
        },
        TEXT.into(),
        vec!["s1".into()],
    ));
    let fields = vec!["verification".into(), "nullable".into(), "empty[]".into()];
    result.projections.push(Projection::new("m1".into(), source.clone(), fields.clone(), vec![
        json!({"field":"verification","present":false,"occurrences":[],"empty_lists":0}),
        json!({"field":"nullable","present":true,"occurrences":[{"path":"nullable","value":null}],"empty_lists":0}),
        json!({"field":"empty[]","present":true,"occurrences":[],"empty_lists":1}),
    ], vec!["s1".into()]));
    result.diagnostics.push(Diagnostic {
        id: "d1".into(),
        code: "missing-heading".into(),
        message: "Requested heading was absent".into(),
        retryable: false,
        affected: vec!["missing".into()],
    });
    for (key, purpose, required, passed, project) in [
        ("maintenance", "For maintenance", true, true, fields),
        ("review", "For independent review", true, true, vec![]),
        (
            "missing",
            "Optional context",
            missing_required,
            false,
            vec![],
        ),
    ] {
        let status = if passed {
            ReadStatus::Acquired
        } else {
            ReadStatus::Failed
        };
        let passage_id = passed.then(|| "p1".to_owned());
        let projection_id = (!project.is_empty()).then(|| "m1".to_owned());
        let diagnostic_ids = if passed { vec![] } else { vec!["d1".into()] };
        let section = Some(vec![if passed {
            "Recovery".into()
        } else {
            "Unavailable".into()
        }]);
        let purpose = Some(purpose.into());
        result.inclusions.push(Inclusion {
            id: format!("i-{key}"),
            rule: "exact".into(),
            source: source.clone(),
            selector: json!({"body":false,"section":section,"fragment":null,"project":project}),
            purpose: purpose.clone(),
            required,
            caller_key: Some(key.into()),
            status,
            passage_id: passage_id.clone(),
            projection_id: projection_id.clone(),
            diagnostic_ids: diagnostic_ids.clone(),
        });
        if required {
            result.requirements.push(Requirement {
                id: format!("r-{key}"),
                rule: "exact-acquisition".into(),
                population: json!({"key":key}),
                status: if passed {
                    Satisfaction::Passed
                } else {
                    Satisfaction::Failed
                },
                evidence: json!({"key":key,"passage_id":passage_id,"projection_id":projection_id}),
                diagnostic_ids: diagnostic_ids.clone(),
            });
        }
        result.request_outcomes.push(ExactOutcome {
            key: key.into(),
            source: source.clone(),
            body: false,
            section,
            project,
            purpose,
            required,
            status,
            passage_id,
            projection_id,
            diagnostic_ids,
        });
    }
    result
}

#[test]
fn owned_exact_result_and_observation_baseline_round_trip() {
    let result = fixture(b"captured source", WHEN, false).seal().unwrap();
    assert!(result.baseline().is_usable());
    let bytes = encode_result(&result).unwrap();
    let saved = decode_result(&bytes, DecodeLimits::default()).unwrap();
    assert_eq!(result, saved);
    let baseline = encode_baseline(result.baseline()).unwrap();
    assert_eq!(
        *result.baseline(),
        decode_baseline(&baseline, DecodeLimits::default()).unwrap()
    );
    assert_eq!(saved.request_outcomes().len(), 3);
    assert_eq!(saved.passages().len(), 1);
    assert_eq!(
        saved.request_outcomes()[0].passage_id(),
        saved.request_outcomes()[1].passage_id()
    );
    assert_eq!(
        saved.projections()[0].cells()[1]["occurrences"][0]["value"],
        Value::Null
    );
}

#[test]
fn baseline_comparison_uses_raw_sources_and_independent_payload_evidence() {
    let old = fixture(b"verified source", WHEN, false).seal().unwrap();
    let later = fixture(b"verified source", "2026-11-30T13:00:00Z", false)
        .seal()
        .unwrap();
    assert_ne!(
        old.baseline().baseline_sha256(),
        later.baseline().baseline_sha256()
    );
    assert_eq!(
        compare_baseline(old.baseline(), later.baseline()).status(),
        ComparisonStatus::Matched
    );

    let current = fixture(b"unverified src!", WHEN, false)
        .seal_with_expected(Some(old.baseline()), true)
        .unwrap();
    assert_eq!(
        old.passages()[0].payload_sha256(),
        current.passages()[0].payload_sha256()
    );
    assert_eq!(current.outcome().satisfaction(), Satisfaction::Failed);
    let comparison = current.baseline_comparison().unwrap();
    assert_eq!(comparison.status(), ComparisonStatus::Changed);
    assert!(
        comparison
            .components()
            .iter()
            .any(|component| component.kind() == "passage"
                && component.status() == ComparisonStatus::Matched)
    );
    assert!(
        comparison
            .components()
            .iter()
            .any(|component| component.kind() == "dependency"
                && component.status() == ComparisonStatus::Changed)
    );
}

#[test]
fn rejects_wrong_digest_missing_members_and_resealed_inconsistent_requirements() {
    let result = fixture(b"observed source", WHEN, true).seal().unwrap();
    let mut corrupted = serde_json::to_value(&result).unwrap();
    corrupted["passages"][0]["bytes"] = json!(42);
    assert!(
        decode_result(
            &serde_json::to_vec(&corrupted).unwrap(),
            DecodeLimits::default()
        )
        .is_err()
    );

    let mut missing_purpose = serde_json::to_value(&result).unwrap();
    missing_purpose["request_outcomes"][0]
        .as_object_mut()
        .unwrap()
        .remove("purpose");
    assert!(
        decode_result(
            &serde_json::to_vec(&missing_purpose).unwrap(),
            DecodeLimits::default()
        )
        .is_err()
    );

    let mut contradictory = result;
    contradictory.requirements.clear();
    contradictory.outcome.satisfaction = Satisfaction::NotApplicable;
    contradictory.baseline.coverage = contradictory.outcome.clone();
    contradictory.baseline.baseline_sha256 =
        codec::baseline_checksum(&contradictory.baseline).unwrap();
    contradictory.result_sha256 = codec::result_checksum(&contradictory).unwrap();
    let bytes = serde_json::to_vec(&contradictory).unwrap();
    let error = decode_result(&bytes, DecodeLimits::default()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("exact acquisition requirement disagrees"),
        "{error}"
    );
}

#[test]
fn pure_render_preserves_time_provenance_optional_gap_and_literal_links() {
    let result = fixture(b"owned source", WHEN, false).seal().unwrap();
    let result = decode_result(&encode_result(&result).unwrap(), DecodeLimits::default()).unwrap();
    for format in [
        RenderFormat::Agent,
        RenderFormat::Markdown,
        RenderFormat::Html,
    ] {
        let full = render_query(
            &result,
            RenderOptions::new(format, RenderProfile::Full).with_source_map(true),
        )
        .unwrap();
        assert_eq!(full.delivery(), Coverage::Partial);
        assert!(!full.full_text_delivered());
        assert!(full.content().contains(WHEN));
        assert!(full.content().contains("fixed") && full.content().contains("snapshot"));
        assert!(full.content().contains("[relative](next.md#heading)"));
        assert!(!full.content().contains("href="));
        let passage = full
            .source_map()
            .unwrap()
            .iter()
            .find(|mapping| {
                mapping.passage_id() == Some("p1") && mapping.inclusion_ids().len() == 2
            })
            .unwrap();
        let span = &full.content()[passage.bytes()];
        assert!(span.contains("café"));
        if format == RenderFormat::Html {
            assert!(!span.contains("<iframe>"));
            assert!(span.contains("&lt;iframe&gt;"));
        } else {
            assert!(span.contains(TEXT));
        }
        let summary =
            render_query(&result, RenderOptions::new(format, RenderProfile::Summary)).unwrap();
        assert_eq!(summary.delivery(), Coverage::Complete);
        assert!(!summary.full_text_delivered());
        assert!(!summary.content().contains("café"));
    }
    let limits = RenderLimits::new(100).unwrap();
    assert!(
        render_query(
            &result,
            RenderOptions::new(RenderFormat::Agent, RenderProfile::Full).with_limits(limits)
        )
        .is_err()
    );
}

#[test]
fn fully_observed_missing_mandatory_heading_remains_a_reusable_baseline() {
    let original = fixture(b"observed source", WHEN, true).seal().unwrap();
    assert_eq!(original.outcome().satisfaction(), Satisfaction::Failed);
    assert_eq!(original.outcome().acquisition(), Coverage::Partial);
    assert!(original.baseline().is_usable());

    let later = fixture(b"observed source", "2026-11-30T13:00:00Z", true)
        .seal_with_expected(Some(original.baseline()), true)
        .unwrap();
    assert_eq!(
        later.baseline_comparison().unwrap().status(),
        ComparisonStatus::Matched
    );
    assert_eq!(later.outcome().satisfaction(), Satisfaction::Failed);
    assert_eq!(
        later.requirements().last().unwrap().status(),
        Satisfaction::Passed
    );
}

#[test]
fn unknown_computed_cell_keeps_its_projection_in_metadata_only_and_combined_rows() {
    for combined in [false, true] {
        let mut result = fixture(b"observed source", WHEN, false);
        result.diagnostics.push(Diagnostic {
            id: "d2".into(),
            code: "projection-unavailable".into(),
            message: "Computed version is unknown".into(),
            retryable: false,
            affected: vec!["maintenance".into()],
        });
        let field = "$version".to_owned();
        result.projections[0].fields.push(field.clone());
        result.projections[0].cells.push(
            json!({"field":field,"present":false,"availability":"unknown","diagnostic_id":"d2"}),
        );
        let row = &mut result.request_outcomes[0];
        row.project.push(field);
        row.status = ReadStatus::Unknown;
        row.diagnostic_ids.push("d2".into());
        if !combined {
            row.section = None;
            row.passage_id = None;
        }
        let inclusion = &mut result.inclusions[0];
        inclusion.selector =
            json!({"body":false,"section":row.section,"fragment":null,"project":row.project});
        inclusion.status = row.status;
        inclusion.passage_id.clone_from(&row.passage_id);
        inclusion.diagnostic_ids.clone_from(&row.diagnostic_ids);
        let requirement = &mut result.requirements[0];
        requirement.status = Satisfaction::Unknown;
        requirement.evidence["passage_id"] = json!(row.passage_id);
        requirement.diagnostic_ids.clone_from(&row.diagnostic_ids);
        result.outcome.satisfaction = Satisfaction::Unknown;
        result.outcome.examination = Coverage::Partial;

        let exact = result.clone().seal().unwrap();
        let bytes = encode_result(&exact).unwrap();
        let saved = decode_result(&bytes, DecodeLimits::default()).unwrap();
        let row = &saved.request_outcomes()[0];
        assert_eq!(row.status(), ReadStatus::Unknown);
        assert_eq!(row.projection_id(), Some("m1"));
        assert_eq!(row.passage_id().is_some(), combined);

        result.query.kind = QueryKind::Inline;
        result.query.start = Some(json!({"concept":"okf://garden.procedures/operations"}));
        result.query.authored_definition_sha256 = sha256_hex(b"authored inline query");
        result.query.evaluation_definition_sha256 = sha256_hex(b"inline query");
        result.request_outcomes.clear();
        for inclusion in &mut result.inclusions {
            inclusion.caller_key = None;
        }
        result.inclusions[0].status = ReadStatus::Acquired;
        let error = result.seal().unwrap_err();
        assert!(
            error
                .to_string()
                .contains("acquired inclusion is missing a requested representation"),
            "{error}"
        );
    }
}

fn named_fixture() -> QueryResult {
    let mut result = fixture(b"observed source", WHEN, true);
    result.query.kind = QueryKind::Named;
    result.query.name = Some("required-context".into());
    result.query.start = Some(json!({"concept":"okf://garden.procedures/operations"}));
    result.query.authored_definition_sha256 = sha256_hex(b"authored named query");
    result.query.evaluation_definition_sha256 = sha256_hex(b"named query");
    result.request_outcomes.clear();
    for (index, (inclusion, requirement)) in result
        .inclusions
        .iter_mut()
        .zip(&mut result.requirements)
        .enumerate()
    {
        inclusion.rule = inclusion.caller_key.take().unwrap();
        requirement.id = format!("selection-obligation-{}", index + 1);
        requirement.rule.clone_from(&inclusion.rule);
        requirement.population = json!({"selection":inclusion.rule});
        requirement.evidence = json!({"inclusion":inclusion.id,"passage_id":inclusion.passage_id,"projection_id":inclusion.projection_id});
    }
    result
}

#[test]
fn named_decoder_requires_one_consistent_obligation_for_each_required_inclusion() {
    let result = named_fixture().seal().unwrap();
    assert_eq!(result.outcome().satisfaction(), Satisfaction::Failed);
    assert_eq!(
        decode_result(&encode_result(&result).unwrap(), DecodeLimits::default()).unwrap(),
        result
    );

    for (changed, expected) in [
        (0, "required inclusion lacks a selection obligation"),
        (
            1,
            "selection obligation disagrees with its required inclusion",
        ),
        (2, "selection obligation references an unknown inclusion"),
        (
            3,
            "selection obligation disagrees with its required inclusion",
        ),
    ] {
        let mut inconsistent = result.clone();
        match changed {
            0 => {
                inconsistent.requirements.clear();
                inconsistent.outcome.satisfaction = Satisfaction::NotApplicable;
                inconsistent.baseline.coverage.satisfaction = Satisfaction::NotApplicable;
            }
            1 => {
                inconsistent.requirements[2].status = Satisfaction::Passed;
                inconsistent.outcome.satisfaction = Satisfaction::Passed;
                inconsistent.baseline.coverage.satisfaction = Satisfaction::Passed;
            }
            2 => inconsistent.requirements[2].evidence["inclusion"] = json!("absent-inclusion"),
            _ => {
                let mut duplicate = inconsistent.requirements[2].clone();
                duplicate.id = "selection-obligation-4".into();
                inconsistent.requirements.push(duplicate);
            }
        }
        inconsistent.baseline.baseline_sha256 =
            codec::baseline_checksum(&inconsistent.baseline).unwrap();
        inconsistent.result_sha256 = codec::result_checksum(&inconsistent).unwrap();
        let error = decode_result(
            &serde_json::to_vec(&inconsistent).unwrap(),
            DecodeLimits::default(),
        )
        .unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn named_obligation_can_be_unknown_when_the_required_flag_is_unavailable() {
    let mut result = named_fixture();
    result.diagnostics.push(Diagnostic {
        id: "required-unavailable".into(),
        code: "selection-required-unavailable".into(),
        message: "Declared edge required flag is missing".into(),
        retryable: false,
        affected: vec!["maintenance".into()],
    });
    result.inclusions[0]
        .diagnostic_ids
        .push("required-unavailable".into());
    result.requirements[0]
        .diagnostic_ids
        .push("required-unavailable".into());
    result.requirements[0].status = Satisfaction::Unknown;
    let saved = result.seal().unwrap();
    assert_eq!(saved.inclusions()[0].status(), ReadStatus::Acquired);
    assert_eq!(saved.requirements()[0].status(), Satisfaction::Unknown);
}

#[test]
fn named_fragment_only_must_select_the_acquired_heading() {
    let mut result = named_fixture();
    result.inclusions[0].selector["section"] = Value::Null;
    result.inclusions[0].selector["fragment"] = json!("rec%6Fvery");
    let mut result = result.seal().unwrap();
    result.inclusions[0].selector["fragment"] = json!("different-heading");
    result.result_sha256 = codec::result_checksum(&result).unwrap();
    let error = decode_result(
        &serde_json::to_vec(&result).unwrap(),
        DecodeLimits::default(),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("inclusion passage disagrees with requested selector"),
        "{error}"
    );
}

fn named_count_fixture() -> QueryResult {
    let mut result = named_fixture();
    let counts = json!({
        "definite_members":1,"possible_members":1,
        "definite_witnesses":1,"possible_witnesses":1,
        "definite_counterexamples":0,"possible_counterexamples":0,
        "lower":1,"upper":1,"unexamined":false,
    });
    result.requirements.push(Requirement {
        id: "authored:aggregate-count".into(),
        rule: "aggregate-count".into(),
        population: json!({"in":"readings","for_each":null}),
        status: Satisfaction::Passed,
        evidence: counts.clone(),
        diagnostic_ids: vec![],
    });
    result.requirements.push(Requirement {
        id: "authored:count-per-task".into(),
        rule: "count-per-task".into(),
        population: json!({"in":"readings","for_each":"$start"}),
        status: Satisfaction::Passed,
        evidence: json!({"parent_coverage":"complete","obligations":[{
            "origin":{"branch":"$start","source":{"bundle":"garden.procedures","id":"/operations"}},
            "status":"passed","evidence":counts,
        }]}),
        diagnostic_ids: vec![],
    });
    result
}

fn decode_rehashed_result(mut result: QueryResult) -> Result<QueryResult> {
    result.result_sha256 = codec::result_checksum(&result).unwrap();
    decode_result(
        &serde_json::to_vec(&result).unwrap(),
        DecodeLimits::default(),
    )
}

#[test]
fn named_decoder_rejects_inconsistent_aggregate_and_per_origin_counts() {
    let result = named_count_fixture().seal().unwrap();
    assert_eq!(decode_rehashed_result(result.clone()).unwrap(), result);
    for (index, path, tampered, message) in [
        (3, "/lower", json!(0), "definite member and witness counts"),
        (
            3,
            "/possible_witnesses",
            json!(2),
            "possible member and witness counts",
        ),
        (3, "/upper", Value::Null, "invalid upper"),
        (
            3,
            "/definite_members",
            json!(-1),
            "invalid definite_members",
        ),
        (
            4,
            "/obligations/0/evidence/upper",
            json!(0),
            "possible member and witness counts",
        ),
        (
            4,
            "/obligations/0/status",
            json!("unknown"),
            "statuses disagree",
        ),
        (
            4,
            "/obligations/0/origin/branch",
            json!("other"),
            "invalid parent obligation origin",
        ),
    ] {
        let mut inconsistent = result.clone();
        *inconsistent.requirements[index]
            .evidence
            .pointer_mut(path)
            .unwrap() = tampered;
        let error = decode_rehashed_result(inconsistent).unwrap_err();
        assert!(error.to_string().contains(message), "{path}: {error}");
    }

    let mut duplicate = result;
    let obligations = duplicate.requirements[4].evidence["obligations"]
        .as_array_mut()
        .unwrap();
    obligations.push(obligations[0].clone());
    let error = decode_rehashed_result(duplicate).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate parent obligation origin")
    );
}

#[test]
fn named_decoder_preserves_unbounded_counts_and_requires_unknown_parent_obligation() {
    let mut result = named_count_fixture();
    result.outcome.examination = Coverage::Partial;
    let evidence = &mut result.requirements[3].evidence;
    evidence["unexamined"] = json!(true);
    for field in [
        "possible_members",
        "possible_witnesses",
        "possible_counterexamples",
        "upper",
    ] {
        evidence[field] = Value::Null;
    }
    let parent = &mut result.requirements[4];
    parent.status = Satisfaction::Unknown;
    parent.evidence["parent_coverage"] = json!("partial");
    parent.evidence["obligations"]
        .as_array_mut()
        .unwrap()
        .push(json!({"status":"unknown","reason":"parent-coverage-unknown"}));
    let result = result.seal().unwrap();
    assert_eq!(decode_rehashed_result(result.clone()).unwrap(), result);

    let mut finite_remainder = result.clone();
    finite_remainder.requirements[3].evidence["upper"] = json!(1);
    let error = decode_rehashed_result(finite_remainder).unwrap_err();
    assert!(error.to_string().contains("unbounded upper counts"));

    let mut missing_unknown = result;
    missing_unknown.requirements[4].evidence["obligations"]
        .as_array_mut()
        .unwrap()
        .pop();
    let error = decode_rehashed_result(missing_unknown).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("coverage disagrees with its unknown obligation")
    );
}

#[test]
fn named_decoder_requires_coverage_diagnostic_and_accepts_additional_causes() {
    let mut result = named_fixture();
    result.outcome.examination = Coverage::Partial;
    for (id, code) in [
        ("cause", "lock-busy"),
        ("coverage", "selection-coverage-unknown"),
    ] {
        result.diagnostics.push(Diagnostic {
            id: id.into(),
            code: code.into(),
            message: "Selection membership remains partially examined".into(),
            retryable: id == "cause",
            affected: vec!["readings".into()],
        });
    }
    result.requirements.push(Requirement {
        id: "selection-coverage-1".into(),
        rule: "readings".into(),
        population: json!({"selection":"readings"}),
        status: Satisfaction::Unknown,
        evidence: json!({"reason":"selection-coverage-unknown","reasons":["lock-busy"]}),
        diagnostic_ids: vec!["cause".into(), "coverage".into()],
    });
    let result = result.seal().unwrap();
    assert_eq!(decode_rehashed_result(result.clone()).unwrap(), result);

    let mut inconsistent = result;
    inconsistent.requirements[3].diagnostic_ids.pop();
    let error = decode_rehashed_result(inconsistent).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("invalid selection coverage obligation")
    );
}

#[test]
fn markdown_purpose_stays_a_paragraph_and_leaves_later_evidence_visible() {
    for (purpose, visible) in [
        ("~~~", "~~~"),
        ("   ~~~code", "~~~code"),
        ("   1. Steps", "1. Steps"),
        ("\t2) Steps", "2) Steps"),
        ("    Indented text", "Indented text"),
        ("[relative](../different.md)", "[relative](../different.md)"),
        (
            "<div>Untrusted markup</div>",
            "&lt;div&gt;Untrusted markup&lt;/div&gt;",
        ),
    ] {
        let mut result = fixture(b"observed source", WHEN, false);
        result.inclusions[0].purpose = Some(purpose.into());
        result.request_outcomes[0].purpose = Some(purpose.into());
        let result = result.seal().unwrap();
        let rendered = render_query(
            &result,
            RenderOptions::new(RenderFormat::Markdown, RenderProfile::Full).with_source_map(true),
        )
        .unwrap();

        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(rendered.content()));
        assert!(
            html.contains(&format!("<p>{visible}</p>")),
            "{purpose:?}\n{html}"
        );
        assert!(html.contains("<h2>Passages</h2>"), "{purpose:?}\n{html}");
        assert!(html.contains("<h2>Diagnostics</h2>"), "{purpose:?}\n{html}");
        assert!(
            html.contains("Requested heading was absent"),
            "{purpose:?}\n{html}"
        );
        let passage = rendered
            .source_map()
            .unwrap()
            .iter()
            .find(|entry| entry.transformation() == "quoted-passage")
            .unwrap();
        assert!(rendered.content()[passage.bytes()].contains(TEXT));
    }
}
