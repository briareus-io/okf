//! scan, validate, lint, stale, affected, diff, stats.
use std::io::{BufRead, IsTerminal};

use crate::cli::{
    AffectedArgs, ChangedBase, DiffArgs, DoctorArgs, FailOnArgs, LintArgs, SourceScanArgs,
    StaleArgs,
};
use crate::output;
use okf_core::bundle::loader::{load_bundle, load_bundle_metadata};
use okf_core::bundle::resolve::resolve_bundle;
use okf_core::bundle::walk::{walk_files, walk_markdown};
use okf_core::check::doctor::doctor_in_context;
use okf_core::check::lint::{FailOn, LintConfig, lint_bundle, meets_threshold};
use okf_core::error::{OkfError, Result};
use okf_core::graph::affected::{AffectedOptions, affected_with_sources};
use okf_core::graph::build::build_graph;
use okf_core::ports::git::Git;
use okf_core::ports::git::RealGit;
use okf_core::query::diff::diff;
use okf_core::query::stats::stats;
use serde_json::json;
use std::path::Path;
use std::str::FromStr;

/// `okf scan [bundle]` — report the candidate concept files the loader would analyze.
pub fn run_scan(args: &FailOnArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let paths = walk_markdown(&root)?;
    if json {
        for path in &paths {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            output::print_line(&json!({
                "kind": "scan",
                "file": path.to_string_lossy(),
                "reserved": matches!(name, "index.md" | "log.md"),
            }))?;
        }
    } else {
        output::print_text_line(format_args!("{} Markdown file(s):", paths.len()))?;
        for path in &paths {
            output::print_text_line(format_args!("  {}", path.display()))?;
        }
    }
    discovery_exit(&args.fail_on, paths.is_empty())
}

pub fn run_source_scan(args: &SourceScanArgs, json_output: bool) -> Result<i32> {
    let root = Path::new(&args.directory);
    let files = walk_files(root)?;
    if json_output {
        for path in files {
            let abs = root.join(&path);
            let size = std::fs::metadata(&abs)
                .map_err(|e| OkfError::io_with(format!("{}: {e}", abs.display()), e))?
                .len();
            output::print_line(&json!({
                "kind": "source-file",
                "file": path.to_string_lossy(),
                "extension": path.extension().and_then(|s| s.to_str()),
                "size": size,
            }))?;
        }
    } else {
        for path in files {
            output::print_text_line(format_args!("{}", path.display()))?;
        }
    }
    Ok(0)
}

/// `okf validate [bundle]` — conformance (three hard rules). Exit 1 on nonconformance.
pub fn run_validate(args: &crate::cli::ValidateArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    use crate::cli::ValidationProfileArg;
    use okf_core::check::validate::ValidationProfile;
    let report = okf_core::check::validate::validate_bundle_profile(
        &root,
        match args.profile {
            ValidationProfileArg::Bundle => ValidationProfile::Bundle,
            ValidationProfileArg::Core => ValidationProfile::Core,
        },
    )?;
    if json {
        if args.profile == ValidationProfileArg::Bundle {
            output::print_line(
                &json!({"kind":"validation-profile","profile":args.profile.as_str(),"conformant":report.is_conformant()}),
            )?;
        }
        for v in &report.violations {
            output::print_line(&json!({
                "kind": "violation",
                "file": v.file,
                "rule": v.rule.as_str(),
                "message": v.message,
            }))?;
        }
    } else if report.is_conformant() {
        output::print_text_line(format_args!("conformant: no violations"))?;
    } else {
        for v in &report.violations {
            output::print_text_line(format_args!(
                "{}\t{}\t{}",
                v.file,
                v.rule.as_str(),
                v.message
            ))?;
        }
        eprintln!("{} violation(s)", report.violations.len());
    }
    Ok(if report.is_conformant() { 0 } else { 1 })
}

/// `okf lint [bundle] [--fix] [--fail-on <sev>]`.
pub fn run_lint(args: &LintArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let context = okf_core::bundle::context::current_context(Some(&root.to_string_lossy()), None)?;
    lint_in(args, json, &context, &mut |record, _| {
        output::print_line(record)
    })
}

pub(super) fn lint_in(
    args: &LintArgs,
    json: bool,
    context: &okf_core::bundle::context::Context,
    emit: &mut super::lint_baseline::Emit<'_>,
) -> Result<i32> {
    let root = &context.primary.root;
    okf_core::check::lint::validate_configuration(root)?;
    let fail_on = FailOn::from_str(args.fail_on.map_or("error", crate::cli::FailOnArg::as_str))?;
    let bundle = load_bundle(root)?;
    let (effective, ontology) = okf_core::bundle::settings::load_in(context, root)?;
    let config = lint_config(&effective.settings)?;
    if args.fix && config.frontmatter_order.is_some() {
        let fixed =
            okf_core::check::lint::rules::frontmatter_order::fix(&bundle, root, ontology.as_ref())?;
        if json {
            output::print_line(
                &json!({"kind": "fix", "rule": "frontmatter-order", "fixed": fixed}),
            )?;
        } else {
            eprintln!("--fix: normalized frontmatter order in {fixed} concepts");
        }
    }
    let bundle = if args.fix { load_bundle(root)? } else { bundle };
    let mut findings = okf_core::check::lint::rules::ontology_violation::declaration_findings(
        ontology.as_ref(),
        config.ontology_violation,
    )?;
    findings.extend(lint_bundle(&bundle, ontology.as_ref(), &config));
    findings.extend(okf_core::check::lint::rules::size::run(
        &bundle,
        &effective.settings.lint,
    )?);
    findings.extend(okf_core::check::lint::rules::invalid_reference::run(
        &bundle,
        ontology.as_ref(),
        context.catalog.as_ref(),
        config.invalid_reference,
    ));
    let index_severity = lint_severity(
        effective.settings.lint.index_coverage.as_deref(),
        okf_core::check::lint::Severity::Warn,
    )?;
    let index_findings = if index_severity.is_some() {
        okf_core::check::lint::rules::index_coverage::check_indexes(
            &bundle,
            &effective.settings.lint.index_exclude,
        )?
    } else {
        Vec::new()
    };
    let (heading_diagnostics, heading_failed) = if let Some(severity) =
        okf_core::check::lint::rules::heading_reference::severity(
            effective.settings.lint.heading_reference.as_deref(),
        ) {
        let graph = okf_core::graph::catalog::build_catalog_graph(context, &[], false, None)?;
        if let Some(examined) = graph.scope.examined.first() {
            super::heading_check::lint(
                &graph,
                examined,
                &bundle,
                ontology.as_ref(),
                severity,
                fail_on,
                json,
                emit,
            )?
        } else {
            (false, false)
        }
    } else {
        (false, false)
    };

    if findings.iter().any(|f| f.rule == "broken-link") {
        crate::learn::signal(crate::learn::Pattern::BrokenLink);
    }
    if json {
        for f in &findings {
            emit(
                &json!({
                    "kind": "finding",
                    "rule": f.rule,
                    "severity": f.severity.as_str(),
                    "concept": f.concept,
                    "message": f.message,
                    "code": f.code,
                    "field_path": f.field_path,
                    "bundle": effective.bundle,
                }),
                f.comparison_detail.as_deref(),
            )?;
        }
    } else {
        if findings.is_empty() && index_findings.is_empty() && !heading_diagnostics {
            output::print_text_line(format_args!("clean: no findings"))?;
        }
        for f in &findings {
            output::print_text_line(format_args!(
                "{}\t{}\t{}\t{}",
                f.severity.as_str(),
                f.rule,
                f.concept.as_deref().unwrap_or("-"),
                f.message
            ))?;
        }
    }

    for finding in &index_findings {
        let Some(index_severity) = index_severity else {
            continue;
        };
        if json {
            let mut record =
                serde_json::to_value(finding).map_err(|e| OkfError::Internal(e.to_string()))?;
            record["kind"] = json!("finding");
            record["rule"] = json!("index-coverage");
            record["severity"] = json!(index_severity.as_str());
            record["bundle"] = json!(effective.bundle);
            emit(&record, None)?;
        } else {
            output::print_text_line(format_args!(
                "{}\tindex-coverage\t{}\t{}",
                index_severity.as_str(),
                finding.directory,
                finding.message
            ))?;
        }
    }

    Ok(
        if heading_failed
            || meets_threshold(&findings, fail_on)
            || (!index_findings.is_empty()
                && index_severity
                    .is_some_and(|severity| fail_on.min_severity().is_some_and(|s| severity >= s)))
        {
            1
        } else {
            0
        },
    )
}

/// `okf stale [bundle] [--fail-on <sev>]` — informational unless `--fail-on` is set.
pub fn run_stale(args: &StaleArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let bundle = load_bundle_metadata(&root)?;
    let context = okf_core::bundle::context::current_context(Some(&root.to_string_lossy()), None)?;
    let report = okf_core::check::stale::check_stale_in_context(
        &bundle,
        &context,
        &super::catalog::examination_scope(),
    );
    let provenance_only = bundle
        .concepts
        .iter()
        .flat_map(|concept| {
            concept
                .frontmatter
                .get("sources")
                .and_then(|value| value.as_sequence())
                .into_iter()
                .flatten()
        })
        .filter(|entry| entry.as_mapping().is_some_and(|mapping| {
            matches!(mapping.get(yaml_serde::Value::String("resource".into())), Some(yaml_serde::Value::String(resource)) if !resource.trim().is_empty())
                && !mapping.contains_key(yaml_serde::Value::String("kind".into()))
        }))
        .count();

    let examined = report
        .concepts
        .iter()
        .map(|c| c.sources.len() + usize::from(c.expired.is_some()))
        .sum::<usize>();
    let matches_state = |state: &str, states: &[crate::cli::SourceState]| {
        states.is_empty() || states.iter().any(|s| s.as_str() == state)
    };
    let displayed = report
        .concepts
        .iter()
        .map(|c| {
            c.sources
                .iter()
                .filter(|s| matches_state(s.drift.as_str(), &args.only))
                .count()
                + usize::from(c.expired.is_some() && matches_state("expired", &args.only))
        })
        .sum::<usize>();
    if json {
        for cd in &report.concepts {
            let sources: Vec<_> = cd
                .sources
                .iter()
                .filter(|s| matches_state(s.drift.as_str(), &args.only))
                .map(|s| json!({"resource": s.resource, "kind": s.kind, "state": s.drift.as_str(), "drift": s.drift.as_str(), "code": format!("source-{}", s.drift.as_str()), "message": s.message}))
                .collect();
            let expired = if matches_state("expired", &args.only) {
                cd.expired.clone()
            } else {
                None
            };
            if sources.is_empty() && expired.is_none() {
                continue;
            }
            output::print_line(&json!({
                "kind": "drift",
                "schema_version": 2,
                "concept": cd.concept,
                "expired": expired,
                "sources": sources,
            }))?;
        }
    } else if displayed == 0 {
        output::print_text_line(format_args!(
            "{}",
            if report.is_empty() {
                "in sync: nothing drifted"
            } else {
                "no displayed findings (filtered)"
            }
        ))?;
    } else {
        for cd in &report.concepts {
            if let Some(exp) = cd
                .expired
                .as_ref()
                .filter(|_| matches_state("expired", &args.only))
            {
                output::print_text_line(format_args!(
                    "{}\texpired\tstale_after {exp}",
                    cd.concept
                ))?;
            }
            for s in &cd.sources {
                if !matches_state(s.drift.as_str(), &args.only) {
                    continue;
                }
                output::print_text_line(format_args!(
                    "{}\t{}\t{}\t{}",
                    cd.concept,
                    s.drift.as_str(),
                    s.resource,
                    s.message
                ))?;
            }
        }
    }
    if args.summary {
        if json {
            output::print_line(
                &json!({"kind":"diagnostic-summary","schema_version":1,"examined":examined,"displayed":displayed,"omitted":examined-displayed,"provenance_only":provenance_only}),
            )?;
        } else {
            output::print_text_line(format_args!(
                "examined={examined} displayed={displayed} omitted={} provenance_only={provenance_only}",
                examined - displayed
            ))?;
        }
    }
    if !args.fail_on_state.is_empty() {
        Ok(i32::from(report.concepts.iter().any(|c| {
            (c.expired.is_some() && matches_state("expired", &args.fail_on_state))
                || c.sources
                    .iter()
                    .any(|s| matches_state(s.drift.as_str(), &args.fail_on_state))
        })))
    } else {
        discovery_exit(&args.fail_on, report.is_empty())
    }
}

/// `okf affected [bundle] --changed <..> [--transitive] [--depth N]` (also reads stdin).
pub fn run_affected(args: &AffectedArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let bundle = load_bundle(&root)?;
    let (_, ontology) = okf_core::bundle::settings::load_for(&root)?;

    let changed = changed_inputs(args, &root)?;

    let graph = build_graph(&bundle, ontology.as_ref());
    let opts = AffectedOptions {
        transitive: args.transitive,
        depth: args.depth,
    };
    let ids = affected_with_sources(&bundle, &graph, &changed, &opts);

    if json {
        for id in &ids {
            output::print_line(&json!({"kind": "affected", "concept": id.0}))?;
        }
    } else if ids.is_empty() && !args.heading_consumers {
        output::print_text_line(format_args!("no affected concepts"))?;
    } else {
        for id in &ids {
            output::print_text_line(format_args!("{}", id.0))?;
        }
    }
    let heading_consumers = if args.heading_consumers {
        let context =
            okf_core::bundle::context::current_context(Some(&root.to_string_lossy()), None)?;
        let graph = okf_core::graph::catalog::build_catalog_graph(&context, &[], false, None)?;
        super::catalog::print_scope(&graph.scope, json)?;
        super::heading_impact::report(
            args,
            &context,
            &graph,
            &changed,
            None,
            okf_core::bundle::snapshot_context::is_inspection_active(),
            json,
        )?
    } else {
        false
    };
    discovery_exit(&args.fail_on, ids.is_empty() && !heading_consumers)
}

/// Resolve the one declared input namespace before either standalone or catalog analysis.
pub fn changed_inputs(args: &AffectedArgs, bundle_root: &Path) -> Result<Vec<String>> {
    let explicit_stdin = args.changed.iter().filter(|s| s.as_str() == "-").count();
    if explicit_stdin > 1 {
        return Err(OkfError::Usage("--changed - may occur only once".into()));
    }
    let mut raw: Vec<String> = args
        .changed
        .iter()
        .filter(|s| s.as_str() != "-")
        .cloned()
        .collect();
    if explicit_stdin == 1 || (args.changed.is_empty() && !std::io::stdin().is_terminal()) {
        for line in std::io::stdin().lock().lines() {
            let line = line.map_err(OkfError::from)?;
            let value = line.trim();
            if !value.is_empty() {
                raw.push(value.to_string());
            }
        }
    }
    if raw.is_empty() {
        return Err(OkfError::Usage(
            "affected requires --changed targets or explicit stdin".into(),
        ));
    }
    if args.changed_base == ChangedBase::Bundle {
        return Ok(raw);
    }
    let base = match args.changed_base {
        ChangedBase::Repo => RealGit.worktree_root(bundle_root).map_err(|e| {
            OkfError::Usage(format!(
                "repository root unavailable for --changed-base repo: {e}"
            ))
        })?,
        ChangedBase::Filesystem => std::env::current_dir()?,
        ChangedBase::Bundle => unreachable!(),
    };
    let bundle_root = okf_core::bundle::catalog::absolute(bundle_root)?;
    let base = okf_core::bundle::catalog::absolute(&base)?;
    raw.into_iter()
        .map(|input| {
            if input.contains(":/") {
                return Err(OkfError::Usage(format!(
                    "qualified changed target requires --changed-base bundle: {input}"
                )));
            }
            let (path, suffix) = split_changed_suffix(&input);
            if path.is_empty() {
                return Err(OkfError::Usage(format!("empty changed path: {input}")));
            }
            let absolute = okf_core::bundle::catalog::normalize(&base.join(path));
            let relative = lexical_relative(&bundle_root, &absolute);
            Ok(format!("{}{}", relative.display(), suffix))
        })
        .collect()
}

fn split_changed_suffix(value: &str) -> (&str, &str) {
    match value.find(['#', '?']) {
        Some(i) => (&value[..i], &value[i..]),
        None => (value, ""),
    }
}

fn lexical_relative(base: &Path, target: &Path) -> std::path::PathBuf {
    let base: Vec<_> = base.components().collect();
    let target: Vec<_> = target.components().collect();
    let shared = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut result = std::path::PathBuf::new();
    for _ in shared..base.len() {
        result.push("..");
    }
    for component in &target[shared..] {
        result.push(component.as_os_str());
    }
    result
}

/// `okf diff <git-ref> [bundle] [--fail-on <sev>]`.
pub fn run_diff(args: &DiffArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let bundle = load_bundle(&root)?;
    let git = RealGit;
    let d = diff(&bundle, &git, &args.git_ref)?;

    if json {
        for (change, ids) in [
            ("added", &d.added),
            ("removed", &d.removed),
            ("modified", &d.modified),
        ] {
            for id in ids {
                output::print_line(&json!({"kind": "diff", "change": change, "concept": id.0}))?;
            }
        }
    } else if d.is_empty() {
        output::print_text_line(format_args!("no changes vs {}", args.git_ref))?;
    } else {
        for id in &d.added {
            output::print_text_line(format_args!("added\t{}", id.0))?;
        }
        for id in &d.removed {
            output::print_text_line(format_args!("removed\t{}", id.0))?;
        }
        for id in &d.modified {
            output::print_text_line(format_args!("modified\t{}", id.0))?;
        }
    }
    discovery_exit(&args.fail_on, d.is_empty())
}

/// `okf stats [bundle] [--fail-on <sev>]`.
pub fn run_stats(args: &FailOnArgs, json: bool) -> Result<i32> {
    let root = resolve_bundle(args.bundle.as_deref())?;
    let bundle = load_bundle(&root)?;
    let (_, ontology) = okf_core::bundle::settings::load_for(&root)?;
    let s = stats(&bundle, ontology.as_ref());

    if json {
        output::print_line(&json!({
            "kind": "stats",
            "total": s.total,
            "by_type": serde_json::to_value(&s.by_type).unwrap_or(serde_json::Value::Null),
            "trust": {
                "unverified": s.trust.unverified,
                "machine_confirmed": s.trust.machine_confirmed,
                "human_reviewed": s.trust.human_reviewed,
            },
            "stale": s.stale,
            "orphans": s.orphans,
        }))?;
    } else {
        output::print_text_line(format_args!("total: {}", s.total))?;
        output::print_text_line(format_args!("by type:"))?;
        for (ty, n) in &s.by_type {
            output::print_text_line(format_args!("  {ty}: {n}"))?;
        }
        output::print_text_line(format_args!("trust:"))?;
        output::print_text_line(format_args!("  unverified: {}", s.trust.unverified))?;
        output::print_text_line(format_args!(
            "  machine-confirmed: {}",
            s.trust.machine_confirmed
        ))?;
        output::print_text_line(format_args!("  human-reviewed: {}", s.trust.human_reviewed))?;
        output::print_text_line(format_args!("orphans: {}", s.orphans))?;
        if let Some(stale) = s.stale {
            output::print_text_line(format_args!("stale: {stale}"))?;
        }
    }
    // Stats is purely informational; only `--fail-on` (non-never) with a non-empty bundle fails.
    discovery_exit(&args.fail_on, s.total == 0)
}

/// Exit code for the informational discovery commands: `0` unless `--fail-on` is set to
/// something other than `never` and there is at least one result.
fn discovery_exit(fail_on: &Option<crate::cli::FailOnArg>, empty: bool) -> Result<i32> {
    match fail_on {
        None => Ok(0),
        Some(s) => {
            let fo = FailOn::from_str(s.as_str())?;
            Ok(if !matches!(fo, FailOn::Never) && !empty {
                1
            } else {
                0
            })
        }
    }
}

/// Compatibility-first preflight and conservative repair for existing bundles.
pub fn run_doctor(args: &DoctorArgs, json_output: bool) -> Result<i32> {
    if let Some(config) = &args.migrate_config {
        let plan = okf_core::bundle::migration::plan_with_options(
            Path::new(config),
            okf_core::bundle::migration::MigrationOptions {
                default_bundle_id: args.default_bundle_id.clone(),
            },
        )?;
        if let Some(path) = &args.migration_plan {
            okf_core::bundle::migration::save(&plan, Path::new(path))?;
        }
        if json_output {
            output::print_line(
                &json!({"kind":"migration-plan","plan":plan,"saved":args.migration_plan}),
            )?;
        } else {
            output::print_text_line(format_args!(
                "{}",
                yaml_serde::to_string(&plan).map_err(|e| OkfError::Internal(e.to_string()))?
            ))?;
        }
        return Ok(if plan.unresolved.is_empty() { 0 } else { 1 });
    }
    if let Some(path) = &args.migration_apply {
        let plan = okf_core::bundle::migration::load(Path::new(path))?;
        let report = okf_core::bundle::migration::apply(&plan)?;
        output::mark_committed();
        if json_output {
            output::print_line(&json!({"kind":"migration-applied","report":report}))?;
        } else {
            output::print_text_line(format_args!(
                "{}",
                yaml_serde::to_string(&report).map_err(|e| OkfError::Internal(e.to_string()))?
            ))?;
        }
        return Ok(0);
    }
    let root = resolve_bundle(args.bundle.as_deref())?;
    let context = okf_core::bundle::context::current_context(Some(&root.to_string_lossy()), None)?;
    let scope = super::catalog::examination_scope();
    let mut diagnostic_roots = vec![context.primary.root.clone()];
    if let Some(catalog) = &context.catalog {
        for id in &scope {
            let entry = catalog.entry(id)?;
            if entry.available {
                diagnostic_roots.push(entry.root.clone());
            }
        }
    }
    let apply = args.fix_safe && args.yes && !args.dry_run;
    let normalize_apply = args.normalize_relative_links && args.yes && !args.dry_run;
    if args.normalize_relative_links {
        let normalization =
            okf_core::mutate::normalize_links::normalize_relative_links(&root, normalize_apply)?;
        if normalization.applied {
            output::mark_committed();
        }
        for change in &normalization.changes {
            let before = std::str::from_utf8(change.before.as_deref().unwrap_or_default())
                .map_err(|e| OkfError::Internal(e.to_string()))?;
            let after = std::str::from_utf8(change.after.as_deref().unwrap_or_default())
                .map_err(|e| OkfError::Internal(e.to_string()))?;
            let diff = crate::structured::preview_diff(&change.path, before, after);
            let links = normalization
                .links
                .iter()
                .filter(|link| link.path == change.path)
                .map(|link| json!({"from": link.from, "to": link.to}))
                .collect::<Vec<_>>();
            if json_output {
                output::print_line(&json!({"kind":"doctor-normalization", "path":change.path,
                    "diff":diff, "applied":normalization.applied, "links":links}))?;
            } else {
                output::print_text_line(format_args!("{diff}"))?;
            }
        }
        if !normalize_apply && !json_output {
            eprintln!(
                "relative-link normalization was dry-run only; pass --normalize-relative-links --yes to apply"
            );
        }
    }
    // Normalization releases its writer lock before this independent diagnostic pass.
    // Safe repair owns the primary writer lock; scoped dependencies remain readers.
    let _diagnostic_guards = if args.normalize_relative_links || args.fix_safe {
        if args.fix_safe {
            diagnostic_roots.retain(|path| path != &context.primary.root);
        }
        okf_core::mutate::transaction::reader_locks(&diagnostic_roots)?
    } else {
        Vec::new() // ordinary doctor already has whole-command reader guards
    };
    let report = doctor_in_context(&context, &scope, &args.target, args.fix_safe, apply)?;
    if json_output {
        for finding in &report.findings {
            output::print_line(&json!({
                "kind": "doctor-finding",
                "id": finding.id,
                "rule": finding.rule,
                "path": finding.path,
                "severity": finding.severity.as_str(),
                "repair": finding.repair.as_str(),
                "message": finding.message,
                "current": finding.current,
                "target": finding.target,
                "proposed_action": finding.proposed_action,
                "applied": finding.applied,
            }))?;
        }
        output::print_line(&json!({
            "kind": "doctor-summary",
            "target": report.target,
            "ready": report.ready(),
            "files_inspected": report.files_inspected,
            "concepts_inspected": report.concepts_inspected,
            "findings": report.findings.len(),
            "applied": apply || normalize_apply,
        }))?;
    } else {
        for finding in &report.findings {
            output::print_text_line(format_args!(
                "{}\t{}\t{}\t{}\t{}",
                finding.severity.as_str(),
                finding.id,
                finding.repair.as_str(),
                finding.path.as_deref().unwrap_or("-"),
                finding.message
            ))?;
        }
        output::print_text_line(format_args!(
            "doctor: {} file(s), {} concept(s), {} finding(s), ready={}",
            report.files_inspected,
            report.concepts_inspected,
            report.findings.len(),
            report.ready()
        ))?;
        if args.fix_safe && !apply {
            eprintln!("safe fixes were dry-run only; pass --fix-safe --yes to apply");
        }
    }
    Ok(if report.ready() { 0 } else { 1 })
}

pub fn lint_severity(
    value: Option<&str>,
    fallback: okf_core::check::lint::Severity,
) -> Result<Option<okf_core::check::lint::Severity>> {
    use okf_core::check::lint::Severity;
    match value {
        None => Ok(Some(fallback)),
        Some("off") => Ok(None),
        Some("info") => Ok(Some(Severity::Info)),
        Some("warn") => Ok(Some(Severity::Warn)),
        Some("error") => Ok(Some(Severity::Error)),
        Some(value) => Err(OkfError::Usage(format!("invalid lint severity {value:?}"))),
    }
}
pub fn lint_config(settings: &okf_core::bundle::settings::BundleSettings) -> Result<LintConfig> {
    let config = LintConfig {
        invalid_reference: lint_severity(
            settings.lint.invalid_reference.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        broken_link: lint_severity(
            settings.lint.broken_link.as_deref(),
            okf_core::check::lint::Severity::Error,
        )?,
        frontmatter_order: lint_severity(
            settings.lint.frontmatter_order.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        missing_title: lint_severity(
            settings.lint.missing_title.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        missing_description: lint_severity(
            settings.lint.missing_description.as_deref(),
            okf_core::check::lint::Severity::Info,
        )?,
        orphan: lint_severity(
            settings.lint.orphan.as_deref(),
            okf_core::check::lint::Severity::Info,
        )?,
        ontology_violation: lint_severity(
            settings.lint.ontology_violation.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        spec_v02: lint_severity(
            settings.lint.spec_v02.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        source_missing: lint_severity(
            settings.lint.source_missing.as_deref(),
            okf_core::check::lint::Severity::Error,
        )?,
        source_unrecorded: lint_severity(
            settings.lint.source_unrecorded.as_deref(),
            okf_core::check::lint::Severity::Warn,
        )?,
        finding_budget: settings.lint.finding_budget.unwrap_or(1000),
    };
    Ok(config)
}
