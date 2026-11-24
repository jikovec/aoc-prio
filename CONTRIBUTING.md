# Contributing

Use Rust and its standard library. Write doc comments for public APIs, explain invariants and complexity where they matter, and test with original data. An annual solution may depend on the pinned framework.

```bash
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline --all-targets
cargo test --locked --offline --all-targets
cargo test --locked --offline --doc
RUSTDOCFLAGS="-D warnings" cargo doc --locked --offline --no-deps
cargo aoc-dev verify
```

Annual repositories use the same checks and `cargo aoc verify`. Start online to acquire the pinned toolchain or Nix inputs and Rust components. In the annual repository run `cargo fetch --locked` to acquire the pinned framework. Thereafter use `nix develop --offline` on a warm Nix installation and Cargo `--offline --locked`. Rustup users can run the same Cargo commands without Nix. Release operations use GitHub and need connectivity.

To test framework changes against annual code, first make a temporary clone or worktree of the annual repository. In that isolated checkout run `cargo test --offline --config 'patch."https://github.com/jikovec/aoc-rust".aoc-rust.path="/absolute/path/to/aoc-rust"'`. This intentionally updates the temporary lockfile. Keep the tracked pin in the normal checkout.

## Releases

1. Choose the next stable SemVer and update the package version, changelog heading `## MAJOR.MINOR.PATCH`, and Cargo.lock. For an annual release, update the release version in progress.tsv and run `cargo aoc readme`. Record original descriptions, confirmed stars, measured comparisons, framework changes, limitations, and verification evidence as they apply.
2. Review the staged paths and contents for personal inputs, puzzle text, copied examples, credentials, answers, and raw reports. Run local checks and commit. For the annual package use `cargo aoc release` to preview the intended tag and notes. For the framework use `cargo aoc-dev release`.
3. Push the approved commit to `main` and wait for its CI. Use `cargo aoc release --publish` from the annual repository or `cargo aoc-dev release --publish` from the framework repository. The tooling requires a clean tree, exact equality with `origin/main`, and a successful CI run on that SHA. It creates and verifies the tag and GitHub release without attaching compiled artifacts. If publication fails after a tag push, the same exact tag can be reused.
4. Verify the GitHub release and tagged commit. Annual meaningful solution, optimization, or documentation increments can bump the minor version while the annual portfolio is in the 0.x series. Corrections can bump the patch version. Reserve annual 1.0.0 for an accepted final portfolio.

Run `cargo aoc install-hook` in an annual Git checkout or `cargo aoc-dev install-hook` in the framework checkout to copy the Rust path guard into that checkout’s existing Git hooks directory. It refuses to replace an existing pre-commit hook. The guard checks staged paths and common restricted file types. Review contents independently before publishing.

Publication is explicit and requires GitHub authentication and repository-owner authority. Local verification and accepted Advent of Code stars are separate records.
