//! Applies mdslw to the doc comments of source files.

mod format;
mod language;
mod mdslw;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, ValueEnum};

use crate::language::Language;

/// Apply mdslw to the doc comments of source files.
///
/// Without paths, formats stdin to stdout.
/// Directories are searched recursively for files of supported languages, skipping files matched by `.gitignore` and `.mdslwignore` files.
/// In file mode the paths of changed files are printed.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[arg(long, value_enum, default_value_t = Mode::Format)]
    mode: Mode,

    /// Path of the stdin input, used to detect its language and to locate `.mdslw.toml` files.
    #[arg(long)]
    stdin_filepath: Option<PathBuf>,

    /// Language of the input, instead of detecting it from file extensions.
    #[arg(long, value_parser = language::by_name)]
    language: Option<&'static dyn Language>,

    paths: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Mode {
    /// Write the formatted files.
    Format,

    /// Don't write files, but exit with a failure if any would change.
    Check,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let result = if args.paths.is_empty() {
        format_stdin(&args)
    } else {
        format_paths(&args)
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Formats the source in `path`, returning `None` if it is already formatted.
///
/// Parts of the source that fail to parse are skipped with a warning, so code the grammar doesn't support doesn't block formatting the rest.
fn format_source(
    language: &dyn Language,
    source: &str,
    path: Option<&Path>,
) -> anyhow::Result<Option<String>> {
    let formatted = format::format(language, source, |blocks| mdslw::format(blocks, path))?;
    let name = path.map_or_else(|| "<stdin>".to_owned(), |path| path.display().to_string());
    for skipped in formatted.skipped {
        eprintln!(
            "warning: {name}:{}: skipped doc comments up to {} in code that failed to parse as {}",
            skipped.start,
            skipped.end,
            language.name(),
        );
    }
    Ok((formatted.source != source).then_some(formatted.source))
}

/// Formats stdin to stdout, returning whether the mode's check passed.
fn format_stdin(args: &Args) -> anyhow::Result<bool> {
    let path = args.stdin_filepath.as_deref();
    let language = match (args.language, path) {
        (Some(language), _) => language,
        (None, Some(path)) => language::for_path(path).with_context(|| {
            format!(
                "unsupported file `{}`, select a language with `--language`",
                path.display()
            )
        })?,
        (None, None) => {
            anyhow::bail!("formatting stdin requires `--stdin-filepath` or `--language`")
        }
    };
    let mut source = String::new();
    std::io::stdin()
        .read_to_string(&mut source)
        .context("failed to read stdin")?;
    let formatted = format_source(language, &source, path).with_context(|| {
        path.map_or_else(|| "<stdin>".to_owned(), |path| path.display().to_string())
    })?;
    match args.mode {
        Mode::Format => {
            let output = formatted.as_deref().unwrap_or(&source);
            std::io::stdout()
                .write_all(output.as_bytes())
                .context("failed to write stdout")?;
            Ok(true)
        }
        Mode::Check => Ok(formatted.is_none()),
    }
}

/// Formats the files in `args.paths`, returning whether the mode's check passed.
fn format_paths(args: &Args) -> anyhow::Result<bool> {
    let mut passed = true;
    for file in files(&args.paths, args.language) {
        let result = file.and_then(|(path, language)| {
            let changed = format_file(language, &path, args.mode)
                .with_context(|| path.display().to_string())?;
            Ok((path, changed))
        });
        match result {
            Ok((path, true)) => {
                println!("{}", path.display());
                passed &= args.mode == Mode::Format;
            }
            Ok((_, false)) => {}
            Err(error) => {
                eprintln!("error: {error:#}");
                passed = false;
            }
        }
    }
    Ok(passed)
}

/// Formats the file at `path`, returning whether it changed (or would, in check mode).
fn format_file(language: &dyn Language, path: &Path, mode: Mode) -> anyhow::Result<bool> {
    let source = std::fs::read_to_string(path).context("failed to read")?;
    let Some(formatted) = format_source(language, &source, Some(path))? else {
        return Ok(false);
    };
    if mode == Mode::Format {
        std::fs::write(path, formatted).context("failed to write")?;
    }
    Ok(true)
}

/// The files to format in `paths` and their languages.
///
/// Files are taken as given, while directories are searched for files of `language`, or of any supported language.
fn files(
    paths: &[PathBuf],
    language: Option<&'static dyn Language>,
) -> Vec<anyhow::Result<(PathBuf, &'static dyn Language)>> {
    let mut files = Vec::new();
    for path in paths {
        if !path.is_dir() {
            let detected = language
                .or_else(|| language::for_path(path))
                .with_context(|| {
                    format!(
                        "unsupported file `{}`, select a language with `--language`",
                        path.display()
                    )
                });
            files.push(detected.map(|language| (path.clone(), language)));
            continue;
        }
        // Only ignore files that are part of the repository, so results don't depend on the local setup.
        let walk = ignore::WalkBuilder::new(path)
            .require_git(false)
            .git_global(false)
            .git_exclude(false)
            .add_custom_ignore_filename(".mdslwignore")
            .sort_by_file_name(Ord::cmp)
            .build();
        for entry in walk {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    files.push(Err(error.into()));
                    continue;
                }
            };
            if !entry
                .file_type()
                .is_some_and(|file_type| file_type.is_file())
            {
                continue;
            }
            let Some(detected) = language::for_path(entry.path()) else {
                continue;
            };
            if language.is_none_or(|language| language.name() == detected.name()) {
                files.push(Ok((entry.into_path(), detected)));
            }
        }
    }
    files
}
