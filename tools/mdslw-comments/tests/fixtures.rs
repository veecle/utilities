//! Runs the binary on each `tests/fixtures/<name>.<ext>.in` and compares the output to `<name>.<ext>.out`.
//!
//! The suffixes keep the fixtures from being formatted or checked as source files themselves.
//! Requires `mdslw`, see `src/mdslw.rs` for how it is found.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Formats `input` as the contents of `path`.
fn format(path: &Path, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mdslw-comments"))
        .arg(format!("--stdin-filepath={}", path.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "formatting {} failed",
        path.display()
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The path each fixture is formatted as, without the `.in` or `.out` suffix.
fn fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut fixtures: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "in"))
        .map(|path| path.with_extension(""))
        .collect();
    fixtures.sort();
    fixtures
}

#[test]
fn fixtures_format_as_expected() {
    let fixtures = fixtures();
    assert!(!fixtures.is_empty());
    let mut failures = Vec::new();
    for path in fixtures {
        let read = |suffix: &str| {
            let file = PathBuf::from(format!("{}.{suffix}", path.display()));
            std::fs::read_to_string(&file)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", file.display()))
        };
        let expected = read("out");
        // Formatting the expected output checks that it is stable.
        for (name, input) in [("input", read("in")), ("expected output", expected.clone())] {
            let actual = format(&path, &input);
            if actual != expected {
                failures.push(format!(
                    "formatting the {name} of {} gave:\n{actual}",
                    path.display()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
