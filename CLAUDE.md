# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Two unrelated things live here: Home Assistant blueprints, one folder each at the root (`ebike-charger/`), and Rust firmware for ESP32 boards in `esp32-projects/`.

`main` is protected, so changes go through pull requests. A PR says how it was tested: blueprints in a real Home Assistant instance, firmware on a real board. CI only covers the ESP32 projects' host tests, lints and builds, so state plainly what still needs Home Assistant or a board.

## ESP32 projects

### Commands

The tools are in a Distrobox container named `esp32` ([setup](esp32-projects/docs/container-setup.md)). Use its `cargo`, even if the host has one. From the host, go through a login shell, or `cargo` isn't found:

```bash
distrobox enter --clean-path esp32 -- bash -lc 'just check'
```

Run these from `esp32-projects/`. They cover every project unless you name some:

| Command | What it does |
| --- | --- |
| `just check [project]` | Exactly what CI runs: format, host tests, clippy with warnings as errors, release build |
| `just test [project]` | Host tests only |
| `just new NAME [-o embassy ...]` | Creates a project that already passes `just check` |
| `just flash esp32-rgb` | Flashes the connected board, then shows its log until `Ctrl+C` |
| `just flash pa001-led-matter wifi` | The same for a workspace. The firmware is `wifi` or `thread` |

`.cargo/config.toml` makes the chip the default target, so plain `cargo test` fails. To run a single test, from the project's folder:

```bash
cargo test-host button::tests::counts_separate_presses
```

```bash
cargo test -p pa001-core --target host-tuple gesture::tests::ignores_bounce_and_glitches
```

```bash
cargo test -p pa001-matter --features pa001-matter/diagnostics --target host-tuple a_factory_reset_forgets_everything
```

The first is for `esp32-rgb` and other single-crate projects. The other two are for `pa001-led-matter`, which has no `test-host` alias.

### Conventions

- Each project is independent, with its own `Cargo.lock` (committed; checks use `--locked`), toolchain file and `.cargo/config.toml`. CI finds projects by `projects/*/Cargo.toml`.
- Logic that doesn't need the chip goes in a `no_std` library with host tests, and time is passed in as an argument. Chip-only dependencies sit under `[target.'cfg(target_os = "none")'.dependencies]`, so the tests build on the computer.
- A project with its own `justfile` must provide `check`, `test`, `flash` and `clean`. The shared `justfile` hands over to it.
- `scripts/new-project.sh` patches `esp-generate`'s output into these conventions and copies `.vscode` files from `esp32-rgb`. Change a shared convention there as well as in the existing projects.
- Local settings and Wi-Fi passwords come from the ignored `esp32-projects/local.toml`. Read them with `option_env!`, because CI has no such file.

### pa001-led-matter

A Matter color light with two firmwares, Wi-Fi and Thread. Always build one firmware at a time with `-p` or the `just` recipes: building both together turns on both radios in each.

- `pa001-core`: pure logic for SW1 gestures, color, LED signals and health.
- `pa001-matter`: everything both firmwares share. `board`, `health` and `storage` are chip-only. The rest runs on the computer, where the tests in `light.rs` drive a whole Matter device with simulated SW1 presses and LED output.
- `pa001-led-matter-over-wifi` and `-over-thread`: mostly startup code in `main.rs`. The two files are near copies, so a change to one usually belongs in the other.

`Panel` (`panel.rs`) is the only link between two sides that never wait for each other:

- An interrupt executor updates the LED and reads SW1 every 4 ms (`board.rs`, `Controls::step`).
- Matter runs in the main executor, with `Panel::serve` beside it for pairing, factory reset and saved counters.

Matter owns the light's state. SW1 never changes the light itself: it signals `Panel.changes`, the cluster hooks in `light.rs` pass that to `rs-matter`, and `rs-matter` calls back to update the panel. That is how Home Assistant follows the button. The watchdog is fed only while both sides run, so blocking either for 20 seconds restarts the board.

Take care with:

- **Saved data.** Changing the storage keys (`VENDOR_KEYS_START + ...` in `light.rs` and `identity.rs`) or moving `matter_kv` in `partitions.csv` loses the pairing or light state on boards in use. `rs-matter`'s factory reset doesn't clear everything: `Panel::serve` and the end of each `main.rs` clear the rest.
- **Git dependencies.** `rs-matter`, `rs-matter-embassy`, `openthread` and `embassy` are pinned to commits that work together. Change them together, following the comment in `Cargo.toml`. Some code works around upstream bugs, with the reason in a comment beside it; check those when updating.
- **Secrets in logs.** The `ESP_LOG` filter in `.cargo/esp-config.toml` keeps the Thread network key out of the log. At `debug`, pairing logs that key and the Wi-Fi password, so leave such logs out of PRs and issues.
- **Memory.** Too small a `TASK_MEMORY` in `main.rs` panics at startup, which only a board shows.
- **Diagnostics.** The `diagnostics` feature adds an endpoint and code paths. `just check` lints and builds both firmwares with and without it.

## ebike-charger

The blueprint has no automated tests. `requirements.md` is the specification, and its **Acceptance tests** table lists the expected behavior for each scenario. Read the matching rows before changing behavior, and update them with it.

`ebike-charger.yaml` is one automation acting as a state machine. Every trigger, including a 5-second watchdog, runs the same steps:

1. Read the helpers and sensors into variables.
2. Compute one `decision` in a single template: the next session, a relay command, a notice and a stop reason.
3. Apply it in a deliberate order: relay off, save the session, relay on, dashboard data, notifications, logbook. The relay turns on only once the session is saved, and user-supplied notification actions run after everything that matters for safety.

Things that aren't obvious from one place:

- **Session state** is `v1:` plus JSON in a text helper, with a `phase` of `starting`, `charging`, `stopping`, `paused` or `scheduled` (none when idle). It must fit in 255 characters. A longer value is silently not saved, and then the relay doesn't turn on.
- **Modes** combine the two toggles: `saver` (80%, off-peak), `full` (100%, off-peak), `saver_now` (80%, any time) and `override` (100%, any time).
- **Stop reasons are matched as text** to choose between "Charging finished" and "Charging stopped", and to skip the notification. Update those lists when rewording a reason.
- **`dashboard.yaml` reads the same JSON** and repeats the peak-window logic with fixed entity IDs, so changes to phases, session keys, dashboard data or peak rules affect both files.
- **The helpers** appear in the blueprint's input defaults, `helpers.yaml`, `dashboard.yaml` and the README table, with the same entity IDs.
- **Fail safe.** Any doubt ends with the plug off. Starts need a person and a confirmed `off`; stops work from anywhere.

When releasing a change:

- Keep existing input names and selectors, and give new inputs a default, because installed automations depend on them.
- Update the version and changelog in `README.md`, and the version in `first forum-post.md`. The HTML comment at the top of the README has the forum post's rules.
- The import badge and `source_url` point to `main`, so merging publishes the blueprint.
