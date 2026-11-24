use aoc_rust::project::{self, NewYear};
use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod profile;
mod release;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T> = std::result::Result<T, Error>;

const HELP: &str = "cargo aoc — Advent of Code repository tooling

  new-year --year YYYY --framework-rev SHA [--path DIR] [--first-date YYYY-MM-DD]
           [--days N] [--parts N] [--final-parts N]
  init --day N
  run --day N | --all [--part N] [--variant reference|optimized] [--input PATH]
      [--release]
  test --day N | --all
  bench --day N | --all [--part N] [--variant reference|optimized] [--input PATH]
        [--debug] [--warmup N] [--iterations N] [--format text|json]
  compare --day N [--part N] [--input PATH] [--release]
  profile --day N [--part N] [--variant reference|optimized] [--input PATH]
          [--tool perf|perf-record|callgrind|massif|heaptrack|time]
  visualize --day N [--part N] [--variant reference|optimized] [--input PATH]
            [--fps N] [--mode auto|plain|ansi] [--step]
  status
  complete --day N --part N
  readme [--check]
  verify
  install-hook
  release [--publish] [--repo OWNER/NAME]

Use the repository root for project commands. --input applies to one day.
Exit codes: 0 success, 1 failure, 2 usage error, 3 unimplemented selection.
";

struct Options {
    verb: String,
    values: BTreeMap<String, OsString>,
}

#[derive(Clone, Copy)]
enum Selection {
    One(u16),
    All,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Option<Self>> {
        let first = args.next();
        let verb = if first.as_deref() == Some(OsStr::new("aoc")) {
            args.next()
        } else {
            first
        };
        let Some(verb) = verb else { return Ok(None) };
        let verb = verb.into_string().map_err(|_| "command must be UTF-8")?;
        if matches!(verb.as_str(), "help" | "--help" | "-h") {
            return Ok(None);
        }
        let (value_flags, switches): (&[&str], &[&str]) = match verb.as_str() {
            "new-year" => (
                &[
                    "year",
                    "framework-rev",
                    "path",
                    "first-date",
                    "days",
                    "parts",
                    "final-parts",
                ],
                &[],
            ),
            "init" => (&["day"], &[]),
            "run" => (&["day", "part", "variant", "input"], &["all", "release"]),
            "test" => (&["day"], &["all"]),
            "bench" => (
                &[
                    "day",
                    "part",
                    "variant",
                    "input",
                    "warmup",
                    "iterations",
                    "format",
                ],
                &["all", "debug"],
            ),
            "compare" => (&["day", "part", "input"], &["release"]),
            "profile" => (&["day", "part", "variant", "input", "tool"], &[]),
            "visualize" => (
                &["day", "part", "variant", "input", "fps", "mode"],
                &["step"],
            ),
            "complete" => (&["day", "part"], &[]),
            "readme" => (&[], &["check"]),
            "status" | "verify" | "install-hook" => (&[], &[]),
            "release" => (&["repo"], &["publish"]),
            _ => return Err(format!("unknown command {verb:?}").into()),
        };
        let mut values = BTreeMap::new();
        while let Some(raw) = args.next() {
            if raw == "--help" || raw == "-h" {
                return Ok(None);
            }
            let flag = raw
                .to_str()
                .and_then(|value| value.strip_prefix("--"))
                .ok_or_else(|| format!("expected a flag, got {raw:?}"))?;
            let value = if switches.contains(&flag) {
                OsString::new()
            } else if value_flags.contains(&flag) {
                args.next()
                    .filter(|value| !value.is_empty() && !value.to_string_lossy().starts_with("--"))
                    .ok_or_else(|| format!("--{flag} needs a value"))?
            } else {
                return Err(format!("--{flag} is unsupported for {verb}").into());
            };
            if values.insert(flag.to_owned(), value).is_some() {
                return Err(format!("--{flag} was provided twice").into());
            }
        }
        let options = Self { verb, values };
        options.validate()?;
        Ok(Some(options))
    }

    fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    fn value(&self, name: &str) -> Result<Option<&str>> {
        self.values
            .get(name)
            .map(|value| {
                value
                    .to_str()
                    .ok_or_else(|| format!("--{name} must be UTF-8").into())
            })
            .transpose()
    }

    fn required(&self, name: &str) -> Result<&str> {
        self.value(name)?
            .ok_or_else(|| format!("--{name} is required").into())
    }

    fn number(&self, name: &str, min: u16, max: u16) -> Result<Option<u16>> {
        self.value(name)?
            .map(|value| {
                value
                    .parse::<u16>()
                    .ok()
                    .filter(|number| (min..=max).contains(number))
                    .ok_or_else(|| format!("--{name} must be an integer in {min}..={max}").into())
            })
            .transpose()
    }

    fn selection(&self) -> Result<Selection> {
        match (self.number("day", 1, u16::MAX)?, self.has("all")) {
            (Some(day), false) => Ok(Selection::One(day)),
            (None, true) if !self.has("input") => Ok(Selection::All),
            (None, true) => Err("--input requires one day".into()),
            _ => Err("select exactly one of --day N or --all".into()),
        }
    }

    fn day(&self) -> Result<u16> {
        self.number("day", 1, u16::MAX)?
            .ok_or_else(|| "--day is required".into())
    }

    fn validate(&self) -> Result<()> {
        match self.verb.as_str() {
            "new-year" => {
                self.number("year", 2015, 9999)?
                    .ok_or("--year is required")?;
                if !release::revision(self.required("framework-rev")?) {
                    return Err("--framework-rev must be a full lowercase Git commit SHA".into());
                }
                self.number("days", 1, 366)?;
                self.number("parts", 1, u16::from(u8::MAX))?;
                self.number("final-parts", 1, u16::from(u8::MAX))?;
            }
            "init" | "compare" | "profile" | "visualize" | "complete" => {
                self.day()?;
            }
            "run" | "test" | "bench" => {
                self.selection()?;
            }
            _ => {}
        }
        let part = self.number("part", 1, u16::from(u8::MAX))?;
        if self.verb == "complete" && part.is_none() {
            return Err("--part is required".into());
        }
        self.number("warmup", 0, u16::MAX)?;
        self.number("iterations", 1, u16::MAX)?;
        self.number("fps", 1, u16::MAX)?;
        for (name, choices) in [
            ("variant", &["reference", "optimized"][..]),
            ("format", &["text", "json"][..]),
            ("mode", &["auto", "plain", "ansi"][..]),
            ("tool", &profile::TOOLS[..]),
        ] {
            if let Some(value) = self.value(name)?
                && !choices.contains(&value)
            {
                return Err(format!("--{name} must be one of {}", choices.join(", ")).into());
            }
        }
        Ok(())
    }

    fn forward(&self, flags: &[&str]) -> Vec<OsString> {
        let mut result = Vec::new();
        for flag in flags {
            if let Some(value) = self.values.get(*flag) {
                result.push(format!("--{flag}").into());
                if !value.is_empty() {
                    result.push(value.clone());
                }
            }
        }
        result
    }
}

fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn process(command: &mut Command) -> Result<u8> {
    let status = command.status().map_err(|error| {
        format!(
            "could not start {}: {error}",
            command.get_program().to_string_lossy()
        )
    })?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(1))
}

fn scaffold(options: &Options) -> Result<u8> {
    let year = options.required("year")?.parse::<u16>()?;
    let parts = options.number("parts", 1, u16::from(u8::MAX))?.unwrap_or(2) as u8;
    let default_destination = PathBuf::from(format!("advent-of-code-{year}"));
    let destination = options
        .values
        .get("path")
        .map(Path::new)
        .unwrap_or(&default_destination);
    let config = NewYear {
        year,
        first_date: options
            .value("first-date")?
            .map_or_else(|| format!("{year}-12-01"), str::to_owned),
        days: options.number("days", 1, 366)?.unwrap_or(12),
        parts,
        final_parts: options
            .number("final-parts", 1, u16::from(u8::MAX))?
            .map_or(parts, |number| number as u8),
        framework_revision: options.required("framework-rev")?.to_owned(),
    };
    project::new_year(destination, &config)?;
    println!("Created {}", destination.display());
    Ok(0)
}

fn day_command(root: &Path, options: &Options) -> Result<u8> {
    let bins = project::days(root)?;
    let selection = options.selection()?;
    let days = match selection {
        Selection::One(day) if bins.contains(&day) => vec![day],
        Selection::One(day) => {
            return Err(
                format!("day {day} is not scaffolded; run cargo aoc init --day {day}").into(),
            );
        }
        Selection::All if options.verb == "test" => {
            return process(
                cargo()
                    .current_dir(root)
                    .args(["test", "--locked", "--offline"]),
            );
        }
        Selection::All if bins.is_empty() => {
            return Err("no daily executables are scaffolded".into());
        }
        Selection::All => bins,
    };
    let mut aggregate = 0;
    for day in days {
        let bin = format!("day{day:02}");
        let mut arguments = options.forward(&["part", "variant", "input"]);
        let code = match options.verb.as_str() {
            "test" => process(cargo().current_dir(root).args([
                "test",
                "--locked",
                "--offline",
                "--bin",
                &bin,
            ]))?,
            "profile" => profile::run(
                root,
                &bin,
                options.value("tool")?.unwrap_or("perf"),
                &arguments,
            )?,
            verb => {
                let mut command = cargo();
                command.current_dir(root).args([
                    "run",
                    "--quiet",
                    "--locked",
                    "--offline",
                    "--bin",
                    &bin,
                ]);
                let release = options.has("release") || (verb == "bench" && !options.has("debug"));
                if release {
                    command.arg("--release");
                }
                match verb {
                    "bench" => {
                        arguments.push("--bench".into());
                        arguments.push("--profile-name".into());
                        arguments.push(if release { "release" } else { "dev" }.into());
                        arguments.extend(options.forward(&["warmup", "iterations", "format"]));
                    }
                    "compare" => arguments.push("--compare".into()),
                    "visualize" => {
                        arguments.push("--visualize".into());
                        arguments.extend(options.forward(&["fps", "mode", "step"]));
                    }
                    _ => {}
                }
                if matches!(selection, Selection::All)
                    && !(verb == "bench" && options.value("format")? == Some("json"))
                {
                    eprintln!("== {bin} ==");
                }
                process(command.arg("--").args(arguments))?
            }
        };
        aggregate = match (aggregate, code) {
            (previous, 0) => previous,
            (0 | 3, current) => current,
            (previous, _) => previous,
        };
    }
    Ok(aggregate)
}

fn dispatch(options: &Options) -> Result<u8> {
    if options.verb == "new-year" {
        return scaffold(options);
    }
    let root = env::current_dir()?;
    match options.verb.as_str() {
        "init" => project::init_day(&root, options.day()?)?,
        "status" => println!("{}", project::status(&root)?),
        "complete" => project::complete(&root, options.day()?, options.required("part")?.parse()?)?,
        "readme" => project::readme(&root, options.has("check"))?,
        "verify" => release::verify(&root)?,
        "install-hook" => release::install_hook(&root)?,
        "release" => release::run(&root, options.value("repo")?, options.has("publish"))?,
        _ => return day_command(&root, options),
    }
    Ok(0)
}

fn main() -> ExitCode {
    if env::current_exe()
        .ok()
        .and_then(|path| path.file_stem().map(OsStr::to_os_string))
        .as_deref()
        == Some(OsStr::new("pre-commit"))
    {
        let result = env::current_dir()
            .map_err(Error::from)
            .and_then(|root| release::audit(&root));
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("aoc pre-commit: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let options = match Options::parse(env::args_os().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("aoc: {error}\nUse cargo aoc --help for usage.");
            return ExitCode::from(2);
        }
    };
    match dispatch(&options) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("aoc {}: {error}", options.verb);
            ExitCode::FAILURE
        }
    }
}
