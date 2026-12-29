//! How the picture is shared between the screens, refresh rate and HDR.

use crate::lang::{fill, t};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{E_FAIL, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::*;
use windows::core::{Error, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Projection {
    FirstOnly,
    Duplicate,
    Extend,
    SecondOnly,
}

impl Projection {
    pub const ALL: [Projection; 4] = [
        Projection::FirstOnly,
        Projection::Duplicate,
        Projection::Extend,
        Projection::SecondOnly,
    ];
}

/// Refresh rates in hertz.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rates {
    pub used: u32,
    pub all: Vec<u32>,
}

pub fn project(projection: Projection) -> Result<()> {
    let topology = match projection {
        Projection::FirstOnly => SDC_TOPOLOGY_INTERNAL,
        Projection::Duplicate => SDC_TOPOLOGY_CLONE,
        Projection::Extend => SDC_TOPOLOGY_EXTEND,
        Projection::SecondOnly => SDC_TOPOLOGY_EXTERNAL,
    };
    let result = unsafe { SetDisplayConfig(None, None, SDC_APPLY | topology) };
    WIN32_ERROR(result as u32).ok()
}

pub fn projection() -> Result<Projection> {
    let mut topology = DISPLAYCONFIG_TOPOLOGY_ID::default();
    paths(QDC_DATABASE_CURRENT, Some(&mut topology))?;
    match topology {
        DISPLAYCONFIG_TOPOLOGY_INTERNAL => Ok(Projection::FirstOnly),
        DISPLAYCONFIG_TOPOLOGY_CLONE => Ok(Projection::Duplicate),
        DISPLAYCONFIG_TOPOLOGY_EXTEND => Ok(Projection::Extend),
        DISPLAYCONFIG_TOPOLOGY_EXTERNAL => Ok(Projection::SecondOnly),
        _ => Err(Error::empty()),
    }
}

fn paths(
    flags: QUERY_DISPLAY_CONFIG_FLAGS,
    topology: Option<&mut DISPLAYCONFIG_TOPOLOGY_ID>,
) -> Result<Vec<DISPLAYCONFIG_PATH_INFO>> {
    let (mut count, mut modes) = (0, 0);
    unsafe {
        GetDisplayConfigBufferSizes(flags, &mut count, &mut modes).ok()?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); count as usize];
        let mut infos = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        QueryDisplayConfig(
            flags,
            &mut count,
            paths.as_mut_ptr(),
            &mut modes,
            infos.as_mut_ptr(),
            topology.map(std::ptr::from_mut),
        )
        .ok()?;
        paths.truncate(count as usize);
        Ok(paths)
    }
}

/// Rates that the main screen can do in its resolution.
pub fn rates() -> Result<Rates> {
    let now = mode(ENUM_CURRENT_SETTINGS).ok_or_else(Error::from_thread)?;
    let same = |mode: &DEVMODEW| {
        (mode.dmPelsWidth, mode.dmPelsHeight, mode.dmBitsPerPel)
            == (now.dmPelsWidth, now.dmPelsHeight, now.dmBitsPerPel)
    };
    let modes = (0..).map_while(|index| mode(ENUM_DISPLAY_SETTINGS_MODE(index)));
    let mut all: Vec<u32> = modes
        .filter(same)
        .map(|mode| mode.dmDisplayFrequency)
        .collect();
    all.sort_unstable();
    all.dedup();
    Ok(Rates {
        used: now.dmDisplayFrequency,
        all,
    })
}

fn mode(index: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe { EnumDisplaySettingsW(None, index, &mut mode) }
        .as_bool()
        .then_some(mode)
}

pub fn set_rate(rate: u32) -> Result<()> {
    let mut mode = mode(ENUM_CURRENT_SETTINGS).ok_or_else(Error::from_thread)?;
    mode.dmDisplayFrequency = rate;
    let result = unsafe { ChangeDisplaySettingsW(Some(&mode), CDS_UPDATEREGISTRY) };
    if result != DISP_CHANGE_SUCCESSFUL {
        let text = fill(t("obrazovka odmítla {} Hz (chyba {})"), &[&rate, &result.0]);
        return Err(Error::new(E_FAIL, text));
    }
    Ok(())
}

/// Screens with HDR and whether it is on.
fn hdr_screens() -> Result<Vec<(DISPLAYCONFIG_DEVICE_INFO_HEADER, bool)>> {
    const SUPPORTED: u32 = 1;
    const ENABLED: u32 = 2;
    let mut screens = Vec::new();
    for path in paths(QDC_ONLY_ACTIVE_PATHS, None)? {
        let header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
            ..Default::default()
        };
        let mut info = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                size: size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32,
                ..header
            },
            ..Default::default()
        };
        unsafe {
            let result = DisplayConfigGetDeviceInfo(&mut info.header);
            WIN32_ERROR(result as u32).ok()?;
            let flags = info.Anonymous.value;
            if flags & SUPPORTED != 0 {
                screens.push((header, flags & ENABLED != 0));
            }
        }
    }
    Ok(screens)
}

/// Fails when no screen has it.
pub fn is_hdr() -> Result<bool> {
    let screens = hdr_screens()?;
    if screens.is_empty() {
        return Err(Error::empty());
    }
    Ok(screens.iter().any(|(_, on)| *on))
}

pub fn set_hdr(on: bool) -> Result<()> {
    for (header, _) in hdr_screens()? {
        let mut state = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE,
                size: size_of::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>() as u32,
                ..header
            },
            ..Default::default()
        };
        state.Anonymous.value = u32::from(on);
        let result = unsafe { DisplayConfigSetDeviceInfo(&state.header) };
        WIN32_ERROR(result as u32).ok()?;
    }
    Ok(())
}
