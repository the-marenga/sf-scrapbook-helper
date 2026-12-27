//! Application logging setup: a single size-capped log file plus stderr.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Context;
use log4rs::append::Append;
use log4rs::append::console::{ConsoleAppender, Target};
use log4rs::config::{Appender, Logger, Root};
use log4rs::encode::Encode;
use log4rs::encode::pattern::PatternEncoder;
use log4rs::encode::writer::simple::SimpleWriter;

use crate::persist::fs_util::atomic_write;

const LOG_FILE: &str = "helper.log";
/// Trim the log file once it exceeds this size; after trimming, the newest
/// [`LOG_FILE_KEEP_BYTES`] of complete lines are kept.
const LOG_FILE_MAX_BYTES: u64 = 1_000_000;
const LOG_FILE_KEEP_BYTES: u64 = 500_000;
const LOG_PATTERN: &str =
    "{d(%Y-%m-%d %H:%M:%S)} | {({l}):5.5} | {M}:{L} | {m}{n}";

/// Known benign messages that repeat on every login and drown out useful
/// diagnostics. Kept out of the log file (and stderr) entirely.
const NOISY_MESSAGES: &[&str] = &[
    "Update ignored ", "Untested S&F Server version: ",
    "Unknown reward type: ", " is not available at ",
    // Upstream sf-api misspells "Unknown" in this warning.
    "Unkown escape sequence",
];

fn is_noise(message: &str) -> bool {
    NOISY_MESSAGES
        .iter()
        .any(|pattern| message.contains(pattern))
}

#[derive(Debug)]
struct IgnoreNoise;

impl log4rs::filter::Filter for IgnoreNoise {
    fn filter(&self, record: &log::Record<'_>) -> log4rs::filter::Response {
        if is_noise(&record.args().to_string()) {
            log4rs::filter::Response::Reject
        } else {
            log4rs::filter::Response::Neutral
        }
    }
}

/// Appends log records to a single file and drops the oldest whole lines when
/// the file grows past `max_bytes`.
#[derive(Debug)]
struct SingleFileAppender {
    path: PathBuf,
    encoder: Box<dyn Encode>,
    max_bytes: u64,
    keep_bytes: u64,
    lock: Mutex<()>,
}

impl SingleFileAppender {
    fn new(
        path: PathBuf,
        max_bytes: u64,
        keep_bytes: u64,
        encoder: Box<dyn Encode>,
    ) -> anyhow::Result<Self> {
        // Validate at startup so an unwritable directory can fall back to
        // another location (or stderr) before logging begins.
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("open log file {}", path.display()))?;
        Ok(Self {
            path,
            encoder,
            max_bytes,
            keep_bytes: keep_bytes.min(max_bytes),
            lock: Mutex::new(()),
        })
    }

    fn trim(&self) -> anyhow::Result<()> {
        let data = fs::read(&self.path)?;
        let mut start = data.len().saturating_sub(self.keep_bytes as usize);
        // Preserve whole lines: if the cut lands mid-line, skip past it.
        if start > 0
            && data[start - 1] != b'\n'
            && let Some(offset) =
                data[start..].iter().position(|&byte| byte == b'\n')
        {
            start += offset + 1;
        }
        atomic_write(&self.path, &data[start.min(data.len())..])?;
        Ok(())
    }
}

impl Append for SingleFileAppender {
    fn append(&self, record: &log::Record<'_>) -> anyhow::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(|err| err.into_inner());
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .with_context(|| {
                format!("open log file {}", self.path.display())
            })?;
        self.encoder
            .encode(&mut SimpleWriter(&mut file), record)
            .with_context(|| {
                format!("write log file {}", self.path.display())
            })?;
        file.flush()?;
        let len = file.metadata()?.len();
        if len > self.max_bytes {
            drop(file);
            self.trim()?;
        }
        Ok(())
    }

    fn flush(&self) {}
}

fn open_logfile() -> Option<Box<dyn Append>> {
    let candidates =
        [PathBuf::from(LOG_FILE), std::env::temp_dir().join(LOG_FILE)];
    let mut errors = Vec::new();
    for path in candidates {
        let encoder = Box::new(PatternEncoder::new(LOG_PATTERN));
        match SingleFileAppender::new(
            path, LOG_FILE_MAX_BYTES, LOG_FILE_KEEP_BYTES, encoder,
        ) {
            Ok(appender) => return Some(Box::new(appender)),
            Err(err) => errors.push(format!("{err:#}")),
        }
    }
    eprintln!("Could not open log file: {}", errors.join("; "));
    None
}

fn get_log_config() -> log4rs::Config {
    let encode =
        || Box::new(PatternEncoder::new(LOG_PATTERN)) as Box<dyn Encode>;
    let stderr = ConsoleAppender::builder()
        .target(Target::Stderr)
        .encoder(encode())
        .build();

    let logfile = open_logfile();
    let appender = if logfile.is_some() {
        "logfile"
    } else {
        "stderr"
    };

    let mut builder = log4rs::Config::builder();
    if let Some(logfile) = logfile {
        builder = builder.appender(
            Appender::builder()
                .filter(Box::new(IgnoreNoise))
                .build("logfile", logfile),
        );
    }
    builder = builder.appender(
        Appender::builder()
            .filter(Box::new(IgnoreNoise))
            .build("stderr", Box::new(stderr)),
    );
    let root = Root::builder().appender("stderr");

    builder
        .logger(
            Logger::builder()
                .appender(appender)
                .build("sf_scrapbook_helper", log::LevelFilter::Debug),
        )
        .logger(
            Logger::builder()
                .appender(appender)
                .build("sf_api", log::LevelFilter::Warn),
        )
        .build(root.build(log::LevelFilter::Error))
        .expect("valid log config")
}

pub(crate) fn init() {
    log4rs::init_config(get_log_config()).expect("initialize logger");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_line(appender: &SingleFileAppender, message: &str) {
        let args = format_args!("{message}");
        let record = log::Record::builder()
            .args(args)
            .level(log::Level::Info)
            .target("test")
            .build();
        appender.append(&record).unwrap();
    }

    fn test_appender(
        path: PathBuf,
        max_bytes: u64,
        keep_bytes: u64,
    ) -> SingleFileAppender {
        let encoder = Box::new(PatternEncoder::new("{m}{n}"));
        SingleFileAppender::new(path, max_bytes, keep_bytes, encoder).unwrap()
    }

    #[test]
    fn noise_filter_matches_known_benign_messages() {
        assert!(is_noise(
            "Update ignored vipstatus -> ResponseVal { value: \"0\" }"
        ));
        assert!(is_noise("Untested S&F Server version: 2026"));
        assert!(is_noise("Unknown reward type: 53"));
        assert!(is_noise(
            "Class icon for BloodWeaver is not available at https://example"
        ));
        assert!(!is_noise("Crawler login failed on f8: timeout"));
        assert!(!is_noise("Failed to save config to helper.toml: denied"));
    }

    #[test]
    fn appender_writes_into_target_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOG_FILE);
        let appender = test_appender(path.clone(), 1_000, 500);
        write_line(&appender, "hello");
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content, "hello\n");
    }

    #[test]
    fn appender_drops_oldest_lines_and_keeps_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOG_FILE);
        let appender = test_appender(path.clone(), 100, 50);
        for index in 0..20 {
            write_line(&appender, &format!("line-{index:02}-abcdefghij"));
        }
        let content = fs::read_to_string(&path).unwrap();
        assert!(
            content.len() <= 100,
            "log file was not trimmed: {} bytes\n{content}",
            content.len()
        );
        assert!(content.contains("line-19-"));
        assert!(!content.contains("line-00-"));
        assert!(
            content.lines().all(|line| line.starts_with("line-")),
            "trim cut through a line: {content:?}"
        );
        let entries: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(entries.len(), 1, "unexpected extra log files: {entries:?}");
    }

    #[test]
    fn oversized_existing_log_is_trimmed_on_next_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOG_FILE);
        let existing: String = (0..200)
            .map(|index| format!("old-{index:03}-abcdefghij\n"))
            .collect();
        fs::write(&path, &existing).unwrap();
        let appender = test_appender(path.clone(), 500, 200);
        write_line(&appender, "newest");
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.len() <= 500);
        assert!(content.contains("newest"));
        assert!(!content.contains("old-000-"));
        assert!(
            content
                .lines()
                .all(|line| line.starts_with("old-") || line == "newest"),
            "trim cut through a line: {content:?}"
        );
    }
}
