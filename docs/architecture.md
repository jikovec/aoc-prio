# Architecture

The reusable framework owns pure Prio helpers, a day template, a minimal host launcher and original synthetic tests. An annual project owns the calendar, progress, day documents and synthetic cases. The annual repository pins the framework Git commit as a submodule; the framework pins the upstream Prio compiler commit.

The host launcher reads a private UTF-8 input file and transports its text and part number through a mode-restricted temporary JSON file using Prio's `--input-file`. It invokes the pinned compiler and default sandbox on the original Prio document and its locked package. It extracts the first return value from the run report. Requests and reports are temporary. Each day shares a build directory under `.aoc/build/`, where Prio validates the source and import closure, toolchain and artifacts before reusing an executable. The compiler holds the per-day output lock through execution. Fixture runs use temporary builds. Each part's function is independent and unimplemented functions fail explicitly.

Prio currently lacks cross-document imports. Composition is an explicit temporary workaround, not a claimed language feature. All reusable algorithms and puzzle logic remain Prio; the Rust launcher handles host-side orchestration. Future ports of the Rust framework's profiling, optimization variants, graph/grid utilities, visualization, annual creation and release automation must be independently tested.

The tracked progress table separates local implementation and verification from owner-confirmed stars. All fixtures must be independently authored. Never publish private input, raw answers, copied puzzle examples or generated artifacts.
