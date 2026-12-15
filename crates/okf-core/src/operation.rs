//! Operation metadata shared by manifest interpretation, CLI admission, and schema discovery.

use std::collections::BTreeSet;

/// Per-command metadata that the CLI argument parser does not model.
#[derive(Debug, Clone, Copy)]
pub struct Metadata {
    pub group: &'static str,
    pub mutates: bool,
    pub stream: &'static str,
}

const fn operation(
    name: &'static str,
    group: &'static str,
    mutates: bool,
    stream: &'static str,
) -> (&'static str, Metadata) {
    (
        name,
        Metadata {
            group,
            mutates,
            stream,
        },
    )
}

const OPERATIONS: &[(&str, Metadata)] = &[
    operation("learn enable", "meta", false, "feedback"),
    operation("learn disable", "meta", false, "feedback"),
    operation("learn status", "meta", false, "feedback"),
    operation("learn report", "meta", false, "feedback"),
    operation("learn purge", "meta", false, "feedback"),
    operation("learn draft", "meta", false, "feedback"),
    operation("learn export", "meta", false, "feedback"),
    operation("schema", "meta", false, "schema,command"),
    operation(
        "catalog",
        "meta",
        false,
        "bundle-registration,effective-settings",
    ),
    operation("catalog sync", "meta", true, "catalog-sync"),
    operation(
        "catalog update",
        "meta",
        true,
        "catalog-update-plan,catalog-update-applied,plan-file",
    ),
    operation("bundle select", "query", false, "bundle-selection"),
    operation(
        "bundle context",
        "query",
        false,
        "context-scope,bundle-context,guidance,workflow,effective-query,context-stats,context-token,context-check",
    ),
    operation("bundle validate", "check", false, "manifest-validation"),
    operation("bundle resource list", "query", false, "bundle-resource"),
    operation("bundle resource show", "query", false, "bundle-resource"),
    operation("version", "meta", false, "version"),
    operation(
        "list",
        "query",
        false,
        "query-filters,concept,concept-identity,scope,projection,query-summary,facet,facet-excluded,relationship,related-concept,expansion-summary,warning",
    ),
    operation(
        "search",
        "query",
        false,
        "query-filters,concept,concept-identity,scope,projection,query-summary,facet,facet-excluded,relationship,related-concept,expansion-summary,warning",
    ),
    operation(
        "query",
        "query",
        false,
        "scope,concept-identity,concept,projection,body,outline,section,warning,saved-query-summary,snapshot-context,guidance-scope,guidance,query-result",
    ),
    operation(
        "read",
        "query",
        false,
        "snapshot-context,guidance-scope,guidance,query-result",
    ),
    operation(
        "show",
        "query",
        false,
        "concept,projection,body,outline,line-range,section",
    ),
    operation("browse", "query", false, "index"),
    operation(
        "backlinks",
        "query",
        false,
        "concept,relationship,scope,bundle-backlink,bundle-edge,query-filters,relationship-query-summary",
    ),
    operation(
        "links",
        "query",
        false,
        "link,relationship,scope,bundle-edge,query-filters,relationship-query-summary",
    ),
    operation(
        "graph",
        "query",
        false,
        "graph,scope,bundle-node,bundle-edge,query-filters,relationship-query-summary",
    ),
    operation("resolve", "query", false, "resolved,scope,bundle-edge"),
    operation("artifact list", "query", false, "artifact"),
    operation("artifact resolve", "query", false, "artifact-resolution"),
    operation("artifact show", "query", false, "artifact-content"),
    operation("artifact put", "mutate", true, "artifact-write"),
    operation("computation check", "check", false, "computation-contract"),
    operation("scan", "check", false, "scan"),
    operation("source-scan", "check", false, "source-file"),
    operation("validate", "check", false, "violation,validation-profile"),
    operation(
        "lint",
        "check",
        true,
        "finding,scope,fix,lint-baseline,lint-comparison,lint-comparison-summary,heading-reference-examination,heading-reference-unchecked",
    ),
    operation("stale", "check", false, "drift,diagnostic-summary"),
    operation(
        "affected",
        "check",
        false,
        "affected,scope,bundle-affected,affected-heading-reference,affected-saved-query,affected-heading-gap",
    ),
    operation("diff", "check", false, "diff"),
    operation("stats", "check", false, "stats"),
    operation(
        "doctor",
        "check",
        true,
        "doctor-finding,doctor-summary,doctor-normalization,migration-plan,migration-applied",
    ),
    operation("init", "mutate", true, "change"),
    operation("add", "mutate", true, "change"),
    operation("edit", "mutate", true, "change"),
    operation("format", "mutate", true, "format-file,format-summary"),
    operation("mv", "mutate", true, "change"),
    operation("rm", "mutate", true, "change"),
    operation("verify", "mutate", true, "change"),
    operation("refresh", "mutate", true, "change"),
    operation("ontology list", "query", false, "ontology_type"),
    operation("ontology show", "query", false, "ontology_type"),
    operation("ontology add", "mutate", true, "change"),
    operation("ontology update", "mutate", true, "change"),
    operation("ontology remove", "mutate", true, "change"),
    operation(
        "ontology field-type list",
        "query",
        false,
        "ontology_field_type",
    ),
    operation(
        "ontology field-type show",
        "query",
        false,
        "ontology_field_type",
    ),
    operation("ontology field-type add", "mutate", true, "change"),
    operation("ontology field-type update", "mutate", true, "change"),
    operation("ontology field-type remove", "mutate", true, "change"),
    operation("ontology apply", "mutate", true, "change"),
    operation("changeset digest", "query", false, "baseline"),
    operation(
        "changeset plan",
        "query",
        false,
        "changeset-file,changeset-dangling-override,changeset-summary",
    ),
    operation(
        "changeset apply",
        "mutate",
        true,
        "changeset-file,changeset-dangling-override,changeset-summary",
    ),
    operation("changeset recover", "mutate", true, "changeset-recovery"),
    operation("transfer validate", "query", false, "transfer-validate"),
    operation("transfer status", "query", false, "transfer-status"),
    operation("transfer plan", "query", false, "transfer-plan"),
    operation("transfer apply", "mutate", true, "transfer-apply"),
    operation("transfer recover", "mutate", true, "transfer-recover"),
    operation("docs", "render", true, "docs,change"),
    operation("render", "render", false, "query-render"),
];

/// Return schema metadata for a documented operation.
pub fn metadata(name: &str) -> Option<Metadata> {
    OPERATIONS
        .iter()
        .find_map(|(operation, metadata)| (*operation == name).then_some(*metadata))
}

/// Return the operation vocabulary for manifest guidance and query presets.
pub fn names() -> Vec<String> {
    let names = OPERATIONS.iter().map(|(name, _)| *name);
    let mut parents = BTreeSet::new();
    for name in names.clone() {
        for (split, _) in name.match_indices(' ') {
            parents.insert(&name[..split]);
        }
    }

    // The legacy CLI registry includes help leaves at the root and every command group.
    let mut operations: Vec<_> = names.clone().map(str::to_owned).collect();
    operations.push("help help".into());
    operations.extend(parents.iter().map(|parent| format!("{parent} help help")));
    for name in names.filter(|name| !parents.contains(name)) {
        operations.push(format!("help {name}"));
        for (split, _) in name.match_indices(' ') {
            let (parent, topic) = name.split_at(split);
            operations.push(format!("{parent} help{topic}"));
        }
    }
    operations
}

/// The same capability table drives runtime admission, help and machine discovery.
pub fn supports_scope(name: &str) -> bool {
    matches!(
        name,
        "graph"
            | "backlinks"
            | "links"
            | "resolve"
            | "affected"
            | "lint"
            | "doctor"
            | "search"
            | "query"
            | "read"
            | "list"
            | "artifact resolve"
            | "artifact show"
            | "stale"
            | "refresh"
            | "bundle context"
            | "catalog update"
            | "mv"
            | "rm"
            | "changeset plan"
            | "changeset apply"
            | "changeset digest"
    )
}
pub fn supports_revision(name: &str) -> bool {
    matches!(
        name,
        "graph"
            | "backlinks"
            | "links"
            | "resolve"
            | "affected"
            | "search"
            | "query"
            | "read"
            | "list"
            | "show"
            | "browse"
            | "artifact resolve"
            | "artifact show"
            | "artifact list"
            | "ontology list"
            | "ontology show"
            | "ontology field-type list"
            | "ontology field-type show"
            | "bundle context"
            | "bundle resource list"
            | "bundle resource show"
    )
}
pub fn supports_bundle(name: &str) -> bool {
    !name.starts_with("learn ")
        && !name.starts_with("transfer ")
        && !matches!(
            name,
            "schema" | "catalog" | "transfer" | "version" | "source-scan" | "render"
        )
}

pub fn supports_catalog(name: &str) -> bool {
    !name.starts_with("learn ") && !matches!(name, "schema" | "version" | "source-scan" | "render")
}
pub fn supports_guidance(name: &str) -> bool {
    supports_bundle(name) && name != "bundle select" && !name.starts_with("catalog")
}
pub fn supports_context(name: &str) -> bool {
    supports_guidance(name) && !matches!(name, "init" | "bundle context" | "changeset recover")
}
pub fn supports_selection(name: &str) -> bool {
    supports_bundle(name)
        && !name.starts_with("catalog")
        && !matches!(name, "init" | "bundle select")
}
