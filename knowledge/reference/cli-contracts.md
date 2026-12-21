---
type: Reference
audience: user
title: CLI globals and record contracts
description: Generated global arguments and extension record shapes.
sources:
- resource: xtask/src/main.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
---
# CLI globals and record contracts

Generated from `okf schema` for CLI 0.7.3. See the [command index](../commands/index.md) for individual arguments and [command contracts](command-contracts.md) for shared behavior.

Commands with a human form accept global `--json` for NDJSON; `schema` is always NDJSON. Most bundle-aware commands take an optional trailing `bundle` path or a separate `--bundle-id` selector; `format` uses `--bundle <path>` and an optional concept ID positional. Selection uses explicit path or ID, `$OKF_BUNDLE` (path), registered containing bundle, configured default, sole catalog entry, then uncataloged cwd. Catalog registration alone does not extend examination scope. Meta commands have no bundle, and `source-scan` takes an explicit arbitrary directory.

Exit codes: 0 means success under the selected failure threshold, not necessarily no findings; 1 means findings or an unsuccessful resolution; 2 means usage errors; 3 means environment/I/O/YAML errors; 4 means an internal error. Inspect findings even with `--fail-on never`. NDJSON is one record per line, not a JSON array. Except for `schema` and `version`, parsed JSON commands begin with `operation-start` and normally end with `operation-complete`; require the terminal record and check the actual exit before accepting a complete result. A successful bounded read may still report partial examination or matching. Preview and dry-run operations do not publish authored content but may create coordination state.

## Global arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--json` | flag | no | Emit NDJSON instead of human text or a bare artifact; schema is always NDJSON |
| `--selection <value>` | string | no | Bind execution to a previously issued bundle selection token (@file supported) |
| `--bundle-id <value>` | string | no | Select an explicitly registered bundle identity (paths keep separate meanings) |
| `--scope-bundle <value>` | repeatable text | no | Add a registered bundle to the examination scope (repeatable) |
| `--catalog-scope` | flag | no | Examine every locally available registered bundle |
| `--revision <value>` | string | no | Inspect a locally available Git revision; never fetches missing objects |
| `--catalog <value>` | string | no | Select a catalog explicitly; relative paths are resolved from the invocation directory |
| `--guidance <value>` | string | no | Incidental guidance delivery; explicit context requests always return selected instructions. Choices: `full`, `summary`, `off` |
| `--context <value>` | repeatable text | no | Check a previously loaded context token before execution (repeat per scoped bundle; @file supported) |
| `--workspace-revision <value>` | string | no | Inspect the consumer repository and its catalog/lock at this revision |
| `--bundle-revision <value>` | repeatable text | no | Inspect a registered bundle at an exact local commit, ID=COMMIT (repeatable) |

### Command support

Commands in the same row accept the same global options.

| Commands | Accepted global options |
| --- | --- |
| <a id="options-for-affected"></a>`affected`, <a id="options-for-artifact-resolve"></a>`artifact resolve`, <a id="options-for-artifact-show"></a>`artifact show`, <a id="options-for-backlinks"></a>`backlinks`, <a id="options-for-graph"></a>`graph`, <a id="options-for-links"></a>`links`, <a id="options-for-list"></a>`list`, <a id="options-for-query"></a>`query`, <a id="options-for-read"></a>`read`, <a id="options-for-resolve"></a>`resolve`, <a id="options-for-search"></a>`search` | `--bundle-id`, `--bundle-revision`, `--catalog`, `--catalog-scope`, `--context`, `--guidance`, `--json`, `--revision`, `--scope-bundle`, `--selection`, `--workspace-revision` |
| <a id="options-for-bundle-context"></a>`bundle context` | `--bundle-id`, `--bundle-revision`, `--catalog`, `--catalog-scope`, `--guidance`, `--json`, `--revision`, `--scope-bundle`, `--selection`, `--workspace-revision` |
| <a id="options-for-artifact-list"></a>`artifact list`, <a id="options-for-browse"></a>`browse`, <a id="options-for-bundle-resource-list"></a>`bundle resource list`, <a id="options-for-bundle-resource-show"></a>`bundle resource show`, <a id="options-for-ontology-field-type-list"></a>`ontology field-type list`, <a id="options-for-ontology-field-type-show"></a>`ontology field-type show`, <a id="options-for-ontology-list"></a>`ontology list`, <a id="options-for-ontology-show"></a>`ontology show`, <a id="options-for-show"></a>`show` | `--bundle-id`, `--bundle-revision`, `--catalog`, `--context`, `--guidance`, `--json`, `--revision`, `--selection`, `--workspace-revision` |
| <a id="options-for-changeset-apply"></a>`changeset apply`, <a id="options-for-changeset-digest"></a>`changeset digest`, <a id="options-for-changeset-plan"></a>`changeset plan`, <a id="options-for-doctor"></a>`doctor`, <a id="options-for-lint"></a>`lint`, <a id="options-for-mv"></a>`mv`, <a id="options-for-refresh"></a>`refresh`, <a id="options-for-rm"></a>`rm`, <a id="options-for-stale"></a>`stale` | `--bundle-id`, `--catalog`, `--catalog-scope`, `--context`, `--guidance`, `--json`, `--scope-bundle`, `--selection` |
| <a id="options-for-catalog-update"></a>`catalog update` | `--bundle-id`, `--catalog`, `--catalog-scope`, `--json`, `--scope-bundle` |
| <a id="options-for-add"></a>`add`, <a id="options-for-artifact-put"></a>`artifact put`, <a id="options-for-bundle-validate"></a>`bundle validate`, <a id="options-for-computation-check"></a>`computation check`, <a id="options-for-diff"></a>`diff`, <a id="options-for-docs"></a>`docs`, <a id="options-for-edit"></a>`edit`, <a id="options-for-format"></a>`format`, <a id="options-for-ontology-add"></a>`ontology add`, <a id="options-for-ontology-apply"></a>`ontology apply`, <a id="options-for-ontology-field-type-add"></a>`ontology field-type add`, <a id="options-for-ontology-field-type-remove"></a>`ontology field-type remove`, <a id="options-for-ontology-field-type-update"></a>`ontology field-type update`, <a id="options-for-ontology-remove"></a>`ontology remove`, <a id="options-for-ontology-update"></a>`ontology update`, <a id="options-for-scan"></a>`scan`, <a id="options-for-stats"></a>`stats`, <a id="options-for-validate"></a>`validate`, <a id="options-for-verify"></a>`verify` | `--bundle-id`, `--catalog`, `--context`, `--guidance`, `--json`, `--selection` |
| <a id="options-for-init"></a>`init` | `--bundle-id`, `--catalog`, `--guidance`, `--json` |
| <a id="options-for-changeset-recover"></a>`changeset recover` | `--bundle-id`, `--catalog`, `--guidance`, `--json`, `--selection` |
| <a id="options-for-bundle-select"></a>`bundle select`, <a id="options-for-catalog-sync"></a>`catalog sync` | `--bundle-id`, `--catalog`, `--json` |
| <a id="options-for-catalog"></a>`catalog`, <a id="options-for-transfer-apply"></a>`transfer apply`, <a id="options-for-transfer-plan"></a>`transfer plan`, <a id="options-for-transfer-recover"></a>`transfer recover`, <a id="options-for-transfer-status"></a>`transfer status`, <a id="options-for-transfer-validate"></a>`transfer validate` | `--catalog`, `--json` |
| <a id="options-for-learn-disable"></a>`learn disable`, <a id="options-for-learn-draft"></a>`learn draft`, <a id="options-for-learn-enable"></a>`learn enable`, <a id="options-for-learn-export"></a>`learn export`, <a id="options-for-learn-purge"></a>`learn purge`, <a id="options-for-learn-report"></a>`learn report`, <a id="options-for-learn-status"></a>`learn status`, <a id="options-for-render"></a>`render`, <a id="options-for-schema"></a>`schema`, <a id="options-for-source-scan"></a>`source-scan`, <a id="options-for-version"></a>`version` | `--json` |

## Extension record contracts

Find the record kind in the command’s JSON output, then look up its fields below. Run `okf schema` to read the complete machine-readable dictionary.

### affected-heading-gap

```json
{
  "code": "string",
  "details": "additional fields identify the affected scope, change, or query",
  "evidence": "string"
}
```

### affected-heading-reference

```json
{
  "basis": "string",
  "changed": "string",
  "evidence": "string",
  "field_path": "string",
  "occurrence": "integer",
  "reference": "string",
  "reference_rule": "string|null",
  "relationship_rule": "string|null",
  "selector": "{fragment:string|null,section:any}",
  "source": "qualified_identity",
  "status": "string",
  "target": "qualified_identity"
}
```

### affected-saved-query

```json
{
  "basis": "string",
  "bundle": "string",
  "changed": "string",
  "definition_sha256": "string",
  "diagnostics": "array<object>",
  "inclusion": "object",
  "query": "string",
  "query_outcome": "object",
  "resolved_section": "object|null",
  "result_sha256": "string",
  "selection": "string",
  "source_dependencies": "array<object>|null",
  "start": "qualified_identity|null",
  "target": "qualified_identity"
}
```

### baseline

```json
{
  "base_digest": "opaque string",
  "bundle": "path",
  "schema_version": 1,
  "scope": "{requested:array<string>,examined:array<string>,unavailable:array<string>} (optional; explicit scoped baseline, includes primary)"
}
```

### body

```json
{
  "body": "string",
  "id": "string"
}
```

### bundle-affected

```json
{
  "bundle": "string",
  "id": "string",
  "version": "string"
}
```

### bundle-backlink

```json
{
  "bundle": "string",
  "id": "string",
  "version": "string"
}
```

### bundle-context

```json
{
  "context_digest": "string",
  "context_digest_version": 2,
  "effective_settings": "object",
  "manifest": "object|null",
  "selection": "object",
  "setting_origins": "object",
  "settings_projection": "{detail:full|compact,omitted:array<string>}",
  "state_digest": "string"
}
```

### bundle-edge

```json
{
  "evidence": "string",
  "fingerprint_status": "string|null",
  "location": "string",
  "relationship": "{source:string,rule:string,field_path:string,raw_reference:string,target:string,authored_kind:string|null,inverse:string|null,attributes:object,status:string}|null",
  "resource": "string",
  "resource_bundle": "string (non-concept resources only)",
  "resource_kind": "reserved|artifact|support (non-concept resources only)",
  "snapshot": "{requested:object,status:string,evidence:string,resolved:qualified_identity|null,candidate:qualified_identity|null}|null",
  "source": "qualified_identity",
  "status": "string",
  "target": "qualified_identity|null"
}
```

### bundle-node

```json
{
  "bundle": "string",
  "id": "string",
  "version": "string"
}
```

### bundle-registration

```json
{
  "available": "boolean",
  "configured_root": "path",
  "id": "string",
  "overridden": "boolean",
  "root": "path"
}
```

### bundle-resource

```json
{
  "content": "string|null",
  "path": "path",
  "sha256": "string|null",
  "truncated": "boolean"
}
```

### bundle-selection

```json
{
  "access": "read-only|read-write",
  "id": "string|null (null for standalone selection)",
  "root": "canonical existing directory path",
  "source": "standalone|directory|git-override|git-snapshot",
  "token": "opaque versioned string"
}
```

### catalog-update-plan

```json
{
  "impact": "object",
  "impact_complete": "boolean",
  "plan_digest": "string",
  "plan_kind": "initial|update|registration-change"
}
```

### changeset-dangling-override

```json
{
  "occurrence": "string"
}
```

### changeset-file

```json
{
  "after_bytes": "integer|null",
  "before_bytes": "integer|null",
  "diff": "string|null",
  "operation": "create|replace|remove",
  "path": "path"
}
```

### changeset-recovery

```json
{
  "paths": "array<path>"
}
```

### changeset-summary

```json
{
  "allowed_dangling": "integer",
  "applied": "boolean",
  "base_digest": "string",
  "files": "integer",
  "publication": "journaled-per-file",
  "scope": "{requested:array<string>,examined:array<string>,unavailable:array<string>} (optional; explicit scoped baseline, includes primary)"
}
```

### concept

```json
{
  "discriminator": "no kind field is added; unprojected concept metadata",
  "frontmatter_conflicts": "optional object preserving authored values whose names collide with computed fields, including authored id",
  "id": "computed suffix-free bundle-relative concept path",
  "identity_projection": "--project '$id' selects computed identity; --project id selects authored frontmatter id",
  "trust_tier": "unverified|machine-confirmed|human-reviewed",
  "verification_current": "boolean|null; latest valid verification compared with generated.at (legacy timestamp fallback); null when either timestamp is unavailable"
}
```

### concept-identity

```json
{
  "bundle": "string",
  "id": "string",
  "schema_version": 1,
  "version": "string"
}
```

### context-check

```json
{
  "context_digest": "string",
  "operations": "array<string>",
  "root": "path",
  "state_digest": "string",
  "valid": "boolean"
}
```

### context-scope

```json
{
  "complete": "boolean",
  "examined": "array<object>",
  "requested": "array<string>",
  "unavailable": "array<string>"
}
```

### context-stats

```json
{
  "budget_exceeded": "boolean; advisory only",
  "delivered_instruction_bytes": "integer",
  "mandatory_budget": "integer|null",
  "mandatory_instruction_bytes": "integer",
  "root": "path",
  "sections": "array<{id,kind,delivered_bytes,mandatory}>"
}
```

### context-token

```json
{
  "bundle": "string|null",
  "root": "path",
  "token": "string; opaque stateless receipt, not a credential"
}
```

### diagnostic-summary

```json
{
  "displayed": "integer",
  "examined": "integer",
  "omitted": "integer",
  "provenance_only": "integer",
  "schema_version": 1
}
```

### doctor-normalization

```json
{
  "applied": "boolean",
  "diff": "string",
  "links": "array<{from:string,to:string}>",
  "path": "path"
}
```

### drift

```json
{
  "concept": "string",
  "expired": "timestamp|null",
  "schema_version": 2,
  "sources": "array<{resource:string,kind:string,state:drifted|unrecorded|missing|unavailable|unsupported,code:string,message:string}>"
}
```

### effective-settings

```json
{
  "bundle": "string",
  "settings": "interpretation-settings"
}
```

### expansion-summary

```json
{
  "bounds": "{edges_per_hit:integer,targets:integer,bytes:integer}",
  "emitted_bytes": "integer",
  "emitted_edges": "integer",
  "emitted_targets": "integer",
  "reasons": "array<string>",
  "schema_version": 1,
  "total_edges": "integer|null",
  "truncated": "boolean"
}
```

### facet

```json
{
  "basis": "all-matches|observed-matches",
  "complete": "boolean",
  "diagnostics": "array<object>",
  "field": "string",
  "omitted_values": "integer",
  "schema_version": 1,
  "truncated": "boolean",
  "values": "array<{value:scalar,count:integer}>"
}
```

### facet-excluded

```json
{
  "complete": "boolean",
  "distinct_values": "integer",
  "field": "string",
  "reason": "string",
  "schema_version": 1,
  "threshold": "integer"
}
```

### feedback

```json
{
  "action": "learn subcommand",
  "data": {
    "draft": "{file:path,text:string}",
    "enable|disable|purge": "{enabled:boolean}",
    "export": "{destination:path,text:string,confirmation:string} or {exported:path}",
    "report": "{enabled:boolean,patterns:array<{version,command,pattern,affected,invocations}>}",
    "status": "{directory:path,enabled:boolean,drafts:integer,bytes:integer}"
  }
}
```

### format-file

```json
{
  "applied": "boolean",
  "diff": "string|null",
  "path": "path",
  "schema_version": 1
}
```

### format-summary

```json
{
  "applied": "boolean",
  "files": "integer",
  "schema_version": 1
}
```

### guidance

```json
{
  "content": "full|summary|shared",
  "context_digest": "string",
  "expand_argv": "array<string> (summary in explicit context)",
  "id": "string",
  "instruction_role": "task-guidance|inspected",
  "instructions": "string (full only)",
  "instructions_ref": "{kind,id} of an earlier full record in this bundle (shared only)",
  "omission_reason": "string (summary)",
  "origin": "object",
  "selection_reason": "string (explicit context)",
  "tier": "mandatory|reference (rules)"
}
```

### guidance-scope

```json
{
  "complete": "boolean",
  "requested": "array<string>",
  "unavailable": "array<string>"
}
```

### heading-reference-examination

```json
{
  "bundle": "string",
  "complete": "boolean",
  "examined": "integer",
  "invalid": "integer",
  "missing_target": "integer",
  "resolved": "integer",
  "unchecked": "integer"
}
```

### heading-reference-unchecked

```json
{
  "bundle": "string",
  "concept": "string",
  "field_path": "string",
  "message": "string",
  "occurrence": "integer",
  "reference": "string",
  "rule": "heading-reference",
  "selector": "{fragment:string|null,section:any}",
  "status": "string",
  "target": "qualified_identity|null"
}
```

### interpretation-settings

```json
{
  "bundle": "string|null",
  "ontology_digest": "string|null",
  "ontology_path": "path|null",
  "settings": "object"
}
```

### line-range

```json
{
  "end": "integer",
  "id": "string",
  "lines": "array<{line:integer,text:string}>",
  "start": "integer",
  "trust_tier": "string"
}
```

### lint-baseline

```json
{
  "bundles": "map<bundle,version> (file capture)",
  "entries": "integer (file capture)",
  "path": "path (file capture)",
  "revision": "commit (Git comparison)"
}
```

### lint-comparison

```json
{
  "classification": "introduced|existing|worsened|improved|resolved",
  "count": "positive integer",
  "identity": "{bundle,rule,concept,code,field_path,subject}",
  "message": "string",
  "previous_severity": "info|warn|error|null",
  "severity": "info|warn|error"
}
```

### lint-comparison-summary

```json
{
  "after_bundles": "map<bundle,version>",
  "before_bundles": "map<bundle,version>",
  "counts": "map<classification,count>"
}
```

### migration-applied

```json
{
  "report": "object"
}
```

### migration-plan

```json
{
  "plan": "object",
  "saved": "path|null"
}
```

### ontology_field_type

```json
{
  "definition": "object",
  "effective": "object",
  "name": "string"
}
```

### operation-complete

```json
{
  "commit_reached": "boolean|null (when recovery-required)",
  "completeness": "{examination,matching,delivery,expansion,content: complete|partial|not-applicable; consistency: working-tree|immutable-revision|guarded-baseline}",
  "exit_code": "integer",
  "outcome": "ok|partial|failed",
  "publication": "not-applicable|not-published|committed|recovery-required",
  "reasons": "array<diagnostic-code>",
  "retryable": "true (optional; terminating lock-busy, exit 3)",
  "schema_version": 1
}
```

### operation-start

```json
{
  "command": "string",
  "schema_version": 1,
  "stream_version": "1|2"
}
```

### outline

```json
{
  "headings": "array<{line:integer,level:integer,text:string}>",
  "id": "string",
  "trust_tier": "string"
}
```

### projection

```json
{
  "bundle": "string|null",
  "fields": "array<{field:string,present:boolean,value?:any,occurrences?:array<{path:string,value:any}>,empty_lists?:integer}>",
  "id": "string",
  "schema_version": 1,
  "version": "string"
}
```

### qualified_identity

```json
{
  "bundle": "string",
  "id": "string",
  "version": "string"
}
```

### query-filters

```json
{
  "filters": "object (relationship filters)",
  "origin": "string",
  "preset": "string|null",
  "query": "object (primary query preset)"
}
```

### query-render

```json
{
  "content": "string",
  "delivery": "complete|partial",
  "format": "agent|md",
  "full_text_delivered": "boolean",
  "media_type": "string",
  "profile": "full",
  "representation": "full",
  "schema_version": 1,
  "source_outcome": "original result outcome",
  "source_result_sha256": "SHA-256 digest string"
}
```

### query-result

```json
{
  "result": "authoritative okf-query-result artifact v1; query contract 2",
  "schema_version": 1
}
```

### query-summary

```json
{
  "examined_documents": "integer",
  "filters": "array<string>",
  "has_more": "boolean",
  "interpretation": "array<interpretation-settings>",
  "limit": "integer|null",
  "next_offset": "integer|null",
  "observed_matches": "integer",
  "offset": "integer",
  "partial": "boolean",
  "returned": "integer",
  "scan_complete": "boolean",
  "scan_limit": "integer|null",
  "schema_version": 1,
  "scope": "array<{bundle:string,root:path,version:string,mutable:boolean}>",
  "total_matches": "integer|null"
}
```

### related-concept

```json
{
  "bundle": "string|null",
  "fields": "projection.fields",
  "id": "string",
  "identity": "string",
  "schema_version": 1,
  "version": "string"
}
```

### relationship

```json
{
  "bundle": "string",
  "edge": "object",
  "primary": "string",
  "schema_version": 1,
  "target_identity": "string|null",
  "target_payload_status": "string (optional)",
  "version": "string"
}
```

### relationship-query-summary

```json
{
  "delivery_complete": "boolean (scoped)",
  "eligible_documents": "integer|null",
  "evidence": "object (local)",
  "examined_documents": "integer|null (scoped)",
  "examined_occurrences": "integer (scoped)",
  "matched_occurrences": "integer (scoped)",
  "scan_complete": "boolean (scoped)",
  "total_matches": "integer|null",
  "unresolved_candidates": "integer (scoped)"
}
```

### saved-query-summary

```json
{
  "delivery_complete": "boolean",
  "examination": "object",
  "matching_complete": "boolean",
  "name": "string",
  "observed_matches": "integer",
  "section_errors": "integer",
  "stages": "array",
  "strategy": "outgoing|scope",
  "unresolved": "integer"
}
```

### scope

```json
{
  "examined": "array<{id:string,root:path,version:string,interpretation:interpretation-settings}>",
  "requested": "array<string>",
  "snapshot_examined": "array<qualified_identity> (optional)",
  "unavailable": "array<string>"
}
```

### section

```json
{
  "end": "integer",
  "id": "string",
  "path": "array<string>",
  "start": "integer",
  "text": "string"
}
```

### snapshot-context

```json
{
  "evidence": "array<object>"
}
```

### transfer-apply

```json
{
  "outcome": "string",
  "schema_version": 1,
  "spec": "path"
}
```

### transfer-plan

```json
{
  "base_digest": "string",
  "blocked": "boolean",
  "candidates": "path|null",
  "candidates_digest": "string|null",
  "destination": "path",
  "digest": "string",
  "items": "array<{action:create|update|unchanged|conflict|review|synthesize,source:string,source_digest:string,destination:string,instructions:path|null,before_digest:string|null,after_digest:string|null,diff:string|null}>",
  "ledger_digest": "string|null",
  "name": "string",
  "schema_version": 1,
  "spec": "path",
  "spec_digest": "string"
}
```

### transfer-recover

```json
{
  "outcome": "string",
  "schema_version": 1,
  "spec": "path"
}
```

### transfer-status

```json
{
  "base_digest": "string",
  "blocked": "boolean",
  "candidates": "path|null",
  "candidates_digest": "string|null",
  "destination": "path",
  "digest": "string",
  "items": "array<{action:create|update|unchanged|conflict|review|synthesize,source:string,source_digest:string,destination:string,instructions:path|null,before_digest:string|null,after_digest:string|null,diff:string|null}>",
  "ledger_digest": "string|null",
  "name": "string",
  "schema_version": 1,
  "spec": "path",
  "spec_digest": "string"
}
```

### transfer-validate

```json
{
  "outcome": "string",
  "schema_version": 1,
  "spec": "path"
}
```

### validation-profile

```json
{
  "conformant": "boolean",
  "profile": "bundle"
}
```

### warning

```json
{
  "limit": "integer|null",
  "message": "string",
  "omitted": "integer|null",
  "reason": "string",
  "schema_version": 1
}
```

### workflow

```json
{
  "content": "full|summary|shared",
  "id": "string",
  "inputs_complete": "boolean (selected only)",
  "instructions": "string (full only)",
  "instructions_ref": "{kind,id} of an earlier full record in this bundle (shared only)",
  "selected": "boolean",
  "uses_queries": "array<string> (full or shared workflow)"
}
```
