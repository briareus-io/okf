# transfer-status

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
