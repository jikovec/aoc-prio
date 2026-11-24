use aoc_rust::{
    bench::{self, Config, Stats},
    day::{self, Error, Part, Puzzle, Variant},
    visual::{Color, Frame, Mode, Options, Player},
};
use std::{
    ffi::OsString,
    fs,
    io::{self, Cursor},
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "aoc-runtime-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct Values(Vec<i64>);

fn sum(values: &Values) -> Result<String, Error> {
    Ok(values.0.iter().sum::<i64>().to_string())
}

fn sum_alternative(values: &Values) -> Result<String, Error> {
    Ok(values.0.iter().rev().sum::<i64>().to_string())
}

fn product(values: &Values) -> Result<String, Error> {
    Ok(values.0.iter().product::<i64>().to_string())
}

struct Example([Part<Values>; 2]);

impl Puzzle for Example {
    type Parsed = Values;

    fn parse(&self, input: &str) -> Result<Self::Parsed, Error> {
        Ok(Values(
            input
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<_, _>>()?,
        ))
    }

    fn parts(&self) -> &[Part<Self::Parsed>] {
        &self.0
    }

    fn visualize(
        &self,
        parsed: &Self::Parsed,
        part: usize,
        variant: Variant,
        draw: &mut dyn FnMut(&Frame) -> io::Result<bool>,
    ) -> Option<Result<(), Error>> {
        let frame =
            Frame::from_lines([format!("part {part}, {variant}: {} values", parsed.0.len())]);
        Some(draw(&frame).map(|_| ()).map_err(Into::into))
    }
}

const EXAMPLE: Example = Example([
    Part {
        reference: Some(sum),
        optimized: Some(sum_alternative),
    },
    Part {
        reference: Some(product),
        optimized: None,
    },
]);

fn invoke(path: &Path, example: &Example, args: &[&str]) -> (u8, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = day::run(
        7,
        path,
        example,
        args.iter().map(OsString::from),
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn absent_part_is_explicit_even_without_input() {
    let dir = FixtureDir::new();
    let (code, out, err) = invoke(&dir.0, &EXAMPLE, &["--part", "2", "--variant", "optimized"]);
    assert_eq!(code, 3);
    assert!(out.is_empty());
    assert!(
        err.contains("part 2") && err.contains("unimplemented"),
        "{err}"
    );
}

#[test]
fn day_runs_both_parts_with_default_input_and_one_with_an_override() {
    let dir = FixtureDir::new();
    fs::create_dir(dir.0.join("inputs")).unwrap();
    fs::write(dir.0.join("inputs/day07.txt"), "3 -4 5\n").unwrap();
    let alternate = dir.0.join("test input.txt");
    fs::write(&alternate, "2 6\n").unwrap();
    let (code, out, err) = invoke(&dir.0, &EXAMPLE, &[]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (0, "Part 1: 4\nPart 2: -60\n", "")
    );
    let (code, out, _) = invoke(
        &dir.0,
        &EXAMPLE,
        &["--part", "2", "--input", alternate.to_str().unwrap()],
    );
    assert_eq!((code, out.as_str()), (0, "Part 2: 12\n"));
}

#[test]
fn compare_requires_both_variants_and_flags_a_wrong_optimized_answer() {
    let dir = FixtureDir::new();
    fs::create_dir(dir.0.join("inputs")).unwrap();
    fs::write(dir.0.join("inputs/day07.txt"), "3 -4 5").unwrap();
    let (code, out, err) = invoke(&dir.0, &EXAMPLE, &["--compare"]);
    assert_eq!(code, 3);
    assert!(out.contains("Part 1") && out.contains("match"));
    assert!(err.contains("part 2"));
    let broken = Example([
        Part {
            reference: Some(sum),
            optimized: Some(product),
        },
        Part {
            reference: None,
            optimized: None,
        },
    ]);
    let (code, out, err) = invoke(&dir.0, &broken, &["--part", "1", "--compare"]);
    assert_eq!(code, 1);
    assert!(!out.contains("-60") && !err.contains("-60"), "{out} {err}");
    assert!(err.contains("mismatch"), "{err}");
    let (code, out, err) = invoke(
        &dir.0,
        &broken,
        &[
            "--part",
            "1",
            "--bench",
            "--iterations",
            "2",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 1);
    assert!(out.is_empty() && err.contains("mismatch"), "{out} {err}");
}

#[test]
fn timing_statistics_and_iteration_counts_are_consistent() {
    let stats = Stats::from_samples(&[
        Duration::from_nanos(5),
        Duration::from_nanos(1),
        Duration::from_nanos(7),
        Duration::from_nanos(3),
    ])
    .unwrap();
    assert_eq!(stats.min_ns, 1.0);
    assert_eq!(stats.max_ns, 7.0);
    assert_eq!(stats.mean_ns, 4.0);
    assert_eq!(stats.median_ns, 4.0);
    assert!((stats.stddev_ns - 5_f64.sqrt()).abs() < 1e-12);
    assert_eq!(stats.total_ns, 16.0);
    assert!(Stats::from_samples(&[]).is_none());

    let mut calls = 0;
    let config = Config {
        warmup: 3,
        iterations: NonZeroUsize::new(7).unwrap(),
    };
    let stats = bench::measure(config, || -> Result<usize, Error> {
        calls += 1;
        Ok(calls)
    })
    .unwrap();
    assert_eq!(calls, 10);
    assert_eq!(stats.samples, 7);
    assert!(stats.min_ns <= stats.median_ns && stats.median_ns <= stats.max_ns);
}

#[test]
fn benchmark_json_contains_separate_stages_without_input_or_answers() {
    let dir = FixtureDir::new();
    fs::create_dir(dir.0.join("inputs")).unwrap();
    fs::write(dir.0.join("inputs/day07.txt"), "1343265207 5932280630").unwrap();
    let (code, out, err) = invoke(
        &dir.0,
        &EXAMPLE,
        &[
            "--part",
            "1",
            "--bench",
            "--iterations",
            "2",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with('{') && out.ends_with("}\n"));
    for key in [
        "metadata",
        "parse",
        "reference",
        "optimized",
        "median_ns",
        "comparisons",
    ] {
        assert!(out.contains(&format!("\"{key}\"")), "{out}");
    }
    for private_value in ["1343265207", "5932280630", "7275545837"] {
        assert!(!out.contains(private_value), "{out}");
    }
    assert!(!out.contains(dir.0.to_str().unwrap()), "{out}");
}

#[test]
fn visual_plain_output_sanitizes_controls_and_prints_annotations() {
    let mut out = Vec::new();
    let mut frame = Frame::from_lines(["a\u{1b}[2J", "λb"]);
    assert!(frame.highlight(1, 1, Color::Cyan));
    assert!(!frame.highlight(1, 2, Color::Cyan));
    frame.set_legend("visit");
    let mut player = Player::new(
        &mut out,
        Cursor::new(b""),
        false,
        false,
        Options {
            mode: Mode::Ansi,
            ..Options::default()
        },
    );
    assert!(player.draw(&frame).unwrap());
    assert_eq!(String::from_utf8(out).unwrap(), "a�[2J\nλb\nvisit\n");
}

#[test]
fn visual_step_is_interruptible_and_ansi_color_is_reset_between_frames() {
    let mut out = Vec::new();
    let mut frame = Frame::from_lines(["#"]);
    frame.highlight(0, 0, Color::Cyan);
    let mut player = Player::new(
        &mut out,
        Cursor::new(b"\nq\n"),
        true,
        true,
        Options {
            mode: Mode::Ansi,
            step: true,
            ..Options::default()
        },
    );
    assert!(player.draw(&frame).unwrap());
    assert!(player.draw(&frame).unwrap());
    assert!(!player.draw(&frame).unwrap());
    assert!(!player.draw(&frame).unwrap());
    let ansi = String::from_utf8(out).unwrap();
    assert_eq!(ansi.matches("\x1b[36m#\x1b[0m").count(), 2, "{ansi:?}");
}

#[test]
fn compare_and_visualize_use_distinct_terminal_modes() {
    let dir = FixtureDir::new();
    fs::create_dir(dir.0.join("inputs")).unwrap();
    fs::write(dir.0.join("inputs/day07.txt"), "3 -4 5").unwrap();
    let (code, out, err) = invoke(
        &dir.0,
        &EXAMPLE,
        &["--part", "1", "--variant", "optimized", "--visualize"],
    );
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (0, "part 1, optimized: 3 values\n", "")
    );
    let (code, _, err) = invoke(&dir.0, &EXAMPLE, &["--compare", "--visualize"]);
    assert_eq!(code, 2);
    assert!(err.contains("one operation"));
}
