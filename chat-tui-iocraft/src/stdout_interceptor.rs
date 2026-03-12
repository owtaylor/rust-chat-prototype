use iocraft::prelude::*;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

/// Accumulated frozen output bytes for replay after terminal clears.
pub type History = Arc<Mutex<Vec<u8>>>;

/// The exact byte sequence iocraft emits when clearing the terminal:
/// `\x1b[2J` (erase display) + `\x1b[3J` (erase scrollback) + `\x1b[1;1H` (cursor home)
const CLEAR_SEQ: &[u8] = b"\x1b[2J\x1b[3J\x1b[1;1H";

/// A `Write` wrapper around `io::Stdout` that detects the iocraft clear sequence
/// and replays accumulated history after it. This preserves frozen conversation
/// output when iocraft needs to clear-and-redraw.
pub struct InterceptingWriter {
    inner: io::Stdout,
    history: History,
    /// Small buffer for detecting the clear sequence across write boundaries.
    pending: Vec<u8>,
}

impl InterceptingWriter {
    pub fn new(history: History) -> Self {
        Self {
            inner: io::stdout(),
            history,
            pending: Vec::with_capacity(CLEAR_SEQ.len()),
        }
    }

    /// Scan pending buffer for the clear sequence. If found, write the clear,
    /// replay history, then continue with the remainder.
    fn drain_pending(&mut self) -> io::Result<()> {
        loop {
            if let Some(pos) = find_subsequence(&self.pending, CLEAR_SEQ) {
                // Write everything up to and including the clear sequence
                let after = pos + CLEAR_SEQ.len();
                self.inner.write_all(&self.pending[..after])?;

                // Replay history
                let history = self.history.lock().unwrap();
                if !history.is_empty() {
                    self.inner.write_all(&history)?;
                }
                drop(history);

                // Keep the remainder
                self.pending.drain(..after);
                // Loop to check for another occurrence in the remainder
            } else {
                // No complete match. Flush everything except the last (SEQ_LEN-1) bytes,
                // which could be a partial match prefix.
                let keep = self.pending.len().min(CLEAR_SEQ.len() - 1);
                let flush_up_to = self.pending.len() - keep;
                if flush_up_to > 0 {
                    self.inner.write_all(&self.pending[..flush_up_to])?;
                    self.pending.drain(..flush_up_to);
                }
                return Ok(());
            }
        }
    }
}

impl Write for InterceptingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len();
        self.pending.extend_from_slice(buf);
        self.drain_pending()?;
        Ok(len)
    }

    fn flush(&mut self) -> io::Result<()> {
        // Flush any remaining pending bytes
        if !self.pending.is_empty() {
            self.inner.write_all(&self.pending)?;
            self.pending.clear();
        }
        self.inner.flush()
    }
}

/// Find the first occurrence of `needle` in `haystack`.
fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Render an element to stdout (like `.print()`) while also recording
/// the exact ANSI output into the history buffer for later replay.
///
/// Renders the element to an in-memory buffer at the current terminal width,
/// then writes the ANSI output to both stdout and the history buffer.
pub fn print_and_record(element: &mut impl ElementExt, history: &History) {
    // Render to a buffer at the current terminal width
    let (width, _) = crossterm::terminal::size().unwrap_or((80, 24));
    let canvas = element.render(Some(width as _));
    let mut buf = Vec::new();
    canvas.write_ansi(&mut buf).unwrap();

    // Write to stdout
    io::stdout().write_all(&buf).unwrap();

    // Record in history
    history.lock().unwrap().extend_from_slice(&buf);
}
