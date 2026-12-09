# Adds a check for each package and app, so `nix flake check` catches them failing to build.
{
  perSystem = {
    config,
    lib,
    pkgs,
    ...
  }: {
    checks =
      lib.mapAttrs' (name: package: lib.nameValuePair "package-${name}" package) config.packages
      # Apps are otherwise only built when run, so this catches build failures (e.g. `shellcheck` in `writeShellApplication`) before someone needs them.
      // lib.mapAttrs' (name: app:
        lib.nameValuePair "app-${name}" (pkgs.runCommand "app-${name}" {} ''
          test -x ${app.program}
          ln -s ${app.program} $out
        ''))
      config.apps;
  };
}
