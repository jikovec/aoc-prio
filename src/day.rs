//! Common runtime for independent day binaries.
//!
//! Each day chooses its parsed representation and solver functions. This
//! module handles local input, variant selection, comparison, timing and
//! optional visualization.

use crate::{
    bench::{self, PartStats, Report},
    visual::{Frame, Mode, Options as VisualOptions, Player},
};
use std::{
    collections::HashSet,
    env,
    ffi::OsString,
    fmt, fs,
    hint::black_box,
    io::{self, BufRead, IsTerminal, Write},
    num::{NonZeroU32, NonZeroUsize},
    path::{Path, PathBuf},
    process::ExitCode,
};

/// A day input, solver or visualization error.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The solver function for one implementation. The result is a display value.
pub type Solver<T> = fn(&T) -> Result<String, Error>;

/// The implementations available for one part.
#[derive(Debug)]
pub struct Part<T> {
    /// The readable reference solution. `None` means unimplemented.
    pub reference: Option<Solver<T>>,
    /// The optional optimized solution. `None` means unimplemented.
    pub optimized: Option<Solver<T>>,
}

impl<T> Part<T> {
    fn get(&self, variant: Variant) -> Option<Solver<T>> {
        match variant {
            Variant::Reference => self.reference,
            Variant::Optimized => self.optimized,
        }
    }
}

/// Which implementation to run for a part.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Variant {
    /// The readable implementation.
    #[default]
    Reference,
    /// The separately maintained optimized implementation.
    Optimized,
}

impl fmt::Display for Variant {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Reference => "reference",
            Self::Optimized => "optimized",
        })
    }
}

/// Supplies a day's parser, available solvers, and optional frames.
///
/// Parts are ordered by one-based puzzle part number. Both variants consume
/// the same parsed representation. A solver should produce the same answer
/// across repeated calls with identical input.
pub trait Puzzle {
    /// The input representation shared across parts and variants.
    type Parsed;

    /// Parses one local UTF-8 input. The runtime preserves its line endings.
    fn parse(&self, input: &str) -> Result<Self::Parsed, Error>;

    /// Returns the supported part slots, including unimplemented parts.
    fn parts(&self) -> &[Part<Self::Parsed>];

    /// Optionally emits frames for an implemented part and variant.
    ///
    /// Return `None` when visualization is unavailable. A successful call to
    /// `draw` returns whether playback should continue. Stop producing frames
    /// once it returns false, and propagate I/O errors to the caller.
    fn visualize(
        &self,
        _parsed: &Self::Parsed,
        _part: usize,
        _variant: Variant,
        _draw: &mut dyn FnMut(&Frame) -> io::Result<bool>,
    ) -> Option<Result<(), Error>> {
        None
    }
}

/// Runs a day binary using process arguments and standard streams.
///
/// Pass the day number and `env!("CARGO_MANIFEST_DIR")` from the day crate.
/// With no input override, reads `inputs/dayNN.txt` in that manifest directory.
///
/// Exit codes are 0 for success or help, 1 for runtime failure or a comparison
/// mismatch, 2 for invalid arguments, and 3 for a missing implementation or
/// visualization. A valid selected part can run even if another is missing.
pub fn entry(day: u16, manifest_dir: &str, puzzle: &impl Puzzle) -> ExitCode {
    let stdout = io::stdout();
    let stdin = io::stdin();
    let output_tty = stdout.is_terminal();
    let input_tty = stdin.is_terminal();
    execute(
        day,
        Path::new(manifest_dir),
        puzzle,
        env::args_os().skip(1),
        Streams {
            output: stdout.lock(),
            diagnostics: io::stderr().lock(),
            controls: stdin.lock(),
            output_tty,
            input_tty,
        },
    )
    .into()
}

/// Runs a day with explicit arguments and streams, useful for integration
/// tests and non-interactive callers. Arguments omit the program name.
///
/// This function uses plain, unpaced visualization and the exit code contract
/// of [`entry`]. Output and diagnostics have distinct streams.
pub fn run(
    day: u16,
    manifest_dir: &Path,
    puzzle: &impl Puzzle,
    arguments: impl IntoIterator<Item = OsString>,
    output: impl Write,
    diagnostics: impl Write,
) -> u8 {
    execute(
        day,
        manifest_dir,
        puzzle,
        arguments,
        Streams {
            output,
            diagnostics,
            controls: io::empty(),
            output_tty: false,
            input_tty: false,
        },
    )
}

struct Streams<W, D, R> {
    output: W,
    diagnostics: D,
    controls: R,
    output_tty: bool,
    input_tty: bool,
}

fn execute<W: Write, D: Write, R: BufRead>(
    day: u16,
    manifest_dir: &Path,
    puzzle: &impl Puzzle,
    arguments: impl IntoIterator<Item = OsString>,
    mut streams: Streams<W, D, R>,
) -> u8 {
    let parts = puzzle.parts();
    let options = match Options::parse(arguments, parts.len()) {
        Ok(Some(options)) => options,
        Ok(None) => {
            return match streams.output.write_all(HELP.as_bytes()) {
                Ok(()) => 0,
                Err(error) => {
                    let _ = writeln!(streams.diagnostics, "error: {error}");
                    1
                }
            };
        }
        Err(error) => {
            let _ = writeln!(
                streams.diagnostics,
                "error: {error}\nUse --help for supported day arguments."
            );
            return 2;
        }
    };
    match perform(day, manifest_dir, puzzle, parts, options, &mut streams) {
        Ok(code) => code,
        Err(error) => {
            let _ = writeln!(streams.diagnostics, "error: {error}");
            1
        }
    }
}

fn perform<P: Puzzle, W: Write, D: Write, R: BufRead>(
    day: u16,
    manifest_dir: &Path,
    puzzle: &P,
    parts: &[Part<P::Parsed>],
    options: Options,
    streams: &mut Streams<W, D, R>,
) -> Result<u8, Error> {
    let variant = options.variant.unwrap_or_default();
    let mut missing = false;
    let mut selected = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let number = index + 1;
        if options.part.is_some_and(|wanted| number != wanted) {
            continue;
        }
        let required = match options.operation {
            Operation::Compare => "reference and optimized variants".to_owned(),
            Operation::Bench if options.variant.is_none() => "any variant".to_owned(),
            _ => format!("{variant} variant"),
        };
        let implemented = match options.operation {
            Operation::Compare => part.reference.is_some() && part.optimized.is_some(),
            Operation::Bench if options.variant.is_none() => {
                part.reference.is_some() || part.optimized.is_some()
            }
            _ => part.get(variant).is_some(),
        };
        if implemented {
            selected.push((number, part));
        } else {
            missing = true;
            writeln!(
                streams.diagnostics,
                "part {number}: unimplemented ({required} required)"
            )?;
        }
    }
    if selected.is_empty() {
        if parts.is_empty() {
            writeln!(streams.diagnostics, "unimplemented: no parts configured")?;
        }
        return Ok(3);
    }

    let input_path = options
        .input
        .unwrap_or_else(|| manifest_dir.join(format!("inputs/day{day:02}.txt")));
    let input = fs::read_to_string(&input_path)
        .map_err(|error| context(&format!("could not read {}", input_path.display()), &error))?;
    let parsed = puzzle
        .parse(&input)
        .map_err(|error| context("could not parse input", error.as_ref()))?;

    match options.operation {
        Operation::Run => {
            for (number, part) in selected {
                let answer = solve(
                    part.get(variant).expect("checked variant"),
                    &parsed,
                    number,
                    variant,
                )?;
                writeln!(streams.output, "Part {number}: {answer}")?;
            }
        }
        Operation::Compare => {
            let mut mismatch = false;
            for (number, part) in selected {
                if variants_match(part, &parsed, number)? {
                    writeln!(
                        streams.output,
                        "Part {number}: reference and optimized match"
                    )?;
                } else {
                    mismatch = true;
                    writeln!(
                        streams.diagnostics,
                        "part {number}: reference and optimized answer mismatch"
                    )?;
                }
            }
            if mismatch {
                return Ok(1);
            }
        }
        Operation::Bench => {
            if options.variant.is_none() {
                for &(number, part) in &selected {
                    if part.reference.is_some()
                        && part.optimized.is_some()
                        && !variants_match(part, &parsed, number)?
                    {
                        return Err(io::Error::other(format!(
                            "part {number}: reference and optimized answer mismatch"
                        ))
                        .into());
                    }
                }
            }
            let config = options.benchmark;
            let parse = bench::measure(config, || puzzle.parse(black_box(&input)))
                .map_err(|error| context("could not benchmark parsing", error.as_ref()))?;
            let mut stats = Vec::with_capacity(selected.len());
            for (number, part) in selected {
                let measure = |variant| {
                    let solver = part.get(variant);
                    if options.variant.is_some_and(|wanted| variant != wanted) {
                        return Ok(None);
                    }
                    solver
                        .map(|solver| {
                            bench::measure(config, || {
                                solve(solver, black_box(&parsed), number, variant)
                            })
                        })
                        .transpose()
                };
                let reference = measure(Variant::Reference)?;
                let optimized = measure(Variant::Optimized)?;
                stats.push(PartStats {
                    part: number,
                    reference,
                    optimized,
                });
            }
            Report {
                day,
                config,
                profile: options.profile,
                parse,
                parts: stats,
            }
            .write(&mut streams.output, manifest_dir, options.json)?;
        }
        Operation::Visualize => {
            let mut player = Player::new(
                &mut streams.output,
                &mut streams.controls,
                streams.output_tty,
                streams.input_tty,
                options.visual,
            );
            for (number, _) in selected {
                match puzzle.visualize(&parsed, number, variant, &mut |frame| player.draw(frame)) {
                    Some(result) => result.map_err(|error| {
                        context(
                            &format!("could not visualize part {number}"),
                            error.as_ref(),
                        )
                    })?,
                    None => {
                        missing = true;
                        writeln!(
                            streams.diagnostics,
                            "part {number}: visualization unavailable ({variant} variant)"
                        )?;
                    }
                }
            }
        }
    }
    Ok(if missing { 3 } else { 0 })
}

fn context(message: &str, source: &dyn std::error::Error) -> Error {
    io::Error::other(format!("{message}: {source}")).into()
}

fn solve<T>(solver: Solver<T>, input: &T, part: usize, variant: Variant) -> Result<String, Error> {
    solver(input).map_err(|error| {
        context(
            &format!("could not run part {part} ({variant})"),
            error.as_ref(),
        )
    })
}

fn variants_match<T>(part: &Part<T>, input: &T, number: usize) -> Result<bool, Error> {
    let reference = solve(
        part.reference.expect("checked reference"),
        input,
        number,
        Variant::Reference,
    )?;
    let optimized = solve(
        part.optimized.expect("checked optimized"),
        input,
        number,
        Variant::Optimized,
    )?;
    Ok(reference == optimized)
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Operation {
    #[default]
    Run,
    Bench,
    Compare,
    Visualize,
}

struct Options {
    operation: Operation,
    part: Option<usize>,
    variant: Option<Variant>,
    input: Option<PathBuf>,
    benchmark: bench::Config,
    json: bool,
    profile: &'static str,
    visual: VisualOptions,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            operation: Operation::default(),
            part: None,
            variant: None,
            input: None,
            benchmark: bench::Config::default(),
            json: false,
            profile: if cfg!(debug_assertions) {
                "dev"
            } else {
                "release"
            },
            visual: VisualOptions::default(),
        }
    }
}

impl Options {
    fn parse(
        arguments: impl IntoIterator<Item = OsString>,
        max_part: usize,
    ) -> Result<Option<Self>, String> {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        let mut flags = HashSet::new();

        while let Some(argument) = arguments.next() {
            let flag = argument
                .into_string()
                .map_err(|_| "arguments other than input paths must be UTF-8".to_owned())?;
            if !flags.insert(flag.clone()) {
                return Err(format!("duplicate argument {flag}"));
            }
            let mut value = || {
                arguments
                    .next()
                    .ok_or_else(|| format!("{flag} requires a value"))
            };
            let mut text = || {
                value()?
                    .into_string()
                    .map_err(|_| format!("{flag} requires a UTF-8 value"))
            };
            match flag.as_str() {
                "--help" | "-h" => return Ok(None),
                "--part" => {
                    let part = text()?
                        .parse::<usize>()
                        .ok()
                        .filter(|&number| (1..=max_part).contains(&number));
                    options.part = Some(part.ok_or_else(|| {
                        format!("--part must identify an existing part (this day has {max_part})")
                    })?);
                }
                "--variant" => {
                    options.variant = Some(match text()?.as_str() {
                        "reference" => Variant::Reference,
                        "optimized" => Variant::Optimized,
                        _ => return Err("--variant must be reference or optimized".to_owned()),
                    });
                }
                "--input" => options.input = Some(value()?.into()),
                "--bench" => options.set_operation(Operation::Bench)?,
                "--compare" => options.set_operation(Operation::Compare)?,
                "--visualize" => options.set_operation(Operation::Visualize)?,
                "--warmup" => {
                    options.benchmark.warmup = text()?
                        .parse()
                        .map_err(|_| "--warmup must be a nonnegative integer".to_owned())?
                }
                "--iterations" => {
                    options.benchmark.iterations = text()?
                        .parse::<NonZeroUsize>()
                        .map_err(|_| "--iterations must be a positive integer".to_owned())?
                }
                "--format" => {
                    options.json = match text()?.as_str() {
                        "text" => false,
                        "json" => true,
                        _ => return Err("--format must be text or json".to_owned()),
                    }
                }
                "--profile-name" => {
                    options.profile = match text()?.as_str() {
                        "dev" | "debug" => "dev",
                        "release" => "release",
                        "profiling" => "profiling",
                        _ => {
                            return Err(
                                "--profile-name must be dev, release or profiling".to_owned()
                            );
                        }
                    }
                }
                "--fps" => {
                    options.visual.frames_per_second = text()?
                        .parse::<NonZeroU32>()
                        .map_err(|_| "--fps must be a positive integer".to_owned())?
                }
                "--mode" => {
                    options.visual.mode = match text()?.as_str() {
                        "auto" => Mode::Auto,
                        "plain" => Mode::Plain,
                        "ansi" => Mode::Ansi,
                        _ => return Err("--mode must be auto, plain or ansi".to_owned()),
                    }
                }
                "--step" => options.visual.step = true,
                _ => return Err(format!("unknown argument {flag}")),
            }
        }

        for (operation, restricted, required_flag) in [
            (
                Operation::Bench,
                &["--warmup", "--iterations", "--format", "--profile-name"][..],
                "--bench",
            ),
            (
                Operation::Visualize,
                &["--fps", "--mode", "--step"][..],
                "--visualize",
            ),
        ] {
            if options.operation != operation
                && let Some(flag) = restricted.iter().find(|&&flag| flags.contains(flag))
            {
                return Err(format!("{flag} requires {required_flag}"));
            }
        }
        if options.operation == Operation::Compare && options.variant.is_some() {
            return Err("--compare runs both variants; omit --variant".to_owned());
        }
        Ok(Some(options))
    }

    fn set_operation(&mut self, operation: Operation) -> Result<(), String> {
        if self.operation != Operation::Run {
            return Err("select one operation: --bench, --compare or --visualize".to_owned());
        }
        self.operation = operation;
        Ok(())
    }
}

const HELP: &str = "\
Usage: dayNN [--part N] [--variant reference|optimized] [--input PATH]
             [--bench | --compare | --visualize]

Without an operation flag, run the selected reference solution(s). Input
defaults to inputs/dayNN.txt. An explicit --input path is relative to the
current directory.

--bench     Measure parsing and each requested implementation in-process.
            With no --variant, measure all available variants after checking
            that paired variants return identical answers.
            --warmup N --iterations N --format text|json
            --profile-name dev|release|profiling
--compare   Check both variants' answers for each selected part.
--visualize Draw optional frames with --fps N --mode auto|plain|ansi --step.
--help      Print this help.

Exit codes: 0 success/help, 1 runtime failure/mismatch, 2 invalid arguments,
3 missing implementation or visualization.
";
