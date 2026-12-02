use csv::{ReaderBuilder, StringRecord, WriterBuilder};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::{Day, Result, day_source};

const START: &str = "<!-- aoc-prio:progress:start -->";
const END: &str = "<!-- aoc-prio:progress:end -->";

pub struct Calendar {
    pub year: i32,
    pub days: BTreeMap<Day, u8>,
}

fn first_line(text: &str) -> Result<(&str, &str)> {
    let (line, rest) = text.split_once('\n').ok_or("missing TSV header")?;
    Ok((line.strip_suffix('\r').unwrap_or(line), rest))
}

fn tsv(text: &str) -> csv::Reader<&[u8]> {
    ReaderBuilder::new()
        .delimiter(b'\t')
        .from_reader(text.as_bytes())
}

fn column(headers: &StringRecord, name: &str) -> Result<usize> {
    let mut matching = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name);
    match (matching.next(), matching.next()) {
        (Some((index, _)), None) => Ok(index),
        _ => Err(format!("expected exactly one {name} column").into()),
    }
}

impl Calendar {
    pub fn read(root: &Path) -> Result<Self> {
        let text = fs::read_to_string(root.join("event.tsv"))?;
        let (header, table) = first_line(&text)?;
        let (_, year) = header.split_once('\t').ok_or("missing calendar year")?;
        let year = year.parse()?;
        let mut reader = tsv(table);
        let headers = reader.headers()?;
        let day_column = column(headers, "day")?;
        let parts_column = column(headers, "parts")?;
        column(headers, "date")?;
        let mut days = BTreeMap::new();
        for row in reader.records() {
            let row = row?;
            let day = row[day_column].parse()?;
            let parts = row[parts_column].parse()?;
            if !(1..=25).contains(&day)
                || !(1..=2).contains(&parts)
                || days.insert(day, parts).is_some()
            {
                return Err("invalid or duplicate calendar day".into());
            }
        }
        Ok(Self { year, days })
    }

    pub fn parts(&self, day: Day) -> Result<u8> {
        self.days
            .get(&day)
            .copied()
            .ok_or_else(|| "day is not in the tracked event calendar".into())
    }
}

struct Row {
    day: Day,
    part: u8,
    fields: StringRecord,
}

pub struct Progress {
    release: String,
    framework: String,
    headers: StringRecord,
    rows: Vec<Row>,
    part: usize,
    state: usize,
    star: usize,
    test: usize,
}

impl Progress {
    pub fn read(root: &Path, calendar: &Calendar) -> Result<Self> {
        let text = fs::read_to_string(root.join("progress.tsv"))?;
        let (release, rest) = first_line(&text)?;
        let (framework, table) = first_line(rest)?;
        let mut reader = tsv(table);
        let headers = reader.headers()?.clone();
        let day_column = column(&headers, "day")?;
        let part_column = column(&headers, "part")?;
        let state = column(&headers, "state")?;
        let star = column(&headers, "star")?;
        let reference = column(&headers, "reference")?;
        let test = column(&headers, "test")?;
        let mut rows = Vec::new();
        let mut observed = BTreeSet::new();
        for row in reader.records() {
            let fields = row?;
            let day = fields[day_column].parse()?;
            let part = fields[part_column].parse()?;
            if !calendar
                .days
                .get(&day)
                .is_some_and(|count| (1..=*count).contains(&part))
                || !observed.insert((day, part))
            {
                return Err("calendar and progress rows differ".into());
            }
            if !matches!(&fields[star], "yes" | "no")
                || !matches!(
                    &fields[state],
                    "not-started" | "in-progress" | "implemented" | "verified"
                )
            {
                return Err("invalid progress state".into());
            }
            if &fields[state] == "verified"
                && (&fields[reference] != "yes" || &fields[test] != "passed")
            {
                return Err("verified requires implemented reference and passing tests".into());
            }
            rows.push(Row { day, part, fields });
        }
        if rows.len()
            != calendar
                .days
                .values()
                .map(|count| usize::from(*count))
                .sum::<usize>()
        {
            return Err("calendar and progress rows differ".into());
        }
        Ok(Self {
            release: release.into(),
            framework: framework.into(),
            headers,
            rows,
            part: part_column,
            state,
            star,
            test,
        })
    }

    pub fn verified_parts(&self, day: Day) -> impl Iterator<Item = u8> + '_ {
        self.rows
            .iter()
            .filter(move |row| row.day == day && &row.fields[self.state] == "verified")
            .map(|row| row.part)
    }

    pub fn render(&self, root: &Path, calendar: &Calendar) -> String {
        let stars = self
            .rows
            .iter()
            .filter(|row| &row.fields[self.star] == "yes")
            .count();
        let verified = self
            .rows
            .iter()
            .filter(|row| &row.fields[self.state] == "verified")
            .count();
        let scaffolded = calendar
            .days
            .keys()
            .filter(|&&day| day_source(root, day).is_file())
            .count();
        let parts = self.rows.len();
        let days = calendar.days.len();
        let mut output = format!(
            "{stars}/{parts} confirmed stars; {verified}/{parts} verified parts; {scaffolded}/{days} scaffolded days.\n\n\
             | Day | Part | Local state | AoC star | Tests |\n| ---: | ---: | --- | --- | --- |"
        );
        use std::fmt::Write;
        for row in &self.rows {
            write!(
                output,
                "\n| {:02} | {} | {} | {} | {} |",
                row.day,
                &row.fields[self.part],
                &row.fields[self.state],
                &row.fields[self.star],
                &row.fields[self.test],
            )
            .expect("writing to a String cannot fail");
        }
        output
    }

    pub fn update_readme(&self, root: &Path, calendar: &Calendar, check_only: bool) -> Result<()> {
        let path = root.join("README.md");
        let old = fs::read_to_string(&path)?;
        let (before, remainder) = old
            .split_once(START)
            .ok_or("README progress start marker is missing")?;
        let (_, after) = remainder
            .split_once(END)
            .ok_or("README progress end marker is missing")?;
        let new = format!(
            "{before}{START}\n\n{}\n\n{END}{after}",
            self.render(root, calendar)
        );
        if check_only {
            if new != old {
                return Err("README progress is stale; run readme".into());
            }
        } else {
            fs::write(path, new)?;
        }
        Ok(())
    }

    pub fn confirm_star(&mut self, root: &Path, day: Day, part: u8) -> Result<()> {
        let row = self
            .rows
            .iter_mut()
            .find(|row| row.day == day && row.part == part)
            .ok_or("calendar and progress rows differ")?;
        row.fields = row
            .fields
            .iter()
            .enumerate()
            .map(
                |(index, field)| {
                    if index == self.star { "yes" } else { field }
                },
            )
            .collect();

        let mut output = format!("{}\n{}\n", self.release, self.framework).into_bytes();
        {
            let mut writer = WriterBuilder::new()
                .delimiter(b'\t')
                .from_writer(&mut output);
            writer.write_record(&self.headers)?;
            for row in &self.rows {
                writer.write_record(&row.fields)?;
            }
            writer.flush()?;
        }
        fs::write(root.join("progress.tsv"), output)?;
        Ok(())
    }
}
