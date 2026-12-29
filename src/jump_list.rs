//! What programs offer after a right click on the taskbar: tasks such as a new
//! window, and recently opened files.

use crate::apps::text;
use crate::lang::t;
use std::path::PathBuf;
use windows::Win32::Foundation::{E_FAIL, PROPERTYKEY};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_IsDestListSeparator, PKEY_Title};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToBoolean, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IStream};
use windows::Win32::System::Ole::OleLoadFromStream;
use windows::Win32::UI::Shell::Common::{IObjectArray, ITEMIDLIST};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{Error, HSTRING, IUnknown, Interface, PCWSTR, Result};

/// A menu longer than this would not fit on small screens.
const MOST_ENTRIES: usize = 12;

#[derive(Clone, PartialEq, Debug)]
pub struct Section {
    pub name: String,
    pub entries: Vec<Entry>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub name: String,
    /// File with the icon and its number there.
    pub icon: (String, i32),
    /// What to open, in the form that the shell uses.
    target: Vec<u8>,
    arguments: String,
    folder: String,
}

impl Entry {
    pub fn open(&self) -> Result<()> {
        let arguments = HSTRING::from(&self.arguments);
        let folder = HSTRING::from(&self.folder);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST,
            lpIDList: self.target.as_ptr() as *mut _,
            lpParameters: PCWSTR(arguments.as_ptr()),
            lpDirectory: PCWSTR(folder.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }
    }
}

/// The list of the program with this AppUserModelID.
pub fn read(id: &str) -> Result<Vec<Section>> {
    let folder = std::env::var_os("APPDATA").ok_or_else(|| failure(t("Chybí proměnná APPDATA")))?;
    let file = PathBuf::from(folder)
        .join("Microsoft\\Windows\\Recent\\CustomDestinations")
        .join(format!("{:x}.customDestinations-ms", hash(id)));
    let mut sections = if file.exists() {
        parse(&std::fs::read(file)?, id)?
    } else {
        // Without a list of its own, Windows shows the recent files.
        vec![documents(id, ADLT_RECENT)?]
    };
    let mut left = MOST_ENTRIES;
    // Tasks are at the end and matter more than files.
    for section in sections.iter_mut().rev() {
        section.entries.truncate(left);
        left -= section.entries.len();
    }
    sections.retain(|section| !section.entries.is_empty());
    Ok(sections)
}

fn failure(text: &str) -> Error {
    Error::new(E_FAIL, text)
}

/// Windows names the files after this CRC-64 of the identifier.
fn hash(id: &str) -> u64 {
    const POLYNOMIAL: u64 = 0x92C6_4265_D321_39A4;
    let bytes = id.to_uppercase();
    let bytes = bytes.encode_utf16().flat_map(u16::to_le_bytes);
    bytes.fold(u64::MAX, |crc, byte| {
        (0..8).fold(crc ^ byte as u64, |crc, _| {
            (crc >> 1) ^ if crc & 1 == 1 { POLYNOMIAL } else { 0 }
        })
    })
}

/// The format is not documented by Microsoft, see "Jump lists format" in the
/// dtformats project.
fn parse(file: &[u8], id: &str) -> Result<Vec<Section>> {
    const VERSION: u32 = 2;
    const END_OF_SECTION: u32 = 0xBABF_FBAB;
    let stream =
        unsafe { SHCreateMemStream(Some(file)) }.ok_or_else(|| failure(t("Nedostatek paměti")))?;
    if number(&stream)? != VERSION {
        return Err(failure(t("Neznámý formát seznamu")));
    }
    let count = number(&stream)?;
    number(&stream)?;
    let mut sections = Vec::new();
    for _ in 0..count {
        let section = match number(&stream)? {
            0 => {
                let length = u16::from_le_bytes(bytes(&stream)?);
                let letters: Result<Vec<u16>> = (0..length)
                    .map(|_| Ok(u16::from_le_bytes(bytes(&stream)?)))
                    .collect();
                Section {
                    name: readable(&String::from_utf16_lossy(&letters?)),
                    entries: entries(&stream)?,
                }
            }
            1 => match number(&stream)? {
                1 => documents(id, ADLT_FREQUENT)?,
                _ => documents(id, ADLT_RECENT)?,
            },
            2 => Section {
                name: t("Úkoly").into(),
                entries: entries(&stream)?,
            },
            _ => return Err(failure(t("Neznámý druh seznamu"))),
        };
        if number(&stream)? != END_OF_SECTION {
            return Err(failure(t("Poškozený seznam")));
        }
        sections.push(section);
    }
    Ok(sections)
}

fn bytes<const COUNT: usize>(stream: &IStream) -> Result<[u8; COUNT]> {
    let mut buffer = [0; COUNT];
    let mut read = 0;
    unsafe {
        stream
            .Read(buffer.as_mut_ptr() as *mut _, COUNT as u32, Some(&mut read))
            .ok()?;
    }
    if read as usize == COUNT {
        Ok(buffer)
    } else {
        Err(failure(t("Seznam není celý")))
    }
}

fn number(stream: &IStream) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(stream)?))
}

/// Saved objects follow each other; each one knows where it ends.
fn entries(stream: &IStream) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for _ in 0..number(stream)? {
        let mut object = std::ptr::null_mut();
        let object = unsafe {
            OleLoadFromStream(stream, &IUnknown::IID, &mut object)?;
            IUnknown::from_raw(object)
        };
        entries.extend(entry(&object)?);
    }
    Ok(entries)
}

/// Files that Windows remembers for the program.
fn documents(id: &str, kind: APPDOCLISTTYPE) -> Result<Section> {
    let mut entries = Vec::new();
    unsafe {
        let lists: IApplicationDocumentLists =
            CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        let list: IObjectArray = lists.GetList(kind, MOST_ENTRIES as u32)?;
        for index in 0..list.GetCount()? {
            entries.extend(entry(&list.GetAt(index)?)?);
        }
    }
    let name = match kind {
        ADLT_FREQUENT => t("Časté"),
        _ => t("Nedávné"),
    };
    Ok(Section {
        name: name.into(),
        entries,
    })
}

/// None for a line between tasks and for a link that leads nowhere.
fn entry(object: &IUnknown) -> Result<Option<Entry>> {
    match object.cast::<IShellLinkW>() {
        Ok(link) => from_link(&link),
        Err(_) => from_item(&object.cast()?).map(Some),
    }
}

fn from_item(item: &IShellItem) -> Result<Entry> {
    unsafe {
        let target = SHGetIDListFromObject(item)?;
        Ok(Entry {
            name: text(item.GetDisplayName(SIGDN_NORMALDISPLAY)?)?,
            icon: (text(item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?)?, 0),
            target: take_list(target),
            arguments: String::new(),
            folder: String::new(),
        })
    }
}

fn from_link(link: &IShellLinkW) -> Result<Option<Entry>> {
    let properties: IPropertyStore = link.cast()?;
    unsafe {
        let line = properties.GetValue(&PKEY_AppUserModel_IsDestListSeparator)?;
        if PropVariantToBoolean(&line).is_ok_and(|line| line.as_bool()) {
            return Ok(None);
        }
        let Ok(target) = link.GetIDList() else {
            return Ok(None);
        };
        if target.is_null() {
            return Ok(None);
        }
        let target = take_list(target);

        let mut buffer = [0; 1024];
        let mut index = 0;
        let path = link
            .GetPath(&mut buffer, std::ptr::null_mut(), 0)
            .map(|()| until_zero(&buffer))
            .unwrap_or_default();
        link.GetIconLocation(&mut buffer, &mut index)?;
        let icon = until_zero(&buffer);
        link.GetArguments(&mut buffer)?;
        let arguments = until_zero(&buffer);
        link.GetWorkingDirectory(&mut buffer)?;
        let folder = until_zero(&buffer);
        let name = match property(&properties, &PKEY_Title)? {
            title if title.is_empty() => PathBuf::from(&path)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            title => readable(&title),
        };
        Ok(Some(Entry {
            name,
            icon: if icon.is_empty() {
                (path, 0)
            } else {
                (icon, index)
            },
            target,
            arguments,
            folder,
        }))
    }
}

/// Empty when the link does not have the property.
fn property(properties: &IPropertyStore, key: &PROPERTYKEY) -> Result<String> {
    unsafe {
        let value = properties.GetValue(key)?;
        PropVariantToStringAlloc(&value).and_then(text)
    }
}

/// Copies the list, which is then no longer needed.
unsafe fn take_list(list: *mut ITEMIDLIST) -> Vec<u8> {
    unsafe {
        let size = ILGetSize(Some(list)) as usize;
        let copy = std::slice::from_raw_parts(list as *const u8, size).to_vec();
        CoTaskMemFree(Some(list as *const _));
        copy
    }
}

fn until_zero(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|letter| *letter == 0);
    String::from_utf16_lossy(&buffer[..length.unwrap_or(buffer.len())])
}

/// Names like "@file.dll,-12" stand for a text inside the file.
fn readable(name: &str) -> String {
    if !name.starts_with('@') {
        return name.to_string();
    }
    let mut buffer = [0; 512];
    match unsafe { SHLoadIndirectString(&HSTRING::from(name), &mut buffer, None) } {
        Ok(()) => until_zero(&buffer),
        Err(_) => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, IPersistStream, STREAM_SEEK_SET,
    };

    #[test]
    fn file_names_match_windows() {
        assert_eq!(hash("Microsoft.Windows.Explorer"), 0xf01b4d95cf55d32a);
        assert_eq!(hash("308046B0AF4A39CB"), 0x6824f4a902c78fbd);
    }

    /// A shortcut the way Windows stores it: class, then its own data.
    fn saved_link(path: &str, arguments: &str) -> Vec<u8> {
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(path)).unwrap();
            link.SetArguments(&HSTRING::from(arguments)).unwrap();
            let stream = SHCreateMemStream(None).unwrap();
            let saved: IPersistStream = link.cast().unwrap();
            saved.Save(&stream, true).unwrap();
            let mut end = 0;
            stream
                .Seek(
                    0,
                    windows::Win32::System::Com::STREAM_SEEK_END,
                    Some(&mut end),
                )
                .unwrap();
            stream.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut data = vec![0u8; end as usize];
            stream
                .Read(data.as_mut_ptr() as *mut _, end as u32, None)
                .unwrap();
            let class = ShellLink;
            let mut all = class.data1.to_le_bytes().to_vec();
            all.extend(class.data2.to_le_bytes());
            all.extend(class.data3.to_le_bytes());
            all.extend(class.data4);
            all.extend(data);
            all
        }
    }

    #[test]
    fn reads_tasks_one_after_another() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        let mut file = Vec::new();
        for value in [2u32, 2, 0] {
            file.extend(value.to_le_bytes());
        }
        // A section with its own name, then the tasks.
        file.extend(0u32.to_le_bytes());
        file.extend(4u16.to_le_bytes());
        file.extend("Weby".encode_utf16().flat_map(u16::to_le_bytes));
        file.extend(1u32.to_le_bytes());
        file.extend(saved_link("C:\\windows\\notepad.exe", "a.txt"));
        file.extend(0xBABF_FBABu32.to_le_bytes());
        file.extend(2u32.to_le_bytes());
        file.extend(2u32.to_le_bytes());
        file.extend(saved_link("C:\\windows\\notepad.exe", "-new-tab"));
        file.extend(saved_link("C:\\windows\\regedit.exe", "-private"));
        file.extend(0xBABF_FBABu32.to_le_bytes());

        let sections = parse(&file, "x").unwrap();
        let names: Vec<&str> = sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Weby", "Úkoly"]);
        assert_eq!(sections[0].entries[0].arguments, "a.txt");
        assert_eq!(sections[1].entries[0].arguments, "-new-tab");
        assert_eq!(sections[1].entries[1].name, "regedit");
        assert!(!sections[1].entries[1].target.is_empty());
    }
}
