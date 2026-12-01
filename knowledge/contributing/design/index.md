# Detailed capability designs

These references record implementation decisions and invariants. For CLI workflows and examples,
start with the [task guides](../../guides/index.md). See also the
[architecture overview](../architecture/overview.md) and [design decisions](../decisions/index.md).

- [Catalog identity and cross-bundle resolution](multi-bundle-capability.md) — Path resolution, scope, and version evidence.
- [Structured metadata interpretation](structured-metadata-capability.md) — Selector evaluation, nested validation, occurrence pairing, and aggregation.
- [Bundle manifest and guidance](bundle-manifest.md) — Portable settings, agent guidance, and catalog configuration.
- [Remote bundles and locked catalog dependencies](remote-bundles.md) — Git acquisition, logical references, reviewed updates, and managed read-only access.
- [Local authoring feedback](local-feedback.md) — Consent, aggregate observation, storage locking, and export confirmation.
- [Context compiler design](context-compiler.md) — Read consistency, per-origin obligations, and retained evidence.
