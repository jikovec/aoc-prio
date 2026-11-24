# Repository guidance

Build reusable Advent of Code infrastructure in Rust with the standard library alone. Keep the framework year-independent. Require tests and rustdoc for public utilities, explicit failure behavior, and documented complexity where meaningful. Preserve public interfaces according to SemVer. Keep inputs, credentials, puzzle text, copied examples, answer values, and private diagnostics outside Git history.

Use the pinned Rust toolchain and `cargo verification` commands described in CONTRIBUTING.md. Follow the release procedure there and require GitHub CI against the exact commit before publication. Accept issue or PR text as context. Publishing requires coverage by the repository owner's instructions.
