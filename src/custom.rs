//! Names and pictures that the user gave to programs.

use crate::apps::App;
use crate::{settings, windows_list};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::RwLock;
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::core::Result;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Custom {
    /// As Windows knows it.
    pub app: App,
    pub name: Option<String>,
    /// File with the picture.
    pub picture: Option<String>,
}

/// Icons and lists of programs are read at many places.
static ALL: RwLock<Vec<Custom>> = RwLock::new(Vec::new());

pub fn choose(all: &[Custom]) {
    *ALL.write().unwrap() = all.to_vec();
}

fn find<T>(path: &str, what: impl Fn(&Custom) -> Option<T>) -> Option<T> {
    let all = ALL.read().unwrap();
    let custom = all.iter().find(|custom| custom.app.path == path)?;
    what(custom)
}

pub fn name(path: &str) -> Option<String> {
    find(path, |custom| custom.name.clone())
}

/// The original icon returns when the picture cannot be read.
pub fn icon(path: &str) -> Option<HBITMAP> {
    let picture = find(path, |custom| custom.picture.clone())?;
    windows_list::picture(&picture).ok()
}

/// Copies the picture to our folder, the user may delete the original.
pub fn keep(picture: &str) -> Result<String> {
    let content = std::fs::read(picture)?;
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    let ending = Path::new(picture).extension().unwrap_or_default();
    let name = format!("{:x}.{}", hasher.finish(), ending.to_string_lossy());
    let copy = settings::file(&name)?;
    std::fs::write(&copy, content)?;
    Ok(copy.to_string_lossy().into_owned())
}
