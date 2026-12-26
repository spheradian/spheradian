# Contributing to Spheradian

Thank you for considering a contribution. Spheradian is an early prototype, so well-scoped patches, test reports, and design feedback all move it forward.

## Ways to contribute

- **Platform reports.** Run it on your system and open an issue with the result. Non-Mesa drivers, multi-monitor, and HiDPI setups are the least covered.
- **Bug fixes and cleanups.** Always welcome. Open the pull request directly; a small change does not need an issue first.
- **Ideas and questions.** Start a [discussion](https://github.com/spheradian/spheradian/discussions). A rough idea is enough.
- **Roadmap work.** See the [roadmap](README.md#roadmap). For a new feature, a new dependency, or a large change, open an issue first so the approach can be agreed before you invest time.
- **Documentation.** Corrections and clarifications are as valuable as code.

## Development setup

You need Rust 1.88 or newer and a working GPU driver (Vulkan, or OpenGL / GLES).

```bash
git clone https://github.com/spheradian/spheradian.git
cd spheradian
cargo run --locked
```

## Before you open a pull request

Run the same checks as CI. If one fails and you are not sure why, open the pull request anyway and say so:

```bash
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

If you have `foot`, Firefox and `gtk3-widget-factory`, `cargo test real_app -- --ignored` tests with these real applications. CI always does.

## Project rules

1. **English only.** Code, comments, log messages, UI strings, documentation, and commit messages.
2. **No `unsafe`.** The crate forbids it. If a change appears to need it, open an issue to discuss alternatives.
3. **Keep dependencies few.** Every new crate enlarges the audit surface. Justify additions in the pull request description.
4. **Security-sensitive changes stay discreet.** Do not include exploit details, proofs of concept, or vulnerability analysis in public issues, pull requests, or commit messages. Report privately as described in [SECURITY.md](SECURITY.md), and describe fixes in plain functional terms.
5. **Do not overstate.** Documentation and log messages must describe what the code actually does today, not what it is intended to do later.

## Commit and pull request style

- Solve one problem per pull request.
- Say what you checked and what you saw. For a visible change, add a screenshot or a short recording.
- Start the pull request title with a [Conventional Commits](https://www.conventionalcommits.org/) prefix: `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `ci:`, `chore:`. Your commit messages can be free-form, and the maintainer can adjust the title for you.
- Add or update tests when you change behavior in `security.rs`, raycasting, or geometry code.
- Note user-visible changes in [CHANGELOG.md](CHANGELOG.md) under `Unreleased`.

## Releases

This part is for maintainers. In one pull request, set the new version in `Cargo.toml` and `Cargo.lock`, and move the notes under `Unreleased` in `CHANGELOG.md` to a heading such as `## [0.1.0]`. After the merge, push the tag `v0.1.0` on that commit. The `Release` workflow then builds and tests the files, and publishes them with their checksums.

`scripts/release-notes.sh v0.1.0` shows the notes of the release, and `scripts/build-release.sh dist` builds its files.

## Licensing

Spheradian is licensed under the [Apache License, Version 2.0](LICENSE). Under section 5 of that license, any contribution you submit is licensed under the same terms, including its patent grant. You keep the copyright in your contribution; there is no Contributor License Agreement to sign and no commit sign-off to add. Only submit work that you have the right to contribute.

### Name and trademark

The license covers the code, not the project's name. See [TRADEMARKS.md](TRADEMARKS.md) for how the Spheradian name may be used, including by forks.
