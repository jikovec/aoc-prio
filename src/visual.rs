//! Optional terminal rendering for streams of grid and text frames.
//!
//! Build frames from algorithm states, then send them to a player. Keep the
//! simulation or traversal independent of terminal I/O and render synthetic
//! data if you intend to publish the output.

use std::{
    io::{self, BufRead, Write},
    num::NonZeroU32,
    thread,
    time::{Duration, Instant},
};

/// A portable ANSI foreground color for highlighted cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// Red.
    Red,
    /// Green.
    Green,
    /// Yellow.
    Yellow,
    /// Blue.
    Blue,
    /// Magenta.
    Magenta,
    /// Cyan.
    Cyan,
}

impl Color {
    fn ansi(self) -> &'static str {
        match self {
            Self::Red => "\x1b[31m",
            Self::Green => "\x1b[32m",
            Self::Yellow => "\x1b[33m",
            Self::Blue => "\x1b[34m",
            Self::Magenta => "\x1b[35m",
            Self::Cyan => "\x1b[36m",
        }
    }
}

/// An owned grid with optional per-cell highlights and a legend.
///
/// Coordinates are zero-based row and column indices counted in Unicode
/// scalar values. Use single-column glyphs for aligned terminal grids.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    rows: Vec<Vec<(char, Option<Color>)>>,
    legend: Option<String>,
}

impl Frame {
    /// Creates a frame. Each input item is one row and rows may vary in width.
    ///
    /// Control characters are replaced by the Unicode replacement character,
    /// including embedded newlines, tabs and escape characters. O(total cells).
    pub fn from_lines(lines: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        Self {
            rows: lines
                .into_iter()
                .map(|line| {
                    line.as_ref()
                        .chars()
                        .map(|ch| (printable(ch), None))
                        .collect()
                })
                .collect(),
            legend: None,
        }
    }

    /// Colors one cell and returns whether its coordinates exist. O(1).
    pub fn highlight(&mut self, row: usize, column: usize, color: Color) -> bool {
        match self.rows.get_mut(row).and_then(|row| row.get_mut(column)) {
            Some(cell) => {
                cell.1 = Some(color);
                true
            }
            None => false,
        }
    }

    /// Replaces the one-line legend, applying the same control-character
    /// replacement as grid rows.
    pub fn set_legend(&mut self, legend: &str) {
        self.legend = Some(legend.chars().map(printable).collect());
    }
}

fn printable(ch: char) -> char {
    if ch.is_control() { '�' } else { ch }
}

/// Terminal color policy.
///
/// Redirected output uses plain text in every mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Use color on an ANSI-capable terminal unless `NO_COLOR` is set.
    #[default]
    Auto,
    /// Use monochrome plain text.
    Plain,
    /// Use ANSI foreground colors on a terminal.
    Ansi,
}

/// Playback configuration. Redirected output never waits for time or input.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Color policy.
    pub mode: Mode,
    /// Maximum frame rate for non-stepped terminal playback.
    pub frames_per_second: NonZeroU32,
    /// Wait for Enter between frames when stdin and stdout are terminals.
    pub step: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            frames_per_second: NonZeroU32::new(10).unwrap(),
            step: false,
        }
    }
}

/// Writes successive frames without switching buffers or modifying terminal modes.
///
/// Each player targets one output and one optional interactive control stream.
pub struct Player<W, R> {
    output: W,
    controls: R,
    color: bool,
    step: bool,
    period: Option<Duration>,
    last_frame: Option<Instant>,
    stopped: bool,
}

impl<W: Write, R: BufRead> Player<W, R> {
    /// Creates a player. The caller determines whether each stream is a terminal.
    ///
    /// Auto mode honors a nonempty `NO_COLOR` and disables ANSI on a dumb terminal.
    /// On Windows it requires a terminal advertising ANSI support through
    /// `TERM` or Windows Terminal. Explicit ANSI mode requests coloring on a TTY.
    pub fn new(
        output: W,
        controls: R,
        output_tty: bool,
        input_tty: bool,
        options: Options,
    ) -> Self {
        let supports_ansi = std::env::var("TERM")
            .is_ok_and(|term| !term.is_empty() && term != "dumb")
            || cfg!(windows) && std::env::var_os("WT_SESSION").is_some();
        let supports_color =
            supports_ansi && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
        let color = output_tty
            && match options.mode {
                Mode::Auto => supports_color,
                Mode::Plain => false,
                Mode::Ansi => true,
            };
        let step = options.step && output_tty && input_tty;
        let period =
            (output_tty && !step).then(|| Duration::from_secs(1) / options.frames_per_second.get());
        Self {
            output,
            controls,
            color,
            step,
            period,
            last_frame: None,
            stopped: false,
        }
    }

    /// Shows one frame in O(frame size) time and temporary space.
    ///
    /// The first frame is immediate. Later frames are paced or wait for
    /// control input on a terminal. In step mode, EOF or a line containing
    /// just `q` stops playback and returns `false`. Treat I/O failures as fatal
    /// to this playback. If an ANSI write fails, the player attempts a reset.
    pub fn draw(&mut self, frame: &Frame) -> io::Result<bool> {
        if self.stopped {
            return Ok(false);
        }
        if let Some(last) = self.last_frame {
            if self.step {
                self.output.write_all(b"[Enter to advance, q to quit] ")?;
                self.output.flush()?;
                let mut line = String::new();
                let read = self.controls.read_line(&mut line)?;
                self.output.write_all(b"\n")?;
                if read == 0 || line.trim() == "q" {
                    self.stopped = true;
                    return Ok(false);
                }
            } else if let Some(period) = self.period {
                thread::sleep(period.saturating_sub(last.elapsed()));
            }
        }
        self.last_frame = Some(Instant::now());

        let mut rendered = String::new();
        for row in &frame.rows {
            for &(ch, color) in row {
                if let Some(color) = color.filter(|_| self.color) {
                    rendered.push_str(color.ansi());
                    rendered.push(ch);
                    rendered.push_str("\x1b[0m");
                } else {
                    rendered.push(ch);
                }
            }
            rendered.push('\n');
        }
        if let Some(legend) = &frame.legend {
            rendered.push_str(legend);
            rendered.push('\n');
        }
        let result = self
            .output
            .write_all(rendered.as_bytes())
            .and_then(|()| self.output.flush());
        if result.is_err() && self.color {
            let _ = self.output.write_all(b"\x1b[0m");
            let _ = self.output.flush();
        }
        result.map(|()| true)
    }
}
