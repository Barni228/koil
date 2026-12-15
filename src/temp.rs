//! A dir of Koil's own in the temp dir, for what isn't on disk but must be.
//! Without Qt.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The dir, made the first time it's asked for (see [`TempDir::path`]), and
/// taken away with all it has as this goes: with the window, whose it is.
#[derive(Default)]
pub struct TempDir(Option<PathBuf>);

impl TempDir {
    /// Where it is, once it's made: a new one, which only the user can
    /// read, so nothing else can be in its place (`/tmp` is everyone's on
    /// Linux).
    pub fn path(&mut self) -> io::Result<PathBuf> {
        if let Some(dir) = &self.0 {
            return Ok(dir.clone());
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let dir = std::env::temp_dir().join(format!("koil-{}-{nanos}", std::process::id()));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&dir)?;
        Ok(self.0.insert(dir).clone())
    }

    /// Where it is, if it was made.
    pub fn made(&self) -> Option<&Path> {
        self.0.as_deref()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
