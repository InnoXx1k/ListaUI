//! Old and large files in the folder Downloads. Only the user deletes them.

use crate::apps::text;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::Result;

/// Older than a month or larger than 100 MB.
const OLD: u32 = 30;
const LARGE: u64 = 100_000_000;

#[derive(Clone, PartialEq, Debug)]
pub struct Download {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    /// Days since the last change.
    pub age: u32,
}

/// None until the folder is read.
pub type Found = Option<Arc<Vec<Download>>>;

#[derive(Default)]
pub struct Downloads(Arc<Mutex<Found>>);

impl Downloads {
    pub fn get(&self) -> Found {
        self.0.lock().unwrap().clone()
    }

    /// Folders with many files take a while.
    pub fn refresh(&self) {
        let found = self.0.clone();
        // An empty list is the same as a folder that is not there.
        std::thread::spawn(move || {
            *found.lock().unwrap() = Some(Arc::new(read().unwrap_or_default()));
        });
    }
}

fn read() -> Result<Vec<Download>> {
    let folder = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)? };
    let now = SystemTime::now();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(text(folder)?)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let details = entry.metadata()?;
        // Zero for a file from the future.
        let age = now.duration_since(details.modified()?).unwrap_or_default();
        let age = (age.as_secs() / 86400) as u32;
        let bytes = if details.is_dir() {
            size(&path)
        } else {
            details.len()
        };
        if name != "desktop.ini" && (age >= OLD || bytes >= LARGE) {
            let path = path.to_string_lossy().into_owned();
            found.push(Download {
                path,
                name,
                bytes,
                age,
            });
        }
    }
    found.sort_by_key(|download| std::cmp::Reverse(download.bytes));
    Ok(found)
}

/// Of everything in the folder that can be read.
fn size(folder: &Path) -> u64 {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let sizes = entries.map(|entry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => size(&entry.path()),
        Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |details| details.len()),
        _ => 0,
    });
    sizes.sum()
}
