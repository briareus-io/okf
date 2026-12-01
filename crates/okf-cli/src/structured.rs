//! Explicit structured input for mutations. Files contain values, not assignments.
use std::io::Read;

use okf_core::error::{OkfError, Result};
pub use okf_core::ports::structured::parse_yaml;

/// Resolve literal text, `@file`, or one stdin input per invocation.
#[derive(Default)]
pub struct InputReader {
    stdin_used: bool,
}

impl InputReader {
    pub fn read(&mut self, input: &str) -> Result<String> {
        if input == "-" {
            let mut text = String::new();
            self.stdin()?
                .read_to_string(&mut text)
                .map_err(|e| OkfError::Environment(format!("cannot read stdin: {e}")))?;
            Ok(text)
        } else if let Some(path) = input.strip_prefix('@') {
            std::fs::read_to_string(path)
                .map_err(|e| OkfError::Environment(format!("cannot read {path}: {e}")))
        } else {
            Ok(input.to_string())
        }
    }

    pub fn read_file_or_stdin(&mut self, input: &str, max_bytes: usize) -> Result<Vec<u8>> {
        let reader: Box<dyn Read> = if input == "-" {
            Box::new(self.stdin()?)
        } else if let Some(path) = input.strip_prefix('@').filter(|path| !path.is_empty()) {
            Box::new(std::fs::File::open(path)?)
        } else {
            return Err(OkfError::usage(
                "saved result input requires @file or stdin (-)",
            ));
        };
        let mut bytes = Vec::new();
        reader.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > max_bytes {
            return Err(OkfError::usage(format!(
                "saved result stream exceeds {max_bytes} bytes"
            )));
        }
        Ok(bytes)
    }

    fn stdin(&mut self) -> Result<std::io::Stdin> {
        if self.stdin_used {
            return Err(OkfError::usage("only one input may consume stdin"));
        }
        self.stdin_used = true;
        Ok(std::io::stdin())
    }
}

/// A complete unified diff for review, including file creation and missing final newlines.
/// Keeping all lines visible avoids introducing a second dependency for small previews.
pub fn preview_diff(path: &std::path::Path, before: &str, after: &str) -> String {
    if before == after {
        return String::new();
    }
    let old_path = if before.is_empty() {
        "/dev/null".into()
    } else {
        path.display().to_string()
    };
    let old_lines = before.lines().count();
    let new_lines = after.lines().count();
    let mut diff = format!(
        "--- {old_path}\n+++ {}\n@@ -{},{} +{},{} @@\n",
        path.display(),
        usize::from(old_lines != 0),
        old_lines,
        usize::from(new_lines != 0),
        new_lines,
    );
    for (prefix, contents) in [('-', before), ('+', after)] {
        for line in contents.lines() {
            diff.push(prefix);
            diff.push_str(line);
            diff.push('\n');
        }
        if !contents.is_empty() && !contents.ends_with('\n') {
            diff.push_str("\\ No newline at end of file\n");
        }
    }
    diff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_objects_lists_json_and_literal_yaml_punctuation() {
        for input in [
            "{within: 72, unit: hours}",
            "[a, b]",
            r#"{"x":[1,true,null]}"#,
            "'!tag &anchor *alias'",
            "text: |\n  !tag &anchor *alias\n",
        ] {
            assert!(parse_yaml(input).is_ok(), "{input}");
        }
    }

    #[test]
    fn rejects_ambiguous_or_unsupported_documents() {
        for input in [
            "a: 1\na: 2",
            "x: {a: 1, a: 2}",
            "1: x",
            "x: !thing hi",
            "x: !!str hi",
            "x: &a hi\ny: *a",
            "<<: {x: 1}",
            "---\na\n---\nb",
            ".inf",
            "{x: [}",
        ] {
            assert!(parse_yaml(input).is_err(), "{input}");
        }
    }

    #[test]
    fn reader_resolves_files_and_rejects_multiple_stdin_consumers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("value.yaml");
        std::fs::write(&path, "{within: 72}").unwrap();
        let mut reader = InputReader::default();
        assert_eq!(
            reader.read(&format!("@{}", path.display())).unwrap(),
            "{within: 72}"
        );
        reader.stdin_used = true;
        assert!(reader.read("-").is_err());
    }
}
