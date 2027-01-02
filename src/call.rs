//! Whether the user is muted in a program that uses the microphone, such as
//! Discord. Programs do not tell it, so their button for it is looked up the
//! way screen readers do it. Nothing else in their windows is read.

use crate::sound;
use crate::windows_list::process_path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, Result};

const OFTEN: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct Shared {
    wanted: AtomicBool,
    muted: AtomicBool,
}

pub struct Call(Arc<Shared>);

impl Call {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let for_thread = shared.clone();
        std::thread::spawn(move || watch(&for_thread).expect("cannot watch calls"));
        Self(shared)
    }

    pub fn want(&self, wanted: bool) {
        self.0.wanted.store(wanted, Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.0.muted.load(Relaxed)
    }
}

fn watch(shared: &Shared) -> Result<()> {
    let automation: IUIAutomation = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?
    };
    // Some programs stop listening while they are muted.
    let mut muted_in: Option<String> = None;
    loop {
        std::thread::sleep(OFTEN);
        if !shared.wanted.load(Relaxed) {
            shared.muted.store(false, Relaxed);
            continue;
        }
        // Fails when a microphone is unplugged at that moment.
        let listening = sound::recording().unwrap_or_default();
        let listening = listening
            .into_iter()
            .filter_map(|one| process_path(one).ok());
        let mut programs: Vec<String> = listening.chain(muted_in.take()).chain(std::env::var("ZK_CALL").ok()).collect();
        programs.sort();
        programs.dedup();
        if !programs.is_empty() {
            let windows = windows();
            muted_in = programs.into_iter().find(|program| {
                let mut theirs = windows.iter().filter(|(_, path)| path == program);
                // Fails for a window that closes at that moment.
                theirs.any(|(window, _)| is_muted(&automation, *window).unwrap_or(false))
            });
        }
        shared.muted.store(muted_in.is_some(), Relaxed);
    }
}

/// Visible windows with the files of their programs.
fn windows() -> Vec<(HWND, String)> {
    unsafe extern "system" fn add(window: HWND, all: LPARAM) -> BOOL {
        let all = unsafe { &mut *(all.0 as *mut Vec<(HWND, String)>) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if unsafe { IsWindowVisible(window) }.as_bool()
            && let Ok(path) = process_path(process)
        {
            all.push((window, path));
        }
        true.into()
    }
    let mut all: Vec<(HWND, String)> = Vec::new();
    // Fails only when the function above stops it.
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&raw mut all as isize)) };
    all
}

fn is_muted(automation: &IUIAutomation, window: HWND) -> Result<bool> {
    unsafe {
        let kind = |kind: UIA_CONTROLTYPE_ID| {
            automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind.0.into())
        };
        let buttons = automation.CreateOrCondition(
            &kind(UIA_ButtonControlTypeId)?,
            &kind(UIA_CheckBoxControlTypeId)?,
        )?;
        // Everything comes at once, asking one by one would take long.
        let request = automation.CreateCacheRequest()?;
        request.AddProperty(UIA_NamePropertyId)?;
        request.AddPattern(UIA_TogglePatternId)?;
        request.AddProperty(UIA_ToggleToggleStatePropertyId)?;
        let found = automation.ElementFromHandle(window)?.FindAllBuildCache(
            TreeScope_Descendants,
            &buttons,
            &request,
        )?;
        for index in 0..found.Length()? {
            let button = found.GetElement(index)?;
            let name = String::from_utf16_lossy(&button.CachedName()?);
            // Only buttons that stay pressed have it.
            let pressed = button
                .GetCachedPattern(UIA_TogglePatternId)
                .and_then(|pattern| pattern.cast::<IUIAutomationTogglePattern>())
                .and_then(|toggle| toggle.CachedToggleState())
                .is_ok_and(|state| state == ToggleState_On);
            if let Some(muted) = tells(&name, pressed) {
                return Ok(muted);
            }
        }
    }
    Ok(false)
}

/// What the button says about the microphone, None for other buttons. Only
/// English and Czech names are known.
fn tells(name: &str, pressed: bool) -> Option<bool> {
    let name = name.to_lowercase();
    let starts = |beginnings: &[&str]| beginnings.iter().any(|one| name.starts_with(one));
    // Pages also have buttons that mute a video or a tab.
    let about_microphone = name.contains("mic") || name.contains("mikrofon");
    let alone = ["mute", "unmute", "ztlumit", "zrušit ztlumení"].contains(&name.as_str());
    if !about_microphone && !alone {
        return None;
    }
    if starts(&[
        "unmute",
        "turn on mic",
        "zrušit ztlumení",
        "zapnout mikrofon",
    ]) {
        Some(true)
    } else if starts(&["mute", "turn off mic", "ztlumit", "vypnout mikrofon"]) {
        Some(pressed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_button_of_the_microphone_counts() {
        assert_eq!(tells("Mute", false), Some(false));
        assert_eq!(tells("Mute", true), Some(true));
        assert_eq!(tells("Zrušit ztlumení", false), Some(true));
        assert_eq!(tells("Unmute mic (Ctrl+Shift+M)", false), Some(true));
        assert_eq!(tells("Turn off microphone (ctrl + d)", false), Some(false));
        assert_eq!(tells("Mute tab", true), None);
        assert_eq!(tells("Ztlumit (m)", true), None);
        assert_eq!(tells("Microphone settings", true), None);
    }
}
