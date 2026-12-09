# yamllint shipping `./defaults.yaml` as a built-in config named `veecle`, which it uses unless the repository has a config file.
# A repository's `.yamllint` replaces it, and can build on it with `extends: veecle`.
{
  lib,
  python3Packages,
  yamllint,
}: let
  config = "${python3Packages.python.sitePackages}/yamllint/conf/veecle.yaml";
  # A one-sentence comment line well past `yamllint`'s default `line-length` of 80.
  longLine = "# ${lib.concatStringsSep " " (lib.replicate 40 "word")}.\nkey: value";
in
  yamllint.overridePythonAttrs (old: {
    postInstall =
      (old.postInstall or "")
      + ''
        install -Dm644 ${./defaults.yaml} "$out/${config}"
      '';

    makeWrapperArgs =
      (old.makeWrapperArgs or [])
      ++ ["--set-default" "YAMLLINT_CONFIG_FILE" "${placeholder "out"}/${config}"];

    # Check that the shared config applies by default, and that a `.yamllint` can extend it.
    postInstallCheck =
      (old.postInstallCheck or "")
      + ''
        # In a subshell, so the later phases still run in the source directory.
        (
          cd "$(mktemp -d)"

          assert_passes() {
            printf '%s\n' "$1" > test.yaml
            if ! "$out/bin/yamllint" --strict test.yaml; then
              printf 'yamllint rejected\n%s\n' "$1" >&2
              exit 1
            fi
          }

          assert_fails() {
            printf '%s\n' "$1" > test.yaml
            if "$out/bin/yamllint" --strict test.yaml; then
              printf 'yamllint accepted\n%s\n' "$1" >&2
              exit 1
            fi
          }

          # Shared config: any line length (`line-length`) and no `---` (`document-start`), but only `true`/`false` (`truthy`).
          assert_passes ${lib.escapeShellArg longLine}
          assert_fails 'key: yes'

          # A config file re-enables `line-length`, while the other shared settings still apply.
          printf 'extends: veecle\nrules:\n  line-length:\n    max: 80\n' > .yamllint
          assert_fails ${lib.escapeShellArg longLine}
          assert_fails 'key: yes'
          assert_passes 'key: true'
        )
      '';
  })
