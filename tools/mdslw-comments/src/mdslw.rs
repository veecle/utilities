//! Running mdslw.

use std::io::Write;
use std::path::{Component, Path};
use std::process::{Command, Stdio};

use anyhow::{Context, ensure};

/// Joins all blocks of a file into a single mdslw invocation.
///
/// mdslw passes HTML blocks through verbatim, and the blank lines around it stop it from merging with neighbouring paragraphs.
const SEPARATOR: &str = "<!-- mdslw-comments: block separator -->";

/// Formats each of `blocks` as Markdown in `filepath`, which is used to locate `.mdslw.toml` files.
///
/// Without `filepath` mdslw locates them from the working directory.
pub fn format(blocks: &[String], filepath: Option<&Path>) -> anyhow::Result<Vec<String>> {
    if blocks.is_empty() {
        return Ok(Vec::new());
    }
    let mut markdown = blocks.join(&format!("\n\n{SEPARATOR}\n\n"));
    markdown.push('\n');

    // For relative paths without a leading `./` mdslw fails to locate `.mdslw.toml` and silently falls back to its default config.
    let filepath = filepath.map(|filepath| match filepath.components().next() {
        Some(Component::Normal(_)) => Path::new(".").join(filepath),
        _ => filepath.to_owned(),
    });
    let formatted = run(&markdown, filepath.as_deref())?;

    let chunks: Vec<_> = formatted
        .split(&format!("\n{SEPARATOR}\n"))
        .map(str::to_owned)
        .collect();
    ensure!(
        chunks.len() == blocks.len(),
        "expected {} blocks back from mdslw, got {}",
        blocks.len(),
        chunks.len(),
    );
    Ok(chunks)
}

fn run(markdown: &str, filepath: Option<&Path>) -> anyhow::Result<String> {
    let program = option_env!("MDSLW").unwrap_or("mdslw");
    let mut command = Command::new(program);
    if let Some(filepath) = filepath {
        command.arg(format!("--stdin-filepath={}", filepath.display()));
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to run `{program}`"))?;

    // Write from a separate thread so a full stdout pipe can't block it.
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let markdown = markdown.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(markdown.as_bytes()));
    let output = child
        .wait_with_output()
        .context("failed to wait for mdslw")?;
    let written = writer.join().expect("writing to mdslw panicked");

    // Checked first, as `mdslw` exiting early also makes writing to it fail.
    ensure!(
        output.status.success(),
        "mdslw failed ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
    written.context("failed to write to mdslw")?;
    String::from_utf8(output.stdout).context("mdslw output is not UTF-8")
}
