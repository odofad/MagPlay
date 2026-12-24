//! Tests of the log: its line format (Magvault's), escaping, daily files, pruning, and
//! the fallback to standard error.

use super::*;
use std::sync::Arc;

/// 2026-12-18T13:58:03Z.
const MOMENT: i64 = 1_797_602_283;
/// The same, in milliseconds, 120 ms in.
const MOMENT_MS: i64 = MOMENT * 1000 + 120;

fn at_moment() -> i64 {
    MOMENT_MS
}

/// A writer the test can read back.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("not poisoned").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().expect("not poisoned").clone()).expect("UTF-8")
    }
}

/// A fresh, empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("magplay-log-{name}-{}", std::process::id()));
    // A leftover from an earlier run may or may not be there.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn an_entry_is_magvaults_line_format() {
    assert_eq!(
        entry(MOMENT_MS, Level::Info, "audio", "opened 8 channels"),
        "2026-12-18T13:58:03.120Z  INFO   audio     opened 8 channels\n"
    );
    assert_eq!(entry(MOMENT_MS, Level::Error, "protocol", "x"), "2026-12-18T13:58:03.120Z  ERROR  protocol  x\n");
    assert_eq!(entry(0, Level::Debug, "decode", ""), "1970-01-01T00:00:00.000Z  DEBUG  decode    \n");
    assert_eq!(entry(-1, Level::Debug, "decode", ""), "1969-12-31T23:59:59.999Z  DEBUG  decode    \n");
}

#[test]
fn dates_are_right_at_awkward_days() {
    assert_eq!(iso_utc_millis(1_709_251_199_000), "2024-02-29T23:59:59.000Z", "a leap day");
    assert_eq!(iso_utc_millis(1_709_251_200_000), "2024-03-01T00:00:00.000Z");
    assert_eq!(iso_utc_millis(951_868_800_000), "2000-03-01T00:00:00.000Z", "after 2000's leap day");
    assert_eq!(iso_utc_millis(-1), "1969-12-31T23:59:59.999Z");
    assert_eq!(file_for(Path::new("/l"), MOMENT), Path::new("/l/2026-12-18.log"));
}

#[test]
fn a_message_cannot_add_lines_or_terminal_sequences() {
    let line = entry(MOMENT_MS, Level::Warn, "media", "A001\nfake line \u{1b}[31mred\r");
    assert_eq!(line.matches('\n').count(), 1, "one line: {line:?}");
    assert!(line.ends_with("A001\\nfake line \\u{1b}[31mred\\r\n"), "{line:?}");
    assert_eq!(escape("Ñandú Été"), "Ñandú Été", "printable text is kept as it is");
}

#[test]
fn a_module_is_named_by_its_place_after_the_crate() {
    assert_eq!(module_name("magplay_core::audio::mix"), "audio");
    assert_eq!(module_name("magplay::protocol"), "protocol");
    assert_eq!(module_name("magplay_view"), "main");
}

#[test]
fn entries_go_to_standard_error_and_the_daily_file() {
    let dir = scratch("both");
    let stderr_out = Shared::default();
    let mut log = Logger::new(Some(dir.clone()), DebugLines::Off, Box::new(stderr_out.clone()), at_moment);
    log.write(Level::Info, "media", "opened /m/A001.mp4");
    log.write(Level::Debug, "media", "not written: debug lines are off");
    let line = "2026-12-18T13:58:03.120Z  INFO   media     opened /m/A001.mp4\n";
    assert_eq!(stderr_out.text(), line);
    assert_eq!(std::fs::read_to_string(dir.join("2026-12-18.log")).expect("the daily file"), line);
    let mut log = Logger::new(None, DebugLines::On, Box::new(stderr_out.clone()), at_moment);
    log.write(Level::Debug, "decode", "written");
    assert!(stderr_out.text().ends_with("DEBUG  decode    written\n"));
}

#[test]
fn a_file_that_cannot_be_written_is_said_once_then_left() {
    let blocker = scratch("blocked");
    std::fs::write(&blocker, "a file where the folder should be").expect("written");
    let stderr_out = Shared::default();
    let mut log = Logger::new(Some(blocker.join("logs")), DebugLines::Off, Box::new(stderr_out.clone()), at_moment);
    log.write(Level::Info, "media", "one");
    log.write(Level::Info, "media", "two");
    let text = stderr_out.text();
    assert_eq!(text.lines().count(), 3, "{text}");
    assert_eq!(text.matches("logging to standard error only").count(), 1, "{text}");
    assert!(text.contains("WARN   log       cannot write the log file"), "{text}");
    // Clean-up is best effort.
    let _ = std::fs::remove_file(&blocker);
}

#[test]
fn pruning_deletes_only_daily_files_older_than_the_days_kept() {
    let dir = scratch("prune");
    std::fs::create_dir_all(&dir).expect("made");
    let names = ["2026-11-17.log", "2026-11-18.log", "2026-12-18.log", "notes.log", "2026-11-01.txt", "2026-1-01.log"];
    for name in names {
        std::fs::write(dir.join(name), "x").expect("written");
    }
    // 30 days before 2026-12-18 is 2026-11-18: that day stays, the day before goes.
    assert_eq!(prune(&dir, MOMENT, KEEP_DAYS).expect("pruned"), 1);
    let mut left: Vec<_> = std::fs::read_dir(&dir)
        .expect("listed")
        .map(|e| e.expect("an entry").file_name().into_string().expect("UTF-8"))
        .collect();
    left.sort();
    assert_eq!(left, ["2026-1-01.log", "2026-11-01.txt", "2026-11-18.log", "2026-12-18.log", "notes.log"]);
    assert_eq!(prune(Path::new("/nonexistent/magplay"), MOMENT, KEEP_DAYS).expect("nothing to prune"), 0);
}

#[test]
fn the_default_folder_is_under_the_state_home() {
    // Read-only check of the rule: XDG_STATE_HOME, else HOME/.local/state.
    let folder = default_folder();
    if let Some(state) = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        assert_eq!(folder, Some(Path::new(&state).join("magplay/logs")));
    } else if let Some(home) = std::env::var_os("HOME") {
        assert_eq!(folder, Some(Path::new(&home).join(".local/state/magplay/logs")));
    }
}

#[test]
fn pruning_a_folder_that_cannot_be_listed_is_an_error_not_nothing_to_delete() {
    let dir = scratch("prune-not-a-folder");
    std::fs::create_dir_all(&dir).expect("made");
    let file = dir.join("logs");
    std::fs::write(&file, "x").expect("written");
    assert!(prune(&file, MOMENT, KEEP_DAYS).is_err());
}

#[test]
fn an_old_file_that_cannot_be_deleted_is_an_error_and_the_others_still_go() {
    let dir = scratch("prune-stuck");
    // A folder with a daily file's name: remove_file fails on it.
    std::fs::create_dir_all(dir.join("2026-11-01.log")).expect("made");
    std::fs::write(dir.join("2026-11-02.log"), "x").expect("written");
    assert!(prune(&dir, MOMENT, KEEP_DAYS).is_err());
    assert!(!dir.join("2026-11-02.log").exists(), "the file that could be deleted was");
}

#[test]
fn a_panic_is_one_line_with_the_thread_the_place_and_the_message() {
    let (tx, rx) = std::sync::mpsc::channel();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Other tests' expected panics may land here too; the one wanted is found below.
        let _ = tx.send(panic_line(info));
    }));
    let boom = std::thread::Builder::new().name("boom".into()).spawn(|| panic!("the reason {}", 7)).expect("spawns");
    assert!(boom.join().is_err());
    std::panic::set_hook(before);
    let lines: Vec<String> = rx.try_iter().collect();
    let line = lines.iter().find(|l| l.starts_with("the boom thread panicked at ")).expect("the boom thread's line");
    assert!(line.contains("log/tests.rs:") && line.ends_with(": the reason 7"), "{line}");
}
