# Development shell, formatter and checks for the Cargo workspace of this repository's tools.
# Only imported by this repository's flake, not exposed as a module.
{root, ...}: {
  perSystem = {
    config,
    lib,
    pkgs,
    ...
  }: let
    utilities = import ./utilities.nix {inherit lib pkgs root;};

    # A check succeeding if `script` does, run in the workspace with its dependencies vendored.
    cargoCheck = name: {
      nativeBuildInputs ? [],
      script,
    }:
      pkgs.stdenv.mkDerivation {
        name = "check-${name}";
        src = utilities.toSource (lib.fileset.unions [
          (root + "/Cargo.toml")
          (root + "/Cargo.lock")
          (root + "/tools")
        ]);
        cargoDeps = pkgs.rustPlatform.importCargoLock {lockFile = root + "/Cargo.lock";};
        nativeBuildInputs = [pkgs.cargo pkgs.rustc pkgs.rustPlatform.cargoSetupHook] ++ nativeBuildInputs;
        buildPhase = script;
        installPhase = "touch $out";
      };
  in {
    make-shells.default.packages = [pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.cargo-nextest];

    jj-fix.tools.rustfmt = {
      command = ["rustfmt" "--emit=stdout" "--edition=2024"];
      patterns = ["glob:**/*.rs"];
    };

    # Kept out of the packages so the repositories using the modules don't run them.
    checks = {
      rust-tests = cargoCheck "rust-tests" {
        # The tests run the tools, which need `mdslw` with the shared settings.
        nativeBuildInputs = [config.packages.mdslw];
        script = "cargo test --workspace --frozen";
      };

      clippy = cargoCheck "clippy" {
        nativeBuildInputs = [pkgs.clippy];
        script = "cargo clippy --workspace --all-targets --frozen -- --deny warnings";
      };

      rustfmt = utilities.mkCheck "rustfmt" {
        src = utilities.toSource (utilities.filesWithExtension "rs");
        nativeBuildInputs = [pkgs.rustfmt];
        buildPhase = "find . -name '*.rs' -exec rustfmt --check --edition=2024 {} +";
      };
    };
  };
}
