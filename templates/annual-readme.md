# Advent of Code @YEAR@

An independent Rust portfolio for the [@YEAR@ Advent of Code event](https://adventofcode.com/@YEAR@). Each day is a separate binary. The project uses the Rust standard library and [aoc-rust](https://github.com/jikovec/aoc-rust), pinned to the commit for framework release `v@FRAMEWORK_VERSION@` through Cargo.

## Getting started

Run `nix develop` on NixOS, or use a Rustup installation on another OS. Run `cargo fetch --locked` once before using Cargo offline.

```sh
cargo install --locked --git https://github.com/jikovec/aoc-rust --rev @FRAMEWORK_REVISION@ --bin cargo-aoc
cargo aoc install-hook
cargo aoc init --day 1
cargo aoc readme
```

Save the manually downloaded input at `inputs/day01.txt`. Add the parser in `src/bin/day01/main.rs` as needed and implement each reference solver in its `partN.rs` module. Change that part's `SOLVER` constant to `Some(solve)`. Return an explicit error for invalid input.

```sh
cargo run --offline --bin day01 -- --part 1
cargo test --offline --bin day01
cargo aoc bench --day 1 --part 1
```

See [the development guide](CONTRIBUTING.md), [repository architecture](docs/architecture.md) and [benchmark recording policy](benchmarks/README.md).

## Progress

<!-- aoc-rust:progress:start -->
<!-- aoc-rust:progress:end -->

Puzzle statements, personal puzzle inputs and copied examples belong with the [original event](https://adventofcode.com/about#faq_copying). Repository fixtures are independently authored. Solution code is available under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
