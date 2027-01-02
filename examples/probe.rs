use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
fn dup() -> Result<IDXGIOutputDuplication> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut last = Error::empty();
        for a in 0.. {
            let Ok(ad) = f.EnumAdapters1(a) else { break };
            for o in 0.. {
                let Ok(out) = ad.EnumOutputs(o) else { break };
                let mut d = None;
                D3D11CreateDevice(
                    &ad,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    Default::default(),
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d),
                    None,
                    None,
                )?;
                match out.cast::<IDXGIOutput1>()?.DuplicateOutput(&d.unwrap()) {
                    Ok(x) => return Ok(x),
                    Err(e) => last = e,
                }
            }
        }
        Err(last)
    }
}
fn main() {
    unsafe {
        let n: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
        let d = dup();
        if let Err(e) = &d {
            println!("dup {e:?}");
        }
        let known = [
            (IDC_ARROW, "arrow"),
            (IDC_IBEAM, "text"),
            (IDC_HAND, "hand"),
            (IDC_APPSTARTING, "busy"),
            (IDC_WAIT, "wait"),
        ]
        .map(|(c, n)| (LoadCursorW(None, c).unwrap(), n));
        let mut seen = None;
        for _ in 0..n {
            if let Ok(d) = &d {
                for _ in 0..10 {
                    let mut i = Default::default();
                    let mut r = None;
                    match d.AcquireNextFrame(15, &mut i, &mut r) {
                        Ok(()) => {
                            if i.LastMouseUpdateTime != 0 {
                                seen = Some(i.PointerPosition.Visible.as_bool());
                            }
                            let _ = d.ReleaseFrame();
                        }
                        Err(_) => break,
                    }
                }
            }
            let mut c = CURSORINFO {
                cbSize: size_of::<CURSORINFO>() as u32,
                ..Default::default()
            };
            let r = GetCursorInfo(&mut c);
            let name = known.iter().find(|k| k.0 == c.hCursor).map_or("?", |k| k.1);
            let p = FindWindowW(w!("ListaPointer"), None).unwrap_or_default();
            let mut q = RECT::default();
            let _ = GetWindowRect(p, &mut q);
            println!(
                "windows pointer seen {seen:?}, flags {} {name} {:?} ok {}, mouse {},{} ours visible {} middle {},{} side {}",
                c.flags.0,
                c.hCursor.0,
                r.is_ok(),
                c.ptScreenPos.x,
                c.ptScreenPos.y,
                IsWindowVisible(p).as_bool(),
                (q.left + q.right) / 2,
                (q.top + q.bottom) / 2,
                q.right - q.left
            );
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
}
