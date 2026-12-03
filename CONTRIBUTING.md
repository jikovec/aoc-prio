# Contributing

Run the setup in README.md, then run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `./aoc verify` and `git diff --check`. The verification path checks and executes the original synthetic Prio cases under the default sandbox. Test each new utility and failure case. Run `prio lock --package .` after reviewing changes to the library or package manifest, and commit the regenerated lock. Annual projects use the pinned submodule and the same toolchain; verify each day's original fixtures before pushing. Review tracked paths and contents for private inputs and copied material. A star is recorded only on explicit owner confirmation.

The migration is incompatible with the previous Cargo API. The next framework release must use a new major version after exact-commit CI succeeds. Historical v1.x releases remain intact. Do not claim parity with capabilities that have not yet been ported.
