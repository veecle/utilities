# Contributing to the utilities

The tooling in this repository applies to itself as well, so the [README](README.md) applies to working on it as for any other repository using it.

## Development

Enter the development shell with `nix develop`, and run all checks with `nix flake check`.
CI runs the checks on both Linux and macOS.

## Layout

- [`flake.nix`](flake.nix) exposes the modules as `flakeModules.<name>` and imports them into this repository's own flake.
- [`nix/modules/`](nix/modules) contains the modules, one file each.
- [`nix/packages/`](nix/packages) contains the packages the modules provide.
- [`nix/utilities.nix`](nix/utilities.nix) contains helpers shared by the modules, such as for selecting the repository's files and defining checks.
- [`tools/`](tools) contains the tools written for the modules, as members of the Cargo workspace at the repository root.
- [`nix/rust-workspace.nix`](nix/rust-workspace.nix) adds the development shell tools, formatter and checks for that workspace to this repository only.
  Its tests, `rustfmt` and `clippy` run as this repository's checks, not as part of the tools' packages, so the repositories using the modules don't run them.

## Adding or changing a module

Changes here reach every repository using it on their next input update, so keep them compatible where possible, and call out breaking changes in the commit message.

When adding a module:

1. Add it to `flakeModules` in [`flake.nix`](flake.nix), which also adds it to the `default` module.
2. Only rely on the importing flake for what all modules may assume, as listed in [`ADOPTING.md`](ADOPTING.md#setup).
3. Only add checks if the repository has something for them to cover, such as files or outputs, see the existing modules for how.
4. Add the tools needed to fix check failures to `make-shells.default`, and register formatters as `jj-fix.tools.<name>`, importing `setup-jj-fix` to declare that option.
5. Use `lib.mkDefault` for outputs a repository may want to replace, such as `formatter`.

Document the changes in both:

- The [README](README.md), for contributors to the repositories using the module: what the checks enforce, how to fix failures and how to opt out.
- [`ADOPTING.md`](ADOPTING.md), for maintainers adding the module to a repository: what it adds and how to configure it.

Rules belong in the [Veecle style guide](https://github.com/veecle/style-guide), link to it rather than restating them.
