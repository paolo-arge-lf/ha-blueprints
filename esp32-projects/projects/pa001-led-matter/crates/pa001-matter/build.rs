//! Adds the Git commit to the firmware version.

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

    // Git adds a line to this file whenever the commit changes.
    println!("cargo:rerun-if-changed=build.rs");
    if let Some(log) = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "logs/HEAD",
    ]) {
        println!("cargo:rerun-if-changed={log}");
    }
}
