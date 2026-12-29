//! Programs that use the microphone or the camera right now. New versions of
//! Windows 11 no longer write it to the registry, so the devices are asked.

use crate::apps::{APPS_FOLDER, App};
use crate::sound;
use crate::windows_list::{package_family, process_path};
use std::sync::{Arc, Mutex};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{Error, HRESULT, Interface, Ref, Result, implement, s, w};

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

type Processes = Arc<Mutex<Vec<u32>>>;

pub struct Watch {
    /// Programs that use a camera, written by Windows from its own thread.
    cameras: Processes,
    /// Reports as long as it lives. None where Windows has no Media Foundation.
    _monitor: Option<IMFSensorActivityMonitor>,
}

#[implement(IMFSensorActivitiesReportCallback)]
struct Reports(Processes);

impl IMFSensorActivitiesReportCallback_Impl for Reports_Impl {
    fn OnActivitiesReport(&self, report: Ref<IMFSensorActivitiesReport>) -> Result<()> {
        let mut processes = Vec::new();
        unsafe {
            let report = report.ok()?;
            for index in 0..report.GetCount()? {
                let camera = report.GetActivityReport(index)?;
                for index in 0..camera.GetProcessCount()? {
                    let process = camera.GetProcessActivity(index)?;
                    if process.GetStreamingState()?.as_bool() {
                        processes.push(process.GetProcessId()?);
                    }
                }
            }
        }
        *self.0.lock().unwrap() = processes;
        Ok(())
    }
}

impl Watch {
    pub fn start() -> Self {
        let cameras = Processes::default();
        Self {
            _monitor: monitor(Reports(cameras.clone())).ok(),
            cameras,
        }
    }

    pub fn read(&self, installed: &[App]) -> Vec<Use> {
        let mut uses = Vec::new();
        // Fails when a microphone is unplugged at that moment.
        let microphones = sound::recording().unwrap_or_default();
        let cameras = self.cameras.lock().unwrap().clone();
        for (sensor, processes) in [(Sensor::Microphone, microphones), (Sensor::Camera, cameras)] {
            for process in processes {
                // None when the program has just ended or belongs to Windows.
                let Some((name, path)) = program(process, installed) else {
                    continue;
                };
                let one = Use { sensor, name, path };
                if !uses.contains(&one) {
                    uses.push(one);
                }
            }
        }
        uses
    }
}

/// Windows without media parts does not have this library, so it is not linked.
fn monitor(reports: Reports) -> Result<IMFSensorActivityMonitor> {
    type Create =
        unsafe extern "system" fn(*mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> HRESULT;
    let reports: IMFSensorActivitiesReportCallback = reports.into();
    unsafe {
        let library = LoadLibraryW(w!("mfsensorgroup.dll"))?;
        let create = GetProcAddress(library, s!("MFCreateSensorActivityMonitor"))
            .ok_or_else(Error::from_thread)?;
        let create: Create = std::mem::transmute(create);
        let mut monitor = std::ptr::null_mut();
        create(reports.as_raw(), &mut monitor).ok()?;
        let monitor = IMFSensorActivityMonitor::from_raw(monitor);
        monitor.Start()?;
        Ok(monitor)
    }
}

/// Name and where its icon is.
fn program(process: u32, installed: &[App]) -> Option<(String, String)> {
    let path = process_path(process).ok()?;
    let package = package_family(process).map(|family| format!("{APPS_FOLDER}{family}!"));
    let app = installed.iter().find(|app| match &package {
        Some(package) => app.path.starts_with(package),
        None => app.exe.eq_ignore_ascii_case(&path),
    });
    if let Some(app) = app {
        return Some((app.name.clone(), app.path.clone()));
    }
    let file = path.rsplit('\\').next().unwrap_or(&path);
    Some((file.trim_end_matches(".exe").into(), path))
}
