//! Map a command result (and lint/stale findings) to an exit code.
//!
//! 0 ok · 1 findings at/above `--fail-on` (later) · 2 usage · 3 env/IO · 4 internal.
use crate::cli::Cli;
use crate::commands;
use clap::FromArgMatches;
use clap::error::ErrorKind;
use clap::parser::ValueSource;
use okf_core::error::FailureReason;

/// Parse argv, dispatch, and return the process exit code.
pub fn run() -> i32 {
    let matches = match crate::cli::command_tree().try_get_matches() {
        Ok(matches) => matches,
        Err(err) => return report_clap(&err),
    };
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(err) => return report_clap(&err),
    };

    okf_core::mutate::transaction::reset_publication_evidence();
    let named = match &cli.command {
        crate::cli::Command::Query(args) => commands::compiler::NamedQuery::prepare(&cli, args),
        _ => Ok(None),
    };
    let stream = !matches!(
        &cli.command,
        crate::cli::Command::Schema | crate::cli::Command::Version
    );
    if stream {
        let name = command_name(&cli.command);
        let writes = crate::commands::catalog::writes_command(&cli.command)
            || matches!(&cli.command, crate::cli::Command::Changeset(crate::cli::ChangeSetCmd::Apply(a)) if !a.dry_run)
            || matches!(
                &cli.command,
                crate::cli::Command::Changeset(crate::cli::ChangeSetCmd::Recover(_))
                    | crate::cli::Command::Transfer(
                        crate::cli::TransferCmd::Apply { .. }
                            | crate::cli::TransferCmd::Recover { .. }
                    )
            );
        let version = if matches!(
            &cli.command,
            crate::cli::Command::Read(_) | crate::cli::Command::Render(_)
        ) {
            2
        } else {
            named
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .map_or(1, commands::compiler::NamedQuery::version)
        };
        let revision = version == 1 && cli.revision.is_some();
        if let Err(err) = crate::output::begin(&name, cli.json, writes, revision, version) {
            return report(&err);
        }
    }
    let family = crate::learn::Family::for_command(&cli.command);
    let result = match named {
        Ok(Some(query)) => query.execute(cli, explicit_unversioned_override(&matches)),
        Ok(None) => commands::run(cli, None),
        Err(err) => Err(err),
    };
    if let Some(family) = family {
        crate::learn::observe(family, &result);
    }
    let code = match result {
        Ok(code) => code,
        Err(err) if crate::output::is_closed_stdout(&err) => return 0,
        Err(err) => {
            // Emit buffered stdout first so partial output precedes the error on a terminal.
            let _ = crate::output::flush();
            eprintln!("okf: {err}");
            let reason = match err.reason() {
                // An ambiguous comparison is reported as an incomplete gate.
                Some(
                    FailureReason::WriteGateIncomplete
                    | FailureReason::WriteGateComparisonAmbiguous,
                ) => "write-gate-incomplete",
                Some(reason) => reason.as_str(),
                None => match err.exit_code() {
                    1 => "policy-rejected",
                    2 => "usage-error",
                    3 => "environment-error",
                    _ => "internal-error",
                },
            };
            crate::output::mark_failure(
                err.exit_code(),
                reason,
                err.reason().is_some_and(FailureReason::retryable),
            );
            if reason == "write-gate-incomplete" {
                crate::output::mark_partial("examination", reason);
            }
            err.exit_code()
        }
    };
    if let Err(err) = crate::output::complete(code) {
        return report(&err);
    }
    if let Err(err) = crate::output::flush() {
        return report(&err);
    }
    code
}

fn report_clap(err: &clap::Error) -> i32 {
    let _ = err.print();
    match err.kind() {
        ErrorKind::DisplayHelp
        | ErrorKind::DisplayVersion
        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => 0,
        _ => 2,
    }
}

fn explicit_unversioned_override(matches: &clap::ArgMatches) -> Option<String> {
    let args = matches.subcommand_matches("query")?;
    [
        ("type_", "type"),
        ("tag", "tag"),
        ("text", "text"),
        ("match_mode", "match"),
        ("in_", "in"),
        ("field", "field"),
        ("facet_filter", "facet-filter"),
        ("sort", "sort"),
        ("limit", "limit"),
        ("offset", "offset"),
        ("project", "project"),
        ("body", "body"),
        ("outline", "outline"),
        ("section", "section"),
    ]
    .into_iter()
    .find_map(|(id, flag)| {
        (args.value_source(id) == Some(ValueSource::CommandLine)).then(|| flag.into())
    })
}

/// Print a failure that ends the run and return its exit code. A reader that
/// closed our stdout (`okf … | head`) is not a failure: exit 0 without a message.
fn report(err: &okf_core::error::OkfError) -> i32 {
    if crate::output::is_closed_stdout(err) {
        return 0;
    }
    eprintln!("okf: {err}");
    err.exit_code()
}

pub(crate) fn command_name(command: &crate::cli::Command) -> String {
    use crate::cli::{
        ArtifactCmd, ChangeSetCmd, Command, ComputationCmd, OntFieldTypeCmd, OntologyCmd,
    };
    match command {
        Command::Artifact(sub) => format!(
            "artifact {}",
            match sub {
                ArtifactCmd::List(_) => "list",
                ArtifactCmd::Resolve(_) => "resolve",
                ArtifactCmd::Show(_) => "show",
                ArtifactCmd::Put(_) => "put",
            }
        ),
        Command::Computation(ComputationCmd::Check(_)) => "computation check".into(),
        Command::Ontology(sub) => format!(
            "ontology {}",
            match sub {
                OntologyCmd::List(_) => "list",
                OntologyCmd::Show(_) => "show",
                OntologyCmd::Add(_) => "add",
                OntologyCmd::Update(_) => "update",
                OntologyCmd::Remove(_) => "remove",
                OntologyCmd::Apply(_) => "apply",
                OntologyCmd::FieldType(field) => match field {
                    OntFieldTypeCmd::List(_) => "field-type list",
                    OntFieldTypeCmd::Show(_) => "field-type show",
                    OntFieldTypeCmd::Add(_) => "field-type add",
                    OntFieldTypeCmd::Update(_) => "field-type update",
                    OntFieldTypeCmd::Remove(_) => "field-type remove",
                },
            }
        ),
        Command::Transfer(sub) => {
            use crate::cli::TransferCmd;
            match sub {
                TransferCmd::Validate { .. } => "transfer validate",
                TransferCmd::Status { .. } => "transfer status",
                TransferCmd::Plan { .. } => "transfer plan",
                TransferCmd::Apply { .. } => "transfer apply",
                TransferCmd::Recover { .. } => "transfer recover",
            }
            .into()
        }
        Command::Changeset(sub) => format!(
            "changeset {}",
            match sub {
                ChangeSetCmd::Digest(_) => "digest",
                ChangeSetCmd::Plan(_) => "plan",
                ChangeSetCmd::Apply(_) => "apply",
                ChangeSetCmd::Recover(_) => "recover",
            }
        ),
        Command::Schema => "schema".into(),
        Command::Catalog(a) => match &a.command {
            None => "catalog",
            Some(crate::cli::CatalogCmd::Sync(_)) => "catalog sync",
            Some(crate::cli::CatalogCmd::Update(_)) => "catalog update",
        }
        .into(),
        Command::Bundle(sub) => match sub {
            crate::cli::BundleCmd::Select(_) => "bundle select",
            crate::cli::BundleCmd::Context(_) => "bundle context",
            crate::cli::BundleCmd::Validate(_) => "bundle validate",
            crate::cli::BundleCmd::Resource(crate::cli::BundleResourceCmd::List(_)) => {
                "bundle resource list"
            }
            crate::cli::BundleCmd::Resource(crate::cli::BundleResourceCmd::Show(_)) => {
                "bundle resource show"
            }
        }
        .into(),
        Command::Learn(sub) => format!("learn {}", sub.name()),
        Command::Version => "version".into(),
        Command::List(_) => "list".into(),
        Command::Query(_) => "query".into(),
        Command::Read(_) => "read".into(),
        Command::Search(_) => "search".into(),
        Command::Show(_) => "show".into(),
        Command::Browse(_) => "browse".into(),
        Command::Backlinks { .. } => "backlinks".into(),
        Command::Links(_) => "links".into(),
        Command::Graph(_) => "graph".into(),
        Command::Resolve(_) => "resolve".into(),
        Command::Scan(_) => "scan".into(),
        Command::SourceScan(_) => "source-scan".into(),
        Command::Validate(_) => "validate".into(),
        Command::Lint(_) => "lint".into(),
        Command::Stale(_) => "stale".into(),
        Command::Affected(_) => "affected".into(),
        Command::Diff(_) => "diff".into(),
        Command::Stats(_) => "stats".into(),
        Command::Doctor(_) => "doctor".into(),
        Command::Init(_) => "init".into(),
        Command::Add(_) => "add".into(),
        Command::Edit(_) => "edit".into(),
        Command::Format(_) => "format".into(),
        Command::Mv(_) => "mv".into(),
        Command::Rm(_) => "rm".into(),
        Command::Verify(_) => "verify".into(),
        Command::Refresh(_) => "refresh".into(),
        Command::Docs(_) => "docs".into(),
        Command::Render(_) => "render".into(),
    }
}
