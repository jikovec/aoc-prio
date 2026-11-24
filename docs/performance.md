# Measurement and profiling

Run these commands from an annual repository after implementing the selected part. Choose a reproducible synthetic input for public reports. The default input is personal. Inspect raw outputs and retain them locally.

```bash
cargo aoc bench --day 1 --part 1 --warmup 20 --iterations 100
cargo aoc bench --day 1 --part 1 --variant optimized --format json
cargo aoc bench --day 1 --part 1 --debug
cargo aoc compare --day 1 --part 1 --release
```

Time sources are monotonic. Input loading, startup, and terminal rendering are outside solver measurements. Parsing and solving have separate measurements. Use the same fixture, compilation profile, warm-ups, and sample counts for compared variants. Report absolute change as reference minus optimized time and relative change as that difference divided by reference time. Repeat measurements if the effect is close to run-to-run variation. Keep the compiler, framework version, Git revision, scope, and hardware context with any published aggregate. Variant comparison verifies output equality on the selected input. Add differential tests with independently checked representative and boundary fixtures.

## Linux tools

```bash
nix develop .#profiling
cargo aoc profile --day 1 --part 1 --variant reference --tool perf
cargo aoc profile --day 1 --part 1 --variant optimized --tool time
cargo aoc profile --day 1 --part 1 --tool perf-record
```

| Option | Evidence |
| --- | --- |
| `perf` | Available performance counters such as CPU time, instructions, branch misses, and cache misses |
| `perf-record` | Sampled call stacks for identifying hot functions |
| `callgrind` | Instrumented instruction counts and call graph |
| `massif` | Heap-use snapshots by allocation site |
| `heaptrack` | Allocation counts and allocation lifetimes |
| `time` | GNU time process accounting and peak resident memory |

Profiles use optimized binaries with symbols. The output goes under ignored `profiles/` directories. A host may restrict kernel counters or unsupported events. The command reports the profiler’s failure. It leaves system policy to the host. Results include tool overhead and whole-process startup or parsing when the profiler measures all of a process.

To generate a local flame graph after `perf-record`, replace the example path with the directory printed by the command:

```bash
set -o pipefail
profile_dir=profiles/DIRECTORY_PRINTED_BY_PERF_RECORD
perf script -i "$profile_dir/perf.data" |
  stackcollapse-perf.pl |
  flamegraph.pl > "$profile_dir/flamegraph.svg"
```

Review any aggregate before publishing. Raw samples, frames, traces, and SVGs can contain paths, process details, or puzzle-derived content.
