//! Generate annual repositories, scaffold independent daily binaries, and maintain
//! explicitly recorded progress. All operations are local and use only tracked
//! configuration and authored metadata.

mod data;
mod files;

use self::data::{Event, Progress, check_version};
use self::files::{Creation, EditLock};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

const START: &str = "<!-- aoc-rust:progress:start -->";
const END: &str = "<!-- aoc-rust:progress:end -->";

/// Project I/O or validation failure. Errors name the affected path or record.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Required inputs for a new annual repository. Customize nonconsecutive dates
/// and individual part counts in the resulting event table before scaffolding.
pub struct NewYear {
    /// Event year in the range 2015–9999.
    pub year: u16,
    /// First release date in Gregorian YYYY-MM-DD form, within the event year.
    pub first_date: String,
    /// Number of consecutive scheduled days, between 1 and 366.
    pub days: u16,
    /// Number of parts per day before the final scheduled day.
    pub parts: u8,
    /// Number of parts for the final scheduled day.
    pub final_parts: u8,
    /// Full lowercase Git commit SHA for the corresponding framework release.
    pub framework_revision: String,
}

fn problem(message: impl Into<String>) -> Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into()).into()
}

fn load_event(root: &Path) -> Result<Event, Error> {
    Event::parse(&files::text(&root.join("event.tsv"))?)
}

fn load_progress(root: &Path, event: &Event) -> Result<Progress, Error> {
    Progress::parse(&files::text(&root.join("progress.tsv"))?, event)
}

fn name(day: u16) -> String {
    format!("day{day:02}")
}

fn discover(root: &Path, event: &Event) -> Result<Vec<u16>, Error> {
    files::directory(&root.join("src"))?;
    let bins = root.join("src/bin");
    files::directory(&bins)?;
    let mut days = Vec::new();

    for entry in fs::read_dir(&bins)? {
        let entry = entry?;
        let filename = entry.file_name();
        let Some(suffix) = filename.to_str().and_then(|s| s.strip_prefix("day")) else {
            continue;
        };
        // Cargo reserves directory main.rs and direct .rs files for auto-discovery.
        // Explicitly require the directory layout for daily targets.
        if !entry.file_type()?.is_dir()
            && !suffix.ends_with(".rs")
            && !suffix.bytes().all(|byte| byte.is_ascii_digit())
        {
            continue;
        }
        let day = suffix
            .parse::<u16>()
            .ok()
            .filter(|&day| event.day(day).is_some() && filename == name(day).as_str())
            .ok_or_else(|| {
                problem(format!(
                    "expected a configured dayNN directory: {}",
                    entry.path().display()
                ))
            })?;
        files::directory(&entry.path())?;
        files::regular(&entry.path().join("main.rs"))?;
        files::directory(&root.join("docs"))?;
        files::directory(&root.join("docs/days"))?;
        files::regular(&root.join(format!("docs/days/{}.md", name(day))))?;
        days.push(day);
    }

    days.sort_unstable();
    Ok(days)
}

fn snapshot(root: &Path) -> Result<(Event, Progress, Vec<u16>), Error> {
    let event = load_event(root)?;
    let progress = load_progress(root, &event)?;
    let days = discover(root, &event)?;
    progress.verify_files(&days)?;
    Ok((event, progress, days))
}

fn generated_readme(original: &str, progress: &str) -> Result<String, Error> {
    let mut starts = original.match_indices(START);
    let mut ends = original.match_indices(END);
    let (Some((start, _)), Some((end, _))) = (starts.next(), ends.next()) else {
        return Err(problem(
            "README.md must contain one pair of progress markers",
        ));
    };
    let after_start = start + START.len();
    if starts.next().is_some()
        || ends.next().is_some()
        || after_start > end
        || !original[..start].ends_with('\n') && start > 0
        || !original[..end].ends_with('\n')
        || !original[after_start..].starts_with(['\n', '\r'])
        || !matches!(
            original.as_bytes()[end + END.len()..].first(),
            None | Some(b'\n' | b'\r')
        )
    {
        return Err(problem(
            "README.md must contain one ordered pair of standalone progress markers",
        ));
    }

    Ok(format!(
        "{}\n\n{progress}\n{}",
        &original[..after_start],
        &original[end..]
    ))
}

fn template(text: &str, year: u16, revision: &str) -> String {
    text.replace("@YEAR@", &year.to_string())
        .replace("@FRAMEWORK_VERSION@", env!("CARGO_PKG_VERSION"))
        .replace("@FRAMEWORK_REVISION@", revision)
        .replace("@RUST_VERSION@", env!("CARGO_PKG_RUST_VERSION"))
}

/// Create an annual project in a nonexistent directory. A normal creation
/// failure removes files created by this operation. Run Git initialization and
/// `cargo generate-lockfile` separately, since dependency acquisition may use
/// the network. Existing directories and files are rejected.
pub fn new_year(destination: &Path, config: &NewYear) -> Result<(), Error> {
    let revision = &config.framework_revision;
    if revision.len() != 40
        || !revision
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(problem(
            "framework revision must be a full 40-character lowercase Git commit SHA",
        ));
    }
    let event = Event::generate(config)?;
    let progress = Progress::empty(&event);
    let readme = generated_readme(
        &template(
            include_str!("../templates/annual-readme.md"),
            event.year,
            revision,
        ),
        &progress.table(&event, &[]),
    )?;

    let mut created = Creation::default();
    created.directory(destination.to_path_buf())?;
    for directory in [
        ".cargo",
        ".github",
        ".github/workflows",
        "src",
        "src/bin",
        "docs",
        "docs/days",
        "tests",
        "inputs",
        "benchmarks",
    ] {
        created.directory(destination.join(directory))?;
    }

    for (path, text) in [
        ("LICENSE-MIT", include_str!("../LICENSE-MIT")),
        ("LICENSE-APACHE", include_str!("../LICENSE-APACHE")),
        (
            "rust-toolchain.toml",
            include_str!("../rust-toolchain.toml"),
        ),
        ("flake.nix", include_str!("../flake.nix")),
        ("flake.lock", include_str!("../flake.lock")),
        (
            ".github/workflows/ci.yml",
            include_str!("../templates/annual-ci.yml"),
        ),
        (
            ".cargo/config.toml",
            include_str!("../templates/annual-cargo-config.toml"),
        ),
        (".gitignore", include_str!("../templates/annual-ignore")),
        ("inputs/.gitignore", "*\n!.gitignore\n"),
        (
            "src/lib.rs",
            "//! Annual Advent of Code project. Each puzzle day is a separate binary.\n",
        ),
        ("src/bin/.gitkeep", ""),
        ("docs/days/.gitkeep", ""),
        (
            "tests/README.md",
            "Use independently authored synthetic fixtures for public tests.\n",
        ),
        (
            "benchmarks/README.md",
            include_str!("../templates/annual-benchmarks.md"),
        ),
        ("AGENTS.md", include_str!("../templates/annual-agents.md")),
        (
            "CHANGELOG.md",
            include_str!("../templates/annual-changelog.md"),
        ),
        (
            "CONTRIBUTING.md",
            include_str!("../templates/annual-contributing.md"),
        ),
        (
            "docs/architecture.md",
            include_str!("../templates/annual-architecture.md"),
        ),
    ] {
        created.file(destination.join(path), text)?;
    }

    created.file(
        destination.join("Cargo.toml"),
        &template(
            include_str!("../templates/annual-cargo.toml"),
            event.year,
            revision,
        ),
    )?;
    created.file(destination.join("event.tsv"), &event.contents())?;
    created.file(destination.join("progress.tsv"), &progress.contents())?;
    created.file(destination.join("README.md"), &readme)?;
    created.finish();
    Ok(())
}

fn part_module() -> &'static str {
    "//! Reference implementation for this part.\n\nuse aoc_rust::day::Solver;\n\npub const SOLVER: Option<Solver<String>> = None;\n"
}

fn day_modules(day: u16, parts: u8) -> (String, String) {
    let mut main = "mod optimized;\n".to_owned();
    let mut optimized =
        "//! Optional faster implementations.\n\nuse aoc_rust::day::Solver;\n\n".to_owned();

    // Module declarations are lexicographic so rustfmt is idempotent even
    // when a project configures more than nine parts.
    let mut modules: Vec<String> = (1..=parts).map(|p| format!("part{p}")).collect();
    modules.sort_unstable();
    for module in modules {
        writeln!(main, "mod {module};").unwrap();
    }
    main.push_str("\nuse aoc_rust::day::{self, Error, Part, Puzzle};\n\nstruct Solution;\n\n");
    writeln!(main, "static PARTS: [Part<String>; {parts}] = [").unwrap();

    for part in 1..=parts {
        writeln!(
            optimized,
            "pub const PART{part}: Option<Solver<String>> = None;"
        )
        .unwrap();
        writeln!(main, "    Part {{\n        reference: part{part}::SOLVER,\n        optimized: optimized::PART{part},\n    }},").unwrap();
    }

    if parts == 1 {
        // rustfmt keeps a single multiline struct as the array's bracket body.
        main = main
            .replace("= [\n    Part {\n        ", "= [Part {\n    ")
            .replace("\n        optimized:", "\n    optimized:")
            .replace("\n    },\n", "\n");
        main.push_str("}];\n");
    } else {
        main.push_str("];\n");
    }

    writeln!(main, "\nimpl Puzzle for Solution {{\n    type Parsed = String;\n\n    fn parse(&self, input: &str) -> Result<Self::Parsed, Error> {{\n        Ok(input.to_owned())\n    }}\n\n    fn parts(&self) -> &[Part<Self::Parsed>] {{\n        &PARTS\n    }}\n}}\n\nfn main() -> std::process::ExitCode {{\n    day::entry({day}, env!(\"CARGO_MANIFEST_DIR\"), &Solution)\n}}").unwrap();
    (main, optimized)
}

/// Scaffold the configured `dayNN` binary and corresponding documentation.
/// Existing work, including an unfinished binary or a standalone notes file,
/// is preserved and reported as a conflict. All new parts start unimplemented.
pub fn init_day(root: &Path, day: u16) -> Result<(), Error> {
    let _lock = EditLock::acquire(root)?;
    let event = load_event(root)?;
    let day = event
        .day(day)
        .ok_or_else(|| problem(format!("day {day} is outside the configured event")))?;
    for directory in ["src", "src/bin", "docs", "docs/days"] {
        files::directory(&root.join(directory))?;
    }
    let binary = root.join("src/bin").join(name(day.number));
    let notes = root.join(format!("docs/days/{}.md", name(day.number)));
    files::unoccupied(&binary)?;
    files::unoccupied(&binary.with_extension("rs"))?;
    files::unoccupied(&notes)?;

    let (main, optimized) = day_modules(day.number, day.parts);
    let mut created = Creation::default();
    created.directory(binary.clone())?;
    created.file(binary.join("main.rs"), &main)?;
    created.file(binary.join("optimized.rs"), &optimized)?;
    for part in 1..=day.parts {
        created.file(binary.join(format!("part{part}.rs")), part_module())?;
    }
    created.file(
        notes,
        &include_str!("../templates/day-notes.md")
            .replace("@DAY@", &day.number.to_string())
            .replace("@DATE@", &day.date.to_string()),
    )?;
    created.finish();
    Ok(())
}

/// Return configured day numbers with discovered Cargo binaries, in ascending
/// order. Reject malformed, out-of-calendar, and undocumented daily binaries.
pub fn days(root: &Path) -> Result<Vec<u16>, Error> {
    let event = load_event(root)?;
    discover(root, &event)
}

/// Verify calendar, progress and daily source/notes consistency.
pub fn validate(root: &Path) -> Result<(), Error> {
    snapshot(root).map(|_| ())
}

/// Summarize recorded stars, local implementation and discovered scaffolds.
pub fn status(root: &Path) -> Result<String, Error> {
    let (event, progress, days) = snapshot(root)?;
    Ok(progress.summary(&event, &days))
}

/// Record manual Advent of Code acceptance for a configured part of an
/// existing daily binary. Repeated recording is idempotent. No answer value
/// is accepted or stored and local progress and test results are independent.
pub fn complete(root: &Path, day: u16, part: u8) -> Result<(), Error> {
    let _lock = EditLock::acquire(root)?;
    let (_, mut progress, days) = snapshot(root)?;
    if !days.contains(&day) {
        return Err(problem(format!("day {day} has no scaffolded binary")));
    }
    if progress.mark_star(day, part)? {
        files::replace(&root.join("progress.tsv"), &progress.contents())?;
    }
    Ok(())
}

/// Update or validate the generated README region, leaving the surrounding
/// author content untouched. Check mode performs no writes.
pub fn readme(root: &Path, check: bool) -> Result<(), Error> {
    let _lock = if check {
        None
    } else {
        Some(EditLock::acquire(root)?)
    };
    let (event, progress, days) = snapshot(root)?;
    let path = root.join("README.md");
    let original = files::text(&path)?;
    let generated = generated_readme(&original, &progress.table(&event, &days))?;
    if original != generated {
        if check {
            return Err(problem("README.md progress is stale; run cargo aoc readme"));
        }

        files::replace(&path, &generated)?;
    }
    Ok(())
}

/// Return the version prepared in the tracked annual release record.
pub fn release(root: &Path) -> Result<String, Error> {
    let event = load_event(root)?;
    Ok(load_progress(root, &event)?.release)
}

/// Return the version named in the tracked annual framework record.
pub fn framework_version(root: &Path) -> Result<String, Error> {
    let event = load_event(root)?;
    Ok(load_progress(root, &event)?.framework)
}

/// Set the tracked annual release version. This does not publish a Git tag or
/// release or update the README. The caller must coordinate related edits.
pub fn configure_release(root: &Path, version: &str) -> Result<(), Error> {
    check_version(version)?;
    let _lock = EditLock::acquire(root)?;
    let (.., mut progress, _) = snapshot(root)?;
    if progress.release != version {
        progress.release = version.to_owned();
        files::replace(&root.join("progress.tsv"), &progress.contents())?;
    }
    Ok(())
}
