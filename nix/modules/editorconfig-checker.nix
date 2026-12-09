# Checks that files follow the repository's `.editorconfig` with `editorconfig-checker`.
# Its own settings, such as excluded files or disabled checks, go in an `.editorconfig-checker.json` at the repository root.
{root, ...}: {
  perSystem = {
    lib,
    pkgs,
    ...
  }: let
    utilities = import ../utilities.nix {inherit lib pkgs root;};
  in {
    make-shells.default.packages = [pkgs.editorconfig-checker];

    # Only add the check if the repository has an `.editorconfig` for it to check against.
    checks = lib.optionalAttrs (builtins.pathExists (root + "/.editorconfig")) {
      editorconfig-checker = utilities.mkCheck "editorconfig-checker" {
        # All files, as `.editorconfig` sections can apply to any of them.
        src = root;
        nativeBuildInputs = [pkgs.editorconfig-checker];
        buildPhase = "editorconfig-checker";
      };
    };
  };
}
