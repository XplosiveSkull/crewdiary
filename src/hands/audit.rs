//! Append-only audit ledger. Every plan, verdict and action lands here,
//! redacted. Nothing is ever edited or deleted by hands.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::hands::risk::redact_secrets;

pub fn home() -> PathBuf {
    crate::db::home_dir().join("hands")
}

pub struct Audit {
    path: PathBuf,
    pub memory: Vec<String>,
}

impl Audit {
    pub fn open() -> Audit {
        let dir = home();
        let _ = std::fs::create_dir_all(&dir);
        Audit {
            path: dir.join("audit.log"),
            memory: Vec::new(),
        }
    }
    #[allow(dead_code)] // tests
    pub fn in_memory() -> Audit {
        Audit {
            path: PathBuf::new(),
            memory: Vec::new(),
        }
    }
    pub fn record(&mut self, event: &str, detail: &str) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!("{ts}\t{event}\t{}", redact_secrets(detail));
        self.memory.push(line.clone());
        if !self.path.as_os_str().is_empty() {
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                let _ = writeln!(f, "{line}");
            }
        }
    }
    pub fn tail(&self, n: usize) -> Vec<String> {
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(n);
            return lines[start..].iter().map(|s| s.to_string()).collect();
        }
        let start = self.memory.len().saturating_sub(n);
        self.memory[start..].to_vec()
    }
}
