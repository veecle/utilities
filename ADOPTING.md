# Adopting the utilities in a repository

This describes how to add the shared tooling to a [flake-parts](https://flake.parts) based repository.
For how the tooling works for contributors, see the [README](README.md).

## Setup

Add this repository as a flake input, and import its `default` flake module:

```nix
{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.05";

    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };

    make-shell = {
      url = "github:nicknovitski/make-shell";
      inputs.flake-compat.follows = "";
    };

    veecle-utilities = {
      url = "github:veecle/utilities";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-parts.follows = "flake-parts";
      inputs.make-shell.follows = "make-shell";
    };
  };

  outputs = inputs:
    inputs.flake-parts.lib.mkFlake {inherit inputs;} {
      imports = [
        inputs.make-shell.flakeModules.default
        inputs.veecle-utilities.flakeModules.default
      ];

      _module.args.root = ./.;

      systems = ["x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin"];
    };
}
```

All modules rely on the importing flake to:

- Import [`make-shell`](https://github.com/nicknovitski/make-shell)'s flake module, so they can add their tools to `make-shells.default`.
- Set `_module.args.root` to the repository root, so they can construct the sources of their checks from the repository's files.

The `default` module imports all the others, so the repository picks up new modules when updating this input.
To opt into only some of them, import them individually as `flakeModules.<name>` instead.

Then:

1. Run `nix flake check` in CI, e.g. as in this repository's [CI workflow](.github/workflows/ci.yaml).
2. Run the formatters once to bring the existing files in line, e.g. with `jj fix --include-unchanged-files` after `nix run .#setup-jj-fix`.
3. Link the [README](README.md) from the repository's contributing guidelines, rather than duplicating its contents, e.g.:

   ```markdown
   The checks and formatters shared between Veecle repositories are described in [veecle/utilities](https://github.com/veecle/utilities#readme).
   ```

   Do document what is specific to the repository, such as its own checks or `.mdslw.toml` exceptions.

## Modules

### `setup-jj-fix`

Adds the `nix run .#setup-jj-fix` app, which writes the formatters registered in the `jj-fix.tools.<name>` per-system option into the repository's `jj` config.
Other modules register their formatters there, and the repository can register its own (`command` and `patterns`, as in [`jj fix`'s config](https://jj-vcs.github.io/jj/latest/config/#code-formatting-and-other-file-content-transformations)):

```nix
perSystem = {pkgs, ...}: {
  make-shells.default.packages = [pkgs.rustfmt]

  jj-fix.tools.rustfmt = {
    command = ["rustfmt" "--emit=stdout" "--edition=2024"];
    patterns = ["glob:**/*.rs"];
  };
};
```

The commands are resolved from `PATH` when `jj fix` runs, so their tools must be in the development shell.

### `mdslw`

Adds the `mdslw` and `mdslw-<language>` checks, development shell tools and `jj fix` formatters described in the [README](README.md#one-sentence-per-line), including how to [opt out or change settings](README.md#opting-out).
The tools are also available as `packages.<system>.mdslw` and `packages.<system>.mdslw-comments`.

### `nix-lint`

Adds the `alejandra` and `deadnix` checks and development shell tools, and `alejandra` as `jj fix` formatter.
It also sets `formatter` to `alejandra` (formatting the whole repository on a bare `nix fmt`), as a default the repository can override with its own `formatter`, e.g. a multi-language one.

### `editorconfig-checker`

Adds the `editorconfig-checker` check and development shell tool, see the [README](README.md#editorconfig).
When replacing a check of the repository's own running `editorconfig-checker`, remove that one to not run it twice.

### `tombi`

Adds the `tombi-format` and `tombi-lint` checks and development shell tool, and `tombi` as `jj fix` formatter, see the [README](README.md#toml-formatting-and-linting).

The schema cache includes the schemas needed by `tombi`'s built-in schemas, such as the one for `[lints.clippy]` in `Cargo.toml`.
Add other schemas the repository references to `tombi.schemaCache`, keyed by their path in `tombi`'s cache (`<scheme>/<host>/<path>` of their URL):

```nix
perSystem = {pkgs, ...}: {
  tombi.schemaCache."https/json.schemastore.org/foo.json" = pkgs.fetchurl {
    url = "https://json.schemastore.org/foo.json";
    hash = "sha256-...";
  };
};
```

The checks only see the repository's TOML files, which includes the `tombi` configuration.
Add other files they need, such as local schemas referenced from the configuration, to `tombi.extraFiles`:

```nix
perSystem = {
  tombi.extraFiles = [./.config/cargo.schema.json];
};
```

For derivations running `tombi` themselves, the cache is available as `config.tombi.cacheHome`, to set as `TOMBI_CACHE_HOME`.

### `yamllint`

Adds the `yamllint` check and development shell tool, see the [README](README.md#yaml-linting).
The tool is also available as `packages.<system>.yamllint`.

A repository that already has a `.yamllint` should remove it, or reduce it to the settings that differ as described in the [README](README.md#yaml-linting).
If it runs `yamllint` in CI separately, drop that in favour of the check.

The check only contains the repository's `*.yaml`, `*.yml` and `.yamllint` files, so settings referencing other files, such as `ignore-from-file` or `yaml-files` with other patterns, don't work in it.

### `output-checks`

Adds a `package-<name>` check for each of the repository's `packages` and an `app-<name>` check for each of its `apps`, so `nix flake check` builds them, rather than the repository listing them as checks itself.
The `app-<name>` checks build the app's program and check that it is executable.

To keep a derivation out of the checks, e.g. a large download only built as part of others, expose it in `legacyPackages` instead of `packages`.
