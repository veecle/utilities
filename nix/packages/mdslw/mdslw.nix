# mdslw wrapped to use `./defaults.toml` as its default config, which `.mdslw.toml` files in the repository then extend and override.
{
  lib,
  runCommand,
  makeBinaryWrapper,
  mdslw-unwrapped,
  defaults ? lib.importTOML ./defaults.toml,
}: let
  # mdslw treats every `MDSLW_*` environment variable as taking precedence over config files, except for values ending in a zero-width space: it uses that internally to mark built-in defaults.
  # See `ValueWOrigin` in `src/cfg.rs`.
  # The check below verifies this keeps working.
  zeroWidthSpace = builtins.fromJSON ''"\u200b"'';
  wrapperArgs = lib.concatLists (lib.mapAttrsToList (key: value: [
      "--set-default"
      "MDSLW_${lib.toUpper (builtins.replaceStrings ["-"] ["_"] key)}"
      "${toString value}${zeroWidthSpace}"
    ])
    defaults);
in
  runCommand "mdslw-${mdslw-unwrapped.version}" {
    nativeBuildInputs = [makeBinaryWrapper];
    meta.mainProgram = "mdslw";
  } ''
    makeWrapper ${lib.getExe mdslw-unwrapped} $out/bin/mdslw ${lib.escapeShellArgs wrapperArgs}

    # Check that the wrapped defaults apply, that `.mdslw.toml` files still override and extend them, and that `.mdslwignore` files apply.
    cd "$(mktemp -d)"

    assert_formats() {
      local result
      result=$(printf '%s\n' "$1" | "$out/bin/mdslw" --stdin-filepath=./test.md)
      if [ "$result" != "$2" ]; then
        printf 'mdslw formatted\n%s\ninto\n%s\ninstead of\n%s\n' "$1" "$result" "$2" >&2
        exit 1
      fi
    }

    input="Note: see Art. 5 for the details of this sentence, which is longer than eighty characters."

    # Defaults: no wrapping (`max-width`), no break at `:` (`end-markers`) or after `Art.` (`suppressions`).
    assert_formats "$input" "$input"

    # A config file overrides `end-markers`, while the other defaults still apply.
    echo 'end-markers = ":"' > .mdslw.toml
    assert_formats "$input" "Note:
    see Art. 5 for the details of this sentence, which is longer than eighty characters."

    # A `.mdslwignore` file excludes files from directory searches.
    # In a fresh directory, as the config file above stops `.` from ending sentences.
    cd "$(mktemp -d)"
    mkdir ignored
    echo 'First sentence. Second sentence.' > ignored/test.md
    if "$out/bin/mdslw" --mode=check ignored; then
      echo 'mdslw accepted an unformatted file' >&2
      exit 1
    fi
    echo 'test.md' > ignored/.mdslwignore
    "$out/bin/mdslw" --mode=check ignored
  ''
