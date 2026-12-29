//! Pictures from a folder for the widget.

use std::path::Path;
use std::time::{Duration, Instant};

/// How long one picture stays.
const STAYS: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Photos {
    folder: Option<String>,
    files: Vec<String>,
    index: usize,
    since: Option<Instant>,
}

impl Photos {
    /// The picture to show now.
    pub fn current(&mut self, folder: Option<&String>) -> Option<String> {
        if self.folder.as_ref() != folder {
            self.folder = folder.cloned();
            self.index = 0;
            self.read();
        }
        if self.since.is_some_and(|since| since.elapsed() > STAYS) {
            self.next();
        }
        self.files.get(self.index).cloned()
    }

    pub fn next(&mut self) {
        // The user may have added some.
        self.read();
        self.index = (self.index + 1) % self.files.len().max(1);
    }

    fn read(&mut self) {
        self.since = Some(Instant::now());
        self.files.clear();
        // A folder on a disk that is not connected has no pictures.
        let entries = self.folder.as_ref().map(std::fs::read_dir);
        for entry in entries.into_iter().flatten().flatten().flatten() {
            let path = entry.path();
            if is_picture(&path) {
                self.files.push(path.to_string_lossy().into_owned());
            }
        }
        self.files.sort();
    }
}

fn is_picture(path: &Path) -> bool {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    [
        "jpg", "jpeg", "png", "bmp", "gif", "webp", "heic", "tif", "tiff",
    ]
    .contains(&extension.to_lowercase().as_str())
}
