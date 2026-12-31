//! Rolling file writer supporting time-based and size-based rotation.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Local, Utc};
use tracing_subscriber::fmt::MakeWriter;

use crate::config::{Rolling, Timezone};
use crate::error::TracingError;

type Clock = Box<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// A file writer that rotates on time boundaries and/or when the active file exceeds `max_size`.
pub(crate) struct RollingWriter {
    directory: PathBuf,
    active: PathBuf,
    active_name: String,
    prefix: String,
    suffix: String,
    rolling: Rolling,
    max_size: Option<u64>,
    max_files: Option<usize>,
    timezone: Timezone,
    clock: Clock,
    bucket: String,
    size: u64,
    file: Option<File>,
}

impl RollingWriter {
    /// Opens the active log file under `directory`, creating the directory when needed.
    pub(crate) fn new(
        directory: PathBuf,
        prefix: String,
        suffix: String,
        rolling: Rolling,
        max_size: Option<u64>,
        max_files: Option<usize>,
        timezone: Timezone,
    ) -> Result<Self, TracingError> {
        Self::with_clock(
            directory,
            prefix,
            suffix,
            rolling,
            max_size,
            max_files,
            timezone,
            Box::new(Utc::now),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_clock(
        directory: PathBuf,
        prefix: String,
        suffix: String,
        rolling: Rolling,
        max_size: Option<u64>,
        max_files: Option<usize>,
        timezone: Timezone,
        clock: Clock,
    ) -> Result<Self, TracingError> {
        fs::create_dir_all(&directory).map_err(|error| io_error(&directory, error))?;
        let active_name = format!("{prefix}.{suffix}");
        let active = directory.join(&active_name);
        let file = open_append(&active).map_err(|error| io_error(&active, error))?;
        let size = file
            .metadata()
            .map_err(|error| io_error(&active, error))?
            .len();
        let now = clock();
        let bucket = format_now(now, timezone, bucket_pattern(rolling));
        Ok(Self {
            directory,
            active,
            active_name,
            prefix,
            suffix,
            rolling,
            max_size,
            max_files,
            timezone,
            clock,
            bucket,
            size,
            file: Some(file),
        })
    }

    fn prepare(&mut self, incoming: usize) -> io::Result<()> {
        let now = (self.clock)();
        let current_bucket = format_now(now, self.timezone, bucket_pattern(self.rolling));
        if self.size == 0 {
            if self.rolling != Rolling::Never {
                self.bucket = current_bucket;
            }
            return Ok(());
        }
        let time_hit = self.rolling != Rolling::Never && current_bucket != self.bucket;
        let size_hit = match self.max_size {
            Some(limit) if limit > 0 => self.size.saturating_add(incoming as u64) > limit,
            _ => false,
        };
        if time_hit || size_hit {
            self.rotate(now, time_hit)?;
        }
        Ok(())
    }

    fn rotate(&mut self, now: DateTime<Utc>, time_hit: bool) -> io::Result<()> {
        drop(self.file.take());
        let stamp = if time_hit {
            self.bucket.clone()
        } else {
            format_now(now, self.timezone, bucket_pattern(self.rolling))
        };
        let archive = self.next_archive(&stamp);
        if self.active.exists() {
            fs::rename(&self.active, &archive)?;
        }
        let file = open_append(&self.active)?;
        self.file = Some(file);
        self.size = 0;
        self.bucket = format_now(now, self.timezone, bucket_pattern(self.rolling));
        if let Some(max_files) = self.max_files {
            let _ = self.cleanup(max_files);
        }
        Ok(())
    }

    fn next_archive(&self, stamp: &str) -> PathBuf {
        let first = self
            .directory
            .join(format!("{}.{}.{}", self.prefix, stamp, self.suffix));
        if !first.exists() {
            return first;
        }
        let mut sequence = 1u64;
        loop {
            let candidate = self.directory.join(format!(
                "{}.{}.{}.{}",
                self.prefix, stamp, sequence, self.suffix
            ));
            if !candidate.exists() {
                return candidate;
            }
            sequence += 1;
        }
    }

    fn cleanup(&self, max_files: usize) -> io::Result<()> {
        let prefix_dot = format!("{}.", self.prefix);
        let suffix_dot = format!(".{}", self.suffix);
        let mut archives = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name == self.active_name
                || !name.starts_with(&prefix_dot)
                || !name.ends_with(&suffix_dot)
            {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            archives.push((modified, entry.path()));
        }
        if archives.len() <= max_files {
            return Ok(());
        }
        archives.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        let remove_count = archives.len() - max_files;
        for (_, path) in archives.into_iter().take(remove_count) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

impl Write for RollingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.prepare(buf.len())?;
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("log file is not open"))?;
        let written = file.write(buf)?;
        self.size = self.size.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.file.as_mut() {
            Some(file) => file.flush(),
            None => Ok(()),
        }
    }
}

/// Cloneable `MakeWriter` that serializes writes into a shared [`RollingWriter`].
#[derive(Clone)]
pub(crate) struct SharedWriter {
    inner: Arc<Mutex<RollingWriter>>,
}

impl SharedWriter {
    pub(crate) fn new(writer: RollingWriter) -> Self {
        Self {
            inner: Arc::new(Mutex::new(writer)),
        }
    }
}

impl Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| io::Error::other("log writer lock is poisoned"))?;
        guard.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| io::Error::other("log writer lock is poisoned"))?;
        guard.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedWriter {
    type Writer = SharedWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn io_error(path: &Path, error: io::Error) -> TracingError {
    TracingError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

fn bucket_pattern(rolling: Rolling) -> &'static str {
    match rolling {
        Rolling::Never => "%Y-%m-%d-%H-%M-%S",
        Rolling::Minutely => "%Y-%m-%d-%H-%M",
        Rolling::Hourly => "%Y-%m-%d-%H",
        Rolling::Daily => "%Y-%m-%d",
    }
}

fn format_now(now: DateTime<Utc>, timezone: Timezone, pattern: &str) -> String {
    match timezone {
        Timezone::Utc => now.format(pattern).to_string(),
        Timezone::Local => now.with_timezone(&Local).format(pattern).to_string(),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::config::{Rolling, Timezone};
    use crate::test_support::{TempDir, ensure_eq, ok};
    use chrono::TimeZone;

    fn fixed_clock(initial: DateTime<Utc>) -> (Arc<Mutex<DateTime<Utc>>>, Clock) {
        let now = Arc::new(Mutex::new(initial));
        let handle = Arc::clone(&now);
        let clock: Clock =
            Box::new(move || *handle.lock().unwrap_or_else(|error| error.into_inner()));
        (now, clock)
    }

    fn timestamp(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Result<DateTime<Utc>, String> {
        Utc.with_ymd_and_hms(year, month, day, hour, minute, second)
            .single()
            .ok_or_else(|| "invalid timestamp".to_string())
    }

    fn log_names(dir: &TempDir) -> Result<Vec<String>, String> {
        let mut names = Vec::new();
        for entry in fs::read_dir(dir.path()).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    fn write_all(writer: &mut RollingWriter, text: &str) -> Result<(), String> {
        writer
            .write_all(text.as_bytes())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn rotates_on_minute_boundary() -> Result<(), String> {
        let dir = TempDir::new()?;
        let (now, clock) = fixed_clock(timestamp(2026, 12, 31, 22, 30, 10)?);
        let mut writer = ok(RollingWriter::with_clock(
            dir.path().to_path_buf(),
            "app".to_string(),
            "log".to_string(),
            Rolling::Minutely,
            Some(1024),
            None,
            Timezone::Utc,
            clock,
        ))?;
        write_all(&mut writer, "first\n")?;
        *now.lock().map_err(|error| error.to_string())? = timestamp(2026, 12, 31, 22, 31, 0)?;
        write_all(&mut writer, "second\n")?;
        ensure_eq(
            log_names(&dir)?,
            vec![
                "app.2026-12-31-22-30.log".to_string(),
                "app.log".to_string(),
            ],
        )?;
        let archived = fs::read_to_string(dir.path().join("app.2026-12-31-22-30.log"))
            .map_err(|error| error.to_string())?;
        ensure_eq(archived.as_str(), "first\n")?;
        let active =
            fs::read_to_string(dir.path().join("app.log")).map_err(|error| error.to_string())?;
        ensure_eq(active.as_str(), "second\n")?;
        Ok(())
    }

    #[test]
    fn rotates_when_size_exceeded_within_same_bucket() -> Result<(), String> {
        let dir = TempDir::new()?;
        let (_, clock) = fixed_clock(timestamp(2026, 12, 31, 22, 30, 10)?);
        let mut writer = ok(RollingWriter::with_clock(
            dir.path().to_path_buf(),
            "app".to_string(),
            "log".to_string(),
            Rolling::Daily,
            Some(8),
            None,
            Timezone::Utc,
            clock,
        ))?;
        write_all(&mut writer, "1234\n")?;
        write_all(&mut writer, "5678\n")?;
        write_all(&mut writer, "9012\n")?;
        ensure_eq(
            log_names(&dir)?,
            vec![
                "app.2026-12-31.1.log".to_string(),
                "app.2026-12-31.log".to_string(),
                "app.log".to_string(),
            ],
        )?;
        let first = fs::read_to_string(dir.path().join("app.2026-12-31.log"))
            .map_err(|error| error.to_string())?;
        ensure_eq(first.as_str(), "1234\n")?;
        let second = fs::read_to_string(dir.path().join("app.2026-12-31.1.log"))
            .map_err(|error| error.to_string())?;
        ensure_eq(second.as_str(), "5678\n")?;
        let active =
            fs::read_to_string(dir.path().join("app.log")).map_err(|error| error.to_string())?;
        ensure_eq(active.as_str(), "9012\n")?;
        Ok(())
    }

    #[test]
    fn keeps_only_max_files_archives() -> Result<(), String> {
        let dir = TempDir::new()?;
        let (now, clock) = fixed_clock(timestamp(2026, 12, 31, 22, 0, 0)?);
        let mut writer = ok(RollingWriter::with_clock(
            dir.path().to_path_buf(),
            "app".to_string(),
            "log".to_string(),
            Rolling::Hourly,
            None,
            Some(2),
            Timezone::Utc,
            clock,
        ))?;
        write_all(&mut writer, "first\n")?;
        for day in [1, 2] {
            *now.lock().map_err(|error| error.to_string())? = timestamp(2027, 1, day, 0, 0, 0)?;
            write_all(&mut writer, "next\n")?;
        }
        let names = log_names(&dir)?;
        ensure_eq(names.len(), 3)?;
        if !names.contains(&"app.log".to_string()) {
            return Err(format!("active log missing: {names:?}"));
        }
        Ok(())
    }
}
