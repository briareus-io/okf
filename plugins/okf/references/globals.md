# Global CLI arguments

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

[Bundle selection, scope, and completion](bundle-context.md)
