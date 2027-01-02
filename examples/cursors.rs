//! Goes over a page with all cursors of CSS and tells where each comes from.
use std::collections::BTreeMap;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const NAMES: [&str; 36] = ["default","pointer","text","wait","progress","crosshair","ew-resize","ns-resize","nwse-resize","nesw-resize","move","not-allowed","help","zoom-in","zoom-out","grab","grabbing","cell","copy","alias","context-menu","no-drop","vertical-text","col-resize","row-resize","all-scroll","n-resize","e-resize","ne-resize","nw-resize","s-resize","w-resize","se-resize","sw-resize","none","auto"];

fn raw<'a>(m: HMODULE, name: PCWSTR, kind: PCWSTR) -> Option<&'a [u8]> { unsafe {
    let r = FindResourceW(Some(m), name, kind); if r.is_invalid() { return None; }
    let g = LoadResource(Some(m), r).ok()?; let n = SizeofResource(Some(m), r);
    Some(std::slice::from_raw_parts(LockResource(g) as *const u8, n as usize)) } }
fn id(n: u16) -> PCWSTR { PCWSTR(n as usize as *const u16) }
fn hash(m: HMODULE, name: PCWSTR) -> Option<(u64, Vec<(u16,u16,u32)>)> {
    let group = raw(m, name, id(12))?; let mut h = 0xcbf29ce484222325u64; let mut sizes = vec![];
    for e in group[6..].chunks_exact(14) {
        let n = u16::from_le_bytes([e[12], e[13]]); let data = raw(m, id(n), id(1))?;
        sizes.push((u16::from_le_bytes([e[0], e[1]]), u16::from_le_bytes([e[2], e[3]]), data.len() as u32));
        for b in data { h = (h ^ *b as u64).wrapping_mul(0x100000001b3); } }
    Some((h, sizes)) }
unsafe extern "system" fn each(_: HMODULE, _: PCWSTR, name: PCWSTR, p: isize) -> BOOL { unsafe {
    let v = &mut *(p as *mut Vec<String>); v.push(if (name.0 as usize) < 65536 { format!("#{}", name.0 as usize) } else { name.to_string().unwrap() }); true.into() } }
fn picture(c: HCURSOR, name: &str) { unsafe {
    let dc = CreateCompatibleDC(None); let s = 64;
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: s, biHeight: -s, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut p = std::ptr::null_mut(); let b = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut p, None, 0).unwrap(); SelectObject(dc, b.into());
    let px = std::slice::from_raw_parts_mut(p as *mut u8, (s * s * 4) as usize); px.fill(160);
    let _ = DrawIconEx(dc, 4, 4, HICON(c.0), 0, 0, 0, None, DI_NORMAL);
    let mut out = format!("P6 {s} {s} 255\n").into_bytes(); for q in px.chunks(4) { out.extend([q[2], q[1], q[0]]); }
    std::fs::write(format!("obrazky/{name}.ppm"), out).unwrap(); } }
fn main() { unsafe {
    let what = std::env::args().nth(1).unwrap();
    if what.contains(".dll") {
        let m = LoadLibraryExW(&HSTRING::from(&what), None, LOAD_LIBRARY_AS_DATAFILE).unwrap(); let mut v: Vec<String> = vec![];
        let _ = EnumResourceNamesW(Some(m), id(12), Some(each), &mut v as *mut _ as isize);
        for n in v { let h = HSTRING::from(&n); if let Ok(c) = LoadCursorW(Some(HINSTANCE(m.0)), PCWSTR(h.as_ptr())) { let f = what.rsplit('\\').next().unwrap(); let _ = std::fs::create_dir_all("obrazky"); picture(c, &format!("{f}{}", n.replace('#', "_"))); } println!("{what} {n} {:x?}", hash(m, PCWSTR(h.as_ptr()))); } return; }
    let mut mods: BTreeMap<String, HMODULE> = BTreeMap::new();
    for (i, name) in NAMES.iter().enumerate() {
        let (x, y) = ((i % 6 * 170 + 85) as i32, (i / 6 * 120 + 60) as i32);
        for k in 0..4 { let _ = SetCursorPos(x + k * 3, y); mouse(); std::thread::sleep(Duration::from_millis(60)); }
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() }; GetCursorInfo(&mut c).unwrap();
        let mut f = ICONINFOEXW { cbSize: size_of::<ICONINFOEXW>() as u32, ..Default::default() };
        let ok = GetIconInfoExW(HICON(c.hCursor.0), &mut f).as_bool();
        let file = String::from_utf16_lossy(&f.szModName).trim_end_matches('\0').split('\0').next().unwrap().to_string();
        let res = String::from_utf16_lossy(&f.szResName).split('\0').next().unwrap().to_string();
        let mut h = None;
        if !file.is_empty() && file.contains(':') { let m = *mods.entry(file.clone()).or_insert_with(|| LoadLibraryExW(&HSTRING::from(&file), None, LOAD_LIBRARY_AS_DATAFILE).unwrap_or_default());
            let hs = HSTRING::from(&res); h = hash(m, if f.wResID != 0 { id(f.wResID) } else { PCWSTR(hs.as_ptr()) }); }
        println!("{what} {name}: flags {} handle {:?} ok {ok} id {} name '{res}' hot {},{} file '{file}' hash {:x?}", c.flags.0, c.hCursor.0, f.wResID, f.xHotspot, f.yHotspot, h);
        picture(c.hCursor, &format!("{what}-{i:02}-{name}"));
    } } }
fn mouse() { use windows::Win32::UI::Input::KeyboardAndMouse::*; unsafe { mouse_event(MOUSEEVENTF_MOVE, 1, 0, 0, 0); mouse_event(MOUSEEVENTF_MOVE, -1, 0, 0, 0); } }
