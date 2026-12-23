//! The state file: the window's size, remembered between runs (build plan M4.4; PLAN §2,
//! item 8; `docs/formats.md`). `$XDG_STATE_HOME/magplay/state.txt`, `key: value` lines under
//! a version line. Written to a temporary file in the same folder, then renamed (coding
//! rulebook §19). A missing file is the defaults; a broken one is an error for the caller to
//! say, and then the defaults (rulebook §4).

use magplay_core::command::WindowSize;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The version line.
pub const FORMAT: &str = "magplay-state/1";

/// What is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowState {
    /// The window's size when it was last the person's own, in logical pixels.
    pub size: Option<WindowSize>,
}

/// Where the file lives: `$XDG_STATE_HOME/magplay/state.txt`; `None` with no home.
#[must_use]
pub fn default_path() -> Option<PathBuf> {
    magplay_core::log::state_home().map(|home| home.join("state.txt"))
}

/// The file's text for `state`.
#[must_use]
pub fn render(state: WindowState) -> String {
    let mut text = format!("format: {FORMAT}\n");
    if let Some(size) = state.size {
        text.push_str(&format!("size: {}x{}\n", size.width, size.height));
    }
    text
}

/// The state in `text`.
///
/// # Errors
///
/// A message naming what is wrong: no version line, another version, a line that is not
/// `key: value`, a size that is not `WxH`. An unknown key is passed over, for a later
/// version to use.
pub fn parse(text: &str) -> Result<WindowState, String> {
    let mut lines = text.lines();
    match lines.next() {
        Some(line) if line == format!("format: {FORMAT}") => {}
        Some(line) => return Err(format!("not a {FORMAT} file: its first line is {line:?}")),
        None => return Err("an empty file".to_string()),
    }
    let mut state = WindowState::default();
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(": ") else {
            return Err(format!("line {}: not `key: value`: {line:?}", n + 2));
        };
        match key {
            // §14 allowed: the state file's own key, not the protocol's field.
            "size" => {
                state.size = Some(
                    WindowSize::try_from(value.to_string()).map_err(|e| format!("line {}: {}", n + 2, e.message()))?,
                );
            }
            _ => magplay_core::log_debug!("state file: the key {key:?} is not known; passed over"),
        }
    }
    Ok(state)
}

/// Reads the state at `path`: the defaults when there is no file yet.
///
/// # Errors
///
/// Any other trouble reading, and a file that does not parse (as `InvalidData`).
pub fn read(path: &Path) -> io::Result<WindowState> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        // The first run: nothing remembered yet (rulebook §4: only NotFound is a default).
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(WindowState::default()),
        Err(e) => return Err(e),
    };
    parse(&text).map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))
}

/// Writes `state` to `path`: the folder made if need be, the text to a temporary file beside
/// it, then renamed into place, so a reader never sees half a file.
///
/// # Errors
///
/// The file system's.
pub fn write(path: &Path, state: WindowState) -> io::Result<()> {
    let folder = path.parent().ok_or_else(|| io::Error::other("the state file has no folder"))?;
    std::fs::create_dir_all(folder)?;
    let name = path.file_name().ok_or_else(|| io::Error::other("the state file has no name"))?;
    let temporary = folder.join(format!(".{}.{}.tmp", name.to_string_lossy(), std::process::id()));
    {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(render(state).as_bytes())?;
        file.sync_all()?;
    }
    std::fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> WindowSize {
        WindowSize { width, height }
    }

    #[test]
    fn the_state_round_trips_through_its_text() {
        let state = WindowState { size: Some(size(800, 450)) };
        let text = render(state);
        assert_eq!(text, "format: magplay-state/1\nsize: 800x450\n");
        assert_eq!(parse(&text).expect("parses"), state);
        assert_eq!(parse(&render(WindowState::default())).expect("parses"), WindowState::default());
    }

    #[test]
    fn a_broken_file_says_what_is_wrong_and_an_unknown_key_is_passed_over() {
        assert!(parse("").expect_err("empty").contains("empty"));
        assert!(parse("format: magplay-state/2\n").expect_err("later version").contains("magplay-state/2"));
        assert!(parse("size: 800x450\n").expect_err("no version line").contains("first line"));
        assert!(parse("format: magplay-state/1\nsize 800x450\n").expect_err("no colon").contains("line 2"));
        assert!(parse("format: magplay-state/1\nsize: 800\n").expect_err("not WxH").contains("line 2"));
        assert!(parse("format: magplay-state/1\nsize: 0x0\n").is_err());
        let later = "format: magplay-state/1\ncolour: teal\nsize: 640x360\n";
        assert_eq!(parse(later).expect("parses").size, Some(size(640, 360)));
    }

    #[test]
    fn the_file_is_written_whole_and_read_back_and_a_missing_one_is_the_defaults() {
        let folder = std::env::temp_dir().join(format!("magplay-state-test-{}", std::process::id()));
        let path = folder.join("deeper").join("state.txt");
        assert_eq!(read(&path).expect("missing is the defaults"), WindowState::default());
        let state = WindowState { size: Some(size(1024, 576)) };
        write(&path, state).expect("writes");
        assert_eq!(read(&path).expect("reads"), state);
        let left: Vec<_> = std::fs::read_dir(path.parent().expect("folder")).expect("lists").collect();
        assert_eq!(left.len(), 1, "no temporary file left behind");
        std::fs::write(&path, "nonsense\n").expect("breaks it");
        let e = read(&path).expect_err("broken");
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        std::fs::remove_dir_all(&folder).expect("cleans up");
    }
}
