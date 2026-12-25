//! An exported game's `save_data` values, kept in its private storage so
//! progress survives closing the game. The editor never uses this.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

const FILE: &str = "save.json";
/// Scripts may save every frame; the disk is written at most this often.
const GAP: f32 = 1.0;

pub(crate) struct GameSave {
    path: PathBuf,
    written: HashMap<String, String>,
    wait: f32,
}

impl GameSave {
    pub(crate) fn open(dir: PathBuf) -> Self {
        let path = dir.join(FILE);
        let written = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                log::warn!("save file is damaged, starting fresh: {error}");
                // Keep it, so the next write does not destroy it.
                if let Err(error) = std::fs::rename(&path, path.with_extension("damaged")) {
                    log::warn!("damaged save not kept: {error}");
                }
                HashMap::new()
            }),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("save file not read: {error}");
                }
                HashMap::new()
            }
        };
        Self {
            path,
            written,
            wait: 0.0,
        }
    }

    pub(crate) fn data(&self) -> &HashMap<String, String> {
        &self.written
    }

    /// Call once per frame: writes changes, no more than once per gap.
    pub(crate) fn tick(&mut self, dt: f32, data: &HashMap<String, String>) {
        self.wait = (self.wait - dt).max(0.0);
        if self.wait == 0.0 && *data != self.written {
            self.wait = GAP;
            self.flush(data);
        }
    }

    /// Writes now if anything changed. False when the write failed.
    pub(crate) fn flush(&mut self, data: &HashMap<String, String>) -> bool {
        if *data == self.written {
            return true;
        }
        match self.write(data) {
            Ok(()) => {
                self.written.clone_from(data);
                true
            }
            Err(error) => {
                log::warn!("progress not saved: {error}");
                false
            }
        }
    }

    /// Replaces the file in one step, so a kill cannot leave half a save.
    fn write(&self, data: &HashMap<String, String>) -> std::io::Result<()> {
        let temp = self.path.with_extension("tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec(data)?)?;
        file.sync_all()?;
        std::fs::rename(temp, &self.path)
    }
}
