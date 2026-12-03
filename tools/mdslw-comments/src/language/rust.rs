use tree_sitter::Node;

use super::{DocComment, Kind, Language};

/// `///` and `//!` doc comments.
///
/// Block doc comments and `#[doc = "..."]` attributes are left alone.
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

    fn doc_comment(&self, node: Node<'_>, source: &str) -> Option<DocComment> {
        if node.kind() != "line_comment" {
            return None;
        }
        node.child_by_field_name("doc")?;
        let marker = if node.child_by_field_name("outer").is_some() {
            "///"
        } else {
            "//!"
        };
        // The node includes the line break ending the comment.
        let text = &source[node.byte_range()];
        let text = text.strip_suffix('\n').unwrap_or(text);
        Some(DocComment {
            range: node.start_byte()..node.start_byte() + text.len(),
            kind: Kind::Line { marker },
        })
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::Rust;
    use crate::language::{Kind, Position, doc_comments};

    const OUTER: Kind = Kind::Line { marker: "///" };
    const INNER: Kind = Kind::Line { marker: "//!" };

    /// The doc comments in `source`, as their kind and text.
    fn comments(source: &str) -> Vec<(Kind, &str)> {
        let found = doc_comments(&Rust, source).unwrap();
        assert_eq!(found.skipped, []);
        found
            .comments
            .into_iter()
            .map(|comment| (comment.kind, &source[comment.range]))
            .collect()
    }

    #[test]
    fn finds_doc_comments() {
        let source = indoc! {"
            //! Inner.

            /// Outer.
            ///
            fn f() {}
                /// Indented.
            struct S;"};
        assert_eq!(
            comments(source),
            [
                (INNER, "//! Inner."),
                (OUTER, "/// Outer."),
                (OUTER, "///"),
                (OUTER, "/// Indented."),
            ],
        );
    }

    #[test]
    fn finds_doc_comment_at_end_of_file() {
        assert_eq!(comments("/// Last."), [(OUTER, "/// Last.")]);
    }

    #[test]
    fn ignores_lookalikes() {
        let source = indoc! {r####"
            // Plain.
            //// Not a doc comment.
            /* /// In a block comment.
               /* /// Nested. */
            */
            const A: &str = "
            /// In a string.
            ";
            const B: &str = r#"
            //! In a raw string.
            "#;
            fn f() {}
        "####};
        assert_eq!(comments(source), []);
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
        let found = doc_comments(&Rust, source).unwrap();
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
