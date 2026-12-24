//! MagPlay's log (PLAN §2, item 9; coding rulebook §9): every entry to standard error and
//! to a daily file `$XDG_STATE_HOME/magplay/logs/YYYY-MM-DD.log` (UTC days).
//!
//! The line format is Magvault's, so the two logs read alike:
//! `2026-12-18T13:58:03.120Z  INFO   audio     message`: UTC time to the millisecond (Magvault's
//! format with the milliseconds added, PLAN §11, 24 December 2026), the level padded to 5, the
//! module padded to 8, then the message. Every control character in a message is escaped
//! (`\n`, `\u{1b}`), so a file name cannot add lines or terminal sequences.
//!
//! The log sink is the one global the rulebook allows (§23). Code logs with [`log_info!`],
//! [`log_warn!`], [`log_error!`] and [`log_debug!`], which take the module's name from
//! `module_path!()`, so no module spells its own name. Debug lines are off unless asked for.
//! Files older than [`KEEP_DAYS`] days are deleted when the log starts. A file that cannot be
//! written is not an error: the log says so once and goes on to standard error alone.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many days of log files are kept (Magvault's default).
pub const KEEP_DAYS: i64 = 30;

/// How serious an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Detail for finding a fault; written only when debug lines are on.
    Debug,
    /// Something worth knowing happened.
    Info,
    /// Something went wrong and MagPlay went on.
    Warn,
    /// Something failed.
    Error,
}

impl Level {
    /// The level's word in a log line.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Whether debug lines are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugLines {
    /// Written (the `--debug` switch).
    On,
    /// Left out.
    Off,
}

/// MagPlay's own folder for what it keeps (PLAN §2, item 11): `$XDG_STATE_HOME/magplay`,
/// else `$HOME/.local/state/magplay`; `None` if neither is set.
#[must_use]
pub fn state_home() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/state")))?;
    Some(state.join("magplay"))
}

/// The folder for the daily files: `logs` under [`state_home`].
#[must_use]
pub fn default_folder() -> Option<PathBuf> {
    state_home().map(|home| home.join("logs"))
}

/// Seconds since 1970 in UTC, now. The log's clock only; never playback's (rulebook §16).
#[must_use]
pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Milliseconds since 1970 in UTC, now: the log lines' clock (a test reads them to the
/// millisecond, as the stick's did on 24 December 2026).
#[must_use]
pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A UTC date and time.
struct Utc {
    year: i64,
    month: u32,
    day: u32,
    hour: i64,
    minute: i64,
    second: i64,
}

/// The civil date of a day counted from 1970-01-01 (Howard Hinnant's algorithm, as Magvault's).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // Both are small by construction: a day 1–31, a month 1–12.
    (year, u32::try_from(month).unwrap_or(1), u32::try_from(day).unwrap_or(1))
}

fn utc(secs: i64) -> Utc {
    let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    Utc { year, month, day, hour: rem / 3600, minute: rem % 3600 / 60, second: rem % 60 }
}

/// `2026-12-18`: the UTC day, as the daily file is named.
fn utc_date(secs: i64) -> String {
    let t = utc(secs);
    format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
}

/// `2026-12-18T13:58:03.120Z`: to the millisecond.
fn iso_utc_millis(millis: i64) -> String {
    let t = utc(millis.div_euclid(1000));
    let ms = millis.rem_euclid(1000);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{ms:03}Z", t.year, t.month, t.day, t.hour, t.minute, t.second)
}

/// `text` with every control character escaped, as Magvault's `util::esc`.
#[must_use]
pub fn escape(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
        out
    })
}

/// A module's name in the log, from its `module_path!()`: the part after the crate
/// (`magplay_core::audio::mix` is `audio`), or `main` for a crate's root.
#[must_use]
pub fn module_name(path: &str) -> &str {
    path.split("::").nth(1).unwrap_or("main")
}

/// One entry, as a line with its newline, at `millis` since 1970.
#[must_use]
pub fn entry(millis: i64, level: Level, module: &str, message: &str) -> String {
    format!("{}  {:<5}  {:<8}  {}\n", iso_utc_millis(millis), level.as_str(), module, escape(message))
}

/// The daily file for the UTC day of `secs`.
#[must_use]
pub fn file_for(folder: &Path, secs: i64) -> PathBuf {
    folder.join(format!("{}.log", utc_date(secs)))
}

/// Deletes the daily files in `folder` older than `keep_days` before the day of `now_secs`.
/// Only files named as daily files are touched. Returns how many were deleted. A folder that
/// is not there yet has nothing to delete.
///
/// # Errors
///
/// The first failure, after trying every file: the folder cannot be listed, or a file
/// cannot be deleted.
pub fn prune(folder: &Path, now_secs: i64, keep_days: i64) -> std::io::Result<usize> {
    let oldest = utc_date(now_secs - keep_days * 86_400);
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let (mut deleted, mut first_failure) = (0, None);
    for entry in entries {
        let name = match entry {
            Ok(entry) => entry.file_name(),
            Err(e) => {
                first_failure.get_or_insert(e);
                continue;
            }
        };
        let Some(name) = name.to_str() else { continue };
        // §4 allowed: the file's name is the daily file's date, the only mark it has.
        let Some(day) = name.strip_suffix(".log") else { continue };
        let is_day = day.len() == 10 && day.bytes().enumerate().all(|(i, b)| [4, 7].contains(&i) == (b == b'-'));
        if is_day && day < oldest.as_str() {
            match std::fs::remove_file(folder.join(name)) {
                Ok(()) => deleted += 1,
                Err(e) => {
                    first_failure.get_or_insert(e);
                }
            }
        }
    }
    first_failure.map_or(Ok(deleted), Err)
}

/// Writes entries to standard error (or another writer, in tests) and to the daily file.
pub struct Logger {
    folder: Option<PathBuf>,
    debug: DebugLines,
    stderr: Box<dyn Write + Send>,
    clock: fn() -> i64,
}

impl Logger {
    /// A logger writing to `stderr` and to daily files in `folder` (none if `None`), with the
    /// time from `clock` in milliseconds since 1970.
    #[must_use]
    pub fn new(folder: Option<PathBuf>, debug: DebugLines, stderr: Box<dyn Write + Send>, clock: fn() -> i64) -> Self {
        Self { folder, debug, stderr, clock }
    }

    /// Writes one entry, unless it is a debug line with debug lines off.
    pub fn write(&mut self, level: Level, module: &str, message: &str) {
        if level == Level::Debug && self.debug == DebugLines::Off {
            return;
        }
        let now = (self.clock)();
        let line = entry(now, level, module, message);
        // Best effort: standard error that cannot be written has nowhere to report to.
        let _ = self.stderr.write_all(line.as_bytes());
        if let Some(folder) = &self.folder {
            let path = file_for(folder, now.div_euclid(1000));
            let written = std::fs::create_dir_all(folder)
                .and_then(|()| OpenOptions::new().create(true).append(true).open(&path))
                .and_then(|mut f| f.write_all(line.as_bytes()));
            if let Err(e) = written {
                self.folder = None;
                let why = format!("cannot write the log file {}: {e}; logging to standard error only", path.display());
                // Best effort, as above.
                let _ = self.stderr.write_all(entry(now, Level::Warn, "log", &why).as_bytes());
            }
        }
    }
}

/// The one log sink (rulebook §23): `None` until [`start`].
static SINK: Mutex<Option<Logger>> = Mutex::new(None);

fn sink() -> MutexGuard<'static, Option<Logger>> {
    // A panic while logging leaves the logger as it was: keep using it.
    SINK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Starts the log: standard error, and daily files in `folder` (pruned to [`KEEP_DAYS`]).
pub fn start(folder: Option<PathBuf>, debug: DebugLines) {
    let pruned = folder.as_deref().map(|f| prune(f, now_secs(), KEEP_DAYS));
    *sink() = Some(Logger::new(folder, debug, Box::new(std::io::stderr()), now_millis));
    if let Some(Err(e)) = pruned {
        // Old log files stay; MagPlay runs on. Said once the log can say it.
        write(Level::Warn, module_path!(), &format!("cannot remove old log files: {e}"));
    }
}

/// From now on a panic on any thread is written to the log as an error (the thread, the
/// place, the message) instead of to standard error alone, so a host's log keeps it.
pub fn panics_to_the_log() {
    std::panic::set_hook(Box::new(|info| write(Level::Error, module_path!(), &panic_line(info))));
}

/// What the log says of a panic: the thread, the place and the message.
#[must_use]
pub fn panic_line(info: &std::panic::PanicHookInfo<'_>) -> String {
    let thread = std::thread::current();
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message");
    let place = info.location().map_or_else(String::new, |l| format!(" at {}:{}", l.file(), l.line()));
    format!("the {} thread panicked{place}: {message}", thread.name().unwrap_or("unnamed"))
}

/// Writes an entry from `module_path` (use the `log_*!` macros). Before [`start`], nothing.
pub fn write(level: Level, module_path: &str, message: &str) {
    if let Some(logger) = sink().as_mut() {
        logger.write(level, module_name(module_path), message);
    }
}

/// Logs an INFO entry from this module: `log_info!("opened {}", path)`.
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Info, module_path!(), &format!($($arg)*)) };
}

/// Logs a WARN entry from this module.
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Warn, module_path!(), &format!($($arg)*)) };
}

/// Logs an ERROR entry from this module.
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Error, module_path!(), &format!($($arg)*)) };
}

/// Logs a DEBUG entry from this module; written only with debug lines on.
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => { $crate::log::write($crate::log::Level::Debug, module_path!(), &format!($($arg)*)) };
}

#[cfg(test)]
mod tests;
