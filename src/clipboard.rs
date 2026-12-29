//! History of what the user copied. It lives in memory; only pinned texts and
//! files are written to disk.

use crate::settings;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
use windows::core::{Result, w};

const FILE: &str = "clipboard.json";
const MOST_ENTRIES: usize = 60;
/// Pictures take megabytes, so fewer of them are kept.
const MOST_PICTURES: usize = 10;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Content {
    Text(String),
    Files(Vec<String>),
    /// Kept as a BMP file.
    Picture {
        bmp: Vec<u8>,
        width: i32,
        height: i32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub content: Arc<Content>,
    pub pinned: bool,
    /// Seconds since 1970.
    pub time: u64,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.pinned, self.time) == (other.id, other.pinned, other.time)
    }
}

pub struct Clipboard {
    /// Pinned entries first, then from the newest.
    pub entries: Vec<Entry>,
    /// Windows raises this number with every change of the clipboard.
    seen: u32,
    next_id: u64,
}

impl Clipboard {
    pub fn load() -> Result<Self> {
        let entries: Vec<Entry> = settings::load(FILE)?;
        let next_id = entries.iter().map(|entry| entry.id + 1).max();
        Ok(Self {
            entries,
            seen: 0,
            next_id: next_id.unwrap_or(0),
        })
    }

    /// Adds what was copied since the last call.
    pub fn poll(&mut self) -> Result<()> {
        let number = unsafe { GetClipboardSequenceNumber() };
        if number == self.seen {
            return Ok(());
        }
        // Another program may be using the clipboard; the next poll tries again.
        let Ok(content) = read() else {
            return Ok(());
        };
        self.seen = number;
        match content {
            Some(content) => self.add(content),
            None => Ok(()),
        }
    }

    fn add(&mut self, content: Content) -> Result<()> {
        // The same thing copied again only moves up.
        let known = self.entries.iter().position(|old| *old.content == content);
        let entry = match known {
            Some(index) => Entry {
                time: now(),
                ..self.entries.remove(index)
            },
            None => {
                self.next_id += 1;
                Entry {
                    id: self.next_id,
                    content: Arc::new(content),
                    pinned: false,
                    time: now(),
                }
            }
        };
        self.entries.push(entry);
        self.sort();
        self.forget_oldest();
        Ok(())
    }

    fn sort(&mut self) {
        self.entries
            .sort_by_key(|entry| (!entry.pinned, u64::MAX - entry.time, u64::MAX - entry.id));
    }

    fn forget_oldest(&mut self) {
        let (mut entries, mut pictures) = (0, 0);
        self.entries.retain(|entry| {
            entries += 1;
            let is_picture = matches!(*entry.content, Content::Picture { .. });
            pictures += is_picture as usize;
            entry.pinned || (entries <= MOST_ENTRIES && !(is_picture && pictures > MOST_PICTURES))
        });
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn toggle_pin(&mut self, id: u64) -> Result<()> {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.pinned = !entry.pinned;
        }
        self.sort();
        self.save()
    }

    pub fn delete(&mut self, id: u64) -> Result<()> {
        self.entries.retain(|entry| entry.id != id);
        self.save()
    }

    fn save(&self) -> Result<()> {
        let lasting =
            |entry: &&Entry| entry.pinned && !matches!(*entry.content, Content::Picture { .. });
        let entries: Vec<&Entry> = self.entries.iter().filter(lasting).collect();
        settings::save(FILE, &entries)
    }
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.expect("the clock is before 1970").as_secs()
}

/// The clipboard closes when this goes away.
struct Open;

impl Open {
    fn new(owner: Option<HWND>) -> Result<Self> {
        unsafe { OpenClipboard(owner)? };
        Ok(Self)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn read() -> Result<Option<Content>> {
    let _open = Open::new(None)?;
    if is_private() {
        return Ok(None);
    }
    if has(CF_HDROP.0) {
        return Ok(Some(Content::Files(read_files()?)));
    }
    if has(CF_UNICODETEXT.0) {
        let text = read_text()?;
        return Ok((!text.trim().is_empty()).then_some(Content::Text(text)));
    }
    if has(CF_DIB.0) {
        return Ok(to_bmp(&read_bytes(CF_DIB.0)?));
    }
    Ok(None)
}

/// Text in the clipboard, for pasting into our own search boxes.
pub fn text() -> Result<String> {
    let _open = Open::new(None)?;
    read_text()
}

fn has(format: u16) -> bool {
    unsafe { IsClipboardFormatAvailable(format as u32) }.is_ok()
}

/// Password managers mark their content so that no history keeps it.
fn is_private() -> bool {
    unsafe {
        let exclude = w!("ExcludeClipboardContentFromMonitorProcessing");
        if IsClipboardFormatAvailable(RegisterClipboardFormatW(exclude)).is_ok() {
            return true;
        }
        let include = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) as u16;
        has(include) && read_bytes(include).is_ok_and(|value| value.starts_with(&[0; 4]))
    }
}

fn read_bytes(format: u16) -> Result<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format as u32)?.0);
        let start = GlobalLock(memory) as *const u8;
        if start.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let bytes = std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Ok(bytes)
    }
}

fn read_text() -> Result<String> {
    let bytes = read_bytes(CF_UNICODETEXT.0)?;
    let letters = bytes.as_chunks::<2>().0.iter();
    let letters = letters.map(|&pair| u16::from_le_bytes(pair));
    let letters: Vec<u16> = letters.take_while(|&letter| letter != 0).collect();
    Ok(String::from_utf16_lossy(&letters))
}

fn read_files() -> Result<Vec<String>> {
    Ok(files(HDROP(
        unsafe { GetClipboardData(CF_HDROP.0 as u32)? }.0,
    )))
}

/// Paths in a list that Windows uses for copying and dragging.
pub fn files(list: HDROP) -> Vec<String> {
    let name = |index| unsafe {
        let mut name = vec![0u16; DragQueryFileW(list, index, None) as usize + 1];
        let length = DragQueryFileW(list, index, Some(&mut name)) as usize;
        String::from_utf16_lossy(&name[..length])
    };
    let count = unsafe { DragQueryFileW(list, u32::MAX, None) };
    (0..count).map(name).collect()
}

const BMP_HEADER: usize = 14;

/// The clipboard has a BMP file without its first header.
fn to_bmp(dib: &[u8]) -> Option<Content> {
    let number = |at: usize| {
        let bytes = dib.get(at..at + 4)?;
        Some(i32::from_le_bytes(bytes.try_into().unwrap()))
    };
    let header = number(0)?;
    let (width, height) = (number(4)?, number(8)?.abs());
    let bits = number(12)? >> 16;
    let compression = number(16)?;
    let colors = match number(32)? {
        0 if bits <= 8 => 1 << bits,
        colors => colors,
    };
    // Colour masks follow only the oldest header.
    let masks = if compression == 3 && header == 40 {
        12
    } else {
        0
    };
    let pixels = BMP_HEADER as i32 + header + masks + colors * 4;

    let mut bmp = Vec::with_capacity(BMP_HEADER + dib.len());
    bmp.extend(b"BM");
    bmp.extend(((BMP_HEADER + dib.len()) as u32).to_le_bytes());
    bmp.extend([0; 4]);
    bmp.extend(pixels.to_le_bytes());
    bmp.extend(dib);
    Some(Content::Picture { bmp, width, height })
}

/// Puts an entry back to the clipboard, which needs a window as its owner.
pub fn write(owner: HWND, content: &Content) -> Result<()> {
    let _open = Open::new(Some(owner))?;
    unsafe { EmptyClipboard()? };
    match content {
        Content::Text(text) => write_bytes(CF_UNICODETEXT.0, &wide(text)),
        Content::Files(files) => {
            let header = DROPFILES {
                pFiles: size_of::<DROPFILES>() as u32,
                fWide: true.into(),
                ..Default::default()
            };
            let start = &raw const header as *const u8;
            let mut bytes =
                unsafe { std::slice::from_raw_parts(start, size_of::<DROPFILES>()) }.to_vec();
            bytes.extend(files.iter().flat_map(|file| wide(file)));
            // An empty name ends the list.
            bytes.extend([0; 2]);
            write_bytes(CF_HDROP.0, &bytes)
        }
        Content::Picture { bmp, .. } => write_bytes(CF_DIB.0, &bmp[BMP_HEADER..]),
    }
}

/// UTF-16 with a closing zero.
fn wide(text: &str) -> Vec<u8> {
    let letters = text.encode_utf16().chain([0]);
    letters.flat_map(u16::to_le_bytes).collect()
}

fn write_bytes(format: u16, bytes: &[u8]) -> Result<()> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let start = GlobalLock(memory) as *mut u8;
        start.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        let _ = GlobalUnlock(memory);
        // From now on the memory belongs to Windows.
        SetClipboardData(format as u32, Some(HANDLE(memory.0)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clipboard() -> Clipboard {
        Clipboard {
            entries: Vec::new(),
            seen: 0,
            next_id: 0,
        }
    }

    #[test]
    fn repeated_text_is_kept_once() {
        let mut clipboard = clipboard();
        for text in ["a", "b", "a"] {
            clipboard.add(Content::Text(text.into())).unwrap();
        }
        assert_eq!(clipboard.entries.len(), 2);
    }

    #[test]
    fn old_entries_are_forgotten() {
        let mut clipboard = clipboard();
        for number in 0..100 {
            clipboard.add(Content::Text(number.to_string())).unwrap();
        }
        assert_eq!(clipboard.entries.len(), MOST_ENTRIES);
        assert_eq!(*clipboard.entries[0].content, Content::Text("99".into()));
    }
}
