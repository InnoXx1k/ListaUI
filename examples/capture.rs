//! How long it takes to read a part of the screen.
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::Foundation::FILETIME;
fn cpu() -> f64 { let mut t = [FILETIME::default(); 4]; let [a, b, c, d] = &mut t; unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d).unwrap() }; let n = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4; n(&t[2]) + n(&t[3]) }
fn main() { unsafe {
    for side in [0, 120, 240, 480] {
        let screen = GetDC(None); let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: side.max(1), biHeight: -side.max(1), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = std::ptr::null_mut(); let b = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut p, None, 0).unwrap(); SelectObject(dc, b.into());
        let mut all = vec![]; let (start, used) = (Instant::now(), cpu());
        while start.elapsed() < Duration::from_secs(4) { let _ = DwmFlush(); let t = Instant::now(); if side > 0 { BitBlt(dc, 0, 0, side, side, Some(screen), 300, 200, SRCCOPY).unwrap(); let _ = GdiFlush(); } all.push(t.elapsed().as_secs_f64() * 1e3); }
        let wall = start.elapsed().as_secs_f64() * 1e3; let used = cpu() - used; all.sort_by(f64::total_cmp); let n = all.len();
        println!("capture {side}: {n} frames in 4 s, half {:.2} ms, 99 % {:.2} ms, most {:.2} ms, one core {:.1} %", all[n / 2], all[n * 99 / 100], all[n - 1], used / wall * 100.0);
    } } }
