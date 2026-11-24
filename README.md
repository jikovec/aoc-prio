# aoc-rust

Reusable Advent of Code infrastructure for Rust 2024. Each day is its own Cargo binary. The framework library and `cargo aoc` tool use only the Rust standard library.

| Module | Responsibility |
| --- | --- |
| `day` | Parse once and dispatch a puzzle part and implementation variant |
| `input`, `math`, `grid`, `search` | Borrowed parsing, checked integer helpers, spatial primitives, and graph traversal |
| `bench` | In-process measurement and machine-readable statistics |
| `visual` | Optional terminal playback of caller-supplied frames |
| `project` | Annual templates, safe scaffolding, progress, and README generation |

Run `cargo doc --locked --offline --no-deps --open` for public API documentation.

## Quick start

Use `nix develop` on NixOS or the pinned `rust-toolchain.toml` with rustup on other platforms. Build the CLI from a release checkout with `cargo install --path . --locked --offline`, or use `cargo aoc-dev --help` in this checkout. Annual binaries also work directly through Cargo.

```bash
cargo aoc --help
# Supply the full commit SHA from an aoc-rust release.
cargo aoc new-year --year 2027 --days 12 --framework-rev "$FRAMEWORK_SHA"
cd advent-of-code-2027
cargo generate-lockfile
cargo fetch --locked
git init -b main
cargo aoc init --day 1
cargo aoc readme
cargo test --locked --offline
```

See [architecture](docs/architecture.md), [measurement and profiling](docs/performance.md), and [contributing and releases](CONTRIBUTING.md).

This independent project references [Advent of Code](https://adventofcode.com/). Publish only your own implementations and original test fixtures and explanations. See the [organizer’s guidelines](https://adventofcode.com/about#faq_copying).

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
