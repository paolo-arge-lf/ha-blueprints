# Rust and VS Code setup

This adds Rust and VS Code to the `esp32` container, ready for several ESP32
projects. Projects use [esp-hal](https://docs.espressif.com/projects/rust/),
Espressif's Rust library that runs without an operating system.

**First do steps 1 and 2 of [Linux development setup](linux-setup.md)**: serial
port access and creating the container. You don't need ESP-IDF for these Rust
projects.

Commands are marked **host** or **container**.

## 1. Enter the container (host)

```bash
distrobox enter --clean-path esp32
```

Keep the `--clean-path` option. Without it the container inherits your host's
`PATH`, and if you have Rust on the host, `cargo` can run the host's copy.

## 2. Install Rust (container)

Install Rust with the ESP32-C6 target:

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --component rust-src,rust-analyzer --target riscv32imac-unknown-none-elf
```

```bash
. "$HOME/.cargo/env"
```

Install Espressif's project generator and flashing tool. Each takes about a
minute to compile.

```bash
cargo install esp-generate espflash --locked
```

Check that `cargo` comes from the container. The path should contain
`distrobox/esp32`:

```bash
which cargo
```

## 3. Install VS Code (container)

This is a separate VS Code from any on your host, with its own extensions and
settings. Add Microsoft's signed package repository:

```bash
curl -fsSL https://packages.microsoft.com/keys/microsoft.asc | sudo gpg --dearmor -o /usr/share/keyrings/microsoft.gpg
```

```bash
sudo tee /etc/apt/sources.list.d/vscode.sources > /dev/null <<'SOURCES'
Types: deb
URIs: https://packages.microsoft.com/repos/code
Suites: stable
Components: main
Architectures: amd64,arm64,armhf
Signed-By: /usr/share/keyrings/microsoft.gpg
SOURCES
```

```bash
sudo apt update && sudo apt install code
```

Install the Rust and TOML extensions:

```bash
code --install-extension rust-lang.rust-analyzer --install-extension tamasfe.even-better-toml
```

Add it to your desktop's app menu:

```bash
distrobox-export --app code --enter-flags "--clean-path"
```

It appears as **Visual Studio Code (on esp32)**.

## 4. Work on a project

In **Visual Studio Code (on esp32)**, choose **File → Open Folder** and open one
project folder, such as `esp32-rgb`, not `esp32-projects`. Each project has its
own chip settings, which VS Code and Cargo read from its folder. Use one window
per project.

The projects here include these tasks, under **Terminal → Run Task**:

| Task | Command | What it does |
| --- | --- | --- |
| Build (`Ctrl+Shift+B`) | `cargo build --release` | Compiles for the board |
| Flash and monitor | `cargo run --release` | Compiles, replaces the program on the board and shows its log. `Ctrl+C` exits. |
| Test on computer | `cargo test-host` | Runs the tests that don't need the board |

The same commands work in any container terminal, from the project's folder.

### Check the board (container)

This shows the chip revision, flash size and features, and restarts the board:

```bash
espflash board-info
```

## Add a new project (container)

Every project is independent, with its own dependencies and chip, so upgrading
one can't break another. From `esp32-projects`, run this with your own project
name:

```bash
esp-generate --headless -o esp32c6 -o unstable-hal -o log -o esp-backtrace -o vscode my-project
```

Run `esp-generate` alone for a menu, or `esp-generate list-options` to see all
the options. `unstable-hal` gives access to parts of esp-hal whose API may still
change, including the one that drives the RGB LED.

The generated project flashes and logs over the board's `USB` port. Copy these
changes from `esp32-rgb`. The [GitHub checks](../CONTRIBUTING.md#esp32-project-guidelines)
need the second one, and find new projects by themselves:

- **`.vscode` is committed.** Delete the generated `.gitignore`, which excludes
  it. The one in `esp32-projects` already covers build output.
- **Logic can be tested on the computer.** Chip-only dependencies are under
  `cfg(target_os = "none")` in `Cargo.toml`, `build.rs` applies its linker
  options only to the program, and `test-host` is defined in
  `.cargo/config.toml`.

For another chip, change `esp32c6` and add its Rust target. The ESP32, ESP32-S2
and ESP32-S3 need Espressif's own Rust toolchain; see
[the Rust on Espressif book](https://docs.espressif.com/projects/rust/book/).

## Troubleshooting

| Problem | Try |
| --- | --- |
| `Permission denied` when flashing from VS Code | Log out of the desktop and back in after joining `dialout`. Then run `distrobox stop esp32`, which also closes the container's VS Code, and start again. |
| ``linker `cc` not found`` | Run `sudo apt install build-essential` in the container. |
| Flashing works but no log appears | Connect the board's `USB` port. These projects log there, not on the `UART` port. |
| `can't find crate for core` | Check `which cargo`. If it isn't the container's, re-enter with `--clean-path`. |
| Rust errors throughout a project in VS Code | Open the project's own folder, not its parent. |
| Two versions of `esp-hal` conflict | A driver crate may need an older esp-hal. In December 2026 `esp-hal-smartled` 0.18 needed 1.2 while `esp-generate` used 1.3, so `esp32-rgb` drives its LED directly. |

## Versions tested

December 2026, on Fedora with an Ubuntu 24.04 container: Rust 1.100.1, esp-hal
1.3.0, esp-generate 2.1.0, espflash 4.7.0 and VS Code 1.151.1.

## References

- [The Rust on Espressif book](https://docs.espressif.com/projects/rust/book/)
- [VS Code on Linux](https://code.visualstudio.com/docs/setup/linux)
- [distrobox-export](https://distrobox.it/usage/distrobox-export/)
