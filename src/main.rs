#![forbid(unsafe_code)]

mod event;

use clap::{Parser, Subcommand};
use event::{Calendar, Progress};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use tempfile::{Builder, TempDir};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Day = u8;

const FRAMEWORK: &str = env!("CARGO_MANIFEST_DIR");

#[derive(Parser)]
#[command(name = "aoc", about = "Run Prio Advent of Code workflows")]
struct Args {
    #[arg(long, default_value = FRAMEWORK)]
    root: PathBuf,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    Init {
        #[arg(long)]
        day: Day,
    },
    Run {
        #[arg(long)]
        day: Day,
        #[arg(long)]
        part: u8,
        #[arg(long)]
        input: Option<PathBuf>,
    },
    Test {
        #[arg(long)]
        day: Day,
    },
    Complete {
        #[arg(long)]
        day: Day,
        #[arg(long)]
        part: u8,
        #[arg(long, required = true)]
        confirm_star: bool,
    },
    Verify,
    Progress,
    Readme {
        #[arg(long)]
        check: bool,
    },
}

fn run_prio(action: &str, program: &Path, extra: &[&OsStr], lock: Option<File>) -> Result<()> {
    let executable = env::var_os("PRIO").unwrap_or_else(|| "prio".into());
    let mut command = Command::new(executable);
    command.arg(action).arg(program).args(extra);
    if let Some(lock) = lock {
        // The request comes through --input-file. Let Prio retain the lock on
        // stdin so an interrupted launcher cannot unlock a running build.
        command.stdin(lock);
    }
    let status = command.status()?;
    if !status.success() {
        return Err(format!("Prio {action} failed ({status})").into());
    }
    Ok(())
}

fn compose(framework: &Path, source: &Path, scratch: &Path) -> Result<PathBuf> {
    let program = scratch.join("program.prio");
    let source = fs::read_to_string(source)?;
    let utilities = fs::read_to_string(framework.join("lib/utilities.prio"))?;
    fs::write(&program, format!("{}\n\n{utilities}", source.trim_end()))?;
    Ok(program)
}

fn scratch_directory(prefix: &str) -> std::io::Result<TempDir> {
    Builder::new()
        .prefix(prefix)
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
}

fn execute(
    framework: &Path,
    source: &Path,
    text: &str,
    part: u8,
    cache: Option<&Path>,
) -> Result<Value> {
    let scratch = scratch_directory("aoc-prio-")?;
    let request = scratch.path().join("input.json");
    fs::write(
        &request,
        serde_json::to_vec(&json!({ "text": text, "part": part }))?,
    )?;
    let report = scratch.path().join("report.json");
    let mut options = vec![
        OsStr::new("--input-file"),
        request.as_os_str(),
        OsStr::new("--report"),
        report.as_os_str(),
    ];
    let mut lock = None;
    if let Some(cache) = cache {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(cache)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(cache.join(".lock"))?;
        file.lock()?;
        lock = Some(file);
        // Share the build between parts. Prio validates the composed source,
        // toolchain identity, and artifact hashes before reuse.
        options.extend([OsStr::new("--out-dir"), cache.as_os_str()]);
    }
    let program = compose(framework, source, cache.unwrap_or(scratch.path()))?;
    run_prio("run", &program, &options, lock)?;
    let result: Value =
        serde_json::from_slice(&fs::read(report)?).map_err(|_| "invalid Prio run report")?;
    if result["status"] != "completed" || result["denied_calls"].as_u64() != Some(0) {
        return Err("Prio run did not complete without denied capabilities".into());
    }
    result["detail"]["values"]
        .as_array()
        .and_then(|values| values.first())
        .cloned()
        .ok_or_else(|| "solver returned no value".into())
}

fn check(framework: &Path, source: &Path) -> Result<()> {
    let scratch = scratch_directory("aoc-prio-check-")?;
    run_prio(
        "check",
        &compose(framework, source, scratch.path())?,
        &[],
        None,
    )
}

fn fixtures(framework: &Path, source: &Path, path: &Path, parts: u8) -> Result<BTreeSet<u8>> {
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(path)?)?;
    if cases.is_empty() {
        return Err(format!("{}: expected nonempty fixture list", path.display()).into());
    }
    let mut covered = BTreeSet::new();
    for (index, case) in cases.iter().enumerate() {
        let invalid = || format!("{}: invalid fixture {}", path.display(), index + 1);
        let part = case["part"]
            .as_u64()
            .and_then(|part| u8::try_from(part).ok())
            .filter(|part| (1..=parts).contains(part))
            .ok_or_else(invalid)?;
        let text = case["text"].as_str().ok_or_else(invalid)?;
        let expected = case.get("expected").ok_or_else(invalid)?;
        let actual = execute(framework, source, text, part, None)?;
        if &actual != expected {
            return Err(
                format!("{}: synthetic fixture {} failed", path.display(), index + 1).into(),
            );
        }
        covered.insert(part);
    }
    let name = source
        .file_name()
        .unwrap_or(source.as_os_str())
        .to_string_lossy();
    println!("{name}: {} synthetic fixtures passed", cases.len());
    Ok(covered)
}

fn audit(root: &Path, framework: &Path) -> Result<()> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()?;
    if !output.status.success() {
        return Err("git ls-files failed during tracked-path audit".into());
    }
    for name in std::str::from_utf8(&output.stdout)?.split_terminator('\0') {
        let path = Path::new(name);
        let owned_rust = root == framework
            && matches!(name, "src/main.rs" | "src/event.rs" | "tests/launcher.rs");
        let restricted = path.components().next().is_some_and(|head| {
            [
                "inputs",
                "profiles",
                "visualizations",
                ".aoc",
                "prio-out",
                "target",
            ]
            .iter()
            .any(|entry| head.as_os_str() == *entry)
        }) && name != "inputs/.gitignore"
            || path
                .components()
                .any(|part| matches!(part.as_os_str().to_str(), Some("prio-out" | "__pycache__")))
            || matches!(
                path.extension().and_then(OsStr::to_str),
                Some("s" | "profraw" | "pyc")
            )
            || !owned_rust && path.extension() == Some(OsStr::new("rs"))
            || path
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|file| file.starts_with(".env"))
            || name.contains(".local.");
        if restricted {
            return Err(format!("restricted tracked path: {name}").into());
        }
    }
    Ok(())
}

fn day_source(root: &Path, day: Day) -> PathBuf {
    root.join(format!("days/day{day:02}.prio"))
}

fn day_fixtures(root: &Path, day: Day) -> PathBuf {
    root.join(format!("tests/day{day:02}.json"))
}

fn init(framework: &Path, source: &Path, year: i32, day: Day, parts: u8) -> Result<()> {
    let parent = source
        .parent()
        .ok_or("day source has no parent directory")?;
    fs::create_dir_all(parent)?;
    let body = fs::read_to_string(framework.join("templates/day.prio"))?;
    let stubs = (1..=parts)
        .map(|part| {
            format!("function part{part}(text)\n  error(\"part {part} not implemented\")\nend")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let dispatch = (1..=parts)
        .map(|part| format!("  if input.part == {part} then return part{part}(input.text) end"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = body
        .replace("@YEAR@", &year.to_string())
        .replace("@DAY@", &format!("{day:02}"))
        .replace("@PARTS@", &stubs)
        .replace("@DISPATCH@", &dispatch);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(source)?
        .write_all(body.as_bytes())?;
    Ok(())
}

fn verify(framework: &Path, root: &Path, calendar: &Calendar, progress: &Progress) -> Result<()> {
    for (&day, &parts) in &calendar.days {
        let source = day_source(root, day);
        let cases = day_fixtures(root, day);
        let mut covered = BTreeSet::new();
        if source.try_exists()? {
            check(framework, &source)?;
            if cases.try_exists()? {
                covered = fixtures(framework, &source, &cases, parts)?;
            }
        } else if cases.try_exists()? {
            return Err(format!("orphan fixture: {}", cases.display()).into());
        }
        if !progress
            .verified_parts(day)
            .all(|part| covered.contains(&part))
        {
            return Err(
                format!("day {day}: verified parts need passing synthetic fixtures").into(),
            );
        }
    }
    progress.update_readme(root, calendar, true)
}

fn validate_part(part: u8, parts: u8) -> Result<()> {
    if !(1..=parts).contains(&part) {
        return Err("part is not in the tracked event calendar".into());
    }
    Ok(())
}

fn run(args: Args) -> Result<()> {
    let framework = Path::new(FRAMEWORK).canonicalize()?;
    let root = args.root.canonicalize()?;
    if matches!(args.command, Action::Verify) {
        audit(&root, &framework)?;
        fixtures(
            &framework,
            &framework.join("tests/utilities.prio"),
            &framework.join("tests/utilities.json"),
            1,
        )?;
        if root == framework {
            return Ok(());
        }
    }
    let calendar = Calendar::read(&root)?;
    let mut progress = Progress::read(&root, &calendar)?;
    match args.command {
        Action::Init { day } => {
            let source = day_source(&root, day);
            init(
                &framework,
                &source,
                calendar.year,
                day,
                calendar.parts(day)?,
            )?;
            progress.update_readme(&root, &calendar, false)?;
            println!("{}", source.display());
        }
        Action::Run { day, part, input } => {
            validate_part(part, calendar.parts(day)?)?;
            let input = input.unwrap_or_else(|| root.join(format!("inputs/day{day:02}.txt")));
            // Reading as UTF-8 preserves CRLF and trailing newlines.
            let text = fs::read_to_string(input)?;
            let cache = root.join(format!(".aoc/build/day{day:02}"));
            println!(
                "{}",
                execute(
                    &framework,
                    &day_source(&root, day),
                    &text,
                    part,
                    Some(&cache)
                )?
            );
        }
        Action::Test { day } => {
            fixtures(
                &framework,
                &day_source(&root, day),
                &day_fixtures(&root, day),
                calendar.parts(day)?,
            )?;
        }
        Action::Complete {
            day,
            part,
            confirm_star: _,
        } => {
            validate_part(part, calendar.parts(day)?)?;
            progress.confirm_star(&root, day, part)?;
            progress.update_readme(&root, &calendar, false)?;
        }
        Action::Verify => verify(&framework, &root, &calendar, &progress)?,
        Action::Progress => println!("{}", progress.render(&root, &calendar)),
        Action::Readme { check } => progress.update_readme(&root, &calendar, check)?,
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aoc: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_permissions_exclude_other_users() {
        let scratch = scratch_directory("aoc-permission-test-").unwrap();
        let mode = fs::metadata(scratch.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}
