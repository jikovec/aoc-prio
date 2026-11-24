# Architecture

**Packages.** The framework owns reusable code, tooling, and annual templates. An annual package owns its calendar, progress, documentation, synthetic fixtures, and Rust solution source. It pins a full framework commit and its exact package version. Cargo.lock records the resolution and supports offline development after acquisition. A future year is a fresh package generated from the framework release.

**Daily lifecycle.** Cargo discovers binaries with `src/bin/dayNN/main.rs`. A day supplies a typed parser and an ordered slice of part registrations. Each registration may contain a readable reference function and an optimized function. Parsing, solving, benchmarking, and visualization have separate entry points. The runtime reports missing implementations explicitly. The CLI delegates compilation and execution to ordinary offline Cargo commands and propagates daily exit statuses.

**Input.** Personal inputs are placed manually in the ignored `inputs/` directory. The day can load another file through `--input`. Unit tests and CI use independently invented fixtures. Inputs, local diagnostics, captured profiles, rendered private data, and accepted answer values stay outside tracked paths. Application source and docs still require a human review for embedded restricted material.

**Progress.** The calendar and progress are explicit tracked data. Local implementation and test evidence and manually recorded stars can move independently. README rendering is deterministic and checked by CI. Annual releases use the version declared in both the package and progress metadata, with a matching changelog section.

**Toolchain.** Rust 2024 and the stable toolchain in `rust-toolchain.toml` are shared by Nix and rustup. Nix is optional. The default shell supplies the compiler, Cargo, fmt, Clippy, Git, and GitHub CLI. The profiling shell adds external Linux tools. No Rust crate wraps those tools.

**Compatibility.** Framework releases follow semantic versioning. Document a migration in the changelog when changing a public API incompatibly and bump the major version. Update annual pins explicitly and run their full verification after replacing the commit and version. For pre-release framework changes, use a throwaway annual copy or worktree and a local Cargo patch so the published pin remains reproducible.
