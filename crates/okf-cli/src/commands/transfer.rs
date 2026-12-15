//! Render transfer results and supply the CLI's existing saved-query evaluator.
use super::saved_query::transfer_selection as select;
use crate::{cli::TransferCmd, output};
use okf_core::{
    error::{OkfError, Result},
    transfer::{self, Plan},
};
use serde_json::json;
use std::path::Path;

fn report(kind: &str, spec: &Path, outcome: &str, json_output: bool) -> Result<()> {
    if json_output {
        output::print_line(&json!({"kind":kind,"schema_version":1,"spec":spec,"outcome":outcome}))
    } else {
        output::print_text_line(format_args!("{outcome}"))
    }
}

fn preview(plan: &Plan, json_output: bool) -> Result<()> {
    if json_output {
        return output::print_line(
            &serde_json::to_value(plan).map_err(|e| OkfError::Internal(e.to_string()))?,
        );
    }
    for item in &plan.items {
        let action = json!(item.action);
        output::print_text_line(format_args!(
            "{} {} -> {}",
            action.as_str().unwrap_or_default(),
            item.source,
            item.destination
        ))?;
        if let Some(instructions) = &item.instructions {
            output::print_text_line(format_args!("instructions {}", instructions.display()))?;
        }
        if let Some(diff) = &item.diff {
            output::print_text_line(format_args!("{diff}"))?;
        }
    }
    output::print_text_line(format_args!(
        "blocked {}\ndigest {}",
        plan.blocked, plan.digest
    ))
}

/// Execute one formal transfer command.
pub fn run(command: &TransferCmd, json_output: bool) -> Result<i32> {
    match command {
        TransferCmd::Validate { spec } => {
            transfer::validate(spec, select)?;
            report("transfer-validate", spec, "valid", json_output)?;
        }
        TransferCmd::Status { spec } => preview(&transfer::status(spec, select)?, json_output)?,
        TransferCmd::Plan {
            spec,
            output,
            candidates,
        } => {
            preview(
                &transfer::plan(spec, candidates.as_deref(), output, select)?,
                json_output,
            )?;
        }
        TransferCmd::Apply { plan, expect } => {
            let (spec, outcome) = transfer::apply(plan, expect, select)?;
            report("transfer-apply", &spec, outcome, json_output)?;
        }
        TransferCmd::Recover { spec } => {
            let (spec, outcome) = transfer::recover(spec)?;
            report("transfer-recover", &spec, outcome, json_output)?;
        }
    }
    Ok(0)
}
