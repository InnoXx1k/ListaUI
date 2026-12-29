//! Reads what the user has pinned on the Windows taskbar. Changes nothing there.

use crate::apps::{APPS_FOLDER, App, text};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HRESULT, IUnknown, Result, interface};

/// Windows has no documented way to list the pins. This one is used by
/// Explorer itself; only the first method of the interface is declared.
const TASKBAND_PIN: GUID = GUID::from_u128(0x90AA3A4E_1CBA_4233_B8BB_535773D48449);

#[interface("0DD79AE2-D156-45D4-9EEB-3B549769E940")]
unsafe trait IPinnedList3: IUnknown {
    fn enum_objects(&self, items: *mut Option<IEnumFullIDList>) -> HRESULT;
}

/// Pinned programs in the order they have on the taskbar.
pub fn read(installed: &[App]) -> Result<Vec<App>> {
    let mut apps = Vec::new();
    unsafe {
        let pins: IPinnedList3 = CoCreateInstance(&TASKBAND_PIN, None, CLSCTX_ALL)?;
        let mut items = None;
        pins.enum_objects(&mut items).ok()?;
        let Some(items) = items else {
            return Ok(apps);
        };
        let mut next = [std::ptr::null_mut()];
        while items.Next(&mut next, None).is_ok() && !next[0].is_null() {
            let item: Result<IShellItem2> = SHCreateItemFromIDList(next[0]);
            ILFree(Some(next[0]));
            next[0] = std::ptr::null_mut();
            let item = item?;
            // Each pin has at least one of these.
            let id = item.GetString(&PKEY_AppUserModel_ID).and_then(text);
            let target = item.GetString(&PKEY_Link_TargetParsingPath).and_then(text);
            let name = text(item.GetDisplayName(SIGDN_NORMALDISPLAY)?)?;
            let (id, target) = (id.unwrap_or_default(), target.unwrap_or_default());
            apps.extend(program(installed, name, &id, &target));
        }
    }
    Ok(apps)
}

/// The installed program behind a pin, or the file it opens. None for a pin
/// that leads nowhere, for example to an uninstalled program.
fn program(installed: &[App], name: String, id: &str, target: &str) -> Option<App> {
    let path = format!("{APPS_FOLDER}{id}");
    let by_id = installed
        .iter()
        .find(|app| app.path.eq_ignore_ascii_case(&path));
    let by_file = || {
        installed
            .iter()
            .find(|app| !target.is_empty() && app.exe.eq_ignore_ascii_case(target))
    };
    by_id.or_else(by_file).cloned().or_else(|| {
        std::path::Path::new(target).is_file().then(|| App {
            name,
            path: target.to_string(),
            exe: target.to_string(),
            apps: Vec::new(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_lead_to_installed_programs() {
        let app = |name: &str, id: &str, exe: &str| App {
            name: name.into(),
            path: format!("shell:AppsFolder\\{id}"),
            exe: exe.into(),
            apps: Vec::new(),
        };
        let installed = [
            app("Obchod", "Store!App", ""),
            app("Firefox", "308046B0AF4A39CB", "C:\\Firefox\\firefox.exe"),
        ];
        let find = |id: &str, target: &str| program(&installed, "x".into(), id, target);
        assert_eq!(find("store!app", ""), Some(installed[0].clone()));
        let firefox = find("", "c:\\firefox\\Firefox.exe");
        assert_eq!(firefox, Some(installed[1].clone()));
        assert_eq!(find("", ""), None);
        assert_eq!(find("Gone!App", "C:\\gone.exe"), None);
    }
}
