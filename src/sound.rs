//! Volume of the default output and of the programs that use it.
//! Every call can fail when the device is unplugged at that moment.

use crate::windows_list::process_path;
use std::path::Path;
use std::ptr::null;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::{PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{Interface, Result};

#[derive(Clone, Copy, PartialEq)]
pub struct Volume {
    pub level: f32,
    pub muted: bool,
}

#[derive(Clone, PartialEq)]
pub struct AppVolume {
    pub name: String,
    /// Program file, empty for system sounds.
    pub path: String,
    pub level: f32,
}

fn device() -> Result<IMMDevice> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

fn master() -> Result<IAudioEndpointVolume> {
    unsafe { device()?.Activate(CLSCTX_ALL, None) }
}

pub fn volume() -> Result<Volume> {
    unsafe {
        let master = master()?;
        Ok(Volume {
            level: master.GetMasterVolumeLevelScalar()?,
            muted: master.GetMute()?.as_bool(),
        })
    }
}

/// Changing the volume also unmutes, like the volume keys do.
pub fn set_volume(level: f32) -> Result<()> {
    unsafe {
        let master = master()?;
        master.SetMute(false, null())?;
        master.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), null())
    }
}

pub fn toggle_mute() -> Result<()> {
    unsafe {
        let master = master()?;
        master.SetMute(!master.GetMute()?.as_bool(), null())
    }
}

pub fn device_name() -> Result<String> {
    // The same key under the type that property stores expect.
    let key = PROPERTYKEY {
        fmtid: DEVPKEY_Device_FriendlyName.fmtid,
        pid: DEVPKEY_Device_FriendlyName.pid,
    };
    unsafe {
        Ok(device()?
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&key)?
            .to_string())
    }
}

/// One entry per program, even if it has more sounds open.
pub fn apps() -> Result<Vec<AppVolume>> {
    let mut apps: Vec<AppVolume> = Vec::new();
    for Session { name, path, volume } in sessions()? {
        if !apps.iter().any(|app| app.name == name) {
            let level = unsafe { volume.GetMasterVolume()? };
            apps.push(AppVolume { name, path, level });
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    Ok(apps)
}

pub fn set_app_volume(name: &str, level: f32) -> Result<()> {
    for session in sessions()?.iter().filter(|session| session.name == name) {
        unsafe {
            session
                .volume
                .SetMasterVolume(level.clamp(0.0, 1.0), null())?
        };
    }
    Ok(())
}

struct Session {
    name: String,
    path: String,
    volume: ISimpleAudioVolume,
}

fn sessions() -> Result<Vec<Session>> {
    let mut sessions = Vec::new();
    unsafe {
        let manager: IAudioSessionManager2 = device()?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        for index in 0..list.GetCount()? {
            let session: IAudioSessionControl2 = list.GetSession(index)?.cast()?;
            if session.GetState()? == AudioSessionStateExpired {
                continue;
            }
            if let Some((name, path)) = session_program(&session) {
                let volume = session.cast()?;
                sessions.push(Session { name, path, volume });
            }
        }
    }
    Ok(sessions)
}

/// Name and path, None when the program has just ended.
fn session_program(session: &IAudioSessionControl2) -> Option<(String, String)> {
    unsafe {
        if session.IsSystemSoundsSession() == S_OK {
            return Some(("Zvuky systému".into(), String::new()));
        }
        let path = process_path(session.GetProcessId().ok()?).ok()?;
        let name = Path::new(&path).file_stem()?.to_string_lossy().into_owned();
        Some((name, path))
    }
}
