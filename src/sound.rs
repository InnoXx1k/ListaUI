//! Volume of the default output and of the programs that use it.
//! Every call can fail when the device is unplugged at that moment.

use crate::lang::{fill, t};
use crate::routes;
use crate::windows_list::process_path;
use std::path::Path;
use std::ptr::null;
use std::sync::Mutex;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::{E_FAIL, ERROR_NOT_FOUND, PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{
    Error, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result, interface,
};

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
    pub muted: bool,
    /// The output chosen for it, None when it follows Windows.
    pub output: Option<String>,
}

/// Speakers, headphones and similar.
#[derive(Clone, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub used: bool,
    /// The user does not want to see it.
    pub hidden: bool,
}

/// Not documented, but Windows has no other way to change the output.
/// Only the methods up to the one we need are declared.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn mix_format(&self) -> HRESULT;
    fn device_format(&self) -> HRESULT;
    fn reset_device_format(&self) -> HRESULT;
    fn set_device_format(&self) -> HRESULT;
    fn processing_period(&self) -> HRESULT;
    fn set_processing_period(&self) -> HRESULT;
    fn share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn property(&self) -> HRESULT;
    fn set_property(&self) -> HRESULT;
    fn set_default_endpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9);

pub fn use_output(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe {
        let config: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            config
                .set_default_endpoint(PCWSTR(id.as_ptr()), role)
                .ok()?;
        }
    }
    Ok(())
}

/// All connected outputs.
pub fn outputs() -> Result<Vec<Output>> {
    let mut outputs = Vec::new();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let used = id(&devices.GetDefaultAudioEndpoint(eRender, eConsole)?)?;
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for index in 0..list.GetCount()? {
            let device = list.Item(index)?;
            let id = id(&device)?;
            outputs.push(Output {
                name: name(&device)?,
                used: id == used,
                hidden: false,
                id,
            });
        }
    }
    Ok(outputs)
}

fn id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string();
        CoTaskMemFree(Some(id.0 as *const _));
        Ok(text?)
    }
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

struct Microphone {
    id: String,
    name: String,
    /// None when the device does not let others change it.
    volume: Option<IAudioEndpointVolume>,
}

impl Microphone {
    /// None when the device does not say.
    fn is_on(&self) -> Option<bool> {
        let volume = self.volume.as_ref()?;
        let muted = unsafe { volume.GetMute() }.ok()?;
        Some(!muted.as_bool())
    }

    fn mute(&self, mute: bool) -> Result<()> {
        self.volume
            .as_ref()
            .map_or(Ok(()), |volume| unsafe { volume.SetMute(mute, null()) })
    }
}

/// The microphones that we have muted.
static MUTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// All connected ones, programs can listen to any of them. Fails when there
/// is none.
fn microphones() -> Result<Vec<Microphone>> {
    let mut microphones = Vec::new();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for index in 0..list.GetCount()? {
            let device = list.Item(index)?;
            microphones.push(Microphone {
                id: id(&device)?,
                name: name(&device)?,
                volume: device.Activate(CLSCTX_ALL, None).ok(),
            });
        }
    }
    if microphones.is_empty() {
        return Err(ERROR_NOT_FOUND.into());
    }
    Ok(microphones)
}

/// Whether anything can be heard through any of them.
pub fn is_microphone_on() -> Result<bool> {
    let microphones = microphones()?;
    Ok(microphones.iter().any(|one| one.is_on() == Some(true)))
}

/// Mutes all microphones, or turns on those that were on before. Fails when
/// some of them can still be heard.
pub fn set_microphone(on: bool) -> Result<()> {
    let microphones = microphones()?;
    let mut muted = MUTED.lock().unwrap();
    if on {
        // Somebody else has muted them when we know about none.
        let ours = microphones.iter().any(|one| muted.contains(&one.id));
        for microphone in &microphones {
            if !ours || muted.contains(&microphone.id) {
                microphone.mute(false)?;
            }
        }
        muted.clear();
        return Ok(());
    }
    muted.clear();
    for microphone in &microphones {
        if microphone.is_on() == Some(true) {
            // One that refuses must not leave the others on.
            let _ = microphone.mute(true);
            muted.push(microphone.id.clone());
        }
    }
    // Asked again, what counts is what other programs get.
    let microphones = self::microphones()?;
    let refuses = microphones.iter().find(|one| one.is_on() != Some(false));
    refuses.map_or(Ok(()), |one| {
        let text = fill(t("Pořád slyší {}"), &[&one.name]);
        Err(Error::new(E_FAIL, text))
    })
}

fn name(device: &IMMDevice) -> Result<String> {
    // The same key under the type that property stores expect.
    let key = PROPERTYKEY {
        fmtid: DEVPKEY_Device_FriendlyName.fmtid,
        pid: DEVPKEY_Device_FriendlyName.pid,
    };
    unsafe {
        Ok(device
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&key)?
            .to_string())
    }
}

/// One entry per program, even if it has more sounds open.
pub fn apps() -> Result<Vec<AppVolume>> {
    let mut apps: Vec<AppVolume> = Vec::new();
    for session in sessions()? {
        if !apps.iter().any(|app| app.name == session.name) {
            apps.push(AppVolume {
                level: unsafe { session.volume.GetMasterVolume()? },
                muted: unsafe { session.volume.GetMute()?.as_bool() },
                // Without the choice in Windows it always follows it.
                output: routes::of(session.process).ok().flatten(),
                name: session.name,
                path: session.path,
            });
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    Ok(apps)
}

pub fn mute_app(name: &str, mute: bool) -> Result<()> {
    for session in sessions()?.iter().filter(|session| session.name == name) {
        unsafe { session.volume.SetMute(mute, null())? };
    }
    Ok(())
}

/// Like the main volume, this also unmutes.
pub fn set_app_volume(name: &str, level: f32) -> Result<()> {
    for session in sessions()?.iter().filter(|session| session.name == name) {
        unsafe {
            session.volume.SetMute(false, null())?;
            session
                .volume
                .SetMasterVolume(level.clamp(0.0, 1.0), null())?
        };
    }
    Ok(())
}

/// Sends the program to another output, None lets it follow Windows.
pub fn set_app_output(name: &str, output: Option<&str>) -> Result<()> {
    for session in sessions()?.iter().filter(|session| session.name == name) {
        routes::set(session.process, output)?;
    }
    Ok(())
}

struct Session {
    name: String,
    path: String,
    process: u32,
    volume: ISimpleAudioVolume,
}

fn sessions() -> Result<Vec<Session>> {
    let mut sessions = Vec::new();
    for session in controls(eRender)? {
        unsafe {
            if session.GetState()? != AudioSessionStateExpired
                && let Some((name, path)) = session_program(&session)
            {
                sessions.push(Session {
                    name,
                    path,
                    process: session.GetProcessId()?,
                    volume: session.cast()?,
                });
            }
        }
    }
    Ok(sessions)
}

/// Processes that record from any microphone just now.
pub fn recording() -> Result<Vec<u32>> {
    let mut processes = Vec::new();
    for session in controls(eCapture)? {
        unsafe {
            if session.GetState()? == AudioSessionStateActive {
                processes.push(session.GetProcessId()?);
            }
        }
    }
    Ok(processes)
}

/// Sounds of all programs on all devices, not only on the main one.
fn controls(flow: EDataFlow) -> Result<Vec<IAudioSessionControl2>> {
    let mut controls = Vec::new();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        for index in 0..devices.GetCount()? {
            // Some virtual devices refuse this, the others still count.
            controls.extend(controls_of(&devices.Item(index)?).unwrap_or_default());
        }
    }
    Ok(controls)
}

/// Only for the test version: every microphone and who listens to it.
pub fn describe_microphones() -> Result<String> {
    let mut text = String::new();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for index in 0..list.GetCount()? {
            let device = list.Item(index)?;
            let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None);
            let muted = volume.and_then(|volume| volume.GetMute());
            text += &format!("{:?} muted: {muted:?}\n", name(&device));
            match controls_of(&device) {
                Ok(controls) => {
                    for control in controls {
                        let process = control.GetProcessId();
                        let path = process.clone().and_then(process_path);
                        let state = control.GetState();
                        text += &format!("    {state:?} {process:?} {path:?}\n");
                    }
                }
                Err(error) => text += &format!("    {error:?}\n"),
            }
        }
    }
    Ok(text)
}

fn controls_of(device: &IMMDevice) -> Result<Vec<IAudioSessionControl2>> {
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        (0..list.GetCount()?)
            .map(|index| list.GetSession(index)?.cast())
            .collect()
    }
}

/// Name and path, None when the program has just ended.
fn session_program(session: &IAudioSessionControl2) -> Option<(String, String)> {
    unsafe {
        if session.IsSystemSoundsSession() == S_OK {
            return Some((t("Zvuky systému").into(), String::new()));
        }
        let path = process_path(session.GetProcessId().ok()?).ok()?;
        let name = Path::new(&path).file_stem()?.to_string_lossy().into_owned();
        Some((name, path))
    }
}
