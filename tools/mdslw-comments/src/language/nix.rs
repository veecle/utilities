use tree_sitter::Node;

use super::{Comment, Kind, Language, spaced};

/// `#` comments.
///
/// Block comments, and comments whose text isn't separated from the `#` by a space, are left alone.
pub struct Nix;

impl Language for Nix {
    fn name(&self) -> &'static str {
        "nix"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["nix"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_nix::LANGUAGE.into()
    }

    fn comment(&self, node: Node<'_>, source: &str) -> Option<Comment> {
        let text = &source[node.byte_range()];
        if node.kind() != "comment" || !text.strip_prefix('#').is_some_and(spaced) {
            return None;
        }
        Some(Comment {
            range: node.byte_range(),
            kind: Kind::Line { marker: "#" },
        })
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::Nix;
    use crate::language::{Kind, Position};

    const COMMENT: Kind = Kind::Line { marker: "#" };

    /// The comments in `source`, as their kind and text.
    fn comments(source: &str) -> Vec<(Kind, &str)> {
        let found = crate::language::comments(&Nix, source).unwrap();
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
            # Top.
            #
            {
              # Indented.
              a = 1; # Trailing.
            }"};
        assert_eq!(
            comments(source),
            [
                (COMMENT, "# Top."),
                (COMMENT, "#"),
                (COMMENT, "# Indented."),
                (COMMENT, "# Trailing."),
            ],
        );
    }

    #[test]
    fn finds_comment_at_end_of_file() {
        assert_eq!(comments("1\n# Last."), [(COMMENT, "# Last.")]);
    }

    #[test]
    fn ignores_comments_without_space() {
        let source = indoc! {"
            #!/usr/bin/env nix-shell
            #a = 1;
            1
        "};
        assert_eq!(comments(source), []);
    }

    #[test]
    fn ignores_lookalikes() {
        let source = indoc! {"
            /* # In a block comment.
               # Still in it. */
            {
              a = \"
              # In a string.
              \";
              b = ''
                # In an indented string.
              '';
            }
        "};
        assert_eq!(comments(source), []);
    }

    #[test]
    fn skips_unparsed_source() {
        let source = indoc! {"
            # Before.
            {
              a = ) 1;
              # After.
              b = 1;
            }
        "};
        let found = crate::language::comments(&Nix, source).unwrap();
        let comments: Vec<_> = found
            .comments
            .into_iter()
            .map(|comment| &source[comment.range])
            .collect();
        assert_eq!(comments, ["# Before.", "# After."]);
        assert_eq!(
            found.skipped,
            [Position { line: 3, column: 7 }..Position { line: 3, column: 8 }]
        );
    }
}
