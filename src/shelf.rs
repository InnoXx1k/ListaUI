//! Files that the user put aside on the bar, kept in `shelf.json`. Only their
//! paths are remembered, the files stay where they are.

use crate::settings;
use serde::{Deserialize, Serialize};
use windows::core::Result;

const FILE: &str = "shelf.json";

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Shelf {
    pub files: Vec<String>,
    /// The user is dragging a file over the bar.
    #[serde(skip)]
    pub offered: bool,
}

impl Shelf {
    pub fn load() -> Result<Self> {
        settings::load(FILE)
    }

    pub fn save(&self) -> Result<()> {
        settings::save(FILE, self)
    }

    /// An empty shelf takes no space on the bar.
    pub fn is_shown(&self) -> bool {
        self.offered || !self.files.is_empty()
    }

    pub fn add(&mut self, files: Vec<String>) {
        for file in files {
            if !self.files.contains(&file) {
                self.files.push(file);
            }
        }
    }
}

/// Name of a file without its folders.
pub fn name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}
