//! Broken-link rule: a concept links (via frontmatter refs or body markdown) at an internal
//! target that is not a loaded concept. Broken links are spec-legal, so this is advisory only.
use crate::check::lint::{Finding, RuleContext};
use crate::model::link::{LinkKind, classify, raw_links, resolve_link};
use crate::query::artifact::{ArtifactKind, ArtifactResolver};

/// Rule identifier.
pub const RULE: &str = "broken-link";

/// One finding per outbound edge whose target does not exist in the bundle.
pub fn run(ctx: &RuleContext<'_>) -> Vec<Finding> {
    let Some(severity) = ctx.config.broken_link else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let resolver = ArtifactResolver::new(&ctx.bundle.root);
    for concept in &ctx.bundle.concepts {
        // Model paths name bundle files independently of the concept graph.
        let mut check_model = |field: &str, index: Option<usize>, path: &str| {
            let resolved = resolver.resolve(None, path);
            if resolved.exists && resolved.kind == ArtifactKind::Artifact {
                return;
            }
            let location = match index {
                Some(i) => format!("{field}[{i}]"),
                None => field.to_owned(),
            };
            out.push(Finding {
                comparison_detail: Some(format!("{field}:{path}")),
                code: Some("invalid-model-path".into()),
                message: format!(
                    "{location} expects an existing bundle artifact, found {path:?} ({})",
                    resolved.kind.as_str()
                ),
                field_path: Some(location),
                rule: RULE.into(),
                severity,
                concept: Some(concept.id.0.clone()),
            });
        };
        if let Some(path) = concept.frontmatter.get_str("model_path") {
            check_model("model_path", None, path);
        }
        if let Some(yaml_serde::Value::Sequence(models)) =
            concept.frontmatter.get("executable_models")
        {
            for (i, model) in models.iter().enumerate() {
                if let Some(path) = model.as_str() {
                    check_model("executable_models", Some(i), path);
                }
            }
        }
        let raw = raw_links(concept, ctx.ontology);
        for target in ctx.graph.outbound(&concept.id.0) {
            if ctx.graph.exists(&target.0) {
                continue;
            }
            let explicit_nested = ctx
                .ontology
                .and_then(|o| concept.concept_type().and_then(|t| o.concepts.get(t)))
                .is_some_and(|ct| {
                    ct.references
                        .iter()
                        .filter_map(|(_, r)| r.selector.as_ref())
                        .any(|raw| {
                            let root =
                                yaml_serde::to_value(&concept.frontmatter.map).unwrap_or_default();
                            crate::query::selector::Selector::parse(raw)
                                .ok()
                                .is_some_and(|s| {
                                    s.select(&root)
                                        .leaves
                                        .iter()
                                        .filter_map(|o| o.value.as_str())
                                        .any(|raw| {
                                            crate::model::link::resolve_link(&concept.id, raw)
                                                == *target
                                        })
                                })
                        })
                });
            // Graph IDs discard .md and include non-concept body links. Resolve the
            // original spelling so real indexes/artifacts do not become false findings.
            // Every occurrence must resolve: a valid alias cannot hide a missing or
            // escaping path which normalized to the same graph ID.
            let mut occurrences = raw
                .iter()
                .filter(|raw| {
                    classify(raw) != LinkKind::External && resolve_link(&concept.id, raw) == *target
                })
                .peekable();
            let existing_artifact = occurrences.peek().is_some()
                && occurrences.all(|raw| {
                    let resolved = resolver.resolve(Some(&concept.id.0), raw);
                    resolved.exists
                        && matches!(
                            resolved.kind,
                            ArtifactKind::Reserved | ArtifactKind::Artifact
                        )
                });
            if !explicit_nested && !existing_artifact {
                out.push(Finding {
                    comparison_detail: Some(target.0.clone()),
                    code: None,
                    field_path: None,
                    rule: RULE.to_string(),
                    severity,
                    concept: Some(concept.id.0.clone()),
                    message: format!("links to missing concept {}", target.0),
                });
            }
        }
    }
    out
}
