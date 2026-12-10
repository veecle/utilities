# Lints YAML files with `yamllint`.
# It defaults to the config in `../packages/yamllint/defaults.yaml`, which a `.yamllint` file in the repository can replace or extend.
{root, ...}: {
  perSystem = {
    lib,
    pkgs,
    ...
  }: let
    utilities = import ../utilities.nix {inherit lib pkgs root;};
    yamllint = pkgs.callPackage ../packages/yamllint/yamllint.nix {};

    # The files yamllint lints by default (see its `yaml-files` setting), which include its config files.
    yamlFiles = lib.fileset.fileFilter (file: file.hasExt "yaml" || file.hasExt "yml" || file.name == ".yamllint") root;
  in {
    make-shells.default.packages = [yamllint];

    # Only add the check if the repository has files for it to cover.
    checks = lib.optionalAttrs (utilities.hasFiles yamlFiles) {
      yamllint = utilities.mkCheck "yamllint" {
        src = utilities.toSource yamlFiles;
        nativeBuildInputs = [yamllint];
        buildPhase = ''
          yamllint --list-files .
          yamllint .
        '';
      };
    };
  };
}
