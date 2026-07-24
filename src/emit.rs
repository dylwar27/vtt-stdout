//! Output contract: committed lines to stdout, live partials to stderr.
//!
//!   stdout = committed, newline-terminated text  → clean for `>> file` / pipes
//!   stderr = the revising partial, redrawn with \r → the live shimmer
//!
//! Redirecting stdout makes the shimmer vanish (it's on stderr). `--json`
//! switches stdout to JSONL. Writing to a closed stdout (`| head`) surfaces as
//! a BrokenPipe error the caller treats as a clean exit.

use std::io::{self, IsTerminal, Write};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Emitter {
    json: bool,
    partials_to_stdout: bool,
    last_partial_len: usize,
    stderr_is_tty: bool,
}

impl Emitter {
    pub fn new(json: bool, partials_to_stdout: bool) -> Self {
        Self {
            json,
            partials_to_stdout,
            last_partial_len: 0,
            stderr_is_tty: io::stderr().is_terminal(),
        }
    }

    /// Show an in-progress hypothesis, redrawn in place on stderr.
    pub fn partial(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.stderr_is_tty {
            let pad = self.last_partial_len.saturating_sub(text.chars().count());
            let mut err = io::stderr().lock();
            let _ = write!(err, "\r{}{}", text, " ".repeat(pad));
            let _ = err.flush();
            self.last_partial_len = text.chars().count();
        }
        if self.partials_to_stdout {
            let _ = self.write_stdout(text, "partial");
        }
    }

    /// Finalize text: clear the shimmer line, print a committed record.
    /// Returns Err on a closed downstream pipe.
    pub fn commit(&mut self, text: &str) -> io::Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.clear_partial_line();
        self.write_stdout(text, "final")
    }

    fn clear_partial_line(&mut self) {
        if self.last_partial_len > 0 && self.stderr_is_tty {
            let mut err = io::stderr().lock();
            let _ = write!(err, "\r{}\r", " ".repeat(self.last_partial_len));
            let _ = err.flush();
        }
        self.last_partial_len = 0;
    }

    fn write_stdout(&self, text: &str, kind: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        if self.json {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            writeln!(
                out,
                "{{\"ts\":{:.3},\"kind\":\"{}\",\"text\":{}}}",
                ts,
                kind,
                json_string(text)
            )?;
        } else {
            writeln!(out, "{text}")?;
        }
        out.flush()
    }
}

/// Minimal JSON string escaping (no external serde dependency).
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
