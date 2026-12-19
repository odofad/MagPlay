//! Reads the fixture clips' manifest, `fixtures/out/manifest.txt` (testing guidelines §5).
//!
//! Test support: tests find the clips `fixtures/make.sh` made, and what each holds, through
//! [`Manifest`]. A test whose clip is missing fails and says to run the script; it never
//! skips in silence.

use crate::blockcode::CodePlace;
use crate::error::{Error, ErrorCode};
use crate::time::FrameRate;
use std::path::{Path, PathBuf};

/// The manifest's format line.
const FORMAT: &str = "format: magplay-fixtures/1";

/// The fixtures' folder in this checkout.
#[must_use]
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/out")
}

/// One clip's block of the manifest: its `key: value` lines.
#[derive(Debug, Clone)]
pub struct ManifestClip {
    name: String,
    keys: Vec<(String, String)>,
}

impl ManifestClip {
    /// The clip's file name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A key's (first) value as the manifest writes it.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Every value of a key that the clip's block repeats (`audio`: one line per stream).
    pub fn values<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.keys.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// How many frames the clip has; 0 if the manifest does not say.
    #[must_use]
    pub fn frames(&self) -> u64 {
        // §14 allowed: a manifest key, not the protocol's word.
        self.value("frames").and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    /// The clip's frame rate.
    #[must_use]
    pub fn rate(&self) -> Option<FrameRate> {
        // §14 allowed: a manifest key, not the protocol's word.
        self.value("rate")?.parse().ok()
    }

    /// Where the block code is.
    #[must_use]
    pub fn code_place(&self) -> Option<CodePlace> {
        // §14 allowed: a manifest key, not the protocol's word.
        let mut n = self.value("code")?.split_whitespace().map(|v| v.parse().ok());
        Some(CodePlace { left: n.next()??, top: n.next()??, square: n.next()?? })
    }
}

/// The fixtures' manifest.
#[derive(Debug, Clone)]
pub struct Manifest {
    folder: PathBuf,
    clips: Vec<ManifestClip>,
}

impl Manifest {
    /// The manifest in this checkout's fixtures folder.
    ///
    /// # Panics
    ///
    /// When the manifest is missing or unreadable: the message says to run
    /// `fixtures/make.sh`. For tests only, which must fail rather than skip.
    #[must_use]
    pub fn load() -> Self {
        Self::read(&folder()).unwrap_or_else(|e| panic!("{e}; run fixtures/make.sh"))
    }

    /// The manifest in `folder`.
    ///
    /// # Errors
    ///
    /// `not_found` if there is no manifest, `unreadable` if it is not one.
    pub fn read(folder: &Path) -> Result<Self, Error> {
        let path = folder.join("manifest.txt");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Error::new(ErrorCode::NotFound, format!("no fixture manifest {}: {e}", path.display())))?;
        if text.lines().next() != Some(FORMAT) {
            return Err(Error::new(ErrorCode::Unreadable, format!("{} is not {FORMAT}", path.display())));
        }
        let mut clips = Vec::new();
        for block in text.split("\n\n").skip(1) {
            let keys: Vec<(String, String)> = block
                .lines()
                .filter_map(|line| line.split_once(": "))
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            let clip = ManifestClip { name: String::new(), keys };
            if let Some(name) = clip.value("clip").map(str::to_owned) {
                clips.push(ManifestClip { name, ..clip });
            }
        }
        Ok(Self { folder: folder.to_owned(), clips })
    }

    /// Every clip, in the manifest's order.
    #[must_use]
    pub fn clips(&self) -> &[ManifestClip] {
        &self.clips
    }

    /// The clip named `name`.
    ///
    /// # Panics
    ///
    /// When there is no such clip: for tests only, which must fail rather than skip.
    #[must_use]
    pub fn clip(&self, name: &str) -> &ManifestClip {
        self.clips.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no fixture {name}; run fixtures/make.sh"))
    }

    /// Where a clip's file is.
    #[must_use]
    pub fn path_of(&self, clip: &ManifestClip) -> PathBuf {
        self.folder.join(&clip.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_lists_the_clips_and_their_keys() {
        let manifest = Manifest::load();
        let clip = manifest.clip("2997-g30.mp4");
        assert_eq!(clip.frames(), 180);
        assert_eq!(clip.rate(), FrameRate::new(30000, 1001));
        assert_eq!(clip.code_place(), Some(CodePlace { left: 16, top: 280, square: 24 }));
        assert!(manifest.path_of(clip).is_file(), "{}", manifest.path_of(clip).display());
        assert!(manifest.clips().len() >= 30);
    }

    #[test]
    fn a_missing_manifest_is_not_found() {
        let e = Manifest::read(Path::new("/nonexistent")).expect_err("no manifest");
        assert_eq!(e.code(), ErrorCode::NotFound);
    }
}
