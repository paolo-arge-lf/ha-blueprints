# Contributing

Thanks for your interest in improving these Home Assistant blueprints.

## Reporting bugs and requesting features

Open an [issue](https://github.com/paolo-arge-lf/ha-blueprints/issues) with:

- The blueprint and version you're using
- Your Home Assistant version
- What you expected and what happened (relevant trace or log excerpts help)

For security problems, see [SECURITY.md](SECURITY.md) instead of opening a public issue.

## Making changes

1. Fork the repo and create a branch from `main`.
2. Make your change. `main` is protected, so all changes go through a pull request.
3. Test the blueprint in a real Home Assistant instance and say how you tested it in the PR.
4. Keep PRs focused: one change per PR, with a short description of the why.

## Blueprint guidelines

- Keep YAML valid and consistently indented (2 spaces).
- Give every input a `name` and `description`, and a sensible `default` where possible.
- Default to the safe behavior (for example, a charger should end up switched off if something goes wrong).
- Update the README or `requirements.md` when inputs or behavior change.

## License

By contributing you agree that your contributions are licensed under the project's [MIT License](LICENSE).
