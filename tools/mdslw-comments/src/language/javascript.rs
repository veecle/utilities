use tree_sitter::Node;

use super::{Comment, Kind, Language, spaced};

/// JSDoc comments (`/** ... */`) and plain `//` comments.
///
/// Other block comments, `///` comments such as triple-slash directives, `//` comments whose text isn't separated from the marker by a space, and `//` comments holding tool directives such as `eslint-disable-next-line` are left alone.
pub struct JavaScript;

/// TypeScript, see [`JavaScript`].
pub struct TypeScript;

/// TypeScript with JSX, see [`JavaScript`].
pub struct Tsx;

impl Language for JavaScript {
    fn name(&self) -> &'static str {
        "javascript"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["js", "mjs", "cjs", "jsx"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_javascript::LANGUAGE.into()
    }

    fn comment(&self, node: Node<'_>, source: &str) -> Option<Comment> {
        comment(node, source)
    }
}

impl Language for TypeScript {
    fn name(&self) -> &'static str {
        "typescript"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["ts", "mts", "cts"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }

    fn comment(&self, node: Node<'_>, source: &str) -> Option<Comment> {
        comment(node, source)
    }
}

impl Language for Tsx {
    fn name(&self) -> &'static str {
        "tsx"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["tsx"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    }

    fn comment(&self, node: Node<'_>, source: &str) -> Option<Comment> {
        comment(node, source)
    }
}

/// Starts of `//` comment text that make the comment a directive to a tool rather than prose.
const DIRECTIVES: &[&str] = &[
    "#",
    "@",
    "biome-ignore",
    "c8 ",
    "cspell:",
    "deno-fmt-ignore",
    "deno-lint-ignore",
    "dprint-ignore",
    "eslint-",
    "istanbul ",
    "oxlint-",
    "prettier-ignore",
    "v8 ",
];

/// The comment `node` is, if it is one to format.
fn comment(node: Node<'_>, source: &str) -> Option<Comment> {
    if node.kind() != "comment" {
        return None;
    }
    let text = &source[node.byte_range()];
    let kind = if text.starts_with("/**") && !text.starts_with("/***") && text != "/**/" {
        Kind::Jsdoc
    } else if let Some(rest) = text.strip_prefix("//")
        && spaced(rest)
        && !DIRECTIVES
            .iter()
            .any(|directive| rest.trim_start().starts_with(directive))
    {
        Kind::Line { marker: "//" }
    } else {
        return None;
    };
    let text = text.trim_end_matches(['\r', '\n']);
    Some(Comment {
        range: node.start_byte()..node.start_byte() + text.len(),
        kind,
    })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::{JavaScript, Tsx, TypeScript};
    use crate::language::{Kind, Language, Position};

    const PLAIN: Kind = Kind::Line { marker: "//" };

    /// The comments in `source`.
    fn comments<'a>(language: &dyn Language, source: &'a str) -> Vec<&'a str> {
        found(language, source)
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }

    /// The comments in `source`, as their kind and text.
    fn found<'a>(language: &dyn Language, source: &'a str) -> Vec<(Kind, &'a str)> {
        let found = crate::language::comments(language, source).unwrap();
        assert_eq!(found.skipped, []);
        found
            .comments
            .into_iter()
            .map(|comment| (comment.kind, &source[comment.range]))
            .collect()
    }

    #[test]
    fn finds_jsdoc_comments() {
        let source = indoc! {"
            /** Single line. */
            /**
             * Multiple lines.
             */
            function f() {
              /** Indented. */
              return 1; /** Trailing. */
            }
            /** Last. */"};
        assert_eq!(
            comments(&JavaScript, source),
            [
                "/** Single line. */",
                "/**\n * Multiple lines.\n */",
                "/** Indented. */",
                "/** Trailing. */",
                "/** Last. */",
            ],
        );
    }

    #[test]
    fn finds_line_comments() {
        let source = indoc! {"
            // Plain.
            //
            function f() {
              // Indented.
              return 1; // Trailing.
            }
            // Last."};
        assert_eq!(
            found(&JavaScript, source),
            [
                (PLAIN, "// Plain."),
                (PLAIN, "//"),
                (PLAIN, "// Indented."),
                (PLAIN, "// Trailing."),
                (PLAIN, "// Last."),
            ],
        );
    }

    #[test]
    fn finds_comments_in_typescript() {
        let source = indoc! {"
            /** A type. */
            // A comment.
            type T = { a: number };
        "};
        assert_eq!(
            comments(&TypeScript, source),
            ["/** A type. */", "// A comment."]
        );
        let source = indoc! {"
            /** A component. */
            // A comment.
            const C = (): JSX.Element => <div />;
        "};
        assert_eq!(
            comments(&Tsx, source),
            ["/** A component. */", "// A comment."]
        );
    }

    #[test]
    fn ignores_directives() {
        let source = indoc! {"
            // eslint-disable-next-line no-console -- A reason. Another.
            //eslint-disable-line
            // @ts-expect-error A reason.
            // prettier-ignore
            // c8 ignore next
            // istanbul ignore next
            // v8 ignore next
            // deno-lint-ignore no-explicit-any
            // deno-fmt-ignore
            // biome-ignore lint: A reason.
            // oxlint-disable-next-line
            // #region Name
            //# sourceMappingURL=a.js.map
        "};
        assert_eq!(comments(&TypeScript, source), Vec::<&str>::new());
    }

    #[test]
    fn ignores_comments_without_space() {
        let source = indoc! {"
            //Plain.
            //foo();
            const a = 1;
        "};
        assert_eq!(comments(&JavaScript, source), Vec::<&str>::new());
    }

    #[test]
    fn ignores_lookalikes() {
        let source = indoc! {r#"
            /// <reference types="node" />
            /// Three slashes.
            /* Block. // In a block comment. */
            /*** Banner. ***/
            /**/
            const a = "/** In a string. */ // In a string.";
            const b = `
            /** In a template string. */
            // In a template string.
            `;
            const c = /\/** In a regex. *\//;
        "#};
        assert_eq!(comments(&JavaScript, source), Vec::<&str>::new());
    }

    #[test]
    fn skips_unparsed_source() {
        let source = indoc! {"
            /** Before. */
            function f() {
              return ) 1;
              // After.
            }
        "};
        let found = crate::language::comments(&TypeScript, source).unwrap();
        let comments: Vec<_> = found
            .comments
            .into_iter()
            .map(|comment| &source[comment.range])
            .collect();
        assert_eq!(comments, ["/** Before. */", "// After."]);
        assert_eq!(
            found.skipped,
            [Position {
                line: 3,
                column: 10
            }..Position {
                line: 3,
                column: 11
            }]
        );
    }
}
