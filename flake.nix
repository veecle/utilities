{
  description = "Common base utilities shared between Veecle repositories";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.05-small";

    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };

    make-shell = {
      url = "github:nicknovitski/make-shell";
      inputs.flake-compat.follows = "";
    };
  };

  outputs = inputs @ {
    flake-parts,
    make-shell,
    ...
  }: let
    # Modules for other flake-parts based repositories to import.
    # They may all assume the importing flake imports `make-shell`'s flake module and sets `_module.args.root` (see `ADOPTING.md`).
    # Bound here rather than referenced via `self` so they can also be imported below, as `imports` can't depend on the flake's outputs.
    flakeModules = {
      setup-jj-fix = ./nix/modules/setup-jj-fix.nix;
      editorconfig-checker = ./nix/modules/editorconfig-checker.nix;
      mdslw = ./nix/modules/mdslw.nix;
      nix-lint = ./nix/modules/nix-lint.nix;
      output-checks = ./nix/modules/output-checks.nix;
      tombi = ./nix/modules/tombi.nix;
      yamllint = ./nix/modules/yamllint.nix;
      # Imports all the other modules.
      # Also required because flake-parts aliases `flake.flakeModule` to this, so evaluating all outputs (e.g. `nix flake show`) fails without it.
      default.imports = builtins.attrValues (builtins.removeAttrs flakeModules ["default"]);
    };
  in
    flake-parts.lib.mkFlake {inherit inputs;} {
      imports = [
        flake-parts.flakeModules.flakeModules
        make-shell.flakeModules.default
        flakeModules.default
        ./nix/rust-workspace.nix
      ];

      flake = {inherit flakeModules;};

      perSystem = {pkgs, ...}: {
        packages = rec {
          mdslw-unwrapped = pkgs.callPackage ./nix/packages/mdslw/mdslw-unwrapped.nix {};
          mdslw = pkgs.callPackage ./nix/packages/mdslw/mdslw.nix {inherit mdslw-unwrapped;};
          mdslw-comments = pkgs.callPackage ./nix/packages/mdslw/mdslw-comments.nix {inherit mdslw;};
          yamllint = pkgs.callPackage ./nix/packages/yamllint/yamllint.nix {};
        };
      };

      # Instead of each module having to use some number of `../`'s to reference the repository root, pass down a nix path they can construct sources from.
      _module.args.root = ./.;

      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
    };
}
