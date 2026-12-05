use crate::output;
use okf_core::{
    bundle::loader::Bundle,
    check::lint::{
        FailOn, Severity,
        rules::heading_reference::{self, Bodies, Status},
    },
    error::Result,
    graph::catalog::{CatalogGraph, ExaminedBundle},
    ontology::schema::Ontology,
};
use serde_json::json;

#[expect(
    clippy::too_many_arguments,
    reason = "inputs come from separate layers (graph, bundle, ontology, output policy) with no shared owning type"
)]
pub(super) fn lint(
    graph: &CatalogGraph,
    examined: &ExaminedBundle,
    bundle: &Bundle,
    ontology: Option<&Ontology>,
    severity: Severity,
    fail_on: FailOn,
    json_output: bool,
    emit: &mut super::lint_baseline::Emit<'_>,
) -> Result<(bool, bool)> {
    let additions = heading_reference::additional_occurrences(
        &bundle.concepts,
        &examined.id,
        &examined.version,
        ontology,
    );
    let checks = heading_reference::inspect(
        graph
            .edges
            .iter()
            .filter(|edge| edge.source.bundle == examined.id)
            .chain(&additions)
            .enumerate(),
        &mut Bodies::new(graph),
    );
    let mut resolved = 0;
    let mut invalid = 0;
    let mut unchecked = 0;
    let mut missing_target = 0;
    for check in &checks {
        let edge = check.edge;
        let evidence = check.status.evidence();
        match check.status {
            Status::Resolved(_) => resolved += 1,
            Status::MissingTarget => missing_target += 1,
            Status::Invalid(_) => {
                invalid += 1;
                let message = format!(
                    "{}: reference {:?}: {evidence}",
                    edge.location, edge.resource
                );
                if json_output {
                    let record = json!({
                        "kind": "finding",
                        "rule": heading_reference::RULE,
                        "code": check.status.code(),
                        "severity": severity.as_str(),
                        "bundle": edge.source.bundle,
                        "concept": edge.source.id,
                        "field_path": edge.location,
                        "message": message,
                        "occurrence": check.occurrence,
                        "reference": edge.resource,
                        "target": check.target(),
                        "selector": check.selector,
                    });
                    let detail = format!("{} {}", edge.resource, record["selector"]);
                    emit(&record, Some(&detail))?;
                } else {
                    output::print_text_line(format_args!(
                        "{}\t{}\t{}\t{message}",
                        severity.as_str(),
                        heading_reference::RULE,
                        edge.source.key()
                    ))?;
                }
            }
            Status::Unchecked(_) => {
                unchecked += 1;
                if json_output {
                    emit(
                        &json!({
                            "kind": "heading-reference-unchecked",
                            "rule": heading_reference::RULE,
                            "bundle": edge.source.bundle,
                            "concept": edge.source.id,
                            "field_path": edge.location,
                            "occurrence": check.occurrence,
                            "reference": edge.resource,
                            "target": check.target(),
                            "selector": check.selector,
                            "status": edge.status,
                            "message": evidence,
                        }),
                        None,
                    )?;
                } else {
                    output::print_text_line(format_args!(
                        "unchecked\t{}\t{}\t{} {:?}: {evidence}",
                        heading_reference::RULE,
                        edge.source.key(),
                        edge.location,
                        edge.resource,
                    ))?;
                }
            }
        }
    }
    if unchecked > 0 {
        output::mark_partial("examination", "heading-reference-unchecked");
    }
    if json_output {
        emit(
            &json!({
                "kind": "heading-reference-examination",
                "bundle": examined.id,
                "examined": checks.len() - unchecked,
                "resolved": resolved,
                "invalid": invalid,
                "missing_target": missing_target,
                "unchecked": unchecked,
                "complete": unchecked == 0,
            }),
            None,
        )?;
    }
    Ok((
        invalid > 0 || unchecked > 0,
        invalid > 0 && fail_on.min_severity().is_some_and(|s| severity >= s),
    ))
}
