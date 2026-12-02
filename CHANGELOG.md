# Changelog

## Unreleased — Prio migration (breaking)
- Move host-side orchestration and launcher tests to Rust. The `./aoc` command now uses Cargo.

- Replace the Rust-authored framework with Prio-authored utilities, native execution, day scaffolding, original fixture tests and progress tracking.
- Pin the Prio language compiler by commit; retain old release tags and history.
- The previous Rust profiling, visualization, optimization comparisons and release tools are not yet ported.

Earlier Rust release changelogs remain available at the corresponding Git tags.
