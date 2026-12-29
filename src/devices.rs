//! Batteries of headphones, mice and other Bluetooth devices.

use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::{DEVPROPKEY, ERROR_NO_MORE_ITEMS};
use windows::core::{Error, GUID, Result, w};

/// Not in the documentation; the settings of Windows show the same number.
const BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
    pid: 2,
};

/// Names of devices and their percent.
pub fn batteries() -> Result<Vec<(String, u8)>> {
    let mut found = Vec::new();
    unsafe {
        let flags = DIGCF_PRESENT | DIGCF_ALLCLASSES;
        for bus in [w!("BTHENUM"), w!("BTHLE")] {
            let set = SetupDiGetClassDevsW(None, bus, None, flags)?;
            let result = read(set, &mut found);
            SetupDiDestroyDeviceInfoList(set)?;
            result?;
        }
    }
    Ok(found)
}

unsafe fn read(set: HDEVINFO, found: &mut Vec<(String, u8)>) -> Result<()> {
    for index in 0.. {
        let mut device = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if let Err(error) = unsafe { SetupDiEnumDeviceInfo(set, index, &mut device) } {
            let end = error.code() == ERROR_NO_MORE_ITEMS.to_hresult();
            return if end { Ok(()) } else { Err(error) };
        }
        let percent = unsafe { property(set, &device, &BATTERY, DEVPROP_TYPE_BYTE) };
        let name = unsafe { name(set, &device) };
        if let (Ok(percent), Ok(name)) = (percent, name)
            && let Some(&percent) = percent.first()
        {
            found.push((name, percent));
        }
    }
    Ok(())
}

unsafe fn name(set: HDEVINFO, device: &SP_DEVINFO_DATA) -> Result<String> {
    let bytes = unsafe {
        property(
            set,
            device,
            &DEVPKEY_Device_FriendlyName,
            DEVPROP_TYPE_STRING,
        )
    }?;
    let letters: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|letter| *letter != 0)
        .collect();
    Ok(String::from_utf16_lossy(&letters))
}

unsafe fn property(
    set: HDEVINFO,
    device: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
    wanted: DEVPROPTYPE,
) -> Result<Vec<u8>> {
    let mut kind = DEVPROPTYPE::default();
    let mut buffer = vec![0u8; 512];
    let mut length = 0;
    let space = Some(&mut buffer[..]);
    unsafe {
        SetupDiGetDevicePropertyW(set, device, key, &mut kind, space, Some(&mut length), 0)?;
    }
    if kind != wanted {
        return Err(Error::empty());
    }
    buffer.truncate(length as usize);
    Ok(buffer)
}
