//! Shapes that programs bring along, such as the magnifier of browsers.
//! Windows tells from which file a shape comes, and the picture in the file
//! tells what it is. The same ones are used by many programs.

use super::shapes::Shape;
use std::collections::HashMap;
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

/// Numbers counted from the pictures by `mark`.
const KNOWN: [(u64, Shape); 44] = [
    // Chrome, Edge, Firefox and programs built on them, such as Discord.
    (0xA3036DDCE7142B12, Shape::ZoomIn),
    (0x9B53865C866CEA52, Shape::ZoomOut),
    (0x17EAEEEF465D0038, Shape::Grab),
    (0xD7CC045AA182DF11, Shape::Grab),
    (0xC164D1709D5DA42E, Shape::Grabbing),
    (0xB24C4E5FDFBFAC95, Shape::Grabbing),
    (0x172D682A9A4141F8, Shape::Cell),
    (0xB2C9D6F9E7C99F77, Shape::Copy),
    (0xE52CF4FDD5FE1A33, Shape::Link),
    (0x4554855CDA8585B0, Shape::SideText),
    (0x89A9455CB6E1418D, Shape::Columns),
    (0x8C4D3FDD9263A8DF, Shape::Rows),
    // Rolling with the middle button there.
    (0xCD31ED1A791063A8, Shape::RollSideways),
    (0xCDC0C9ECEE2F64E9, Shape::Roll),
    (0x68608EDE994E8B49, Shape::RollSideways),
    (0x24E32909EE8DDBF5, Shape::RollUpright),
    (0x631B36DFF530A0E8, Shape::RollUpright),
    (0xDC984A09CA40594A, Shape::Roll),
    (0xFCEB9CD6CB2BF64D, Shape::Roll),
    (0x37BF0CC2A20AD820, Shape::RollUpright),
    (0x3198D86F7A165AA6, Shape::Roll),
    (0x7CB36D4FAA3350FD, Shape::Roll),
    (0xDEED5E668DB1667C, Shape::RollSideways),
    // Dragging of files.
    (0x813A35C259CA342D, Shape::No),
    (0xECE56EB0175FE2EF, Shape::Arrow),
    (0xF1EDC8CA90DCC3F9, Shape::Copy),
    (0x5CCB0E4559E1D2D8, Shape::Link),
    (0xFD190CFBD399BE8F, Shape::Arrow),
    (0xE55A713B48AF6584, Shape::Copy),
    (0xC5B6A87435FB3A53, Shape::Link),
    // Lists and older programs of Windows.
    (0x067DE0F3A8A48A98, Shape::Grabbing),
    (0xBAAF42C909DBF48, Shape::Columns),
    (0x1FFED82F21832575, Shape::Columns),
    (0xA43E477D5F368951, Shape::Hand),
    (0x21855431CEF75DEC, Shape::RollUpright),
    (0xD2126874460D51EF, Shape::RollSideways),
    (0xC93B6504546A3093, Shape::Roll),
    (0xF61A74AA3FCA5995, Shape::RollUpright),
    (0x75CCE6079897A236, Shape::RollUpright),
    (0x252A4130226587EB, Shape::RollSideways),
    (0x475B1081FF8FE5E8, Shape::RollSideways),
    (0xF4820376328B81E2, Shape::Roll),
    (0x06AF8B944F3DA17F, Shape::Roll),
    (0x2FCB7EE15EF217DA, Shape::Rows),
];

/// What was already looked up, by the file and the number in it.
#[derive(Default)]
pub struct Known(HashMap<(String, u16), Option<Shape>>);

impl Known {
    /// None for what only the program itself can draw.
    pub fn shape(&mut self, cursor: HCURSOR) -> Option<Shape> {
        let (file, number) = origin(cursor)?;
        let found = self.0.entry((file, number));
        *found.or_insert_with_key(|(file, number)| {
            let mark = in_file(file, *number)?;
            let mut known = KNOWN.iter();
            known.find(|(one, _)| *one == mark).map(|(_, shape)| *shape)
        })
    }
}

/// The file of the shape and its number there.
fn origin(cursor: HCURSOR) -> Option<(String, u16)> {
    let mut info = ICONINFOEXW {
        cbSize: size_of::<ICONINFOEXW>() as u32,
        ..Default::default()
    };
    unsafe {
        // Fails for a shape that has just been thrown away.
        if !GetIconInfoExW(cursor.into(), &mut info).as_bool() {
            return None;
        }
        // Shapes in two colours have no second picture.
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DeleteObject(info.hbmColor.into());
    }
    let end = info.szModName.iter().position(|one| *one == 0)?;
    let file = String::from_utf16_lossy(&info.szModName[..end]);
    // Those drawn by a page or a game come from no file.
    (info.wResID != 0 && !file.is_empty()).then_some((file, info.wResID))
}

fn in_file(file: &str, number: u16) -> Option<u64> {
    unsafe {
        let library = LoadLibraryExW(&HSTRING::from(file), None, LOAD_LIBRARY_AS_DATAFILE).ok()?;
        let mark = mark(library, number);
        let _ = FreeLibrary(library);
        mark
    }
}

/// A number that differs for every picture (FNV-1a).
fn mark(library: HMODULE, number: u16) -> Option<u64> {
    const GROUP: u16 = 12;
    const PICTURE: u16 = 1;
    /// Before the list of sizes, and for one of them.
    const HEAD: usize = 6;
    const ENTRY: usize = 14;
    let sizes = part(library, number, GROUP)?.get(HEAD..)?;
    let sizes = sizes.as_chunks::<ENTRY>().0;
    sizes.iter().try_fold(0xCBF29CE484222325, |mark, entry| {
        let picture = part(library, u16::from_le_bytes([entry[12], entry[13]]), PICTURE)?;
        let add = |mark: u64, byte: &u8| (mark ^ *byte as u64).wrapping_mul(0x100000001B3);
        Some(picture.iter().fold(mark, add))
    })
}

fn part(library: HMODULE, number: u16, kind: u16) -> Option<&'static [u8]> {
    let id = |number: u16| PCWSTR(number as usize as *const u16);
    unsafe {
        let found = FindResourceW(Some(library), id(number), id(kind));
        let length = SizeofResource(Some(library), found);
        let data = LockResource(LoadResource(Some(library), found).ok()?);
        (!data.is_null()).then(|| std::slice::from_raw_parts(data.cast(), length as usize))
    }
}
