use tree_sitter::Node;

use super::{Comment, Kind, Language, spaced};

/// Line comments: `///` and `//!` doc comments, and plain `//` comments.
///
/// Block comments, `#[doc = "..."]` attributes, and plain comments whose text isn't separated from the marker by a space are left alone.
pub struct Rust;

impl Language for Rust {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    fn comment(&self, node: Node<'_>, source: &str) -> Option<Comment> {
        if node.kind() != "line_comment" {
            return None;
        }
        let marker = if node.child_by_field_name("doc").is_none() {
            if !spaced(&source[node.byte_range()]["//".len()..]) {
                return None;
            }
            "//"
        } else if node.child_by_field_name("outer").is_some() {
            "///"
        } else {
            "//!"
        };
        // Doc comment nodes include the line break ending the comment.
        let text = &source[node.byte_range()];
        let text = text.strip_suffix('\n').unwrap_or(text);
        Some(Comment {
            range: node.start_byte()..node.start_byte() + text.len(),
            kind: Kind::Line { marker },
        })
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::Rust;
    use crate::language::{Kind, Position, comments};

    const OUTER: Kind = Kind::Line { marker: "///" };
    const INNER: Kind = Kind::Line { marker: "//!" };
    const PLAIN: Kind = Kind::Line { marker: "//" };

    /// The comments in `source`, as their kind and text.
    fn found(source: &str) -> Vec<(Kind, &str)> {
        let found = comments(&Rust, source).unwrap();
        assert_eq!(found.skipped, []);
        found
            .comments
            .into_iter()
            .map(|comment| (comment.kind, &source[comment.range]))
            .collect()
    }

    #[test]
    fn finds_comments() {
        let source = indoc! {"
            //! Inner.

            /// Outer.
            ///
            fn f() {}
                /// Indented.
            // Plain.
            //
            struct S;"};
        assert_eq!(
            found(source),
            [
                (INNER, "//! Inner."),
                (OUTER, "/// Outer."),
                (OUTER, "///"),
                (OUTER, "/// Indented."),
                (PLAIN, "// Plain."),
                (PLAIN, "//"),
            ],
        );
    }

    #[test]
    fn ignores_plain_comments_without_space() {
        let source = indoc! {"
            //Plain.
            //// Four slashes.
            fn f() {}
        "};
        assert_eq!(found(source), []);
    }

    #[test]
    fn finds_comment_at_end_of_file() {
        assert_eq!(found("/// Last."), [(OUTER, "/// Last.")]);
        assert_eq!(found("// Last."), [(PLAIN, "// Last.")]);
    }

    #[test]
    fn ignores_lookalikes() {
        let source = indoc! {r####"
            /* /// In a block comment.
                /* // Nested. */
            */
            /** Block doc comment. */
            const A: &str = "
            /// In a string.
            ";
            const B: &str = r#"
            // In a raw string.
            "#;
            fn f() {}
        "####};
        assert_eq!(found(source), []);
    }

    #[test]
    fn skips_unparsed_source() {
        let source = indoc! {"
            /// Before.
            fn f() {}
            fn g() -> impl A + for<'a> B<'a> {}
            /// After.
            fn h() {}
        "};
        let found = comments(&Rust, source).unwrap();
        let comments: Vec<_> = found
            .comments
            .into_iter()
            .map(|comment| &source[comment.range])
            .collect();
        assert_eq!(comments, ["/// Before.", "/// After."]);
        assert_eq!(
            found.skipped,
            [Position {
                line: 3,
                column: 18
            }..Position {
                line: 3,
                column: 33
            }]
        );
    }
}
