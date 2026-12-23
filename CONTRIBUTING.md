# Contributing

Thanks for your interest in improving these Home Assistant blueprints and
ESP32 projects.

## Reporting bugs and requesting features

Open an [issue](https://github.com/paolo-arge-lf/ha-blueprints/issues) with:

- The blueprint and version you're using
- Your Home Assistant version
- What you expected and what happened (relevant trace or log excerpts help)

For security problems, see [SECURITY.md](SECURITY.md) instead of opening a public issue.

## Making changes

1. Fork the repo and create a branch from `main`.
2. Make your change. `main` is protected, so all changes go through a pull request.
3. Test it and say how in the PR: blueprints in a real Home Assistant instance, ESP32 projects on a real board.
4. Keep PRs focused: one change per PR, with a short description of the why.

## Blueprint guidelines

- Keep YAML valid and consistently indented (2 spaces).
- Give every input a `name` and `description`, and a sensible `default` where possible.
- Default to the safe behavior (for example, a charger should end up switched off if something goes wrong).
- Update the README or `requirements.md` when inputs or behavior change.

## ESP32 project guidelines

GitHub checks every Rust project in `esp32-projects` when a pull request changes
that folder. Run the same checks first, from the project's folder:

```bash
cargo fmt --check
cargo test-host --locked
cargo clippy --locked --lib --tests --target host-tuple -- -D warnings
cargo clippy --locked --release -- -D warnings
cargo build --locked --release
```

- Commit `Cargo.lock`. The checks fail if it is missing or out of date.
- Keep logic that doesn't need the chip in `src/lib.rs`, with tests.
- The checks can't see the hardware, so say which board you used and what you saw.

## License

By contributing you agree that your contributions are licensed under the project's [MIT License](LICENSE).
