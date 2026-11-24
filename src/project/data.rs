use super::{Error, NewYear, problem};
use std::collections::{BTreeMap, btree_map::Entry};
use std::fmt::{self, Display, Write};

const EVENT_HEADER: &str = "day\tdate\tparts";
const PROGRESS_HEADER: &str = "day\tpart\tstate\tstar\treference\toptimized\ttest\treference_ns\toptimized_ns\tprofile\tvisual\tcomplexity";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    fn parse(text: &str) -> Result<Self, Error> {
        let (year, month, day) = match text.as_bytes() {
            [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2]
                if [y1, y2, y3, y4, m1, m2, d1, d2]
                    .iter()
                    .all(|byte| byte.is_ascii_digit()) =>
            {
                (&text[..4], &text[5..7], &text[8..])
            }
            _ => return Err(problem(format!("invalid date {text:?}; use YYYY-MM-DD"))),
        };

        let date = Self {
            year: year.parse()?,
            month: month.parse()?,
            day: day.parse()?,
        };
        if date.year == 0
            || !(1..=12).contains(&date.month)
            || !(1..=date.month_days()).contains(&date.day)
        {
            return Err(problem(format!("invalid Gregorian date {text:?}")));
        }
        Ok(date)
    }

    fn month_days(self) -> u8 {
        match self.month {
            4 | 6 | 9 | 11 => 30,
            2 if self.year.is_multiple_of(4)
                && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400)) =>
            {
                29
            }
            2 => 28,
            _ => 31,
        }
    }

    fn next(self) -> Self {
        if self.day < self.month_days() {
            Self {
                day: self.day + 1,
                ..self
            }
        } else if self.month < 12 {
            Self {
                month: self.month + 1,
                day: 1,
                ..self
            }
        } else {
            Self {
                year: self.year + 1,
                month: 1,
                day: 1,
            }
        }
    }
}

impl Display for Date {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Day {
    pub(super) number: u16,
    pub(super) date: Date,
    pub(super) parts: u8,
}

pub(super) struct Event {
    pub(super) year: u16,
    pub(super) days: Vec<Day>,
}

fn valid_year(year: u16) -> Result<(), Error> {
    if !(2015..=9999).contains(&year) {
        return Err(problem("Advent of Code year must be between 2015 and 9999"));
    }
    Ok(())
}

fn prefix<'a>(line: Option<&'a str>, header: &str, file: &str) -> Result<&'a str, Error> {
    line.and_then(|line| line.strip_prefix(header))
        .ok_or_else(|| problem(format!("{file} must start with {header:?}")))
}

fn checked_header(line: Option<&str>, header: &str, file: &str) -> Result<(), Error> {
    if line != Some(header) {
        return Err(problem(format!("{file} has an unexpected column header")));
    }
    Ok(())
}

impl Event {
    pub(super) fn generate(config: &NewYear) -> Result<Self, Error> {
        valid_year(config.year)?;
        if !(1..=366).contains(&config.days) || config.parts == 0 || config.final_parts == 0 {
            return Err(problem(
                "configure 1–366 days and at least one part per day",
            ));
        }

        let mut date = Date::parse(&config.first_date)?;
        let mut days = Vec::with_capacity(usize::from(config.days));
        for number in 1..=config.days {
            if date.year != config.year {
                return Err(problem("all scheduled dates must belong to the event year"));
            }

            let parts = if number == config.days {
                config.final_parts
            } else {
                config.parts
            };
            days.push(Day {
                number,
                date,
                parts,
            });
            date = date.next();
        }

        Ok(Self {
            year: config.year,
            days,
        })
    }

    pub(super) fn parse(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        let year = prefix(lines.next(), "year\t", "event.tsv")?.parse()?;
        valid_year(year)?;
        checked_header(lines.next(), EVENT_HEADER, "event.tsv")?;
        let mut days: Vec<Day> = Vec::new();

        for (index, line) in lines.enumerate() {
            let Some([number, date, parts]) = fields(line) else {
                return Err(problem(format!(
                    "event.tsv:{} expected three columns",
                    index + 3
                )));
            };
            let number: u16 = number.parse()?;
            let date = Date::parse(date)?;
            let parts = parts.parse()?;
            if index >= 366
                || usize::from(number) != index + 1
                || parts == 0
                || date.year != year
                || days.last().is_some_and(|previous| previous.date >= date)
            {
                return Err(problem(format!(
                    "event.tsv:{} expected consecutive day numbers, ascending dates in {year}, and positive part counts",
                    index + 3
                )));
            }
            days.push(Day {
                number,
                date,
                parts,
            });
        }

        if days.is_empty() {
            return Err(problem("event.tsv must configure at least one day"));
        }
        Ok(Self { year, days })
    }

    pub(super) fn day(&self, number: u16) -> Option<Day> {
        self.days.get(usize::from(number.checked_sub(1)?)).copied()
    }

    pub(super) fn contents(&self) -> String {
        let mut result = format!("year\t{}\n{EVENT_HEADER}\n", self.year);
        for day in &self.days {
            writeln!(result, "{}\t{}\t{}", day.number, day.date, day.parts).unwrap();
        }
        result
    }
}

fn fields<const N: usize>(line: &str) -> Option<[&str; N]> {
    let mut parts = line.split('\t');
    let mut result = [""; N];
    for field in &mut result {
        *field = parts.next()?;
    }
    parts.next().is_none().then_some(result)
}

#[derive(Default, Clone, Copy, Eq, PartialEq)]
enum State {
    #[default]
    NotStarted,
    InProgress,
    Implemented,
    Verified,
}

impl State {
    fn parse(input: &str) -> Result<Self, Error> {
        match input {
            "not-started" => Ok(Self::NotStarted),
            "in-progress" => Ok(Self::InProgress),
            "implemented" => Ok(Self::Implemented),
            "verified" => Ok(Self::Verified),
            _ => Err(problem(format!("unknown local progress state {input:?}"))),
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::NotStarted => "not-started",
            Self::InProgress => "in-progress",
            Self::Implemented => "implemented",
            Self::Verified => "verified",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::NotStarted => "Not started",
            Self::InProgress => "In progress",
            Self::Implemented => "Implemented locally",
            Self::Verified => "Verified locally",
        }
    }
}

#[derive(Default)]
struct PartStatus {
    state: State,
    star: bool,
    reference: bool,
    optimized: bool,
    test: Option<bool>,
    reference_ns: Option<u64>,
    optimized_ns: Option<u64>,
    profile: bool,
    visual: bool,
    complexity: String,
}

fn presence(text: &str) -> Result<bool, Error> {
    match text {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(problem(format!("expected yes or no, got {text:?}"))),
    }
}

fn present(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn time(text: &str) -> Result<Option<u64>, Error> {
    if text == "-" {
        return Ok(None);
    }
    Ok(Some(text.parse()?))
}

fn duration(value: Option<u64>) -> String {
    value.map_or_else(|| "-".into(), |ns| format!("{ns} ns"))
}

/// Restrict releases to stable numeric MAJOR.MINOR.PATCH versions.
pub(super) fn check_version(input: &str) -> Result<(), Error> {
    let mut pieces = input.split('.');
    let valid = (0..3).all(|_| {
        pieces.next().is_some_and(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'))
                && part.parse::<u64>().is_ok()
        })
    });
    if !valid || pieces.next().is_some() {
        return Err(problem(format!(
            "invalid release version {input:?}; use MAJOR.MINOR.PATCH"
        )));
    }
    Ok(())
}

impl PartStatus {
    fn parse(columns: [&str; 10]) -> Result<Self, Error> {
        let [
            state,
            star,
            reference,
            optimized,
            test,
            reference_ns,
            optimized_ns,
            profile,
            visual,
            complexity,
        ] = columns;
        if complexity.len() > 120 || complexity.chars().any(char::is_control) {
            return Err(problem(
                "complexity must be printable and at most 120 bytes",
            ));
        }

        let part = Self {
            state: State::parse(state)?,
            star: presence(star)?,
            reference: presence(reference)?,
            optimized: presence(optimized)?,
            test: match test {
                "-" => None,
                "passed" => Some(true),
                "failed" => Some(false),
                _ => return Err(problem(format!("unknown test status {test:?}"))),
            },
            reference_ns: time(reference_ns)?,
            optimized_ns: time(optimized_ns)?,
            profile: presence(profile)?,
            visual: presence(visual)?,
            complexity: complexity.to_owned(),
        };
        if (part.optimized
            || part.reference_ns.is_some()
            || part.profile
            || part.visual
            || part.implemented())
            && !part.reference
            || part.optimized_ns.is_some() && !part.optimized
            || part.state == State::Verified && part.test != Some(true)
        {
            return Err(problem(
                "implementation, features, and measurements require their variant; verified also requires passing tests",
            ));
        }
        Ok(part)
    }

    fn implemented(&self) -> bool {
        matches!(self.state, State::Implemented | State::Verified)
    }

    fn uses_day(&self) -> bool {
        self.star || self.reference || self.test.is_some()
    }

    fn test_label(&self) -> &'static str {
        match self.test {
            Some(true) => "passed",
            Some(false) => "failed",
            None => "-",
        }
    }

    fn fields(&self) -> [String; 10] {
        [
            self.state.field().to_owned(),
            present(self.star).to_owned(),
            present(self.reference).to_owned(),
            present(self.optimized).to_owned(),
            self.test_label().to_owned(),
            self.reference_ns
                .map_or_else(|| "-".into(), |ns| ns.to_string()),
            self.optimized_ns
                .map_or_else(|| "-".into(), |ns| ns.to_string()),
            present(self.profile).to_owned(),
            present(self.visual).to_owned(),
            self.complexity.clone(),
        ]
    }

    fn improvement(&self) -> String {
        let (Some(before), Some(after)) = (self.reference_ns, self.optimized_ns) else {
            return "-".into();
        };

        let saved = i128::from(before) - i128::from(after);
        if before == 0 {
            format!("{saved:+} ns saved")
        } else {
            let ratio = 100.0 * saved as f64 / before as f64;
            format!("{saved:+} ns saved ({ratio:+.2}%)")
        }
    }
}

pub(super) struct Progress {
    pub(super) release: String,
    pub(super) framework: String,
    parts: BTreeMap<(u16, u8), PartStatus>,
}

impl Progress {
    pub(super) fn empty(event: &Event) -> Self {
        let parts = event
            .days
            .iter()
            .flat_map(|day| {
                (1..=day.parts).map(move |part| {
                    let status = PartStatus {
                        complexity: "-".into(),
                        ..PartStatus::default()
                    };
                    ((day.number, part), status)
                })
            })
            .collect();
        Self {
            release: "0.1.0".into(),
            framework: env!("CARGO_PKG_VERSION").into(),
            parts,
        }
    }

    pub(super) fn parse(text: &str, event: &Event) -> Result<Self, Error> {
        let mut lines = text.lines();
        let release = prefix(lines.next(), "release\t", "progress.tsv")?.to_owned();
        check_version(&release)?;
        let framework = prefix(lines.next(), "framework\t", "progress.tsv")?.to_owned();
        check_version(&framework)?;
        checked_header(lines.next(), PROGRESS_HEADER, "progress.tsv")?;
        let mut parts = BTreeMap::new();

        for (index, line) in lines.enumerate() {
            let Some(
                [
                    day,
                    part,
                    state,
                    star,
                    reference,
                    optimized,
                    test,
                    reference_ns,
                    optimized_ns,
                    profile,
                    visual,
                    complexity,
                ],
            ) = fields(line)
            else {
                return Err(problem(format!(
                    "progress.tsv:{} expected twelve columns",
                    index + 4
                )));
            };
            let day = day.parse()?;
            let part = part.parse()?;
            if !event
                .day(day)
                .is_some_and(|config| (1..=config.parts).contains(&part))
            {
                return Err(problem(format!(
                    "progress.tsv:{} day/part not in event.tsv",
                    index + 4
                )));
            }
            match parts.entry((day, part)) {
                Entry::Vacant(entry) => {
                    let row = PartStatus::parse([
                        state,
                        star,
                        reference,
                        optimized,
                        test,
                        reference_ns,
                        optimized_ns,
                        profile,
                        visual,
                        complexity,
                    ])
                    .map_err(|error| problem(format!("progress.tsv:{}: {error}", index + 4)))?;
                    entry.insert(row);
                }
                Entry::Occupied(_) => {
                    return Err(problem(format!(
                        "progress.tsv:{} duplicate day/part",
                        index + 4
                    )));
                }
            }
        }

        let expected: usize = event.days.iter().map(|day| usize::from(day.parts)).sum();
        if parts.len() != expected {
            return Err(problem(format!(
                "progress.tsv must record every configured part; expected {expected}, found {}",
                parts.len()
            )));
        }
        Ok(Self {
            release,
            framework,
            parts,
        })
    }

    pub(super) fn contents(&self) -> String {
        let mut result = format!(
            "release\t{}\nframework\t{}\n{PROGRESS_HEADER}\n",
            self.release, self.framework
        );
        for ((day, part), row) in &self.parts {
            writeln!(result, "{day}\t{part}\t{}", row.fields().join("\t")).unwrap();
        }
        result
    }

    pub(super) fn mark_star(&mut self, day: u16, part: u8) -> Result<bool, Error> {
        let row = self.parts.get_mut(&(day, part)).ok_or_else(|| {
            problem(format!(
                "day {day} part {part} is outside the configured event"
            ))
        })?;
        Ok(!std::mem::replace(&mut row.star, true))
    }

    pub(super) fn verify_files(&self, discovered: &[u16]) -> Result<(), Error> {
        for (&(day, part), row) in &self.parts {
            if row.uses_day() && !discovered.contains(&day) {
                return Err(problem(format!(
                    "progress.tsv records day {day} part {part} without its binary"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn summary(&self, event: &Event, discovered: &[u16]) -> String {
        let stars = self.parts.values().filter(|part| part.star).count();
        let implemented_parts = self
            .parts
            .values()
            .filter(|part| part.implemented())
            .count();
        let implemented_days = event
            .days
            .iter()
            .filter(|day| (1..=day.parts).all(|part| self.parts[&(day.number, part)].implemented()))
            .count();
        let total = self.parts.len();
        let percent = 100.0 * stars as f64 / total as f64;

        format!(
            "{stars}/{total} stars ({percent:.1}%); {implemented_parts}/{total} locally implemented parts; {implemented_days}/{} fully implemented days; {}/{} scaffolded days.",
            event.days.len(),
            discovered.len(),
            event.days.len(),
        )
    }

    pub(super) fn table(&self, event: &Event, discovered: &[u16]) -> String {
        let mut text = format!(
            "{}\n\nFramework `v{}` · Annual release version `v{}`\n\n",
            self.summary(event, discovered),
            self.framework,
            self.release,
        );
        text.push_str(
            "| Day | Release date | Part | Local progress | AoC star | Reference | Optimized | Tests | Reference mean | Optimized mean | Mean time saved | Profile | Visual | Complexity |\n| ---: | :--- | ---: | :--- | :---: | :---: | :---: | :--- | ---: | ---: | ---: | :---: | :---: | :--- |\n",
        );

        for (&(day, part), row) in &self.parts {
            let mut label = format!("{day:02}");
            if discovered.contains(&day) {
                label = format!(
                    "[{label}](src/bin/day{day:02}/main.rs) · [notes](docs/days/day{day:02}.md)"
                );
            }
            let complexity = row.complexity.chars().fold(String::new(), |mut safe, ch| {
                match ch {
                    '&' => safe.push_str("&amp;"),
                    '<' => safe.push_str("&lt;"),
                    '>' => safe.push_str("&gt;"),
                    '|' => safe.push_str("&#124;"),
                    '\\' => safe.push_str("&#92;"),
                    '[' => safe.push_str("&#91;"),
                    ']' => safe.push_str("&#93;"),
                    '`' => safe.push_str("&#96;"),
                    _ => safe.push(ch),
                }
                safe
            });
            let date = event.days[usize::from(day - 1)].date;
            writeln!(
                text,
                "| {label} | {date} | {part} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {complexity} |",
                row.state.label(),
                if row.star { "Accepted" } else { "-" },
                present(row.reference),
                present(row.optimized),
                row.test_label(),
                duration(row.reference_ns),
                duration(row.optimized_ns),
                row.improvement(),
                present(row.profile),
                present(row.visual),
            ).unwrap();
        }
        text
    }
}
