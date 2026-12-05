use crate::{cli::AffectedArgs, output};
use okf_core::{
    bundle::{
        context::{Context, SelectedBundle},
        settings::{self, SavedQuery},
        snapshot_context::SnapshotSelection,
    },
    check::lint::rules::heading_reference::{self, Bodies, Status},
    error::Result,
    graph::catalog::{CatalogGraph, ExaminedBundle, Node},
    model::concept::ConceptId,
    query::{
        definition::{QueryInput, QueryStart as StartDefinition, Selection, SourceMode},
        engine::{
            ExaminationScope, QueryInputs, QueryRequest, QueryStart, ReadSession, SelectionInput,
            SessionOptions,
        },
        evidence::{Coverage, PassageSelector},
        section::{SectionIndex, SectionSpan},
    },
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::PathBuf,
};

struct Change<'a> {
    raw: &'a str,
    target: Node,
    fragment: Option<&'a str>,
    span: Option<SectionSpan>,
}

const MAX_SAVED_QUERY_EVALUATIONS: usize = 128;

impl Change<'_> {
    fn overlap(&self, consumer: Option<Range<usize>>) -> Option<&'static str> {
        if self.fragment.is_none() {
            return Some("changed-document");
        }
        match (&self.span, consumer) {
            (Some(changed), Some(read)) => {
                let changed = changed.bytes();
                (changed.start < read.end && read.start < changed.end).then_some("section-overlap")
            }
            _ => Some("unresolved-section-overlap"),
        }
    }
}

pub(super) fn report(
    args: &AffectedArgs,
    context: &Context,
    graph: &CatalogGraph,
    changed: &[String],
    historical_revision: Option<&str>,
    historical_selection: bool,
    json_output: bool,
) -> Result<bool> {
    if !args.heading_consumers || args.depth == Some(0) {
        return Ok(false);
    }
    let mut bodies = Bodies::new(graph);
    let mut changes = Vec::new();
    for raw in changed.iter().collect::<BTreeSet<_>>() {
        let target = graph.target(context, raw);
        let fragment = raw.trim().split_once('#').map(|(_, fragment)| fragment);
        let span = if let Some(fragment) = fragment {
            let resolved = bodies.get(&target).map_err(str::to_owned).and_then(|body| {
                SectionIndex::new(body)
                    .by_fragment(fragment)
                    .map_err(|error| error.to_string())
            });
            match resolved {
                Ok(span) => Some(span),
                Err(evidence) => {
                    gap(
                        json_output,
                        "changed-selector-unresolved",
                        json!({"changed": raw, "target": target, "evidence": evidence}),
                    )?;
                    None
                }
            }
        } else {
            None
        };
        changes.push(Change {
            raw,
            target,
            fragment,
            span,
        });
    }

    if let Some(catalog) = &context.catalog {
        let unexamined = catalog
            .entries
            .keys()
            .filter(|id| !graph.scope.requested.contains(id))
            .collect::<Vec<_>>();
        if !unexamined.is_empty() {
            gap(
                json_output,
                "consumer-bundles-out-of-scope",
                json!({"bundles": unexamined, "evidence": "registered bundles outside requested scope"}),
            )?;
        }
    }
    if !graph.scope.unavailable.is_empty() {
        gap(
            json_output,
            "consumer-bundles-unavailable",
            json!({"bundles": graph.scope.unavailable, "evidence": "requested bundles could not be examined"}),
        )?;
    }
    let targets: BTreeSet<_> = changes.iter().map(|change| &change.target).collect();
    // Only the changed document can author an in-page link to itself. Ordinary cross-file
    // occurrences are provided by the same qualified graph as the legacy reverse walk.
    let mut in_page = Vec::new();
    for member in &graph.scope.examined {
        let local = targets
            .iter()
            .copied()
            .filter(|target| target.bundle == member.id);
        let mut local = local.peekable();
        if local.peek().is_none() {
            continue;
        }
        let ontology = match member.version.strip_prefix("git:") {
            Some(commit) => settings::for_context_at(context, &member.root, commit)?.1,
            None => settings::load_in(context, &member.root)?.1,
        };
        for target in local {
            if let Ok(concept) = bodies.concept(target) {
                in_page.extend(
                    heading_reference::additional_occurrences(
                        std::iter::once(concept),
                        &target.bundle,
                        &target.version,
                        ontology.as_ref(),
                    )
                    .into_iter()
                    .filter(|edge| edge.target.is_some()),
                );
            }
        }
    }
    let checks = heading_reference::inspect(
        graph
            .edges
            .iter()
            .chain(&in_page)
            .enumerate()
            .filter(|(_, edge)| {
                edge.target
                    .as_ref()
                    .is_some_and(|target| targets.contains(target))
            }),
        &mut bodies,
    );
    let mut observed = false;
    let changed_nodes = targets
        .iter()
        .map(|target| (*target).clone())
        .collect::<Vec<_>>();
    let mut default_starts = graph
        .affected(&changed_nodes, args.transitive, args.depth)
        .into_iter()
        .chain(changed_nodes)
        .collect::<BTreeSet<_>>();
    for check in checks {
        let Some(target) = check.target() else {
            continue;
        };
        let consumer_span = match &check.status {
            Status::Resolved(span) => Some(span.bytes()),
            _ => None,
        };
        for change in changes.iter().filter(|change| &change.target == target) {
            let Some(basis) = change.overlap(consumer_span.clone()) else {
                continue;
            };
            observed = true;
            default_starts.insert(check.edge.source.clone());
            if basis == "unresolved-section-overlap" || matches!(check.status, Status::Unchecked(_))
            {
                output::mark_partial("examination", "heading-consumer-unchecked");
            }
            let evidence = check.status.evidence();
            if json_output {
                output::print_line(&json!({
                    "kind": "affected-heading-reference",
                    "changed": change.raw,
                    "source": check.edge.source,
                    "target": target,
                    "reference": check.edge.resource,
                    "field_path": check.edge.location,
                    "reference_rule": check.edge.reference_rule,
                    "relationship_rule": check.edge.relationship.as_ref().map(|r| &r.rule),
                    "occurrence": check.occurrence,
                    "selector": check.selector,
                    "status": check.status.code(),
                    "basis": basis,
                    "evidence": evidence,
                }))?;
            } else {
                output::print_text_line(format_args!(
                    "section reference\t{}\t{}\t{}\t{}\t{basis}\t{evidence}",
                    check.edge.source.key(),
                    check.edge.location,
                    check.edge.resource,
                    target.key(),
                ))?;
            }
        }
    }
    observed |= saved_queries(
        args,
        context,
        graph,
        &changes,
        default_starts,
        historical_revision,
        historical_selection,
        json_output,
    )?;
    Ok(observed)
}

#[expect(
    clippy::too_many_arguments,
    reason = "single call site; the arguments are independent request and output settings"
)]
fn saved_queries(
    args: &AffectedArgs,
    context: &Context,
    graph: &CatalogGraph,
    changes: &[Change<'_>],
    default_starts: BTreeSet<Node>,
    historical_revision: Option<&str>,
    historical_selection: bool,
    json_output: bool,
) -> Result<bool> {
    let starts: BTreeSet<_> = if args.consumer_start.is_empty() {
        default_starts
            .into_iter()
            .filter(|start| graph.nodes.contains(start))
            .collect()
    } else {
        args.consumer_start
            .iter()
            .map(|raw| graph.target(context, raw))
            .collect()
    };
    let mut observed = false;
    let mut evaluations = 0;
    'queries: for owner in &graph.scope.examined {
        for (name, saved) in &owner.interpretation.settings.saved_queries {
            let SavedQuery::V2(definition) = saved else {
                continue;
            };
            let section_rules: BTreeSet<_> = definition
                .selections()
                .iter()
                .filter(|rule| rule.has_section())
                .map(Selection::id)
                .collect();
            if section_rules.is_empty() {
                continue;
            }
            if historical_selection && definition.source().mode() == SourceMode::Current {
                gap(
                    json_output,
                    "saved-query-current-source-required",
                    json!({
                        "bundle": owner.id, "query": name, "evidence": "saved query requires a current source selection",
                    }),
                )?;
                continue;
            }
            if definition.inputs().values().any(QueryInput::is_required) {
                gap(
                    json_output,
                    "saved-query-inputs-required",
                    json!({
                        "bundle": owner.id, "query": name, "evidence": "saved query requires inputs to establish its selected sections",
                    }),
                )?;
                continue;
            }
            let invocation_starts = if matches!(definition.from(), StartDefinition::Concept) {
                if args.consumer_start.is_empty()
                    && graph.nodes.iter().any(|anchor| !starts.contains(anchor))
                {
                    gap(
                        json_output,
                        "saved-query-start-coverage",
                        json!({
                            "bundle": owner.id, "query": name, "anchors": starts,
                            "evidence": "evaluated changed documents and observed reverse concept consumers as anchors; additional starts may select this document",
                        }),
                    )?;
                }
                starts.iter().map(Some).collect::<Vec<_>>()
            } else {
                vec![None]
            };
            for start in invocation_starts {
                if evaluations >= MAX_SAVED_QUERY_EVALUATIONS {
                    gap(
                        json_output,
                        "saved-query-evaluation-limit",
                        json!({
                            "bundle": owner.id, "query": name, "start": start,
                            "limit": MAX_SAVED_QUERY_EVALUATIONS,
                            "evidence": "saved-query evaluation limit reached; remaining invocations are unchecked",
                        }),
                    )?;
                    break 'queries;
                }
                evaluations += 1;
                let result =
                    evaluate_saved(context, graph, owner, name, start, historical_revision);
                let result = match result {
                    Ok(result) => result,
                    Err(error) => {
                        gap(
                            json_output,
                            "saved-query-evaluation-unavailable",
                            json!({
                                "bundle": owner.id, "query": name, "start": start, "evidence": error.to_string(),
                            }),
                        )?;
                        continue;
                    }
                };
                if result.outcome().examination() != Coverage::Complete
                    || result.outcome().acquisition() == Coverage::Partial
                {
                    gap(
                        json_output,
                        "saved-query-coverage-incomplete",
                        json!({
                            "bundle": owner.id, "query": name, "start": start, "outcome": result.outcome(),
                            "diagnostics": result.diagnostics(), "evidence": "saved query examination or acquisition is partial",
                        }),
                    )?;
                }
                let passages: BTreeMap<_, _> = result
                    .passages()
                    .iter()
                    .map(|passage| (passage.id(), passage))
                    .collect();
                for inclusion in result
                    .inclusions()
                    .iter()
                    .filter(|row| section_rules.contains(row.rule()))
                {
                    let passage = inclusion.passage_id().and_then(|id| passages.get(id));
                    let span = match passage.map(|passage| passage.selector()) {
                        Some(PassageSelector::Section {
                            byte_start,
                            byte_end,
                            ..
                        }) => Some(*byte_start..*byte_end),
                        Some(PassageSelector::Body) => continue,
                        _ => None,
                    };
                    let bundle = inclusion.source().bundle().unwrap_or(&owner.id);
                    for change in changes.iter().filter(|change| {
                        change.target.bundle == bundle
                            && change.target.id == inclusion.source().id()
                    }) {
                        let Some(basis) = change.overlap(span.clone()) else {
                            continue;
                        };
                        observed = true;
                        if basis == "unresolved-section-overlap" {
                            output::mark_partial("examination", "saved-query-selector-unresolved");
                        }
                        if json_output {
                            output::print_line(&json!({
                                "kind": "affected-saved-query", "bundle": owner.id,
                                "query": name, "start": start, "selection": inclusion.rule(),
                                "changed": change.raw, "target": change.target, "basis": basis,
                                "inclusion": inclusion, "resolved_section": passage.map(|p| p.selector()),
                                "source_dependencies": passage.map(|p| result.sources().iter().filter(|d| p.source_dependency_ids().iter().any(|id| id == d.id())).collect::<Vec<_>>()),
                                "query_outcome": result.outcome(), "definition_sha256": result.query().authored_definition_sha256(),
                                "result_sha256": result.result_sha256(),
                                "diagnostics": result.diagnostics().iter().filter(|d| inclusion.diagnostic_ids().iter().any(|id| id == d.id())).collect::<Vec<_>>(),
                            }))?;
                        } else {
                            output::print_text_line(format_args!(
                                "saved-query section\t{}:{name}\t{}\t{}\t{basis}",
                                owner.id,
                                inclusion.rule(),
                                change.target.key(),
                            ))?;
                        }
                    }
                }
            }
        }
    }
    Ok(observed)
}

fn evaluate_saved(
    context: &Context,
    graph: &CatalogGraph,
    owner: &ExaminedBundle,
    name: &str,
    start: Option<&Node>,
    historical_revision: Option<&str>,
) -> Result<okf_core::query::evidence::QueryResult> {
    let registered = |id: &str| {
        context
            .catalog
            .as_ref()
            .is_some_and(|c| c.entries.contains_key(id))
    };
    let mut owner_context = context.clone();
    owner_context.primary = SelectedBundle {
        id: registered(&owner.id).then(|| owner.id.clone()),
        root: owner.root.clone(),
    };
    if owner_context.primary.id.is_some()
        && graph
            .scope
            .examined
            .iter()
            .any(|bundle| !registered(&bundle.id))
    {
        return Err(okf_core::error::OkfError::usage(
            "the saved query owner cannot address the standalone primary in this scope",
        ));
    }
    let ids = graph
        .scope
        .requested
        .iter()
        .filter(|id| registered(id))
        .cloned()
        .collect::<Vec<_>>();
    let cwd = std::env::current_dir()?;
    let overrides = std::env::var_os("OKF_SETTINGS_OVERRIDES").map(PathBuf::from);
    let selection = SelectionInput::new(cwd)
        .with_environment(None, None, None, overrides)
        .with_context(owner_context);
    let scope = if ids.iter().all(|id| id == &owner.id) {
        ExaminationScope::Primary
    } else {
        ExaminationScope::Explicit(ids)
    };
    let mut options = SessionOptions::new(selection)
        .with_scope(scope)
        .with_commands(super::bundle::command_names());
    if let Some(revision) = historical_revision {
        if owner.id.starts_with("path:") {
            options = options.with_primary_revision(revision.to_owned());
        } else {
            options = options.with_sources(SnapshotSelection {
                workspace_revision: None,
                bundle_revisions: graph
                    .scope
                    .examined
                    .iter()
                    .filter_map(|bundle| {
                        bundle
                            .version
                            .strip_prefix("git:")
                            .map(|commit| (bundle.id.clone(), commit.to_owned()))
                    })
                    .collect(),
            });
        }
    }
    let session = ReadSession::open(options)?;
    // Confirm that query evidence addresses the same versions as the consumer inventory.
    for member in session.bundles() {
        let id = member.id().unwrap_or(&owner.id);
        if let Some(expected) = graph.scope.examined.iter().find(|bundle| bundle.id == id)
            && member
                .version()
                .is_some_and(|actual| actual != expected.version)
        {
            return Err(okf_core::error::OkfError::Environment(format!(
                "selected bundle {id} changed version before saved-query evaluation"
            )));
        }
    }
    let start = match start {
        Some(node) if registered(&node.bundle) => {
            QueryStart::concept(Some(node.bundle.clone()), ConceptId::parse(&node.id)?)
        }
        Some(node) if node.bundle == owner.id => {
            QueryStart::concept(None, ConceptId::parse(&node.id)?)
        }
        Some(node) => {
            return Err(okf_core::error::OkfError::usage(format!(
                "unaddressable concept start {}",
                node.key()
            )));
        }
        None => QueryStart::Preset,
    };
    session.evaluate(QueryRequest::named(
        name.to_owned(),
        start,
        QueryInputs::default(),
    ))
}

fn gap(json_output: bool, code: &str, mut fields: Value) -> Result<()> {
    output::mark_partial("examination", code);
    if json_output {
        fields["kind"] = json!("affected-heading-gap");
        fields["code"] = json!(code);
        output::print_line(&fields)
    } else {
        let affected = if let (Some(bundle), Some(query)) =
            (fields["bundle"].as_str(), fields["query"].as_str())
        {
            format!("{bundle}:{query}")
        } else if let Some(changed) = fields["changed"].as_str() {
            changed.to_owned()
        } else {
            fields["bundles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        };
        output::print_text_line(format_args!(
            "section impact gap\t{code}\t{affected}\t{}",
            fields["evidence"].as_str().unwrap_or(code),
        ))
    }
}
