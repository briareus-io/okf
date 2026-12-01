# Changeset input

A changeset uses `version: 1` and an ordered `operations` list. Pass the YAML or JSON document inline, as `@file`, or as `-` for standard input.

| Operation | What to supply |
| --- | --- |
| `create` | Destination `path` and either complete Markdown `content` or `frontmatter` plus optional `body`. |
| `replace` | Existing `path` and complete Markdown `content`. |
| `edit` | Existing `concept` and a frontmatter `patch`, replacement `body`, or both. |
| `move` | Concept IDs in `from` and `to`. |
| `retarget` | Old and new target IDs in `from` and `to`. Use `within` to limit referrers. |
| `remove` | Bundle-relative file `path`. |
| `put-artifact` | Bundle-relative `path` and text `content`. Supply `replace: true` to overwrite. |
