#!/usr/bin/env bash
# Creates a Rust project for the ESP32-C6 in projects/, using Espressif's
# generator plus the conventions shared by the projects here.
#
# Usage: new-project.sh NAME [esp-generate options, such as: -o embassy]
set -euo pipefail

name=${1:?"usage: new-project.sh NAME [esp-generate options]"}
shift
if [[ ! $name =~ ^[a-z][a-z0-9-]*$ ]]; then
    echo "Use lowercase letters, digits and hyphens for the name: $name" >&2
    exit 1
fi

cd "$(dirname "$0")/../projects"
example=$PWD/esp32-rgb
if [[ -e $name ]]; then
    echo "projects/$name already exists" >&2
    exit 1
fi

esp-generate --headless -o esp32c6 -o unstable-hal -o log -o esp-backtrace -o vscode "$@" "$name"
cd "$name"

# Replaces text in a generated file, and stops if a newer esp-generate no longer
# writes that text.
replace() {
    local file=$1 old=$2 new=$3 content
    content=$(<"$file")
    if [[ $content != *"$old"* ]]; then
        echo "esp-generate changed $file: '$old' not found. Update scripts/new-project.sh." >&2
        exit 1
    fi
    printf '%s\n' "${content//"$old"/"$new"}" >"$file"
}

# Let the library's tests build and run on the computer.
replace src/lib.rs '#![no_std]' '#![cfg_attr(not(test), no_std)]'
replace build.rs 'cargo:rustc-link-arg=' 'cargo:rustc-link-arg-bins='
replace build.rs $'fn main() {\n    linker_be_nice();' 'fn main() {
    // Only the chip needs these linker settings. The linker also runs this
    // program to explain errors, with arguments and without this variable.
    if std::env::args().len() == 1 && std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none")
    {
        return;
    }
    linker_be_nice();'
replace Cargo.toml $'[lib]\nbench = false\ntest  = false' $'[lib]\nbench = false'
replace Cargo.toml '[dependencies]' \
    $'# Only for the chip, so the library tests also build on the computer.\n[target.\'cfg(target_os = "none")\'.dependencies]'
cat >>.cargo/config.toml <<'TOML'

[alias]
# Runs the hardware-independent tests on the computer.
test-host = "test --lib --target host-tuple"
TOML

# Read Wi-Fi passwords and other local settings from esp32-projects/local.toml.
replace .cargo/config.toml 'include = ["esp-config.toml"]' \
    'include = ["esp-config.toml", { path = "../../../local.toml", optional = true }]'

# Share the VS Code tasks and the ignore rules in esp32-projects.
cp "$example/.vscode/tasks.json" "$example/.vscode/extensions.json" .vscode/
rm -f .vscode/launch.json .gitignore

cat >README.md <<MARKDOWN
# $name

What it does, in a sentence or two.

## Wiring

| Board pin | Connects to |
| --- | --- |
| | |

## Build and flash

Set up the tools with [Rust and VS Code setup](../../docs/rust-setup.md), connect
the board's \`USB\` port, and run this in the container from this folder:

\`\`\`bash
cargo run --release
\`\`\`
MARKDOWN

cargo fmt
cargo generate-lockfile

echo
echo "Created projects/$name. Next:"
echo "  - describe it in projects/$name/README.md and add it to the tables in README.md and ../README.md"
echo "  - check it with: just check $name"
echo "  - put it on the board with: just flash $name"
