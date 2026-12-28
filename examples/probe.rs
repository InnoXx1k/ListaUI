use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

extern "system" fn log(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let mut class = [0u16; 40];
    let n = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    if msg >= WM_USER || msg == 0x4A {
        println!("{} msg {msg:#x} w {:#x} l {:#x} insend {:?}", String::from_utf16_lossy(&class[..n]), w.0, l.0, unsafe{InSendMessage()});
        if msg == 0x4A { unsafe {
            let d = &*(l.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
            let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
            println!("  copydata {} len {} {:x?}", d.dwData, d.cbData, &b[..b.len().min(80)]);
        }}
        // what kind of thing is lparam
        let mut info = ICONINFO::default();
        if l.0 != 0 { println!("  icon? {:?}", unsafe{GetIconInfo(HICON(l.0 as _), &mut info)}); }
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
fn window(name: PCWSTR) -> HWND { unsafe {
    let i: HINSTANCE = GetModuleHandleW(None).unwrap().into();
    RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(log),hInstance:i,lpszClassName:name,..Default::default()});
    CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW, name, name, WS_POPUP,0,0,0,0,None,None,Some(i),None).unwrap()
}}
fn pump(ms: u64) { let t=std::time::Instant::now(); let mut m=MSG::default(); while t.elapsed().as_millis()<ms as u128 { unsafe{ while PeekMessageW(&mut m,None,0,0,PM_REMOVE).as_bool(){ DispatchMessageW(&m);} } std::thread::sleep(std::time::Duration::from_millis(5)); } }

#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuiet: IUnknown {
    fn get(&self, p: *mut PWSTR) -> HRESULT;
    fn put(&self, p: PCWSTR) -> HRESULT;
}
fn quiet() -> Result<IQuiet> { unsafe { CoCreateInstance(&GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf), None, CLSCTX_ALL) } }
fn quiet_now() -> String { match quiet() { Ok(q)=>unsafe{ let mut p=PWSTR::null(); let r=q.get(&mut p); format!("{r:?} {}", if p.is_null(){"null".into()}else{p.to_string().unwrap()}) }, Err(e)=>format!("{e:?}") } }

fn main() { unsafe {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    if let Some(h) = std::env::args().nth(1) {
        let h = HWND(h.parse::<isize>().unwrap() as *mut c_void);
        let t: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_ALL).unwrap();
        println!("init {:?}", t.HrInit());
        println!("== progress 30/100 {:?}", t.SetProgressValue(h, 30, 100));
        println!("== progress 700M/1000M {:?}", t.SetProgressValue(h, 700_000_000_000, 1_000_000_000_000));
        for s in [TBPF_INDETERMINATE, TBPF_NORMAL, TBPF_ERROR, TBPF_PAUSED, TBPF_NOPROGRESS] { println!("== state {s:?} {:?}", t.SetProgressState(h, s)); std::thread::sleep(std::time::Duration::from_millis(100)); }
        let icon = LoadIconW(None, IDI_WARNING).unwrap();
        println!("== overlay {:?} {:?}", icon, t.SetOverlayIcon(h, icon, w!("5 new")));
        let made = CreateIcon(None, 16, 16, 1, 1, [255u8;32].as_ptr(), [0u8;32].as_ptr()).unwrap();
        println!("== overlay {:?} {:?}", made, t.SetOverlayIcon(h, made, w!("5 new")));
        std::thread::sleep(std::time::Duration::from_millis(300));
        println!("== none {:?}", t.SetOverlayIcon(h, HICON::default(), None));
        return;
    }
    // where does the real one live
    let real = FindWindowW(w!("Shell_TrayWnd"), None);
    println!("real {real:?} prop {:?}", real.as_ref().map(|r| GetPropW(*r, w!("TaskbandHWND"))));
    let me = std::env::current_exe().unwrap();
    let target = window(w!("ProbeTarget"));
    println!("target {target:?}");
    for with_prop in [false, true] {
        let tray = window(w!("Shell_TrayWnd"));
        let band = window(w!("MSTaskSwWClass"));
        if with_prop { SetPropW(tray, w!("TaskbandHWND"), Some(HANDLE(band.0))).unwrap(); }
        println!("--- prop {with_prop} tray {tray:?} band {band:?} found {:?}", FindWindowW(w!("Shell_TrayWnd"), None));
        let mut c = std::process::Command::new(&me).arg((target.0 as isize).to_string()).spawn().unwrap();
        pump(4000); let _ = c.wait();
        let _ = DestroyWindow(tray); let _ = DestroyWindow(band);
    }
    println!("quiet {}", quiet_now());
    for p in [w!("Microsoft.QuietHoursProfile.PriorityOnly"), w!("Microsoft.QuietHoursProfile.AlarmsOnly"), w!("Microsoft.QuietHoursProfile.Unrestricted")] {
        println!("put {:?}", quiet().map(|q| q.put(p)));
        std::thread::sleep(std::time::Duration::from_secs(2));
        println!("now {}", quiet_now());
        if p == w!("Microsoft.QuietHoursProfile.PriorityOnly") {}
    }
    let mut scheme = std::ptr::null_mut();
    println!("scheme {:?}", PowerGetActiveScheme(None, &mut scheme));
    let sub = GUID::from_u128(0xde830923_a562_41af_a086_e3a2c6bad2da);
    let thr = GUID::from_u128(0xe69653ca_cf7f_4f05_aa73_cb833fa90ad4);
    let read = || { let mut v=0u32; let r=PowerReadDCValueIndex(None, Some(scheme), Some(&sub), Some(&thr), &mut v); (r,v) };
    println!("threshold {:?}", read());
    println!("write {:?}", PowerWriteDCValueIndex(None, scheme, Some(&sub), Some(&thr), 100));
    println!("active {:?}", PowerSetActiveScheme(None, Some(scheme)));
    println!("threshold {:?}", read());
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate");
    let mut b=[0u8;200]; let mut n=200u32;
    let r=RegGetValueW(HKEY_CURRENT_USER,key,w!("Data"),RRF_RT_ANY,None,Some(b.as_mut_ptr().cast()),Some(&mut n));
    println!("night {r:?} {:x?}", &b[..n.min(200) as usize]);
}}
