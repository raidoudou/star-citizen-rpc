//! Suivi incrémental de Game.log (lecture à chaque sondage).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailOutput {
    /// Le fichier a été recréé (plus petit que la position suivie).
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

    /// Lit les lignes complètes ajoutées depuis le dernier sondage.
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

        let mut lines = Vec::new();
        while let Some(i) = self.partial.iter().position(|&b| b == b'\n') {
            let mut raw: Vec<u8> = self.partial.drain(..=i).collect();
            raw.pop();
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            lines.push(String::from_utf8_lossy(&raw).into_owned());
        }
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
    fn missing_file_is_not_found() {
        let mut t = LogTailer::new(temp_path());
        assert_eq!(t.poll().unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
