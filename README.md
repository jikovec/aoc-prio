# aoc-prio

Reusable Advent of Code infrastructure written in [Prio](https://github.com/trioseed/prio-lang), formerly aoc-rust. Daily solvers and common algorithms are authored as Prio and compiled to native executables through Prio's Rust/assembly pipeline. Git history and previous Rust releases are retained; they are not the current framework.

## Setup

On a Linux host with Nix, enter the development shell for the pinned Prio revision:

```sh
nix develop "github:trioseed/prio-lang/$(cat prio-revision)"
```

From that shell, build Prio and verify the framework.

```sh
mkdir -p .aoc
nix build --out-link .aoc/prio "github:trioseed/prio-lang/$(cat prio-revision)#prio"
export PRIO="$PWD/.aoc/prio/bin/prio"
./aoc verify
```

The pinned revision is shared by CI and annual projects. Use the same binary when operating offline. The `aoc` launcher uses Cargo and the committed dependency lockfile. The first build may fetch dependencies. Use Rust 1.95 or newer with Cargo if running outside the development shell. The Prio host retains its default sandbox; no capabilities are granted to puzzle programs.

An annual repository pins this framework as a Git submodule at `framework/`, places its `event.tsv` and `progress.tsv` at the root, and invokes `framework/aoc --root .`. See [the 2026 repository](https://github.com/jikovec/advent-of-code-2026) for the canonical annual layout. Create a day with `init --day N`, then run `run --day N --part P` and `test --day N`. Inputs are manually downloaded into ignored storage. The annual package declares the pinned `framework/` submodule as a local dependency. Day documents import its utilities with `## import util`. The launcher gives Prio each original day file and the annual package root. Commit an updated `prio.lock.prio` after reviewing framework pins. Runs share the compiled program for each day under `.aoc/build/`. Never edit generated artifacts.

See [architecture](docs/architecture.md) and [contributing](CONTRIBUTING.md). The old Cargo APIs, native Rust benchmarks, profiling, visualization and release automation are historical; they are not yet ported. The current launcher implements scaffolding, sandboxed execution, synthetic fixture testing, verification, progress and explicit star recording.

This independent project references [Advent of Code](https://adventofcode.com/). Publish only your own implementations and original fixtures. Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
