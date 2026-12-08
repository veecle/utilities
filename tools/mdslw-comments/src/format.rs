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

    /// Whether the block is on a single line in the source.
    single_line: bool,

    /// The text of each line after its marker.
    lines: Vec<&'a str>,
}

impl Block<'_> {
    /// The Markdown of the block's comments, if they have any to format.
    ///
    /// The space separating each line's text from its marker, if any, is stripped from the Markdown.
    fn markdown(&self) -> Option<Markdown> {
        let kept = match self.kind {
            Kind::Line { .. } => self.lines.len(),
            // Block tags such as `@param` aren't Markdown, so they and everything after them are kept as they are.
            Kind::Jsdoc => self
                .lines
                .iter()
                .position(|line| line.trim_start().starts_with('@'))
                .unwrap_or(self.lines.len()),
        };
        let lines: Vec<_> = self.lines[..kept]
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
            kept,
        })
    }

    /// The source text of the block with `lines` as the text of its lines after their marker.
    fn render(&self, lines: &[String]) -> String {
        match self.kind {
            Kind::Line { marker } => {
                let separator = format!("\n{}", self.indent);
                lines
                    .iter()
                    .map(|line| format!("{marker}{line}"))
                    .collect::<Vec<_>>()
                    .join(&separator)
            }
            Kind::Jsdoc => match lines {
                [line] if self.single_line => format!("/**{line} */"),
                _ => {
                    let mut rendered = "/**".to_owned();
                    for line in lines {
                        rendered.push_str(&format!("\n{} *{line}", self.indent));
                    }
                    rendered.push_str(&format!("\n{} */", self.indent));
                    rendered
                }
            },
        }
    }
}

struct Markdown {
    /// Number of empty lines before `body`.
    leading: usize,

    body: String,

    /// Number of empty lines after `body`.
    trailing: usize,

    /// Index of the first of the block's lines that are kept as they are.
    kept: usize,
}

/// The text of each line of the JSDoc comment `comment` after its `*` marker.
///
/// The opening `/**` and closing `*/` lines only count if they hold text besides those markers.
/// Fails if a line inside the comment doesn't start with `*`.
fn jsdoc_lines(comment: &str) -> Option<Vec<&str>> {
    let inner = comment.strip_prefix("/**")?.strip_suffix("*/")?;
    // A `*` doubling the one of the closing `*/`.
    let inner = inner.strip_suffix('*').unwrap_or(inner);
    let mut parts = inner.split('\n');
    let first = parts.next()?.trim_end();
    let Some(last) = parts.next_back() else {
        return Some(vec![first]);
    };
    let mut lines = Vec::new();
    if !first.is_empty() {
        lines.push(first);
    }
    for part in parts {
        lines.push(part.trim_start().strip_prefix('*')?);
    }
    let last = last.trim();
    if !last.is_empty() {
        let last = last.strip_prefix('*')?;
        if !last.is_empty() {
            lines.push(last);
        }
    }
    Some(lines)
}

/// Splits the `comments` of `source` into blocks.
///
/// Comments sharing a line with code aren't part of any block.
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
                        block.single_line = false;
                        block.lines.push(text);
                    }
                    _ => blocks.push(Block {
                        range: comment.range,
                        indent,
                        kind: comment.kind,
                        single_line: true,
                        lines: vec![text],
                    }),
                }
            }
            Kind::Jsdoc => {
                let rest_of_line = source[comment.range.end..].split('\n').next();
                if rest_of_line.is_some_and(|rest| !rest.trim().is_empty()) {
                    continue;
                }
                let text = &source[comment.range.clone()];
                let Some(lines) = jsdoc_lines(text) else {
                    continue;
                };
                blocks.push(Block {
                    range: comment.range,
                    indent,
                    kind: comment.kind,
                    single_line: !text.contains('\n'),
                    lines,
                });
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
        let lines: Vec<_> = std::iter::repeat_n("", markdown.leading)
            .chain(formatted.trim_matches('\n').split('\n'))
            .chain(std::iter::repeat_n("", markdown.trailing))
            .map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!(" {line}")
                }
            })
            .chain(
                block.lines[markdown.kept..]
                    .iter()
                    .map(|&line| line.to_owned()),
            )
            .collect();
        result.push_str(&source[end..block.range.start]);
        result.push_str(&block.render(&lines));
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

    use super::{blocks, format, jsdoc_lines};
    use crate::language::{Kind, Language, by_name, comments};

    fn rust() -> &'static dyn Language {
        by_name("rust").unwrap()
    }

    /// Formats `source` by splitting each block's Markdown into one word per line.
    fn split_words(source: &str) -> String {
        split_words_in(rust(), source)
    }

    /// Formats `source` in `language` by splitting each block's Markdown into one word per line.
    fn split_words_in(language: &dyn Language, source: &str) -> String {
        format(language, source, |bodies| {
            Ok(bodies.iter().map(|body| body.replace(' ', "\n")).collect())
        })
        .unwrap()
        .source
    }

    #[test]
    fn splits_jsdoc_into_lines() {
        assert_eq!(jsdoc_lines("/** a */"), Some(vec![" a"]));
        assert_eq!(jsdoc_lines("/**a*/"), Some(vec!["a"]));
        assert_eq!(
            jsdoc_lines("/**\n * a\n *\n *  b\n */"),
            Some(vec![" a", "", "  b"]),
        );
        assert_eq!(jsdoc_lines("/** a\n   * b */"), Some(vec![" a", " b"]));
        assert_eq!(jsdoc_lines("/**\n * a\n **/"), Some(vec![" a"]));
        assert_eq!(jsdoc_lines("/** a **/"), Some(vec![" a"]));
        assert_eq!(jsdoc_lines("/**\n * a\n * b **/"), Some(vec![" a", " b"]));
        assert_eq!(jsdoc_lines("/**\n a\n */"), None);
        assert_eq!(jsdoc_lines("/**\n * a\n b */"), None);
    }

    #[test]
    fn formats_jsdoc() {
        let typescript = by_name("typescript").unwrap();
        let source = indoc! {"
            /** a */
            /** b c */
            class C {
              /**
               * d e
               *
               * f
               */
              g() {}

              /** h i
               * j */
              k() {}
            }
        "};
        let expected = indoc! {"
            /** a */
            /**
             * b
             * c
             */
            class C {
              /**
               * d
               * e
               *
               * f
               */
              g() {}

              /**
               * h
               * i
               * j
               */
              k() {}
            }
        "};
        assert_eq!(split_words_in(typescript, source), expected);
    }

    #[test]
    fn keeps_jsdoc_tags() {
        let typescript = by_name("typescript").unwrap();
        let source = indoc! {"
            /**
             * a b
             *
             * @param x c d
             *   e f
             *@returns g h
             */
            /** @deprecated i j */
        "};
        let expected = indoc! {"
            /**
             * a
             * b
             *
             * @param x c d
             *   e f
             *@returns g h
             */
            /** @deprecated i j */
        "};
        assert_eq!(split_words_in(typescript, source), expected);
    }

    #[test]
    fn keeps_jsdoc_sharing_a_line_with_code() {
        let typescript = by_name("typescript").unwrap();
        let source = indoc! {"
            f(/** a b */ x);
            /** c d */ let y;
            let z; /** e f */
        "};
        assert_eq!(split_words_in(typescript, source), source);
    }

    #[test]
    fn splits_blocks_at_directives() {
        let typescript = by_name("typescript").unwrap();
        let source = indoc! {"
            // a b
            // eslint-disable-next-line c -- d e
            // f g
            let x;
        "};
        let expected = indoc! {"
            // a
            // b
            // eslint-disable-next-line c -- d e
            // f
            // g
            let x;
        "};
        assert_eq!(split_words_in(typescript, source), expected);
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

        let typescript = by_name("typescript").unwrap();
        let source = indoc! {"
            /**
             * a b
             *c d
             */
        "};
        let expected = indoc! {"
            /**
             * a
             * b
             * c
             * d
             */
        "};
        assert_eq!(split_words_in(typescript, source), expected);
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

        let nix = by_name("nix").unwrap();
        let source = indoc! {"
            # a b
            #c d
            # e f
        "};
        let expected = indoc! {"
            # a
            # b
            #c d
            # e
            # f
        "};
        assert_eq!(split_words_in(nix, source), expected);

        let typescript = by_name("typescript").unwrap();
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
        assert_eq!(split_words_in(typescript, source), expected);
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
