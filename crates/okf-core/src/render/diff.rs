/// A complete unified diff for review, including file creation and missing final newlines.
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
