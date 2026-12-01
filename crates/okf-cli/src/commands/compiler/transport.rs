//! Validate the NDJSON envelope independently of the core's acquired result codec.
use super::{coverage, failure_reasons, source_consistency};
use crate::{output::COMPILER_STREAM_BYTES, structured::InputReader};
use okf_core::error::{OkfError, Result};
use okf_core::query::evidence::{DecodeLimits, QueryKind, QueryResult, decode_json, decode_result};
use serde::Deserialize;
use serde_json::{Value, value::RawValue};

#[derive(Deserialize)]
struct ResultPayload<'a> {
    #[serde(borrow)]
    result: &'a RawValue,
}

pub(super) fn read(input: &mut InputReader, raw: &str) -> Result<QueryResult> {
    let bytes = input.read_file_or_stdin(raw, COMPILER_STREAM_BYTES)?;
    decode(&bytes)
}

fn invalid(message: &str) -> OkfError {
    OkfError::usage(format!("invalid saved result stream: {message}"))
}

fn decode(bytes: &[u8]) -> Result<QueryResult> {
    let limits = DecodeLimits::default();
    let transport_limits = DecodeLimits::new(COMPILER_STREAM_BYTES, limits.max_depth() + 1)?;
    let bytes = bytes
        .strip_suffix(b"\n")
        .ok_or_else(|| invalid("incomplete final record"))?;
    let mut lines = bytes.split(|byte| *byte == b'\n');
    let head = lines
        .next()
        .ok_or_else(|| invalid("missing operation-start"))?;
    let head = decode_json(head, transport_limits)?;
    let kind = match (
        head["kind"].as_str(),
        head["command"].as_str(),
        head["schema_version"].as_u64(),
        head["stream_version"].as_u64(),
    ) {
        (Some("operation-start"), Some("read"), Some(1), Some(2)) => QueryKind::Exact,
        (Some("operation-start"), Some("query"), Some(1), Some(2)) => QueryKind::Named,
        _ => return Err(invalid("expected a stream v2 query or read start record")),
    };
    let trailer = lines
        .next_back()
        .ok_or_else(|| invalid("missing operation-complete"))?;
    let trailer = decode_json(trailer, transport_limits)?;
    if trailer["kind"] != "operation-complete" || trailer["schema_version"] != 1 {
        return Err(invalid("expected operation-complete as the final record"));
    }
    let mut result = None;
    for line in lines {
        let row = decode_json(line, transport_limits)?;
        match row["kind"].as_str() {
            Some("query-result") if result.is_none() && row["schema_version"] == 1 => {
                // Keep the original representation for the embedded byte bound. Re-encoding
                // a parsed value could hide a result inflated with whitespace or escapes.
                let payload: ResultPayload<'_> = serde_json::from_slice(line)
                    .map_err(|_| invalid("missing or malformed query-result payload"))?;
                result = Some(decode_result(payload.result.get().as_bytes(), limits)?);
            }
            Some("query-result") => return Err(invalid("duplicate or unsupported query-result")),
            Some(
                "operation-start"
                | "operation-complete"
                | "query-plan"
                | "query-render"
                | "query-source-map"
                | "query-explain"
                | "saved-query-summary"
                | "query-summary",
            ) => {
                return Err(invalid("unexpected operation control or result record"));
            }
            Some("guidance" | "guidance-scope" | "scope" | "snapshot-context")
                if result.is_some() =>
            {
                return Err(invalid(
                    "guidance or scope record follows the acquired result",
                ));
            }
            Some(_) => (), // Stream v2 permits optional record extensions.
            None => return Err(invalid("record kind must be a string")),
        }
    }
    let result = result.ok_or_else(|| invalid("missing acquired query-result"))?;
    if result.query().kind() != kind {
        return Err(invalid(
            "query-result identity disagrees with operation-start",
        ));
    }
    validate_completion(&trailer, &result, kind)?;
    Ok(result)
}

fn validate_completion(trailer: &Value, result: &QueryResult, kind: QueryKind) -> Result<()> {
    let failures = failure_reasons(result);
    let exit = i64::from(!failures.is_empty());
    let acquisition = coverage(result.outcome().acquisition());
    let examination = coverage(result.outcome().examination());
    let coverage = &trailer["completeness"];
    let expected = if exit == 1 {
        "failed"
    } else if acquisition == "partial" || examination == "partial" {
        "partial"
    } else {
        "ok"
    };
    let reasons = trailer["reasons"]
        .as_array()
        .ok_or_else(|| invalid("missing reasons list"))?;
    if reasons.iter().any(|reason| !reason.is_string()) {
        return Err(invalid("non-string completion reason"));
    }
    let recorded = reasons.iter().filter_map(Value::as_str).collect::<Vec<_>>();
    let contradictory_failure = [
        "query-cancelled",
        "query-requirements-failed",
        "query-requirements-unknown",
    ]
    .into_iter()
    .any(|reason| failures.contains(&reason) != recorded.contains(&reason));
    let fatal = recorded.iter().any(|reason| {
        matches!(
            *reason,
            "usage-error" | "environment-error" | "internal-error"
        )
    });
    let contradictory_diagnostics = result
        .diagnostics()
        .iter()
        .any(|row| !recorded.contains(&row.code()))
        || (recorded.contains(&"lock-busy")
            && !result
                .diagnostics()
                .iter()
                .any(|row| row.code() == "lock-busy"));
    let matching = if kind == QueryKind::Named {
        examination
    } else {
        "not-applicable"
    };
    if trailer["outcome"] != expected
        || trailer["exit_code"].as_i64() != Some(exit)
        || trailer["publication"] != "not-applicable"
        || !trailer["retryable"].is_null()
        || !trailer["commit_reached"].is_null()
        || contradictory_failure
        || contradictory_diagnostics
        || fatal
        || coverage["delivery"] != "complete"
        || coverage["examination"] != examination
        || coverage["matching"] != matching
        || coverage["expansion"] != acquisition
        || coverage["content"] != acquisition
        || coverage["consistency"] != source_consistency(result)
    {
        return Err(invalid(
            "operation-complete disagrees with acquired result evidence",
        ));
    }
    Ok(())
}
