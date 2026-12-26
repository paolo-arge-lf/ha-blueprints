# Security Policy

## Reporting a vulnerability

Please report security issues privately through GitHub's
[private vulnerability reporting](https://github.com/paolo-arge-lf/ha-blueprints/security/advisories/new)
rather than opening a public issue.

Include what you found, how to reproduce it, and which blueprint or ESP32
project is affected. Remove passwords and keys from any logs you attach.
You can expect an initial response within a few days.

## Scope

**Home Assistant blueprints.** Relevant issues include unsafe default behavior
(for example, a charger left switched on unexpectedly) or anything that could
leak credentials or entity data.

**ESP32 projects.** Relevant issues include:

- Wi-Fi passwords or network keys in the log at its default level
- Control of a device over the network, or access to its data, without being
  paired with it
- Pairing or network settings that a device still uses after a factory reset

These are known, and not vulnerabilities:

- `pa001-led-matter` uses the Matter project's public test identity and pairing
  code, so anyone nearby can pair with a board while it is open for pairing. It
  is not a certified product.
- At the `debug` log level, its log shows the Wi-Fi password and the Thread
  network key while pairing.
- Settings from `local.toml` are stored in the compiled program, so anyone who
  has that file or the board can read them.

## Supported versions

Only the latest version on `main` is supported.
