# Architecture

The reusable framework owns pure Prio helpers, a day template, a minimal host launcher and original synthetic tests. An annual project owns the calendar, progress, day documents and synthetic cases. The annual repository pins the framework Git commit as a submodule; the framework pins the upstream Prio compiler commit.

The host launcher reads a private UTF-8 input file and transports its text and part number through a mode-restricted temporary JSON file using Prio's `--input-file`. It composes trusted tracked Prio script sections in a temporary directory, invokes the pinned compiler and default sandbox, and extracts the first return value from the run report. No input text is inserted into code and no host capabilities are granted. The temporary source, report and native artifacts are deleted when the command exits. An individual day is a single independently runnable program through the launcher. Each part's function is independent; unimplemented functions fail explicitly.

Prio currently lacks cross-document imports. Composition is an explicit temporary workaround, not a claimed language feature. All reusable algorithms and puzzle logic remain Prio; the Rust launcher handles host-side orchestration. Future ports of the Rust framework's profiling, optimization variants, graph/grid utilities, visualization, annual creation and release automation must be independently tested.

The tracked progress table separates local implementation and verification from owner-confirmed stars. All fixtures must be independently authored. Never publish private input, raw answers, copied puzzle examples or generated artifacts.
