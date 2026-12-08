//! Checks that searching directories skips files matched by `.mdslwignore` files.
//!
//! Requires `mdslw`, see `src/mdslw.rs` for how it is found.

use std::path::Path;
use std::process::Command;

#[test]
fn skips_ignored_files() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skips_ignored_files");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("ignored")).unwrap();
    let source = "/// First sentence. Second sentence.\nfn f() {}\n";
    std::fs::write(root.join("checked.rs"), source).unwrap();
    std::fs::write(root.join("ignored/skipped.rs"), source).unwrap();
    std::fs::write(root.join("ignored/.mdslwignore"), "*.rs\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mdslw-comments"))
        .args(["--mode=check", "."])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "./checked.rs\n");
}
