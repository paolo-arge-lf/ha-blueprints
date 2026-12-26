# Rust and VS Code setup

This adds Rust and VS Code to the `esp32` container, ready for several ESP32
projects. Projects use [esp-hal](https://docs.espressif.com/projects/rust/),
Espressif's Rust library that runs without an operating system.

**First do [Container setup](container-setup.md).** You don't need ESP-IDF for
these Rust projects.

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
project folder, such as `projects/esp32-rgb`, not `esp32-projects`. Each project
has its own chip settings, which VS Code and Cargo read from its folder. Use one
window per project.

The projects here include these tasks, under **Terminal → Run Task**:

| Task | Command | What it does |
| --- | --- | --- |
| Build (`Ctrl+Shift+B`) | `cargo build --release` | Compiles for the board |
| Flash and monitor | `cargo run --release` | Compiles, replaces the program on the board and shows its log. `Ctrl+C` exits. |
| Test on computer | `cargo test-host` | Runs the tests that don't need the board |
| Check | `just check <project>` | Runs the same checks as GitHub on this project |

The same commands work in any container terminal, from the project's folder.

### Check the board (container)

This shows the chip revision, flash size and features, and restarts the board:

```bash
espflash board-info
```

## Add a new project (container)

From `esp32-projects`, run this with your own project name:

```bash
just new my-project
```

This creates `projects/my-project` with Espressif's generator, then adds what the
projects here share: tests that run on the computer, the VS Code tasks, local
settings and a README to fill in. Add the project to the tables in
[the ESP32 README](../README.md) and [the main README](../../README.md).

To include Wi-Fi, add the generator's options:

```bash
just new my-project -o embassy -o alloc -o wifi
```

`esp-generate list-options` shows them all. Wi-Fi projects use Embassy, which
runs several tasks at once.

Every project is independent, with its own dependencies, so upgrading one can't
break another.

`just new` is for the ESP32-C6. For another chip, run `esp-generate` yourself and
copy the changes that [the script](../scripts/new-project.sh) makes. The ESP32,
ESP32-S2 and ESP32-S3 also need Espressif's own Rust toolchain; see
[the Rust on Espressif book](https://docs.espressif.com/projects/rust/book/).

## Commands for all projects (container)

Run these from `esp32-projects`:

| Command | What it does |
| --- | --- |
| `just check` | Runs the same checks as GitHub. Do this before a pull request. |
| `just test` | Tests the logic on the computer |
| `just flash esp32-rgb` | Flashes one project and shows its log |
| `just clean` | Deletes build files, which can exceed 1 GB per project |

`check`, `test` and `clean` cover every project unless you name some, as in
`just check esp32-rgb`.

A project made of several packages has its own `justfile` with `check`, `test`,
`flash` and `clean`, and these commands use it. Inside that project's folder,
`just` finds only the project's own commands. Inside the other projects, it finds
the ones above.

## Wi-Fi passwords and other local settings

Put them in `esp32-projects/local.toml`. Git ignores this file, and every project
reads it:

```toml
[env]
WIFI_SSID = "my-network"
WIFI_PASSWORD = "my-password"
```

Read them in Rust with `option_env!("WIFI_SSID")`. Don't use `env!`, because the
GitHub checks have no `local.toml` and the build would fail.

The values are stored in the compiled program, so anyone who gets that file or
the board can read them.

You can also set `ESPFLASH_PORT` here to choose a serial port, or `ESP_LOG` to
change how much is logged.

## Troubleshooting

For ports, permissions and flashing, see
[Container setup](container-setup.md#troubleshooting).

| Problem | Try |
| --- | --- |
| Flashing works but no log appears | Connect the board's `USB` port. These projects log there, not on the `UART` port. |
| `can't find crate for core` | Check `which cargo`. If it isn't the container's, re-enter with `--clean-path`. |
| Rust errors throughout a project in VS Code | Open the project's own folder, not its parent. |
| Two versions of `esp-hal` conflict | A driver crate may need an older esp-hal. In December 2026 `esp-hal-smartled` 0.18 needed 1.2 while `esp-generate` used 1.3, so `esp32-rgb` drives its LED directly. |

## Versions tested

December 2026, on Fedora with an Ubuntu 24.04 container: Rust 1.100.1, esp-hal
1.3.0, esp-generate 2.1.0, espflash 4.7.0, just 1.21.0 and VS Code
1.151.1.

## References

- [The Rust on Espressif book](https://docs.espressif.com/projects/rust/book/)
- [VS Code on Linux](https://code.visualstudio.com/docs/setup/linux)
- [distrobox-export](https://distrobox.it/usage/distrobox-export/)
