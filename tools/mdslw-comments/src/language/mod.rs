//! The languages whose doc comments can be formatted, and finding those comments in their source.

mod rust;

use std::ops::Range;
use std::path::Path;

use anyhow::Context;
use tree_sitter::{Node, Parser, Point};

/// A doc comment.
#[derive(Debug, PartialEq, Eq)]
pub struct DocComment {
    /// Byte range of the comment, excluding the line break ending it.
    pub range: Range<usize>,

    pub kind: Kind,
}

/// The kinds of doc comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A single-line comment starting with `marker`, such as `///`.
    Line { marker: &'static str },
}

/// A language with a tree-sitter grammar and doc comments.
pub trait Language: Sync {
    /// The name to select the language with on the command line.
    fn name(&self) -> &'static str;

    /// File extensions of the language's source files, without the leading `.`.
    fn extensions(&self) -> &'static [&'static str];

    fn grammar(&self) -> tree_sitter::Language;

    /// The doc comment `node` is, if it is one.
    fn doc_comment(&self, node: Node<'_>, source: &str) -> Option<DocComment>;
}

pub static LANGUAGES: &[&dyn Language] = &[&rust::Rust];

pub fn by_name(name: &str) -> anyhow::Result<&'static dyn Language> {
    LANGUAGES
        .iter()
        .copied()
        .find(|language| language.name() == name)
        .with_context(|| {
            let names: Vec<_> = LANGUAGES.iter().map(|language| language.name()).collect();
            format!(
                "unknown language `{name}`, expected one of: {}",
                names.join(", ")
            )
        })
}

pub fn for_path(path: &Path) -> Option<&'static dyn Language> {
    let extension = path.extension()?.to_str()?;
    LANGUAGES
        .iter()
        .copied()
        .find(|language| language.extensions().contains(&extension))
}

/// The doc comments found in a source file.
#[derive(Debug, Default)]
pub struct DocComments {
    /// The doc comments, in order.
    pub comments: Vec<DocComment>,

    /// The parts of the source that failed to parse, in order.
    ///
    /// Doc comments within these parts are left out, rather than guessing which of their text is comments.
    pub skipped: Vec<Range<Position>>,
}

/// A position in a source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// 1-based line number.
    pub line: usize,

    /// 1-based column, in bytes.
    pub column: usize,
}

impl std::fmt::Display for Position {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// The doc comments in `source`.
pub fn doc_comments(language: &dyn Language, source: &str) -> anyhow::Result<DocComments> {
    let mut parser = Parser::new();
    parser
        .set_language(&language.grammar())
        .context("failed to load the grammar")?;
    let tree = parser.parse(source, None).context("failed to parse")?;

    let mut result = DocComments::default();
    preorder(tree.root_node(), |node| {
        // Missing nodes are empty, so skipping them doesn't skip any doc comments.
        if node.is_missing() {
            return false;
        }
        if node.is_error() {
            result
                .skipped
                .push(position(node.start_position())..position(node.end_position()));
            return false;
        }
        if let Some(comment) = language.doc_comment(node, source) {
            result.comments.push(comment);
        }
        true
    });
    Ok(result)
}

/// The 1-based position of a tree-sitter `point`.
fn position(point: Point) -> Position {
    Position {
        line: point.row + 1,
        column: point.column + 1,
    }
}

/// Calls `visit` on `root` and its descendants, in source order.
///
/// The descendants of a node are skipped if `visit` returns `false` for it.
fn preorder<'tree>(root: Node<'tree>, mut visit: impl FnMut(Node<'tree>) -> bool) {
    let mut cursor = root.walk();
    loop {
        if visit(cursor.node()) && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}
