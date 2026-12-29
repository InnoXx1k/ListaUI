//! Programs that use the microphone or the camera right now. Windows writes it
//! down for its own icon in the taskbar.

use crate::apps::{APPS_FOLDER, App};
use crate::registry;
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::core::Result;

const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sensor {
    Microphone,
    Camera,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Use {
    pub sensor: Sensor,
    pub name: String,
    /// Where its icon is.
    pub path: String,
}

pub fn read(installed: &[App]) -> Vec<Use> {
    let mut uses = Vec::new();
    for (sensor, name) in [
        (Sensor::Microphone, "microphone"),
        (Sensor::Camera, "webcam"),
    ] {
        let store = format!(r"{STORE}\{name}");
        let classic = format!(r"{store}\NonPackaged");
        // The keys are missing until the first program asks for the device.
        for key in registry::keys_in(&store).unwrap_or_default() {
            if !is_used(&format!(r"{store}\{key}")).unwrap_or(false) {
                continue;
            }
            // The name of the package begins the path of its program.
            let path = format!("{APPS_FOLDER}{key}!");
            let app = installed.iter().find(|app| app.path.starts_with(&path));
            uses.push(Use {
                sensor,
                name: app.map_or(key, |app| app.name.clone()),
                path: app.map(|app| app.path.clone()).unwrap_or_default(),
            });
        }
        for key in registry::keys_in(&classic).unwrap_or_default() {
            if is_used(&format!(r"{classic}\{key}")).unwrap_or(false) {
                let path = key.replace('#', r"\");
                uses.push(Use {
                    sensor,
                    name: name_of(&path, installed),
                    path,
                });
            }
        }
    }
    uses
}

fn name_of(path: &str, installed: &[App]) -> String {
    let app = installed
        .iter()
        .find(|app| app.exe.eq_ignore_ascii_case(path));
    let file = path.rsplit('\\').next().unwrap_or(path);
    app.map_or(file.trim_end_matches(".exe"), |app| &app.name)
        .into()
}

/// The end is zero while the program uses the device.
fn is_used(key: &str) -> Result<bool> {
    let start = registry::read_long(key, "LastUsedTimeStart")?;
    let stop = registry::read_long(key, "LastUsedTimeStop")?;
    // After a power cut the end is never written.
    Ok(stop == 0 && start > started())
}

/// When Windows started, in the units of the registry.
fn started() -> u64 {
    let (now, running) = unsafe { (GetSystemTimeAsFileTime(), GetTickCount64()) };
    let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
    now.saturating_sub(running * 10_000)
}
