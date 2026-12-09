//! Incremental following of Game.log (read on every poll).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailOutput {
    /// The file was recreated (smaller than the tracked position).
    pub reset: bool,
    pub lines: Vec<String>,
}

#[derive(Debug)]
pub struct LogTailer {
    path: PathBuf,
    pos: u64,
    partial: Vec<u8>,
}

impl LogTailer {
    pub fn new(path: PathBuf) -> Self {
        LogTailer {
            path,
            pos: 0,
            partial: Vec::new(),
        }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Reads the complete lines added since the last poll.
    pub fn poll(&mut self) -> io::Result<TailOutput> {
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        let reset = len < self.pos;
        if reset {
            self.pos = 0;
            self.partial.clear();
        }
        file.seek(SeekFrom::Start(self.pos))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        self.pos += buf.len() as u64;
        self.partial.extend_from_slice(&buf);

        // A single pass over the buffer then a single `drain`: linear in log size.
        let mut lines = Vec::new();
        let mut start = 0;
        for i in memchr::memchr_iter(b'\n', &self.partial) {
            let raw = &self.partial[start..i];
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            lines.push(String::from_utf8_lossy(raw).into_owned());
            start = i + 1;
        }
        self.partial.drain(..start);
        Ok(TailOutput { reset, lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_path() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        std::env::temp_dir().join(format!(
            "sc_rpc_tailer_{}_{}.log",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ))
    }

    #[test]
    fn tails_existing_content_on_start() {
        let p = temp_path();
        fs::write(&p, "a\nb\r\nc\n").unwrap();
        let mut t = LogTailer::new(p.clone());
        let out = t.poll().unwrap();
        assert!(!out.reset);
        assert_eq!(out.lines, vec!["a", "b", "c"]);
        assert!(t.poll().unwrap().lines.is_empty());
        fs::remove_file(p).ok();
    }

    #[test]
    fn detects_recreated_log() {
        let p = temp_path();
        fs::write(&p, "one\ntwo\nthree\n").unwrap();
        let mut t = LogTailer::new(p.clone());
        t.poll().unwrap();
        fs::write(&p, "new\n").unwrap();
        let out = t.poll().unwrap();
        assert!(out.reset);
        assert_eq!(out.lines, vec!["new"]);
        fs::remove_file(p).ok();
    }

    #[test]
    fn waits_for_complete_line_and_tolerates_invalid_utf8() {
        let p = temp_path();
        fs::write(&p, "abc").unwrap();
        let mut t = LogTailer::new(p.clone());
        assert!(t.poll().unwrap().lines.is_empty());
        let mut data = fs::read(&p).unwrap();
        data.extend_from_slice(b"\xFFdef\n");
        fs::write(&p, data).unwrap();
        assert_eq!(t.poll().unwrap().lines, vec!["abc\u{FFFD}def"]);
        fs::remove_file(p).ok();
    }

    #[test]
    fn replays_a_large_log_quickly() {
        let p = temp_path();
        let line = format!(
            "<2026-12-07T12:00:00.000Z> [Notice] {} \r\n",
            "x".repeat(80)
        );
        let count = 10 * 1024 * 1024 / line.len();
        fs::write(&p, line.repeat(count)).unwrap();
        let mut t = LogTailer::new(p.clone());
        let started = std::time::Instant::now();
        let out = t.poll().unwrap();
        let elapsed = started.elapsed();
        assert_eq!(out.lines.len(), count);
        assert_eq!(out.lines[count - 1], line.trim_end_matches(['\r', '\n']));
        // Old quadratic implementation: several minutes. Linear: well under a second.
        assert!(elapsed.as_secs() < 10, "replay took {elapsed:?}");
        fs::remove_file(p).ok();
    }

    #[test]
    fn missing_file_is_not_found() {
        let mut t = LogTailer::new(temp_path());
        assert_eq!(t.poll().unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
