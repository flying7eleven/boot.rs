use std::{
    borrow::Cow,
    io::{ErrorKind, Read},
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Result, bail};

const ESCAPE: u8 = 0x1b;

#[derive(Clone, Copy)]
enum State {
    Text,
    Escape,
    ControlSequence,
}

/// Text a machine wrote to its serial port, without terminal escape sequences.
pub struct Console {
    chunks: Receiver<Vec<u8>>,
    state: State,
    text: Vec<u8>,
    /// The end of the last expected marker.
    position: usize,
}

impl Console {
    pub fn new(reader: impl Read + Send + 'static) -> Self {
        let (sender, chunks) = sync_channel(16);
        thread::spawn(move || forward(reader, &sender));
        Self {
            chunks,
            state: State::Text,
            text: Vec::new(),
            position: 0,
        }
    }

    /// Waits for `marker` after the previously expected one.
    pub fn expect(&mut self, marker: &str, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        let mut searched = self.position;
        loop {
            let found = self.text[searched..]
                .windows(marker.len())
                .position(|window| window == marker.as_bytes());
            if let Some(start) = found {
                self.position = searched + start + marker.len();
                return Ok(());
            }
            // The marker may have started at the end of the searched text.
            searched = searched.max(self.text.len().saturating_sub(marker.len() - 1));
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                bail!("timed out waiting for {marker:?}, got:\n{}", self.text());
            }
            match self.chunks.recv_timeout(remaining) {
                Ok(chunk) => self.append(&chunk),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    bail!("output ended before {marker:?}, got:\n{}", self.text())
                }
            }
        }
    }

    /// Everything received while waiting for markers.
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.text)
    }

    fn append(&mut self, chunk: &[u8]) {
        for &byte in chunk {
            self.state = match (self.state, byte) {
                (_, ESCAPE) | (State::Escape, 0x20..=0x2f) => State::Escape,
                (State::Text, _) => {
                    self.text.push(byte);
                    State::Text
                }
                (State::Escape, b'[') => State::ControlSequence,
                (State::ControlSequence, 0x40..=0x7e) | (State::Escape, _) => State::Text,
                (State::ControlSequence, _) => State::ControlSequence,
            };
        }
    }
}

fn forward(mut reader: impl Read, sender: &SyncSender<Vec<u8>>) {
    let mut buffer = [0; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return,
            Ok(length) => {
                if sender.send(buffer[..length].to_vec()).is_err() {
                    return;
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        time::Instant,
    };

    use super::*;

    const LONG: Duration = Duration::from_secs(10);
    const SHORT: Duration = Duration::from_millis(50);

    fn console(output: &'static [u8]) -> Console {
        Console::new(output)
    }

    #[test]
    fn finds_a_marker_between_other_output() {
        console(b"BdsDxe: starting\r\nhello\r\nmore")
            .expect("hello", LONG)
            .unwrap();
    }

    #[test]
    fn finds_a_marker_split_across_reads() {
        let (reader, mut writer) = io::pipe().unwrap();
        let mut console = Console::new(reader);
        writer.write_all(b"hel").unwrap();
        assert!(console.expect("hello", SHORT).is_err());
        writer.write_all(b"lo").unwrap();
        console.expect("hello", LONG).unwrap();
    }

    #[test]
    fn ignores_terminal_escape_sequences() {
        console(b"\x1b[2J\x1b[01;01Hhel\x1b[0m\x1b[37mlo")
            .expect("hello", LONG)
            .unwrap();
    }

    #[test]
    fn ignores_an_escape_sequence_split_across_reads() {
        let (reader, mut writer) = io::pipe().unwrap();
        let mut console = Console::new(reader);
        writer.write_all(b"hel\x1b[0").unwrap();
        assert!(console.expect("hello", SHORT).is_err());
        writer.write_all(b"1mlo").unwrap();
        console.expect("hello", LONG).unwrap();
    }

    #[test]
    fn ignores_escape_sequences_with_intermediate_bytes() {
        console(b"hel\x1b(Blo").expect("hello", LONG).unwrap();
    }

    #[test]
    fn an_escape_restarts_an_unfinished_sequence() {
        console(b"\x1b[0\x1b[1m\x1b\x1b[1mhello!")
            .expect("hello!", LONG)
            .unwrap();
        let error = console(b"\x1b[0\x1b[1mhello")
            .expect("missing", LONG)
            .unwrap_err();
        assert!(error.to_string().ends_with("got:\nhello"), "{error}");
    }

    #[test]
    fn expects_markers_in_order() {
        let mut console = console(b"one two one");
        console.expect("two", LONG).unwrap();
        console.expect("one", LONG).unwrap();
        assert!(console.expect("one", LONG).is_err());
    }

    #[test]
    fn a_failed_expectation_consumes_nothing() {
        let mut console = console(b"one two");
        assert!(console.expect("three", LONG).is_err());
        console.expect("one", LONG).unwrap();
    }

    #[test]
    fn tolerates_invalid_utf8() {
        console(b"\xff\xfehello").expect("hello", LONG).unwrap();
    }

    #[test]
    fn times_out_while_the_machine_stays_silent() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"something else").unwrap();
        let error = Console::new(reader).expect("hello", SHORT).unwrap_err();
        let error = error.to_string();
        assert!(error.contains("timed out"), "{error}");
        assert!(error.contains("something else"), "{error}");
    }

    #[test]
    fn times_out_while_the_machine_keeps_talking() {
        let error = Console::new(io::repeat(b'.'))
            .expect("hello", SHORT)
            .unwrap_err();
        assert!(error.to_string().contains("timed out"));
    }

    #[test]
    fn fails_immediately_when_the_output_ends() {
        let start = Instant::now();
        let error = console(b"panic").expect("hello", LONG).unwrap_err();
        let error = error.to_string();
        assert!(start.elapsed() < LONG, "waited for the timeout");
        assert!(error.contains("ended"), "{error}");
        assert!(error.contains("panic"), "{error}");
    }
}
