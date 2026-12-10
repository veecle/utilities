//! Formatting the comments of a source file as Markdown.

use std::ops::Range;

use crate::language::{self, Comment, Kind, Language, Position};

/// The lines of a comment, or of consecutive single-line comments with the same marker and indentation.
#[derive(Debug, PartialEq, Eq)]
struct Block<'a> {
    /// Byte range from the start of the first comment to the end of the last comment, excluding its line break.
    range: Range<usize>,

    /// What precedes the first comment on its line.
    indent: &'a str,

    kind: Kind,

    /// The text of each line after its marker.
    lines: Vec<&'a str>,
}

impl Block<'_> {
    /// The Markdown of the block's comments, if they have any to format.
    ///
    /// The space separating each line's text from its marker, if any, is stripped from the Markdown.
    fn markdown(&self) -> Option<Markdown> {
        let lines: Vec<_> = self
            .lines
            .iter()
            .map(|line| line.strip_prefix(' ').unwrap_or(line))
            .collect();
        // Leading and trailing empty lines are kept as they are, as mdslw would drop them.
        let start = lines.iter().position(|line| !line.is_empty())?;
        let end = lines.iter().rposition(|line| !line.is_empty())? + 1;
        Some(Markdown {
            leading: start,
            body: lines[start..end].join("\n"),
            trailing: lines.len() - end,
        })
    }

    /// The source text of the block with `lines` as its comments' text.
    fn render(&self, lines: impl IntoIterator<Item = String>) -> String {
        match self.kind {
            Kind::Line { marker } => {
                let separator = format!("\n{}", self.indent);
                lines
                    .into_iter()
                    .map(|line| {
                        if line.is_empty() {
                            marker.to_owned()
                        } else {
                            format!("{marker} {line}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(&separator)
            }
        }
    }
}

struct Markdown {
    /// Number of empty lines before `body`.
    leading: usize,

    body: String,

    /// Number of empty lines after `body`.
    trailing: usize,
}

/// Splits the `comments` of `source` into blocks.
///
/// Comments following code on the same line aren't part of any block.
fn blocks(source: &str, comments: Vec<Comment>) -> Vec<Block<'_>> {
    let mut blocks = Vec::<Block<'_>>::new();
    for comment in comments {
        let line_start = source[..comment.range.start]
            .rfind('\n')
            .map_or(0, |line_break| line_break + 1);
        let indent = &source[line_start..comment.range.start];
        if !indent
            .chars()
            .all(|character| character == ' ' || character == '\t')
        {
            continue;
        }
        match comment.kind {
            Kind::Line { marker } => {
                let text = &source[comment.range.start + marker.len()..comment.range.end];
                match blocks.last_mut() {
                    Some(block)
                        if block.kind == comment.kind
                            && block.indent == indent
                            && source.get(block.range.end..line_start) == Some("\n") =>
                    {
                        block.range.end = comment.range.end;
                        block.lines.push(text);
                    }
                    _ => blocks.push(Block {
                        range: comment.range,
                        indent,
                        kind: comment.kind,
                        lines: vec![text],
                    }),
                }
            }
        }
    }
    blocks
}

/// A source file with formatted comments.
#[derive(Debug)]
pub struct Formatted {
    pub source: String,

    /// The parts of the source that failed to parse, whose comments were left alone.
    pub skipped: Vec<Range<Position>>,
}

/// Formats the comments of `source` with `format_markdown`.
///
/// `format_markdown` is called once with the Markdown of all blocks, and has to return their formatted Markdown in the same order.
pub fn format(
    language: &dyn Language,
    source: &str,
    format_markdown: impl FnOnce(&[String]) -> anyhow::Result<Vec<String>>,
) -> anyhow::Result<Formatted> {
    let found = language::comments(language, source)?;
    let blocks: Vec<_> = blocks(source, found.comments)
        .into_iter()
        .filter_map(|block| block.markdown().map(|markdown| (block, markdown)))
        .collect();
    if blocks.is_empty() {
        return Ok(Formatted {
            source: source.to_owned(),
            skipped: found.skipped,
        });
    }

    let bodies: Vec<_> = blocks
        .iter()
        .map(|(_, markdown)| markdown.body.clone())
        .collect();
    let formatted = format_markdown(&bodies)?;
    anyhow::ensure!(
        formatted.len() == blocks.len(),
        "expected {} blocks of formatted Markdown, got {}",
        blocks.len(),
        formatted.len(),
    );

    let mut result = String::with_capacity(source.len());
    let mut end = 0;
    for ((block, markdown), formatted) in blocks.iter().zip(formatted) {
        let lines = std::iter::repeat_n(String::new(), markdown.leading)
            .chain(formatted.trim_matches('\n').split('\n').map(str::to_owned))
            .chain(std::iter::repeat_n(String::new(), markdown.trailing));
        result.push_str(&source[end..block.range.start]);
        result.push_str(&block.render(lines));
        end = block.range.end;
    }
    result.push_str(&source[end..]);
    Ok(Formatted {
        source: result,
        skipped: found.skipped,
    })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::{blocks, format};
    use crate::language::{Kind, by_name, comments};

    fn rust() -> &'static dyn crate::language::Language {
        by_name("rust").unwrap()
    }

    /// Formats `source` by splitting each block's Markdown into one word per line.
    fn split_words(source: &str) -> String {
        format(rust(), source, |bodies| {
            Ok(bodies.iter().map(|body| body.replace(' ', "\n")).collect())
        })
        .unwrap()
        .source
    }

    #[test]
    fn groups_lines_into_blocks() {
        let source = indoc! {"
            //! Inner.
            /// Outer.
            ///
            /// More.
            // Plain.
            //
            // More plain.
            fn f() {} /// Trailing.
            /// After code.

            /// After a blank line.
                /// Indented.
        "};
        let comments = comments(rust(), source).unwrap().comments;
        let lines: Vec<_> = blocks(source, comments)
            .into_iter()
            .map(|block| (block.indent, block.kind, block.lines))
            .collect();
        let inner = Kind::Line { marker: "//!" };
        let outer = Kind::Line { marker: "///" };
        let plain = Kind::Line { marker: "//" };
        assert_eq!(
            lines,
            [
                ("", inner, vec![" Inner."]),
                ("", outer, vec![" Outer.", "", " More."]),
                ("", plain, vec![" Plain.", "", " More plain."]),
                ("", outer, vec![" After code."]),
                ("", outer, vec![" After a blank line."]),
                ("    ", outer, vec![" Indented."]),
            ],
        );
    }

    #[test]
    fn formats_blocks() {
        let source = indoc! {"
            //! a b
            mod m {
                /// c
                ///
                /// d e
                fn f() {
                    // f g
                }
            }
        "};
        let expected = indoc! {"
            //! a
            //! b
            mod m {
                /// c
                ///
                /// d
                /// e
                fn f() {
                    // f
                    // g
                }
            }
        "};
        assert_eq!(split_words(source), expected);
    }

    #[test]
    fn adds_missing_space_after_marker() {
        let source = indoc! {"
            /// a b
            ///c d
        "};
        let expected = indoc! {"
            /// a
            /// b
            /// c
            /// d
        "};
        assert_eq!(split_words(source), expected);
    }

    #[test]
    fn splits_blocks_at_plain_comments_without_space_after_marker() {
        let source = indoc! {"
            // a b
            //c d
            // e f
        "};
        let expected = indoc! {"
            // a
            // b
            //c d
            // e
            // f
        "};
        assert_eq!(split_words(source), expected);
    }

    #[test]
    fn keeps_leading_and_trailing_empty_lines() {
        let source = indoc! {"
            ///
            /// a b
            ///
        "};
        let expected = indoc! {"
            ///
            /// a
            /// b
            ///
        "};
        assert_eq!(split_words(source), expected);
    }

    #[test]
    fn skips_empty_blocks() {
        let source = indoc! {"
            ///
            ///
            fn f() {}"};
        let formatted = format(rust(), source, |bodies| {
            assert!(bodies.is_empty());
            Ok(Vec::new())
        });
        assert_eq!(formatted.unwrap().source, source);
    }

    #[test]
    fn keeps_end_of_file() {
        assert_eq!(split_words("/// a b"), "/// a\n/// b");
        assert_eq!(split_words("/// a b\n\n"), "/// a\n/// b\n\n");
    }
}
