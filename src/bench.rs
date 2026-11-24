//! In-process wall-clock timing with separate warm-up and measurement iterations.
//!
//! Keep setup, input loading, process launches, and report generation outside the
//! operation. Results describe the samples in this run. They do not establish
//! hardware-counter behavior or a repeatable regression on another machine.

use std::{
    error::Error,
    fmt, fs,
    hint::black_box,
    io::{self, Write},
    num::NonZeroUsize,
    path::Path,
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Number of invocations for each measured stage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    /// Unmeasured invocations before collecting any samples.
    pub warmup: usize,
    /// Number of measured invocations. At least one is required.
    pub iterations: NonZeroUsize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            warmup: 5,
            iterations: NonZeroUsize::new(50).unwrap(),
        }
    }
}

/// Descriptive timing statistics in nanoseconds, with fractional aggregates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Number of samples.
    pub samples: usize,
    /// Shortest measured invocation.
    pub min_ns: f64,
    /// Longest measured invocation.
    pub max_ns: f64,
    /// Arithmetic mean.
    pub mean_ns: f64,
    /// Middle sample or mean of the two middle samples.
    pub median_ns: f64,
    /// Population standard deviation. A single sample has a deviation of zero.
    pub stddev_ns: f64,
    /// Sum of measured durations, excluding warm-up.
    pub total_ns: f64,
}

impl Stats {
    /// Summarizes samples in O(n log n) time and O(n) extra space.
    ///
    /// Returns `None` when the input is empty.
    pub fn from_samples(samples: &[Duration]) -> Option<Self> {
        Self::summarize(&mut samples.to_vec())
    }

    fn summarize(samples: &mut [Duration]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }

        let nanos = |duration: Duration| duration.as_nanos() as f64;
        samples.sort_unstable();
        let count = samples.len();
        let total_ns: f64 = samples.iter().copied().map(nanos).sum();
        let mean_ns = total_ns / count as f64;
        let median_ns = (nanos(samples[(count - 1) / 2]) + nanos(samples[count / 2])) / 2.0;
        let variance = samples
            .iter()
            .map(|&sample| (nanos(sample) - mean_ns).powi(2))
            .sum::<f64>()
            / count as f64;
        Some(Self {
            samples: count,
            min_ns: nanos(samples[0]),
            max_ns: nanos(samples[count - 1]),
            mean_ns,
            median_ns,
            stddev_ns: variance.sqrt(),
            total_ns,
        })
    }

    fn write_json(self, out: &mut impl Write) -> io::Result<()> {
        write!(
            out,
            "{{\"samples\":{},\"min_ns\":{},\"max_ns\":{},\"mean_ns\":{},\"median_ns\":{},\"stddev_ns\":{},\"total_ns\":{}}}",
            self.samples,
            self.min_ns,
            self.max_ns,
            self.mean_ns,
            self.median_ns,
            self.stddev_ns,
            self.total_ns
        )
    }
}

impl fmt::Display for Stats {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "n={} min={:.1} ns max={:.1} ns mean={:.1} ns median={:.1} ns stddev={:.1} ns total={:.1} ns",
            self.samples,
            self.min_ns,
            self.max_ns,
            self.mean_ns,
            self.median_ns,
            self.stddev_ns,
            self.total_ns
        )
    }
}

/// Measures one fallible operation using a monotonic clock.
///
/// The operation runs `warmup + iterations` times on success. The first error
/// aborts immediately. Result destruction and timing aggregation occur outside
/// the timed interval. The sample buffer uses O(iterations) space and may fail
/// to allocate. Keep operation inputs stable across invocations for meaningful
/// comparisons.
///
/// ```
/// use aoc_rust::bench::{Config, measure};
/// use std::{hint::black_box, num::NonZeroUsize};
///
/// let config = Config { warmup: 0, iterations: NonZeroUsize::new(2).unwrap() };
/// let result = measure(config, || Ok(black_box(21) * 2)).unwrap();
/// assert_eq!(result.samples, 2);
/// ```
pub fn measure<T>(
    config: Config,
    mut operation: impl FnMut() -> Result<T, Box<dyn Error + Send + Sync>>,
) -> Result<Stats, Box<dyn Error + Send + Sync>> {
    let mut samples = Vec::new();
    samples.try_reserve_exact(config.iterations.get())?;
    for _ in 0..config.warmup {
        black_box(operation()?);
    }
    for _ in 0..config.iterations.get() {
        let start = Instant::now();
        let result = black_box(operation()?);
        samples.push(start.elapsed());
        drop(result);
    }
    Ok(Stats::summarize(&mut samples).expect("a nonzero number of iterations"))
}

#[derive(Clone, Copy)]
pub(crate) struct PartStats {
    pub(crate) part: usize,
    pub(crate) reference: Option<Stats>,
    pub(crate) optimized: Option<Stats>,
}

pub(crate) struct Report {
    pub(crate) day: u16,
    pub(crate) config: Config,
    pub(crate) profile: &'static str,
    pub(crate) parse: Stats,
    pub(crate) parts: Vec<PartStats>,
}

impl Report {
    pub(crate) fn write(
        &self,
        output: &mut impl Write,
        manifest_dir: &Path,
        json: bool,
    ) -> io::Result<()> {
        let metadata = Metadata::inspect(manifest_dir);
        if json {
            self.write_json(output, &metadata)
        } else {
            self.write_text(output, &metadata)
        }
    }

    fn write_text(&self, output: &mut impl Write, metadata: &Metadata) -> io::Result<()> {
        writeln!(
            output,
            "Day {:02} ({}, {}, {})",
            self.day, self.profile, metadata.source, metadata.timestamp
        )?;
        writeln!(
            output,
            "{} / {} | CPU {} | rustc {} | aoc-rust {} | Git {}{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            metadata.cpu.as_deref().unwrap_or("unknown"),
            env!("AOC_RUSTC_VERSION"),
            env!("CARGO_PKG_VERSION"),
            metadata.revision.as_deref().unwrap_or("unknown"),
            if metadata.dirty == Some(true) {
                " (dirty)"
            } else {
                ""
            }
        )?;
        writeln!(
            output,
            "Warm-up {} | iterations {} | parse {}",
            self.config.warmup, self.config.iterations, self.parse
        )?;
        for part in &self.parts {
            if let Some(stats) = part.reference {
                writeln!(output, "Part {} reference: {stats}", part.part)?;
            }
            if let Some(stats) = part.optimized {
                writeln!(output, "Part {} optimized: {stats}", part.part)?;
            }
            if let Some((difference, percent)) = median_improvement(*part) {
                write!(
                    output,
                    "Part {} median improvement: {difference:+.1} ns",
                    part.part
                )?;
                if let Some(percent) = percent {
                    write!(output, " ({percent:+.1}%)")?;
                }
                writeln!(output)?;
            }
        }
        Ok(())
    }

    fn write_json(&self, output: &mut impl Write, metadata: &Metadata) -> io::Result<()> {
        write!(
            output,
            "{{\"schema_version\":1,\"day\":{},\"metadata\":{{\"os\":\"{}\",\"arch\":\"{}\",\"framework_version\":\"{}\",\"profile\":\"{}\",\"source\":\"{}\",\"timestamp_utc\":\"{}\",\"git_dirty\":{},\"cpu\":",
            self.day,
            std::env::consts::OS,
            std::env::consts::ARCH,
            env!("CARGO_PKG_VERSION"),
            self.profile,
            metadata.source,
            metadata.timestamp,
            metadata
                .dirty
                .map_or("null", |dirty| if dirty { "true" } else { "false" })
        )?;
        write_json_string(output, metadata.cpu.as_deref())?;
        write!(output, ",\"rustc_version\":")?;
        write_json_string(output, Some(env!("AOC_RUSTC_VERSION")))?;
        write!(output, ",\"git_revision\":")?;
        write_json_string(output, metadata.revision.as_deref())?;
        write!(
            output,
            "}},\"config\":{{\"warmup\":{},\"iterations\":{}}},\"parse\":",
            self.config.warmup, self.config.iterations
        )?;
        self.parse.write_json(output)?;
        write!(output, ",\"parts\":[")?;
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                write!(output, ",")?;
            }
            write!(output, "{{\"part\":{},\"reference\":", part.part)?;
            write_json_stats(output, part.reference)?;
            write!(output, ",\"optimized\":")?;
            write_json_stats(output, part.optimized)?;
            write!(output, "}}")?;
        }
        write!(output, "],\"comparisons\":[")?;
        let comparisons = self
            .parts
            .iter()
            .filter_map(|part| Some((part.part, median_improvement(*part)?)));
        for (index, (part, (difference, percent))) in comparisons.enumerate() {
            if index > 0 {
                write!(output, ",")?;
            }
            write!(
                output,
                "{{\"part\":{part},\"median_improvement_ns\":{difference},\"median_improvement_percent\":"
            )?;
            if let Some(percent) = percent {
                write!(output, "{percent}")?;
            } else {
                write!(output, "null")?;
            }
            write!(output, "}}")?;
        }
        writeln!(output, "]}}")
    }
}

fn write_json_stats(output: &mut impl Write, stats: Option<Stats>) -> io::Result<()> {
    match stats {
        Some(stats) => stats.write_json(output),
        None => write!(output, "null"),
    }
}

fn median_improvement(part: PartStats) -> Option<(f64, Option<f64>)> {
    let reference = part.reference?.median_ns;
    let improvement = reference - part.optimized?.median_ns;
    let percent = (reference > 0.0).then(|| 100.0 * improvement / reference);
    Some((improvement, percent))
}

struct Metadata {
    cpu: Option<String>,
    revision: Option<String>,
    dirty: Option<bool>,
    source: &'static str,
    timestamp: String,
}

impl Metadata {
    fn inspect(root: &Path) -> Self {
        let revision = command_stdout(root, "git", &["rev-parse", "HEAD"]).filter(|value| {
            matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
        let dirty = revision
            .as_ref()
            .and_then(|_| command_stdout(root, "git", &["status", "--porcelain"]))
            .map(|status| !status.is_empty());
        let ci = ["CI", "GITHUB_ACTIONS"].iter().any(|key| {
            std::env::var(key)
                .is_ok_and(|value| matches!(value.to_ascii_lowercase().as_str(), "true" | "1"))
        });
        Self {
            cpu: cpu_model(root),
            revision,
            dirty,
            source: if ci { "ci" } else { "local" },
            timestamp: utc_timestamp(SystemTime::now()),
        }
    }
}

fn command_stdout(root: &Path, program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn cpu_model(root: &Path) -> Option<String> {
    let model = match std::env::consts::OS {
        "linux" => {
            let cpu = fs::read_to_string("/proc/cpuinfo").ok()?;
            cpu.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| matches!(key.trim(), "model name" | "Hardware"))
                .map(|(_, value)| value.trim().to_owned())
        }
        "macos" => command_stdout(root, "sysctl", &["-n", "machdep.cpu.brand_string"]),
        "windows" => std::env::var("PROCESSOR_IDENTIFIER").ok(),
        _ => None,
    }?;
    // Hardware labels should be short and must never carry paths or controls.
    (!model.is_empty()
        && model.len() <= 160
        && model
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
        && !model.contains(['/', '\\']))
    .then_some(model)
}

fn write_json_string(output: &mut impl Write, value: Option<&str>) -> io::Result<()> {
    let Some(value) = value else {
        return write!(output, "null");
    };
    write!(output, "\"")?;
    for ch in value.chars() {
        match ch {
            '"' => write!(output, "\\\"")?,
            '\\' => write!(output, "\\\\")?,
            '\0'..='\u{1f}' => write!(output, "\\u{:04x}", u32::from(ch))?,
            _ => write!(output, "{ch}")?,
        }
    }
    write!(output, "\"")
}

fn utc_timestamp(time: SystemTime) -> String {
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => i128::from(duration.as_secs()),
        Err(error) => {
            let duration = error.duration();
            -i128::from(duration.as_secs()) - i128::from(duration.subsec_nanos() != 0)
        }
    };
    let days = seconds.div_euclid(86_400);
    let clock = seconds.rem_euclid(86_400);

    // Gregorian 400-year eras, based on March so leap days end each year.
    // The epoch offset places 1970-01-01 at its day within that calendar.
    let era_days = days + 719_468;
    let era = era_days.div_euclid(146_097);
    let day_of_era = era_days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let month = (march_month + 2) % 12 + 1;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let year = era * 400 + year_of_era + i128::from(month <= 2);
    let hour = clock / 3_600;
    let minute = clock / 60 % 60;
    let second = clock % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamp_handles_epoch_and_leap_day_without_local_timezone() {
        assert_eq!(utc_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            utc_timestamp(UNIX_EPOCH - Duration::from_nanos(1)),
            "1969-12-31T23:59:59Z"
        );
        assert_eq!(
            utc_timestamp(UNIX_EPOCH + Duration::from_secs(1_709_251_199)),
            "2024-02-29T23:59:59Z"
        );
    }
}
