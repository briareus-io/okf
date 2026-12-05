//! Strict, non-executable YAML and JSON input.
use crate::error::{OkfError, Result};
use std::marker::PhantomData;
use std::mem::MaybeUninit;
use unsafe_libyaml as unsafe_yaml;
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
    let mut scanner = Scanner::new(input)?;
    loop {
        let (kind, line) = scanner.next_token()?;
        if matches!(
            kind,
            unsafe_yaml::YAML_ALIAS_TOKEN
                | unsafe_yaml::YAML_ANCHOR_TOKEN
                | unsafe_yaml::YAML_TAG_TOKEN
                | unsafe_yaml::YAML_TAG_DIRECTIVE_TOKEN
        ) {
            return Err(OkfError::Usage(format!(
                "YAML anchors, aliases and tags are unsupported (line {line})"
            )));
        }
        if kind == unsafe_yaml::YAML_STREAM_END_TOKEN {
            return Ok(());
        }
    }
}

/// An initialized libyaml scanner reading from a borrowed `input`; deleted on drop.
///
/// Invariants: `parser` comes from `Box::into_raw`, was successfully initialized in
/// [`Scanner::new`], and is deleted and freed exactly once, in [`Drop`]. The `'a` borrow
/// keeps the input bytes alive while the parser holds a raw pointer to them.
///
/// The parser stores pointers to itself (its read handler's data), so it is held only as
/// a raw pointer: moving or reborrowing an owning `Box` would invalidate those pointers.
struct Scanner<'a> {
    parser: *mut unsafe_yaml::yaml_parser_t,
    _input: PhantomData<&'a str>,
}

impl<'a> Scanner<'a> {
    fn new(input: &'a str) -> Result<Self> {
        let len = u64::try_from(input.len())
            .map_err(|_| OkfError::Usage("structured YAML input is too large".into()))?;
        let storage = Box::into_raw(Box::new(MaybeUninit::<unsafe_yaml::yaml_parser_t>::uninit()));
        let parser = storage.cast::<unsafe_yaml::yaml_parser_t>();
        // SAFETY: `parser` is non-null and points to writable storage for one parser, which
        // `yaml_parser_initialize` zeroes and fills in.
        if unsafe { unsafe_yaml::yaml_parser_initialize(parser) }.fail {
            // A failed initialize frees its own allocations; only our storage remains.
            // SAFETY: `storage` came from `Box::into_raw` above and is not used again.
            drop(unsafe { Box::from_raw(storage) });
            return Err(OkfError::Internal("cannot initialize YAML scanner".into()));
        }
        // SAFETY: the parser was initialized above; `input` outlives the returned scanner
        // through its `'a` borrow, and `len` is the exact byte length of `input`.
        unsafe { unsafe_yaml::yaml_parser_set_input_string(parser, input.as_ptr(), len) };
        Ok(Self {
            parser,
            _input: PhantomData,
        })
    }

    /// Scan the next token, returning its type and 1-based line.
    fn next_token(&mut self) -> Result<(unsafe_yaml::yaml_token_type_t, u64)> {
        let mut token = MaybeUninit::<unsafe_yaml::yaml_token_t>::uninit();
        // SAFETY: the parser is initialized and its input is alive (struct invariants);
        // `token` is valid writable storage for one token.
        if unsafe { unsafe_yaml::yaml_parser_scan(self.parser, token.as_mut_ptr()) }.fail {
            return Err(OkfError::Usage("invalid structured YAML syntax".into()));
        }
        // SAFETY: a successful `yaml_parser_scan` fully initializes the token.
        let mut token = unsafe { token.assume_init() };
        let kind = token.type_;
        let line = token.start_mark.line + 1;
        // SAFETY: the token was produced by a successful scan and is deleted exactly once;
        // it is not read after this call.
        unsafe { unsafe_yaml::yaml_token_delete(&mut token) };
        Ok((kind, line))
    }
}

impl Drop for Scanner<'_> {
    fn drop(&mut self) {
        // SAFETY: the parser was initialized in `Scanner::new`; this is the only place it is
        // deleted, and its storage came from `Box::into_raw` and is freed exactly once here.
        unsafe {
            unsafe_yaml::yaml_parser_delete(self.parser);
            drop(Box::from_raw(
                self.parser
                    .cast::<MaybeUninit<unsafe_yaml::yaml_parser_t>>(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_nested_yaml() {
        let value = parse_yaml("a: 1\nb:\n  - x\n  - 'quoted &not_an_anchor'\n").unwrap();
        assert_eq!(value["b"][1].as_str(), Some("quoted &not_an_anchor"));
    }

    #[test]
    fn accepts_empty_input() {
        assert!(check_tokens("").is_ok());
    }

    #[test]
    fn rejects_anchor_alias_and_tag_with_line() {
        for (input, line) in [
            ("a: &x 1\nb: *x\n", 1),
            ("a: 1\nb: !!str 2\n", 2),
            ("%TAG ! tag:example.com,2000:\n---\na: 1\n", 1),
        ] {
            let err = check_tokens(input).unwrap_err().to_string();
            assert!(err.contains(&format!("(line {line})")), "{input:?}: {err}");
        }
    }

    #[test]
    fn rejects_invalid_syntax_and_releases_scanner() {
        let err = check_tokens("a: 'unterminated\n").unwrap_err().to_string();
        assert!(err.contains("invalid structured YAML syntax"), "{err}");
    }
}
