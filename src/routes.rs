//! Which output each program plays through. Windows remembers it and shows the
//! same choice in its volume mixer.
//!
//! The interface is not documented. It has had this form since Windows 11.

use std::ffi::c_void;
use windows::Win32::Media::Audio::{EDataFlow, ERole, eConsole, eMultimedia, eRender};
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::core::{HRESULT, HSTRING, IUnknown, Result, h, interface};

/// Only the methods up to those we need are declared. The first three
/// belong to every interface of this kind.
#[interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IAudioPolicyConfigFactory: IUnknown {
    fn unused1(&self) -> HRESULT;
    fn unused2(&self) -> HRESULT;
    fn unused3(&self) -> HRESULT;
    fn unused4(&self) -> HRESULT;
    fn unused5(&self) -> HRESULT;
    fn unused6(&self) -> HRESULT;
    fn unused7(&self) -> HRESULT;
    fn unused8(&self) -> HRESULT;
    fn unused9(&self) -> HRESULT;
    fn unused10(&self) -> HRESULT;
    fn unused11(&self) -> HRESULT;
    fn unused12(&self) -> HRESULT;
    fn unused13(&self) -> HRESULT;
    fn unused14(&self) -> HRESULT;
    fn unused15(&self) -> HRESULT;
    fn unused16(&self) -> HRESULT;
    fn unused17(&self) -> HRESULT;
    fn unused18(&self) -> HRESULT;
    fn unused19(&self) -> HRESULT;
    fn unused20(&self) -> HRESULT;
    fn unused21(&self) -> HRESULT;
    fn unused22(&self) -> HRESULT;
    fn set_output(&self, process: u32, flow: EDataFlow, role: ERole, id: *mut c_void) -> HRESULT;
    fn output(&self, process: u32, flow: EDataFlow, role: ERole, id: *mut *mut c_void) -> HRESULT;
}

/// Around the name of the device that the rest of Windows uses.
const BEFORE: &str = r"\\?\SWD#MMDEVAPI#";
const AFTER: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";

fn factory() -> Result<IAudioPolicyConfigFactory> {
    unsafe { RoGetActivationFactory(h!("Windows.Media.Internal.AudioPolicyConfig")) }
}

/// None follows the output of Windows again.
pub fn set(process: u32, output: Option<&str>) -> Result<()> {
    // An empty text is the same as null.
    let id = output.map_or_else(HSTRING::new, |id| {
        HSTRING::from(format!("{BEFORE}{id}{AFTER}"))
    });
    let factory = factory()?;
    for role in [eConsole, eMultimedia] {
        unsafe {
            let id = std::mem::transmute_copy(&id);
            factory.set_output(process, eRender, role, id).ok()?;
        }
    }
    Ok(())
}

pub fn of(process: u32) -> Result<Option<String>> {
    let mut id = HSTRING::new();
    unsafe {
        let place = (&raw mut id).cast();
        factory()?
            .output(process, eRender, eMultimedia, place)
            .ok()?;
    }
    let id = id.to_string_lossy();
    let id = id
        .strip_prefix(BEFORE)
        .and_then(|id| id.strip_suffix(AFTER));
    Ok(id.map(String::from))
}
