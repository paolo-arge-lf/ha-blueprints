//! Adds the Git commit to the firmware version.

use std::path::Path;
use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    (output.status.success() && !text.trim().is_empty()).then(|| text.trim().to_owned())
}

fn main() {
    // Without Git, such as in a downloaded copy, the version has no commit.
    let commit = git(&["rev-parse", "--short=7", "HEAD"]);
    let suffix = commit.map(|commit| format!("+{commit}"));
    println!(
        "cargo:rustc-env=VERSION_SUFFIX={}",
        suffix.unwrap_or_default()
    );

    // One of these changes with the commit. Cargo would run this every time if it
    // were told about a missing one, and not every copy has a log.
    println!("cargo:rerun-if-changed=build.rs");
    for path in ["HEAD", "logs/HEAD", "refs/heads"] {
        let path = git(&["rev-parse", "--path-format=absolute", "--git-path", path]);
        if let Some(path) = path.filter(|path| Path::new(path).exists()) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}
