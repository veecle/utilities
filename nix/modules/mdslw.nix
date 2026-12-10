# Enforces the "one sentence per line" style on Markdown files and the comments of source files.
# Both tools default to the config in `../packages/mdslw/defaults.toml`, which `.mdslw.toml` files in the repository can extend and override.
# Both skip files matched by `.mdslwignore` files when searching directories, as the checks do.
{root, ...}: {
  imports = [./setup-jj-fix.nix];

  perSystem = {
    lib,
    pkgs,
    ...
  }: let
    utilities = import ../utilities.nix {inherit lib pkgs root;};
    mdslw = pkgs.callPackage ../packages/mdslw/mdslw.nix {
      mdslw-unwrapped = pkgs.callPackage ../packages/mdslw/mdslw-unwrapped.nix {};
    };
    mdslw-comments = pkgs.callPackage ../packages/mdslw/mdslw-comments.nix {inherit mdslw;};

    filesWithExtensions = extensions: lib.fileset.unions (map utilities.filesWithExtension extensions);

    sourceWithExtensions = extensions:
      utilities.toSource (lib.fileset.unions [
        (filesWithExtensions extensions)
        (lib.fileset.fileFilter (file: file.name == ".mdslw.toml" || file.name == ".mdslwignore") root)
      ]);

    # The languages `mdslw-comments` covers, each with a check and formatter named after it.
    # Keep in sync with the list in the README.
    commentLanguages = {
      mdslw-javascript = ["js" "mjs" "cjs" "jsx"];
      mdslw-nix = ["nix"];
      mdslw-rust = ["rs"];
      mdslw-typescript = ["ts" "mts" "cts" "tsx"];
    };
  in {
    make-shells.default.packages = [mdslw mdslw-comments];

    jj-fix.tools =
      {
        mdslw = {
          # `./` prefix: for directory-less paths such as `README.md`, `mdslw` fails to locate `.mdslw.toml` and silently falls back to its default config.
          command = ["mdslw" "--stdin-filepath=./$path"];
          patterns = ["glob:**/*.md"];
        };
      }
      // lib.mapAttrs (_: extensions: {
        command = ["mdslw-comments" "--stdin-filepath=$path"];
        patterns = map (extension: "glob:**/*.${extension}") extensions;
      })
      commentLanguages;

    # Only add the checks if the repository has files for them to cover.
    checks =
      lib.optionalAttrs (utilities.hasFiles (utilities.filesWithExtension "md")) {
        mdslw = utilities.mkCheck "mdslw" {
          src = sourceWithExtensions ["md"];
          nativeBuildInputs = [mdslw];
          buildPhase = "mdslw --mode=check --report=changed .";
        };
      }
      // lib.concatMapAttrs (name: extensions:
        lib.optionalAttrs (utilities.hasFiles (filesWithExtensions extensions)) {
          ${name} = utilities.mkCheck name {
            # Only contains the files of the language, so `mdslw-comments` doesn't need to be told which.
            src = sourceWithExtensions extensions;
            nativeBuildInputs = [mdslw-comments];
            buildPhase = "mdslw-comments --mode=check .";
          };
        })
      commentLanguages;
  };
}
