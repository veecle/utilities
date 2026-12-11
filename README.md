# Veecle utilities

Shared development tooling for Veecle repositories: formatters and linters enforcing parts of the [Veecle style guide][style-guide], provided to each repository through its Nix flake.

If a repository's contributing guidelines linked you here, this document describes how that tooling works for you as a contributor.
The style guide is the source of the rules themselves, this repository only enforces them.

To add this tooling to a repository, see [`ADOPTING.md`](ADOPTING.md).
To work on this repository itself, see [`CONTRIBUTING.md`](CONTRIBUTING.md).

[style-guide]: https://github.com/veecle/style-guide

## Quick reference

```sh
# Enter the development shell, which provides all the tools below.
nix develop

# Run all checks, the same ones CI runs.
nix flake check

# Configure `jj fix` with the formatters the checks use (for `jj` users).
nix run .#setup-jj-fix
```

| Check                  | Covers                                                    | Fix it with (in the development shell)        |
|------------------------|-----------------------------------------------------------|-----------------------------------------------|
| `mdslw`                | `*.md` files                                              | `mdslw --mode=format .`                       |
| `mdslw-<language>`     | Comments of the [supported languages](#comment-languages) | `mdslw-comments .`                            |
| `alejandra`            | `*.nix` files                                             | `alejandra .`                                 |
| `deadnix`              | `*.nix` files                                             | `deadnix --edit`, then review what it removed |
| `editorconfig-checker` | All files, if the repository has an `.editorconfig`       | By hand, see [below](#editorconfig)           |
| `tombi-format`         | `*.toml` files                                            | `tombi format`                                |
| `tombi-lint`           | `*.toml` files                                            | `tombi lint`, then fix what it reports        |
| `yamllint`             | `*.yaml` and `*.yml` files                                | By hand, `yamllint .` lists the problems      |
| `package-<name>`       | Building the `<name>` package                             | Fix the build of the package                  |
| `app-<name>`           | Building the `<name>` app                                 | Fix the build of the app                      |

A check is only added if the repository has something for it to cover, and a repository may add checks of its own besides these.
With `jj` set up as [below](#jj-fix), `jj fix` runs all the formatters.

## Running the checks

`nix flake check` builds every check, the same as CI.
To run a single one, build it directly, e.g. `nix build .#checks.x86_64-linux.mdslw` (with your system in place of `x86_64-linux`).

Nix only sees files tracked by git, so `git add` new files before running the checks.
With `jj`, running any `jj` command (such as `jj status`) does this.

## `jj fix`

If you use [`jj`](https://jj-vcs.github.io/jj/), `nix run .#setup-jj-fix` configures [`jj fix`][jj-fix] in your clone with the same formatters the checks use.
It shows the `jj config set --repo` commands it will run and asks for confirmation first.
After that, `jj fix` formats the files changed in your mutable revisions.

- Run `jj fix` from inside the development shell, as it finds the formatters on `PATH`.
- Rerun `nix run .#setup-jj-fix` when a repository gains new formatters, e.g. after updating this repository's input.
- The setup only adds or overwrites entries; if a formatter is renamed or removed, delete its stale entry with `jj config unset --repo fix.tools.<name>`.

[jj-fix]: https://jj-vcs.github.io/jj/latest/config/#code-formatting-and-other-file-content-transformations

## One sentence per line

Markdown files and code comments are written [one sentence per line][markdown-style], which [`mdslw`][mdslw] (the MarkDown Sentence Line Wrapper) enforces.

Lines are never wrapped by length, only after the end of each sentence, so a long sentence stays on a single line.
To reflow existing text into this style, run the formatters, rather than splitting lines by hand.

[markdown-style]: https://github.com/veecle/style-guide/blob/main/src/markdown.md
[mdslw]: https://github.com/razziel89/mdslw

### Comment languages

`mdslw-comments` applies `mdslw` to code comments, treating their text as Markdown.
It covers these languages and comments, with a check named after each language:

| Language   | Check              | Comments                  |
|------------|--------------------|---------------------------|
| JavaScript | `mdslw-javascript` | JSDoc (`/** */`) and `//` |
| Nix        | `mdslw-nix`        | `#`                       |
| Rust       | `mdslw-rust`       | `///`, `//!` and `//`     |
| TypeScript | `mdslw-typescript` | JSDoc (`/** */`) and `//` |

Comments sharing a line with code, plain comments lacking a space after their marker, and other block comments are left alone.
So are comments holding tool directives, such as `// eslint-disable-next-line` or `/// <reference />`, which also split the surrounding comments into separate blocks.
Syntax within comments that isn't Markdown, such as JSDoc block tags like `@param`, is left alone together with everything after it.
It parses the source files to find them.
Code it fails to parse, such as syntax its grammar doesn't support, is skipped with a warning, and the comments in the rest of the file are still formatted.

### Sentence boundaries

`mdslw` detects the end of a sentence as a `.`, `!` or `?` followed by a space.
Common abbreviations such as "e.g." are recognized and don't end a sentence.
It doesn't look through surrounding syntax, so a few habits keep its wrapping correct:

- Keep the punctuation ending a sentence outside of syntax enclosing the whole sentence.
  Write `(Foo bar).`, `"Foo bar".` and `**Foo bar**.` rather than `(Foo bar.)`, `"Foo bar."` or `**Foo bar.**`, as otherwise the sentence is never broken.
- Use headings rather than bold sentence fragments starting a paragraph, as `**Fragment.**` wraps badly.

### Opting out

Where a line must not be wrapped:

- Wrap a region in `<!-- mdslw-ignore-start -->` and `<!-- mdslw-ignore-end -->` to leave it unformatted.
  `<!-- prettier-ignore-start -->` and `<!-- prettier-ignore-end -->` work as well.
- Replace a space with a non-breaking space to prevent a line break at that position.

Where whole files must not be formatted, such as copies of released files, list them in an `.mdslwignore` file, which uses the `.gitignore` syntax.
The checks and searching directories with `mdslw` and `mdslw-comments` skip them.
`jj fix` still formats them when they change, as does naming them directly on the command line.

A repository can also change the settings with `.mdslw.toml` files, which apply to the files in and below their directory.
They are merged on top of the [shared settings](nix/packages/mdslw/defaults.toml), so they only contain the settings that differ.
See [`mdslw`'s documentation][mdslw] for the available settings.

## EditorConfig

Repositories with an [`.editorconfig`](https://editorconfig.org/) at their root check that all files follow it with [`editorconfig-checker`][editorconfig-checker], e.g. that [text files end with a newline][text-files].
It only reports violations, so [configure EditorConfig support in your editor](https://editorconfig.org/#download) to follow the settings automatically, and fix what remains by hand.

Where a file must not follow the settings:

- Add a section to `.editorconfig` for its path, setting the affected properties to `unset`.
- Exclude it in `.editorconfig-checker.json` at the repository root, which also configures which of the checks `editorconfig-checker` runs.
- Add an `editorconfig-checker-disable-line` comment on a line, or `editorconfig-checker-disable-file` on the first line of the file.
  These markers take effect wherever the text appears on such a line, even when only quoted, as on the line above.

See [`editorconfig-checker`'s documentation][editorconfig-checker] for the available settings.

[editorconfig-checker]: https://github.com/editorconfig-checker/editorconfig-checker
[text-files]: https://github.com/veecle/style-guide/blob/main/src/introduction.md#text-files

## Nix formatting and linting

Nix files are formatted with [`alejandra`](https://github.com/kamadorueda/alejandra).
In most repositories `nix fmt` runs it on the whole repository, but repositories may configure `nix fmt` to run a different formatter.

[`deadnix`](https://github.com/astro/deadnix) reports unused bindings and function arguments.
`deadnix --edit` removes them, but check the result, as an unused binding can be a sign of a mistake rather than something to delete.
A `# deadnix: skip` comment exempts the bindings on the line following it.

## TOML formatting and linting

TOML files are formatted and linted with [`tombi`](https://tombi-toml.github.io/tombi/), which validates them against the schemas it knows for them, such as `Cargo.toml`'s.

It runs offline, so the checks give the same result everywhere.
The development shell sets `TOMBI_OFFLINE` and `TOMBI_CACHE_HOME` to make `tombi` use a cache of the schemas the repository needs.
If `tombi` fails to resolve a schema, the repository has to add it to the cache, see [`ADOPTING.md`](ADOPTING.md#tombi).

### Opting out

Files can be excluded with `files.exclude` in the [`tombi` configuration](https://tombi-toml.github.io/tombi/docs/configuration), and formatting or lint rules can be disabled for a file or a single value with [comment directives](https://tombi-toml.github.io/tombi/docs/comment-directive).

## YAML linting

YAML files are linted with [`yamllint`][yamllint], which has no formatter, so fix the reported problems by hand.
The [shared settings](nix/packages/yamllint/defaults.yaml) adjust `yamllint`'s default rules, e.g. not limiting the line length (so comments can be written [one sentence per line](#one-sentence-per-line)), not requiring a `---` document start, and only accepting `true` and `false` as booleans.

To exempt parts of a file, use `# yamllint disable-line rule:<rule>` or `# yamllint disable rule:<rule>` and `# yamllint enable rule:<rule>` comments, see [`yamllint`'s documentation][yamllint-disable].

A repository can change the settings with a `.yamllint` file at its root.
It replaces the shared settings, so it should start with `extends: veecle` to only contain the settings that differ.
See [`yamllint`'s documentation][yamllint-config] for the available settings.

[yamllint]: https://github.com/adrienverge/yamllint
[yamllint-disable]: https://yamllint.readthedocs.io/en/stable/disable_with_comments.html
[yamllint-config]: https://yamllint.readthedocs.io/en/stable/configuration.html
