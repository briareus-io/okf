//! One thin function per command: parse args -> call okf-core -> hand result to output.
//!
//! Handlers return the *success* exit code: `0` for ok/clean, `1` for reportable findings
//! at/above a command's threshold. Errors bubble as [`OkfError`] and are mapped to 2/3/4 by
//! [`crate::exit`]. Core never calls `process::exit`.
pub mod artifact;
pub mod bundle;
pub mod catalog;
pub mod changeset;
pub mod check;
pub(crate) mod compiler;
pub mod filters;
pub mod format;
mod heading_check;
mod heading_impact;
mod lint_baseline;
pub mod mutate;
pub mod ontology;
pub mod query;
pub mod read_guard;
pub mod render;
mod saved_query;
pub mod schema;
mod transfer;

use crate::cli::{ArtifactCmd, Cli, Command, ComputationCmd, OntologyCmd};
use okf_core::error::Result;
use okf_core::query::engine::QueryContract;

/// Dispatch a parsed CLI invocation to its command handler, returning an exit code.
pub fn run(mut cli: Cli, expected_unversioned_definition: Option<&QueryContract>) -> Result<i32> {
    if let Command::Learn(command) = &cli.command {
        if cli.bundle_id.is_some()
            || cli.catalog.is_some()
            || cli.selection.is_some()
            || !cli.scope_bundle.is_empty()
            || cli.catalog_scope
            || !cli.context.is_empty()
            || cli.guidance.is_some()
            || cli.revision.is_some()
            || cli.workspace_revision.is_some()
            || !cli.bundle_revision.is_empty()
        {
            return Err(okf_core::error::OkfError::usage(
                "learn accepts only the --json global option",
            ));
        }
        return crate::learn::run(command, cli.json);
    }
    if let Command::Render(args) = &cli.command {
        return compiler::render(&cli, args);
    }
    let _command_registry = okf_core::bundle::manifest::command_registry(bundle::command_names());
    if let Command::Read(args) = &cli.command {
        return compiler::read(&cli, args);
    }
    let command_name = crate::exit::command_name(&cli.command);
    if !cli.context.is_empty() && !crate::cli::supports_context(&command_name) {
        return Err(okf_core::error::OkfError::Usage(format!(
            "{command_name} does not accept --context"
        )));
    }
    if cli.catalog.is_some() && !crate::cli::supports_catalog(&command_name) {
        return Err(okf_core::error::OkfError::Usage(format!(
            "{command_name} does not accept --catalog"
        )));
    }
    if cli.guidance.is_some() && !crate::cli::supports_guidance(&command_name) {
        return Err(okf_core::error::OkfError::Usage(format!(
            "{command_name} does not accept --guidance"
        )));
    }
    if command_name == "changeset recover"
        && cli
            .guidance
            .is_some_and(|v| v != crate::cli::GuidanceArg::Off)
    {
        return Err(okf_core::error::OkfError::Usage(
            "changeset recover accepts only --guidance off".into(),
        ));
    }
    if cli.selection.is_some() && !crate::cli::supports_selection(&command_name) {
        return Err(okf_core::error::OkfError::Usage(format!(
            "{command_name} does not accept --selection"
        )));
    }
    if cli.selection.is_some()
        && matches!(&cli.command, Command::Doctor(a) if a.migrate_config.is_some() || a.migration_apply.is_some())
    {
        return Err(okf_core::error::OkfError::Usage(
            "--selection cannot be used with doctor configuration migration".into(),
        ));
    }
    if cli.selection.is_some()
        && (cli.revision.is_some()
            || cli.workspace_revision.is_some()
            || !cli.bundle_revision.is_empty())
    {
        return Err(okf_core::error::OkfError::Usage(
            "--selection cannot be used for historical inspection".into(),
        ));
    }
    if command_name == "bundle select"
        && (!cli.scope_bundle.is_empty()
            || cli.catalog_scope
            || cli.revision.is_some()
            || cli.workspace_revision.is_some()
            || !cli.bundle_revision.is_empty())
    {
        return Err(okf_core::error::OkfError::Usage(
            "bundle select does not accept scope or historical revision flags".into(),
        ));
    }
    // `--catalog` beats `$OKF_CATALOG`: install it for this invocation instead of mutating
    // the process environment. Core readers consult it via `context::catalog_selector`.
    let _catalog_guard = match &cli.catalog {
        Some(path) => Some(okf_core::bundle::context::install_catalog_override(
            std::env::current_dir()?.join(path),
        )),
        None => None,
    };
    if let Command::Transfer(command) = &cli.command {
        if cli.bundle_id.is_some()
            || !cli.scope_bundle.is_empty()
            || cli.catalog_scope
            || cli.revision.is_some()
            || cli.workspace_revision.is_some()
            || !cli.bundle_revision.is_empty()
        {
            return Err(okf_core::error::OkfError::usage(
                "transfer selects current bundles from its specification and accepts only --catalog and --json as global options",
            ));
        }
        return transfer::run(command, cli.json);
    }
    if let Command::Bundle(crate::cli::BundleCmd::Select(args)) = &cli.command {
        return bundle::select(args, cli.bundle_id.as_deref(), cli.json);
    }
    let _selection_guard = if let Some(raw) = &cli.selection {
        let explicit = catalog::bundle_slot(&mut cli.command).and_then(|slot| slot.clone());
        let receipt = bundle::checked_selection(
            raw,
            cli.catalog.as_deref(),
            explicit.as_deref(),
            cli.bundle_id.as_deref(),
        )?;
        if let Some(slot) = catalog::bundle_slot(&mut cli.command) {
            *slot = Some(receipt.root.to_string_lossy().into_owned());
        }
        cli.bundle_id = None;
        Some(
            if matches!(
                &cli.command,
                Command::Changeset(crate::cli::ChangeSetCmd::Recover(_))
            ) {
                okf_core::bundle::selection::activate_for_recovery(receipt)?
            } else {
                okf_core::bundle::selection::activate(receipt)?
            },
        )
    } else {
        None
    };
    match &cli.command {
        Command::Computation(ComputationCmd::Check(a)) if a.details => {
            return Err(okf_core::error::OkfError::Usage(
                "computation check --details has no effect".into(),
            ));
        }
        Command::Affected(a) if a.depth.is_some() && !a.transitive => {
            return Err(okf_core::error::OkfError::Usage(
                "affected --depth requires --transitive".into(),
            ));
        }
        Command::Init(a) if a.title.is_some() && a.no_index => {
            return Err(okf_core::error::OkfError::Usage(
                "init --title conflicts with --no-index".into(),
            ));
        }
        _ => {}
    }

    let failure_alias = match &cli.command {
        Command::Scan(a) | Command::Stats(a) => a.fail_on.map(crate::cli::FailOnArg::as_str),
        Command::Stale(a) => a.fail_on.map(crate::cli::FailOnArg::as_str),
        Command::Affected(a) => a.fail_on.map(crate::cli::FailOnArg::as_str),
        Command::Diff(a) => a.fail_on.map(crate::cli::FailOnArg::as_str),
        _ => None,
    };
    if let Some(alias @ ("info" | "warn" | "error")) = failure_alias {
        eprintln!(
            "okf: discovery --fail-on {alias} is a compatibility alias for any; results have no severity"
        );
    }
    let legacy_revision = cli.revision.clone().filter(|_| {
        matches!(
            &cli.command,
            Command::Show(_)
                | Command::Browse(_)
                | Command::Artifact(_)
                | Command::Ontology(_)
                | Command::Bundle(_)
        )
    });
    let _legacy_snapshot_guard = if let Some(revision) = legacy_revision {
        let name = crate::exit::command_name(&cli.command);
        if !crate::cli::supports_revision(&name) || catalog::writes_command(&cli.command) {
            return Err(okf_core::error::OkfError::Usage(format!(
                "{name} does not support historical inspection"
            )));
        }
        if !cli.scope_bundle.is_empty() || cli.catalog_scope {
            return Err(okf_core::error::OkfError::Usage("legacy --revision with multiple bundles is ambiguous; use --workspace-revision or --bundle-revision".into()));
        }
        let path = catalog::bundle_slot(&mut cli.command).and_then(|v| v.clone());
        let context =
            okf_core::bundle::context::current_context(path.as_deref(), cli.bundle_id.as_deref())?;
        let snapshot =
            okf_core::bundle::snapshot_context::prepare_primary_revision(&context, &revision)?;
        if let Some(slot) = catalog::bundle_slot(&mut cli.command) {
            *slot = Some(snapshot.context.primary.root.to_string_lossy().into_owned());
        }
        cli.bundle_id = None;
        cli.revision = None;
        if cli.json {
            output_snapshot_evidence(&snapshot.evidence)?;
        }
        Some(snapshot.install())
    } else {
        None
    };
    let historical = cli.workspace_revision.is_some() || !cli.bundle_revision.is_empty();
    let _snapshot_guard = if historical {
        let name = crate::exit::command_name(&cli.command);
        if !crate::cli::supports_revision(&name) || catalog::writes_command(&cli.command) {
            return Err(okf_core::error::OkfError::Usage(format!(
                "{name} does not support historical inspection"
            )));
        }
        let path = catalog::bundle_slot(&mut cli.command).and_then(|v| v.clone());
        let context =
            okf_core::bundle::context::current_context(path.as_deref(), cli.bundle_id.as_deref())?;
        let mut ids = cli.scope_bundle.clone();
        if cli.catalog_scope
            && let Some(c) = &context.catalog
        {
            ids.extend(c.entries.keys().cloned());
        }
        if let Some(id) = &context.primary.id {
            ids.push(id.clone());
        }
        ids.sort();
        ids.dedup();
        let selection = okf_core::bundle::snapshot_context::SnapshotSelection::parse(
            cli.workspace_revision.clone(),
            &cli.bundle_revision,
        )?;
        let snapshot = okf_core::bundle::snapshot_context::prepare(&context, selection, &ids)?;
        if let Some(slot) = catalog::bundle_slot(&mut cli.command) {
            *slot = Some(snapshot.context.primary.root.to_string_lossy().into_owned());
        }
        cli.bundle_id = None;
        if cli.json {
            output_snapshot_evidence(&snapshot.evidence)?;
        }
        Some(snapshot.install())
    } else {
        None
    };
    let _protection_guard = if !matches!(
        cli.command,
        Command::Schema | Command::Version | Command::SourceScan(_) | Command::Catalog(_)
    ) {
        let path = catalog::bundle_slot(&mut cli.command).and_then(|v| v.clone());
        let context =
            okf_core::bundle::context::current_context(path.as_deref(), cli.bundle_id.as_deref())?;
        context
            .catalog
            .as_ref()
            .map(okf_core::bundle::remote::protect_catalog)
            .transpose()?
    } else {
        None
    };
    let _read_guards = read_guard::acquire(&mut cli)?;
    bundle::check_execution_context(&mut cli)?;
    if let Some(code) = catalog::prepare(&mut cli, expected_unversioned_definition)? {
        return Ok(code);
    }
    let json = cli.json;
    match &cli.command {
        Command::Transfer(_) | Command::Learn(_) => unreachable!("handled before bundle selection"),
        // META
        Command::Schema => schema::run_schema(json),
        Command::Catalog(a) => catalog::run_catalog_command(a, &cli),
        Command::Bundle(a) => bundle::run(a, json),
        Command::Version => schema::run_version(json),
        // QUERY
        Command::List(a) => query::run_list(a, json),
        Command::Query(_) => unreachable!("saved queries run with resolved bundle context"),
        Command::Read(_) => unreachable!("handled by the compiler adapter"),
        Command::Render(_) => unreachable!("handled before bundle selection"),
        Command::Search(a) => query::run_search(a, json),
        Command::Show(a) => query::run_show(a, json),
        Command::Browse(a) => query::run_browse(a, json),
        Command::Backlinks { args, no_align } => query::run_backlinks(args, json, *no_align),
        Command::Links(a) => query::run_links(a, json),
        Command::Graph(a) => query::run_graph(a, json),
        Command::Resolve(a) => query::run_resolve(a, json),
        Command::Artifact(cmd) => match cmd {
            ArtifactCmd::List(a) => artifact::run_list(a, json),
            ArtifactCmd::Resolve(a) => artifact::run_resolve(a, json),
            ArtifactCmd::Show(a) => artifact::run_show(a, json),
            ArtifactCmd::Put(a) => artifact::run_put(a, json),
        },
        Command::Computation(cmd) => match cmd {
            ComputationCmd::Check(a) => artifact::run_computation_check(a, json),
        },
        // CHECK
        Command::Scan(a) => check::run_scan(a, json),
        Command::SourceScan(a) => check::run_source_scan(a, json),
        Command::Validate(a) => check::run_validate(a, json),
        Command::Lint(a) => check::run_lint(a, json),
        Command::Stale(a) => check::run_stale(a, json),
        Command::Affected(a) => check::run_affected(a, json),
        Command::Diff(a) => check::run_diff(a, json),
        Command::Stats(a) => check::run_stats(a, json),
        Command::Doctor(a) => check::run_doctor(a, json),
        // MUTATE
        Command::Init(a) => mutate::run_init(a, json),
        Command::Add(a) => mutate::run_add(a, json),
        Command::Edit(a) => mutate::run_edit(a, json),
        Command::Format(a) => format::run(a, json),
        Command::Mv(a) => mutate::run_mv(a, json),
        Command::Rm(a) => mutate::run_rm(a, json),
        Command::Verify(a) => mutate::run_verify(a, json),
        Command::Refresh(a) => mutate::run_refresh(a, json),
        // ontology (query + mutate)
        Command::Ontology(cmd) => match cmd {
            OntologyCmd::List(a) => ontology::run_list(a, json),
            OntologyCmd::Show(a) => ontology::run_show(a, json),
            OntologyCmd::Add(a) => ontology::run_add(a, json),
            OntologyCmd::Update(a) => ontology::run_update(a, json),
            OntologyCmd::Remove(a) => ontology::run_remove(a, json),
            OntologyCmd::FieldType(cmd) => ontology::run_field_type(cmd, json),
            OntologyCmd::Apply(a) => ontology::run_apply(a, json),
        },
        Command::Changeset(a) => changeset::run(a, json, &cli.scope_bundle, cli.catalog_scope),
        // RENDER
        Command::Docs(a) => render::run_docs(a, json),
    }
}

fn output_snapshot_evidence<T: serde::Serialize + ?Sized>(value: &T) -> Result<()> {
    crate::output::print_line(&serde_json::json!({"kind":"snapshot-context","evidence":value}))
}
