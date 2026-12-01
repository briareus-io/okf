//! Strict, non-executable YAML and JSON input.
use crate::error::{OkfError, Result};
use std::mem::MaybeUninit;
use yaml_serde::Value;

/// Parse one YAML document with string mapping keys and no tags/anchors/aliases.
/// `yaml_serde::Value` rejects duplicate mapping keys, including nested duplicates.
pub fn parse_yaml(input: &str) -> Result<Value> {
    check_tokens(input)?;
    let value: Value = yaml_serde::from_str(input)
        .map_err(|e| OkfError::Usage(format!("invalid structured YAML: {e}")))?;
    validate_yaml_value(&value)?;
    Ok(value)
}

pub(crate) fn validate_yaml_value(value: &Value) -> Result<()> {
    check_value(value, 0)
}

fn check_value(value: &Value, depth: usize) -> Result<()> {
    if depth > 128 {
        return Err(OkfError::Usage(
            "structured YAML exceeds nesting limit (128)".into(),
        ));
    }
    match value {
        Value::Mapping(map) => {
            for (key, value) in map {
                if !matches!(key, Value::String(_)) {
                    return Err(OkfError::Usage(
                        "structured YAML mapping keys must be strings".into(),
                    ));
                }
                if key.as_str() == Some("<<") {
                    return Err(OkfError::Usage("YAML merge keys are unsupported".into()));
                }
                check_value(value, depth + 1)?;
            }
        }
        Value::Sequence(items) => {
            for item in items {
                check_value(item, depth + 1)?;
            }
        }
        Value::Tagged(_) => return Err(OkfError::Usage("YAML tags are unsupported".into())),
        Value::Number(n) if n.as_f64().is_some_and(|n| !n.is_finite()) => {
            return Err(OkfError::Usage(
                "structured YAML numbers must be finite".into(),
            ));
        }
        _ => {}
    }
    Ok(())
}

/// Inspect tokens before deserialization so aliases cannot expand or lose their identity.
/// Token inspection leaves quoted and block scalar contents untouched.
fn check_tokens(input: &str) -> Result<()> {
    use unsafe_libyaml as unsafe_yaml;
    // SAFETY: parser lives in one boxed allocation until deletion, input remains alive for
    // the entire scan, and each successful scan's initialized token is deleted exactly once.
    unsafe {
        let mut parser = Box::new(MaybeUninit::<unsafe_yaml::yaml_parser_t>::uninit());
        let parser_ptr = parser.as_mut_ptr();
        if unsafe_yaml::yaml_parser_initialize(parser_ptr).fail {
            return Err(OkfError::Internal("cannot initialize YAML scanner".into()));
        }
        unsafe_yaml::yaml_parser_set_input_string(parser_ptr, input.as_ptr(), input.len() as u64);
        let result = loop {
            let mut token = MaybeUninit::<unsafe_yaml::yaml_token_t>::uninit();
            if unsafe_yaml::yaml_parser_scan(parser_ptr, token.as_mut_ptr()).fail {
                break Err(OkfError::Usage("invalid structured YAML syntax".into()));
            }
            let mut token = token.assume_init();
            let kind = token.type_;
            let line = token.start_mark.line + 1;
            unsafe_yaml::yaml_token_delete(&mut token);
            if matches!(
                kind,
                unsafe_yaml::YAML_ALIAS_TOKEN
                    | unsafe_yaml::YAML_ANCHOR_TOKEN
                    | unsafe_yaml::YAML_TAG_TOKEN
                    | unsafe_yaml::YAML_TAG_DIRECTIVE_TOKEN
            ) {
                break Err(OkfError::Usage(format!(
                    "YAML anchors, aliases and tags are unsupported (line {line})"
                )));
            }
            if kind == unsafe_yaml::YAML_STREAM_END_TOKEN {
                break Ok(());
            }
        };
        unsafe_yaml::yaml_parser_delete(parser_ptr);
        result
    }
}
