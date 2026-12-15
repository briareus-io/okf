//! `okf schema` and `okf version`.
//!
//! `schema` is **derived** from the clap command tree (never hand-maintained): it walks the
//! parsed [`crate::cli::Cli`] `Command`, and for each leaf command emits one NDJSON line whose
//! args come straight from clap introspection. Core operation metadata supplies each command's
//! `group`, `mutates` flag and output `stream` (things clap does not model).
use crate::output;
use clap::{ArgAction, Command as ClapCommand};
use okf_core::error::{OkfError, Result};
use serde_json::{Value, json};

/// OKF spec version(s) this CLI targets.
const OKF_SPEC: &[&str] = &["0.2"];

fn compiler_capabilities() -> Value {
    json!({
        "request_kinds": ["exact", "named"],
        "core_request_kinds": ["exact", "named", "inline"],
        "exact_request_versions": [1],
        "saved_query_versions": [1, 2],
        "query_result_versions": [1],
        "baseline_comparison": true,
        "saved_result_rendering": true,
    })
}

/// `okf version`.
pub fn run_version(json: bool) -> Result<i32> {
    let ver = env!("CARGO_PKG_VERSION");
    if json {
        output::print_line(&json!({
            "kind": "version",
            "tool": "okf",
            "tool_version": ver,
            "okf_spec": OKF_SPEC,
            "manifest_versions": okf_core::bundle::manifest::SUPPORTED_VERSIONS,
            "catalog_versions": [1,2], "lock_versions": [1],
            "operation_stream_versions": [1, 2],
            "context_compiler": compiler_capabilities(),
        }))?;
    } else {
        output::print_text_line(format_args!("okf {ver} (OKF spec {})", OKF_SPEC.join(", ")))?;
    }
    Ok(0)
}

/// `okf schema` — always NDJSON, regardless of `--json` (it is the machine-discovery surface).
pub fn run_schema(_json: bool) -> Result<i32> {
    let cli = crate::cli::command_tree();
    // Header line describing the tool/contract.
    output::print_line(&json!({
        "kind": "schema",
        "tool": "okf",
        "tool_version": env!("CARGO_PKG_VERSION"),
        "okf_spec": OKF_SPEC,
        "ndjson_schema": "3",
        "manifest_versions": okf_core::bundle::manifest::SUPPORTED_VERSIONS,
        "catalog_versions": [1,2], "lock_versions": [1],
        "operation_stream_versions": [1, 2],
        "context_compiler": compiler_capabilities(),
        "operation_stream": {"schema_version":1,"stream_version":1,"stream_versions":[1,2],"start":{"kind":"operation-start","cardinality":1,"position":"first"},"complete":{"kind":"operation-complete","cardinality":1,"position":"last"},"applies_to":"all commands except schema, version, and parse errors","extension_policy":"optional payload fields and records may be added within a stream version; required records, ordering, and closed enums require a new version"},
        "global_args": cli.get_arguments()
            .filter(|arg| arg.is_global_set() && arg.get_id() != "help" && arg.get_id() != "version")
            .map(|arg| arg_record("", arg)).collect::<Vec<_>>(),
        "bundle_resolution": ["explicit:path-or-id", "env:OKF_BUNDLE:path", "catalog:cwd-containing-root", "config:default_bundle", "catalog:sole-entry", "cwd:without-catalog"],
        "scope": {"default": "selected-bundle", "additional_bundles": "explicit", "registration_authorizes_traversal": false},
        "output_records": output_record_contracts(),
    }))?;

    fn emit_leaves(prefix: &str, cmd: &ClapCommand, aliases: &[String]) -> Result<()> {
        if cmd.get_name() == "help" {
            return Ok(());
        }
        let name = if prefix.is_empty() {
            cmd.get_name().to_owned()
        } else {
            format!("{prefix} {}", cmd.get_name())
        };
        let mut spellings: Vec<_> = aliases
            .iter()
            .map(|alias| format!("{alias} {}", cmd.get_name()))
            .collect();
        spellings.extend(cmd.get_visible_aliases().map(|alias| {
            if prefix.is_empty() {
                alias.to_owned()
            } else {
                format!("{prefix} {alias}")
            }
        }));
        if cmd.has_subcommands() {
            if name == "catalog" {
                output::print_line(&command_record(&name, cmd, &spellings)?)?;
            }
            for child in cmd.get_subcommands() {
                emit_leaves(&name, child, &spellings)?;
            }
        } else {
            output::print_line(&command_record(&name, cmd, &spellings)?)?;
        }
        Ok(())
    }
    for sub in cli.get_subcommands() {
        emit_leaves("", sub, &[])?;
    }
    Ok(0)
}

/// New extension records are separate from authored concept output. The field contracts
/// identify typed identities and statuses without imposing metadata schemas on concepts.
fn output_record_contracts() -> Value {
    let transfer = json!({
        "schema_version": 1,
        "spec":"path", "name":"string", "destination":"path",
        "spec_digest":"string", "ledger_digest":"string|null", "base_digest":"string",
        "candidates":"path|null", "candidates_digest":"string|null",
        "digest":"string", "blocked":"boolean",
        "items":"array<{action:create|update|unchanged|conflict|review|synthesize,source:string,source_digest:string,destination:string,instructions:path|null,before_digest:string|null,after_digest:string|null,diff:string|null}>"
    });
    json!({
        "body":{"id":"string","body":"string"},
        "outline":{"id":"string","trust_tier":"string","headings":"array<{line:integer,level:integer,text:string}>"},
        "section":{"id":"string","path":"array<string>","start":"integer","end":"integer","text":"string"},
        "saved-query-summary":{"name":"string","strategy":"outgoing|scope","stages":"array","examination":"object","unresolved":"integer","observed_matches":"integer","matching_complete":"boolean","delivery_complete":"boolean","section_errors":"integer"},
        "line-range":{"id":"string","trust_tier":"string","start":"integer","end":"integer","lines":"array<{line:integer,text:string}>"},
        "operation-start": {"schema_version":1,"command":"string","stream_version":"1|2"},
        "query-result": {"schema_version":1,"result":"authoritative okf-query-result artifact v1; query contract 2"},
        "query-render": {"schema_version":1,"format":"agent|md","profile":"full","media_type":"string","content":"string","source_result_sha256":"SHA-256 digest string","representation":"full","delivery":"complete|partial","full_text_delivered":"boolean","source_outcome":"original result outcome"},
        "operation-complete": {"schema_version":1,"outcome":"ok|partial|failed","exit_code":"integer","publication":"not-applicable|not-published|committed|recovery-required","commit_reached":"boolean|null (when recovery-required)","completeness":"{examination,matching,delivery,expansion,content: complete|partial|not-applicable; consistency: working-tree|immutable-revision|guarded-baseline}","reasons":"array<diagnostic-code>","retryable":"true (optional; terminating lock-busy, exit 3)"},
        "guidance": {"id":"string","content":"full|summary|shared","instructions_ref":"{kind,id} of an earlier full record in this bundle (shared only)","instructions":"string (full only)","instruction_role":"task-guidance|inspected","context_digest":"string","origin":"object","tier":"mandatory|reference (rules)","selection_reason":"string (explicit context)","omission_reason":"string (summary)","expand_argv":"array<string> (summary in explicit context)"},
        "context-scope": {"requested":"array<string>","examined":"array<object>","unavailable":"array<string>","complete":"boolean"},
        "guidance-scope": {"requested":"array<string>","unavailable":"array<string>","complete":"boolean"},
        "bundle-selection": {"root":"canonical existing directory path","id":"string|null (null for standalone selection)","source":"standalone|directory|git-override|git-snapshot","access":"read-only|read-write","token":"opaque versioned string"},
        "bundle-context": {"context_digest":"string","context_digest_version":2,"manifest":"object|null","effective_settings":"object","selection":"object","setting_origins":"object","state_digest":"string","settings_projection":"{detail:full|compact,omitted:array<string>}"},
        "validation-profile": {"profile":"bundle","conformant":"boolean"},
        "lint-baseline": {"path":"path (file capture)","bundles":"map<bundle,version> (file capture)","entries":"integer (file capture)","revision":"commit (Git comparison)"},
        "lint-comparison": {"classification":"introduced|existing|worsened|improved|resolved","identity":"{bundle,rule,concept,code,field_path,subject}","severity":"info|warn|error","previous_severity":"info|warn|error|null","count":"positive integer","message":"string"},
        "lint-comparison-summary": {"counts":"map<classification,count>","before_bundles":"map<bundle,version>","after_bundles":"map<bundle,version>"},
        "migration-plan": {"plan":"object","saved":"path|null"},
        "migration-applied": {"report":"object"},
        "doctor-normalization": {"path":"path","diff":"string","applied":"boolean","links":"array<{from:string,to:string}>"},
        "workflow": {"id":"string","selected":"boolean","content":"full|summary|shared","instructions_ref":"{kind,id} of an earlier full record in this bundle (shared only)","instructions":"string (full only)","uses_queries":"array<string> (full or shared workflow)","inputs_complete":"boolean (selected only)"},
        "bundle-resource": {"path":"path","content":"string|null","sha256":"string|null","truncated":"boolean"},
        "query-filters": {"filters":"object (relationship filters)","query":"object (primary query preset)","preset":"string|null","origin":"string"},
        "relationship-query-summary": {"evidence":"object (local)","total_matches":"integer|null","eligible_documents":"integer|null","examined_documents":"integer|null (scoped)","examined_occurrences":"integer (scoped)","matched_occurrences":"integer (scoped)","unresolved_candidates":"integer (scoped)","scan_complete":"boolean (scoped)","delivery_complete":"boolean (scoped)"},
        "catalog-update-plan": {"plan_kind":"initial|update|registration-change","plan_digest":"string","impact_complete":"boolean","impact":"object"},
        "snapshot-context": {"evidence":"array<object>"},
        "baseline": {"schema_version":1,"bundle":"path","base_digest":"opaque string","scope":"{requested:array<string>,examined:array<string>,unavailable:array<string>} (optional; explicit scoped baseline, includes primary)"},
        "drift": {"schema_version":2,"concept":"string","expired":"timestamp|null","sources":"array<{resource:string,kind:string,state:drifted|unrecorded|missing|unavailable|unsupported,code:string,message:string}>"},
        "diagnostic-summary": {"schema_version":1,"examined":"integer","displayed":"integer","omitted":"integer","provenance_only":"integer"},
        "format-file": {"schema_version":1,"path":"path","applied":"boolean","diff":"string|null"},
        "format-summary": {"schema_version":1,"files":"integer","applied":"boolean"},
        "transfer-validate": {"schema_version":1,"spec":"path","outcome":"string"},
        "transfer-status": transfer,
        "transfer-plan": transfer,
        "transfer-apply": {"schema_version":1,"spec":"path","outcome":"string"},
        "transfer-recover": {"schema_version":1,"spec":"path","outcome":"string"},
        "changeset-file": {"path":"path","operation":"create|replace|remove","before_bytes":"integer|null","after_bytes":"integer|null","diff":"string|null"},
        "context-token": {"root":"path","bundle":"string|null","token":"string; opaque stateless receipt, not a credential"},
        "context-check": {"valid":"boolean","root":"path","context_digest":"string","state_digest":"string","operations":"array<string>"},
        "context-stats": {"root":"path","sections":"array<{id,kind,delivered_bytes,mandatory}>","delivered_instruction_bytes":"integer","mandatory_instruction_bytes":"integer","mandatory_budget":"integer|null","budget_exceeded":"boolean; advisory only"},
        "changeset-dangling-override": {"occurrence":"string"},
        "changeset-summary": {"allowed_dangling":"integer","base_digest":"string","files":"integer","applied":"boolean","publication":"journaled-per-file","scope":"{requested:array<string>,examined:array<string>,unavailable:array<string>} (optional; explicit scoped baseline, includes primary)"},
        "changeset-recovery": {"paths":"array<path>"},
        "ontology_field_type": {"name":"string","definition":"object","effective":"object"},
        "feedback": {"action":"learn subcommand", "data":{"enable|disable|purge":"{enabled:boolean}","status":"{directory:path,enabled:boolean,drafts:integer,bytes:integer}","report":"{enabled:boolean,patterns:array<{version,command,pattern,affected,invocations}>}","draft":"{file:path,text:string}","export":"{destination:path,text:string,confirmation:string} or {exported:path}" }},
        "qualified_identity": {"bundle": "string", "id": "string", "version": "string"},
        "scope": {"requested": "array<string>", "examined": "array<{id:string,root:path,version:string,interpretation:interpretation-settings}>", "unavailable": "array<string>", "snapshot_examined": "array<qualified_identity> (optional)"},
        "interpretation-settings": {"bundle": "string|null", "ontology_path": "path|null", "ontology_digest": "string|null", "settings": "object"},
        "effective-settings": {"bundle": "string", "settings": "interpretation-settings"},
        "concept-identity": {"schema_version": 1, "id": "string", "bundle": "string", "version": "string"},
        "concept": {
            "discriminator": "no kind field is added; unprojected concept metadata",
            "id": "computed suffix-free bundle-relative concept path",
            "frontmatter_conflicts": "optional object preserving authored values whose names collide with computed fields, including authored id",
            "trust_tier": "unverified|machine-confirmed|human-reviewed",
            "verification_current": "boolean|null; latest valid verification compared with generated.at (legacy timestamp fallback); null when either timestamp is unavailable",
            "identity_projection": "--project '$id' selects computed identity; --project id selects authored frontmatter id"
        },
        "query-summary": {
            "schema_version": 1, "total_matches": "integer|null", "observed_matches": "integer", "returned": "integer",
            "offset": "integer", "limit": "integer|null", "has_more": "boolean", "next_offset": "integer|null",
            "scan_complete": "boolean", "partial": "boolean", "examined_documents": "integer", "scan_limit": "integer|null",
            "filters": "array<string>", "scope": "array<{bundle:string,root:path,version:string,mutable:boolean}>", "interpretation": "array<interpretation-settings>"
        },
        "projection": {
            "schema_version": 1, "id": "string", "bundle": "string|null", "version": "string",
            "fields": "array<{field:string,present:boolean,value?:any,occurrences?:array<{path:string,value:any}>,empty_lists?:integer}>"
        },
        "facet": {
            "schema_version": 1, "field": "string", "basis": "all-matches|observed-matches", "complete": "boolean",
            "truncated": "boolean", "omitted_values": "integer", "values": "array<{value:scalar,count:integer}>", "diagnostics": "array<object>"
        },
        "facet-excluded": {"schema_version": 1, "field": "string", "reason": "string", "threshold": "integer", "distinct_values": "integer", "complete": "boolean"},
        "relationship": {"schema_version": 1, "primary": "string", "bundle": "string", "version": "string", "edge": "object", "target_identity": "string|null", "target_payload_status": "string (optional)"},
        "related-concept": {"schema_version": 1, "identity": "string", "id": "string", "bundle": "string|null", "version": "string", "fields": "projection.fields"},
        "expansion-summary": {"schema_version": 1, "emitted_edges": "integer", "emitted_targets": "integer", "emitted_bytes": "integer", "bounds": "{edges_per_hit:integer,targets:integer,bytes:integer}", "truncated": "boolean", "reasons": "array<string>", "total_edges": "integer|null"},
        "warning": {"schema_version": 1, "reason": "string", "limit": "integer|null", "omitted": "integer|null", "message": "string"},
        "bundle-registration": {"id": "string", "configured_root": "path", "root": "path", "overridden": "boolean", "available": "boolean"},
        "bundle-backlink": {"bundle": "string", "id": "string", "version": "string"},
        "bundle-affected": {"bundle": "string", "id": "string", "version": "string"},
        "heading-reference-examination": {
            "bundle": "string", "examined": "integer", "resolved": "integer",
            "invalid": "integer", "missing_target": "integer", "unchecked": "integer", "complete": "boolean"
        },
        "heading-reference-unchecked": {
            "rule": "heading-reference", "bundle": "string", "concept": "string", "field_path": "string",
            "occurrence": "integer", "reference": "string", "target": "qualified_identity|null",
            "selector": "{fragment:string|null,section:any}", "status": "string", "message": "string"
        },
        "affected-heading-reference": {
            "changed": "string", "source": "qualified_identity", "target": "qualified_identity",
            "reference": "string", "field_path": "string", "reference_rule": "string|null", "relationship_rule": "string|null",
            "occurrence": "integer", "selector": "{fragment:string|null,section:any}", "status": "string", "basis": "string", "evidence": "string"
        },
        "affected-saved-query": {
            "bundle": "string", "query": "string", "start": "qualified_identity|null", "selection": "string",
            "changed": "string", "target": "qualified_identity", "basis": "string", "inclusion": "object",
            "resolved_section": "object|null", "source_dependencies": "array<object>|null", "query_outcome": "object", "definition_sha256": "string",
            "result_sha256": "string", "diagnostics": "array<object>"
        },
        "affected-heading-gap": {"code":"string", "evidence":"string", "details":"additional fields identify the affected scope, change, or query"},
        "bundle-node": {"bundle": "string", "id": "string", "version": "string"},
        "bundle-edge": {
            "source": "qualified_identity", "target": "qualified_identity|null",
            "resource": "string", "location": "string", "status": "string", "evidence": "string",
            "resource_kind": "reserved|artifact|support (non-concept resources only)",
            "resource_bundle": "string (non-concept resources only)",
            "snapshot": "{requested:object,status:string,evidence:string,resolved:qualified_identity|null,candidate:qualified_identity|null}|null",
            "fingerprint_status": "string|null",
            "relationship": "{source:string,rule:string,field_path:string,raw_reference:string,target:string,authored_kind:string|null,inverse:string|null,attributes:object,status:string}|null"
        }
    })
}

/// Build the `{"kind":"command",...}` record for one leaf command.
fn command_record(full_name: &str, cmd: &ClapCommand, aliases: &[String]) -> Result<Value> {
    let okf_core::operation::Metadata {
        group,
        mutates,
        stream,
    } = okf_core::operation::metadata(full_name).ok_or_else(|| {
        OkfError::Internal(format!(
            "clap command {full_name} has no operation metadata"
        ))
    })?;
    let summary = cmd
        .get_about()
        .map(std::string::ToString::to_string)
        .unwrap_or_default();

    let args: Vec<Value> = cmd
        .get_arguments()
        .filter(|a| {
            let id = a.get_id().as_str();
            // Skip global/auto args (`--json`, `--help`, `--version`).
            id != "json" && id != "help" && id != "version" && !a.is_global_set()
        })
        .map(|arg| {
            let mut record = arg_record(full_name, arg);
            record["conflicts_with"] = json!(
                cmd.get_arg_conflicts_with(arg)
                    .iter()
                    .map(|a| a.get_long().unwrap_or(a.get_id().as_str()))
                    .collect::<Vec<_>>()
            );
            record
        })
        .collect();

    let mutates_when = match full_name {
        "lint" => json!({"fix": true}),
        "format" => json!({"check": false, "dry-run": false}),
        "doctor" => {
            json!({"any_of":[{"fix-safe": true, "yes": true, "dry-run": false},{"normalize-relative-links":true,"yes":true,"dry-run":false},{"migration-apply":"present"}]})
        }
        "catalog update" => json!({"apply":"present"}),
        "catalog sync" => json!({"check":false}),
        "docs" => json!({"format": "index"}),
        _ if cmd
            .get_arguments()
            .any(|arg| arg.get_long() == Some("dry-run")) =>
        {
            json!({"dry-run": false})
        }
        _ => Value::Null,
    };
    let output = match full_name {
        "show" => {
            json!({"stream":stream,"stream_when":{"--section":"section","--body":"body","--outline":"outline","--lines":"line-range","--numbered":"line-range","--project":"projection","otherwise":"concept"}})
        }
        "docs" => json!({
            "stream": "docs,change",
            "stream_when": {"format=index": "change", "otherwise": "docs"},
        }),
        "read" => {
            json!({"stream":stream,"exact_request_version":1,"required_when_acquired":"query-result","exit_codes":compiler_exit_codes(),"stdin_limit":1})
        }
        "query" => json!({
            "stream":stream,
            "stream_when":{"query_version: 2": "query-result", "unversioned": "saved-query-summary and legacy records"},
            "v2_only_options":["inputs","at","passage-bytes","explain","expect","format"],
            "v2_conflicts_with":["type","tag","text","match","in","field","facet-filter","sort","limit","offset","project","body","outline","section"],
            "v2_source_constraints":{"at":"source.mode: selected","expect_required":"source.baseline: match","scoped_revision_flags":["workspace-revision","bundle-revision"]},
            "v2_stdin_limit":1,
            "v2_exit_codes":compiler_exit_codes(),
        }),
        "render" => {
            json!({"stream":stream,"required_on_success":"query-render","exit_codes":{"0":"artifact rendered","2":"invalid input","3":"I/O failure","4":"internal failure"}})
        }
        _ => json!({"stream": stream}),
    };

    Ok(json!({
        "kind": "command",
        "name": full_name,
        "aliases": aliases,
        "group": group,
        "capabilities": {"scope":crate::cli::supports_scope(full_name),"revision":crate::cli::supports_revision(full_name),"catalog":crate::cli::supports_catalog(full_name),"guidance":crate::cli::supports_guidance(full_name),"context":crate::cli::supports_context(full_name),"selection":crate::cli::supports_selection(full_name)},
        "mutates": mutates,
        "mutates_when": if mutates {mutates_when} else {Value::Null},
        "supported_globals": {"json":true,"bundle-id":crate::cli::supports_bundle(full_name),"scope-bundle":crate::cli::supports_scope(full_name),"catalog-scope":crate::cli::supports_scope(full_name),"revision":crate::cli::supports_revision(full_name),"workspace-revision":crate::cli::supports_revision(full_name),"bundle-revision":crate::cli::supports_revision(full_name),"catalog":crate::cli::supports_catalog(full_name),"guidance":crate::cli::supports_guidance(full_name),"context":crate::cli::supports_context(full_name),"selection":crate::cli::supports_selection(full_name)},
        "selection_restrictions": if full_name == "doctor" {json!(["incompatible with --migrate-config and --migration-apply"])} else {json!([])},
        "guidance_values": if full_name == "changeset recover" {json!([crate::cli::GuidanceArg::Off.as_str()])} else if crate::cli::supports_guidance(full_name) {json!(<crate::cli::GuidanceArg as clap::ValueEnum>::value_variants().iter().map(|mode| mode.as_str()).collect::<Vec<_>>())} else {json!([])},
        "availability": {"remote_fetch": cfg!(feature="url-sources"), "pdf":false},
        "summary": summary,
        "args": args,
        "output": output,
        "stream_contract": stream_contract(full_name, stream),
        "effects": effects(full_name, mutates),
    }))
}

fn compiler_exit_codes() -> Value {
    json!({
        "0":"all mandatory requirements passed, or no mandatory requirements",
        "1":"failed or unknown mandatory requirements, or cancelled",
        "2":"invalid invocation, definition, or expected result",
        "3":"global environment or I/O failure",
        "4":"internal failure",
    })
}

fn stream_contract(name: &str, stream: &str) -> Value {
    let version = match name {
        "schema" | "version" => return Value::Null,
        "read" | "render" => 2,
        _ => 1,
    };
    let mut result = json!({
        "version":version,
        "mandatory":["operation-start","operation-complete"],
        "ordering":"start,payload*,complete",
        "payload_families":stream.split(',').collect::<Vec<_>>(),
        "required_completion":true,
    });
    if name == "query" {
        result["versions"] = json!([1, 2]);
        result["version_when"] =
            json!({"query_version: 2":2,"unversioned":1,"contract-unresolved":1});
    }
    result
}

fn effects(name: &str, mutates: bool) -> Value {
    let authored = if mutates {
        match name {
            "lint" => json!({"when":{"fix":true}}),
            "doctor" => {
                json!({"any_of":[{"fix-safe":true,"yes":true,"dry-run":false},{"normalize-relative-links":true,"yes":true,"dry-run":false},{"migration-apply":"present"}]})
            }
            "docs" => json!({"when":{"format":"index"}}),
            "changeset apply" => json!({"when":{"dry-run":false}}),
            _ => json!({"when":"successful non-no-op publication"}),
        }
    } else {
        json!(false)
    };
    let mutation_coordination = matches!(
        name,
        "transfer plan"
            | "transfer status"
            | "transfer validate"
            | "changeset plan"
            | "changeset apply"
            | "changeset recover"
    ) || mutates;
    // Working-tree reads may create the stable coordination inode before taking a
    // shared publication lock. They do not stage or publish authored content.
    let read_coordination = matches!(
        name,
        "list"
            | "query"
            | "read"
            | "search"
            | "show"
            | "browse"
            | "backlinks"
            | "links"
            | "graph"
            | "resolve"
            | "computation check"
            | "scan"
            | "validate"
            | "stale"
            | "affected"
            | "diff"
            | "stats"
            | "changeset digest"
            | "bundle context"
            | "bundle validate"
            | "bundle resource list"
            | "bundle resource show"
            | "artifact list"
            | "artifact resolve"
            | "artifact show"
            | "ontology list"
            | "ontology show"
            | "ontology field-type list"
            | "ontology field-type show"
    );
    json!({
        "authored_bundle_writes":authored,
        "bundle_reads":match name {
            "read" | "query" | "transfer validate" | "transfer status" | "transfer plan" | "transfer apply" | "transfer recover" => json!(true),
            "render" => json!(false),
            _ => Value::Null,
        },
        "local_feedback_writes":match name {
            "learn enable" | "learn disable" | "learn purge" | "learn draft" => json!(true),
            "lint" | "validate" | "mv" | "changeset apply" | "ontology apply" => json!({"when":"local consent and a qualifying result"}),
            _ => json!(false),
        },
        "coordination_metadata_writes":mutation_coordination || read_coordination,
        "temporary_staging_writes":mutation_coordination,
        "external_output_file_writes":match name {
            "transfer plan" => json!(true),
            "transfer apply" | "transfer recover" => json!({"when":"transfer journal or ledger update"}),
            "learn export" => json!({"when":{"confirm":"present"}}),
            "lint" => json!({"when":{"write-baseline":"present"}}),
            "doctor" => json!({"when":{"migration-plan":"present"}}),
            "catalog update" => json!({"when":"candidate plan or acceptance report publication"}),
            _ => json!(false),
        },
        "network_access": match name {
            "artifact show" => json!({"when":"explicit supported URL resource"}),
            "catalog sync" => json!({"when":{"check":false,"rebuild":false}}),
            "catalog update" => json!({"when":{"apply":"absent"}}),
            _ => json!(false),
        },
    })
}

/// Derive one arg's record from clap introspection.
fn arg_record(command: &str, arg: &clap::Arg) -> Value {
    let kind = if arg.is_positional() {
        "positional"
    } else {
        "flag"
    };
    // Positionals use their clap id; flags advertise the spelling users actually pass.
    let id = arg.get_id().as_str().trim_end_matches('_');
    let derived_long = id.replace('_', "-");
    let name = if arg.is_positional() {
        id.to_string()
    } else {
        arg.get_long().unwrap_or(&derived_long).to_string()
    };
    let action = arg.get_action();
    let is_bool = matches!(action, ArgAction::SetTrue | ArgAction::SetFalse);
    let repeatable = matches!(action, ArgAction::Append);
    let ty = if is_bool {
        "bool".to_string()
    } else if repeatable {
        "list<string>".to_string()
    } else if arg.get_value_parser().type_id() == std::any::TypeId::of::<usize>() {
        "int".to_string()
    } else if id == "bundle"
        || matches!(
            (command, id),
            ("source-scan", "directory") | ("add", "path")
        )
    {
        "path".to_string()
    } else {
        "string".to_string()
    };

    let mut default = if repeatable {
        let delimiter = arg.get_value_delimiter();
        Value::Array(
            arg.get_default_values()
                .iter()
                .flat_map(|value| {
                    let value = value.to_string_lossy();
                    match delimiter {
                        Some(delimiter) => value
                            .split(delimiter)
                            .map(|part| Value::String(part.to_string()))
                            .collect::<Vec<_>>(),
                        None => vec![Value::String(value.into_owned())],
                    }
                })
                .collect(),
        )
    } else if matches!(action, ArgAction::SetTrue) {
        json!(false)
    } else if matches!(action, ArgAction::SetFalse) {
        json!(true)
    } else {
        arg.get_default_values()
            .first()
            .map_or(Value::Null, |value| {
                let value = value.to_string_lossy();
                if ty == "int" {
                    value
                        .parse::<u64>()
                        .map_or_else(|_| Value::String(value.into_owned()), Value::from)
                } else {
                    Value::String(value.into_owned())
                }
            })
    };
    if default.is_null() {
        default = match (command, id) {
            ("graph", "direction") => json!("outgoing"),
            ("lint", "fail_on") => json!("error"),
            ("scan" | "stale" | "affected" | "diff" | "stats" | "refresh", "fail_on") => {
                json!("never")
            }
            _ => Value::Null,
        };
    }
    let possible_values: Vec<String> = arg
        .get_possible_values()
        .iter()
        .map(|value| value.get_name().to_string())
        .collect();
    let stdin = matches!(
        (command, id),
        ("affected", "changed")
            | ("query", "inputs" | "expect")
            | ("read", "from" | "expect")
            | ("render", "from")
    ) || matches!(
        id,
        "set_yaml"
            | "set_path"
            | "field_yaml"
            | "ref_yaml"
            | "relationship_yaml"
            | "patch"
            | "add_source_json"
            | "inline_computation"
            | "set_body"
            | "append_body"
            | "set_section"
            | "append_section"
    ) || (command == "add" && id == "body")
        || (id == "from"
            && (command.starts_with("ontology ") || command.starts_with("changeset ")));
    let requires: &[&str] = match (command, id) {
        ("search" | "list" | "query", "offset") => &["limit"],
        ("graph", "depth") => &["root"],
        ("edit", "all") => &["replace"],
        _ => &[],
    };
    let resolution = (name == "bundle").then(|| {
        vec![
            "explicit:path",
            "env:OKF_BUNDLE:path",
            "catalog:cwd-containing-root",
            "config:default_bundle",
            "catalog:sole-entry",
            "cwd:without-catalog",
        ]
    });

    // The doc-comment help text, so consumers can document an arg without a `--help` round-trip.
    let help = arg.get_help().map(std::string::ToString::to_string);
    // Multi-value args (e.g. `--set-section <HEADING> <TEXT>`) advertise their value names.
    let value_names: Vec<String> = arg
        .get_value_names()
        .map(|names| names.iter().map(std::string::ToString::to_string).collect())
        .filter(|v: &Vec<String>| v.len() > 1)
        .unwrap_or_default();

    json!({
        "name": name,
        "kind": kind,
        "type": ty,
        "required": arg.is_required_set(),
        "repeatable": repeatable,
        "default": default,
        "help": help,
        "value_names": value_names,
        "possible_values": possible_values,
        "resolution": resolution,
        "stdin": stdin,
        "requires": requires,
        "requires_any": if command == "doctor" && id == "yes" {json!(["fix-safe", "normalize-relative-links"])} else {json!([])},
        "aliases": arg.get_all_aliases().unwrap_or_default(),
        "value_delimiter": arg.get_value_delimiter().map(|c| c.to_string()),
        "arity": arg.get_num_args().map(|n| json!({"min":n.min_values(),"max":n.max_values()})),
    })
}
