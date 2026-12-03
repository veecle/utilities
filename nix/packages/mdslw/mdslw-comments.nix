# mdslw-comments applies mdslw to the comments of source files.
{
  lib,
  rustPlatform,
  mdslw,
}: let
  # Relative to this file rather than the `root` module argument, which is the root of the repository importing the modules.
  root = ../../..;
in
  rustPlatform.buildRustPackage {
    pname = "mdslw-comments";
    inherit ((lib.importTOML (root + "/tools/mdslw-comments/Cargo.toml")).package) version;
    src = lib.fileset.toSource {
      inherit root;
      fileset = lib.fileset.unions [
        (root + "/Cargo.toml")
        (root + "/Cargo.lock")
        (root + "/tools")
      ];
    };
    cargoLock.lockFile = root + "/Cargo.lock";
    cargoBuildFlags = ["--package=mdslw-comments"];

    # Found at compile time, see `src/mdslw.rs`.
    env.MDSLW = lib.getExe mdslw;

    # The tests are run by this repository's checks instead, to keep them out of the builds of the repositories using the modules.
    doCheck = false;

    meta.mainProgram = "mdslw-comments";
  }
