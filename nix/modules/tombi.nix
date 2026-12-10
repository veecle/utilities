# Formats and lints TOML files with `tombi`.
# All runs are offline, with schemas referenced from other schemas served from a pre-populated cache instead, so the checks and formatters behave the same everywhere.
{root, ...}: {
  imports = [./setup-jj-fix.nix];

  perSystem = {
    config,
    lib,
    pkgs,
    ...
  }: let
    utilities = import ../utilities.nix {inherit lib pkgs root;};
    cfg = config.tombi;

    tomlFiles = utilities.filesWithExtension "toml";
  in {
    options.tombi = {
      schemaCache = lib.mkOption {
        description = ''
          Schemas to pre-populate `tombi`'s schema cache with, so runs with `--offline` can resolve them.
          Keyed by the entry's path in the cache, mirroring `tombi`'s cache layout of `<scheme>/<host>/<path>` for the schema's URL.
          Definitions merge with the defaults, so a repository only needs to add the schemas its files or configuration reference, and can replace a default entry by defining the same key.
        '';
        example = lib.literalExpression ''
          {
            "https/json.schemastore.org/foo.json" = pkgs.fetchurl {
              url = "https://json.schemastore.org/foo.json";
              hash = "...";
            };
          }
        '';
        type = lib.types.attrsOf lib.types.path;
      };

      extraFiles = lib.mkOption {
        description = "Files or filesets besides the TOML files that the checks need, such as local schemas referenced from the `tombi` configuration.";
        example = lib.literalExpression "[(root + /.config/cargo.schema.json)]";
        default = [];
        type = lib.types.listOf lib.types.raw;
      };

      cacheHome = lib.mkOption {
        description = "The schema cache built from `schemaCache`, for use as `TOMBI_CACHE_HOME` in derivations running `tombi` themselves.";
        readOnly = true;
        type = lib.types.package;
      };
    };

    config = {
      tombi = {
        schemaCache = {
          # Tombi's built-in `Cargo.toml` schema references these schemas for `[lints.clippy]` and `[lints.rust]`.
          "https/www.schemastore.org/cargo-lints-clippy.json" = lib.mkDefault (pkgs.fetchurl {
            url = "https://raw.githubusercontent.com/SchemaStore/schemastore/144ba338f6931f2678daa7267e1cec6f3b1f21b3/src/schemas/json/cargo-lints-clippy.json";
            hash = "sha256-I9QO7h6ADve5ktX2Rl4yh7/aA3UnifDXVAT6oGY01Js=";
          });
          "https/www.schemastore.org/cargo-lints-rust.json" = lib.mkDefault (pkgs.fetchurl {
            url = "https://raw.githubusercontent.com/SchemaStore/schemastore/144ba338f6931f2678daa7267e1cec6f3b1f21b3/src/schemas/json/cargo-lints-rust.json";
            hash = "sha256-wugWb6GWPLSgA5AtlD99+mrKTj1QlZmnhvEjyT9R1DM=";
          });
        };

        cacheHome = pkgs.linkFarm "tombi-schema-cache" cfg.schemaCache;
      };

      make-shells.default = {
        packages = [pkgs.tombi];
        env = {
          TOMBI_CACHE_HOME = cfg.cacheHome;
          # Behave the same as the checks: no fetching of uncached schemas.
          TOMBI_OFFLINE = "true";
        };
      };

      jj-fix.tools.tombi = {
        command = ["tombi" "format" "--quiet" "--offline" "--stdin-filename=$path" "-"];
        patterns = ["glob:**/*.toml"];
      };

      # Only add the checks if the repository has files for them to cover.
      checks = let
        src = utilities.toSource (lib.fileset.unions ([tomlFiles] ++ cfg.extraFiles));
      in
        lib.optionalAttrs (utilities.hasFiles tomlFiles) {
          tombi-format = utilities.mkCheck "tombi-format" {
            inherit src;
            TOMBI_CACHE_HOME = cfg.cacheHome;
            nativeBuildInputs = [pkgs.tombi];
            buildPhase = "tombi format --check --offline --verbose";
          };

          tombi-lint = utilities.mkCheck "tombi-lint" {
            inherit src;
            TOMBI_CACHE_HOME = cfg.cacheHome;
            nativeBuildInputs = [pkgs.tombi];
            buildPhase = "tombi lint --offline --verbose";
          };
        };
    };
  };
}
