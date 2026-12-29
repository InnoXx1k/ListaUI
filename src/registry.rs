//! Values that Windows keeps for the signed in user.

use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result};

pub fn read_number(key: PCWSTR, name: PCWSTR) -> Result<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let data = Some((&raw mut value).cast());
    let (root, kind) = (HKEY_CURRENT_USER, RRF_RT_REG_DWORD);
    unsafe { RegGetValueW(root, key, name, kind, None, data, Some(&mut size)) }.ok()?;
    Ok(value)
}

pub fn read_long(key: &str, name: &str) -> Result<u64> {
    let mut value = 0u64;
    let mut size = size_of::<u64>() as u32;
    let data = Some((&raw mut value).cast());
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let (root, kind) = (HKEY_CURRENT_USER, RRF_RT_REG_QWORD);
    unsafe { RegGetValueW(root, &key, &name, kind, None, data, Some(&mut size)) }.ok()?;
    Ok(value)
}

/// Names of the keys inside the key.
pub fn keys_in(key: &str) -> Result<Vec<String>> {
    let mut names = Vec::new();
    unsafe {
        let mut opened = HKEY::default();
        let key = HSTRING::from(key);
        RegOpenKeyExW(HKEY_CURRENT_USER, &key, None, KEY_READ, &mut opened).ok()?;
        // The longest name that Windows allows.
        let mut name = [0u16; 256];
        let mut length = name.len() as u32;
        let text = Some(PWSTR(name.as_mut_ptr()));
        while RegEnumKeyExW(
            opened,
            names.len() as u32,
            text,
            &mut length,
            None,
            None,
            None,
            None,
        )
        .is_ok()
        {
            names.push(String::from_utf16_lossy(&name[..length as usize]));
            length = name.len() as u32;
        }
        RegCloseKey(opened).ok()?;
    }
    Ok(names)
}

pub fn write_number(key: PCWSTR, name: PCWSTR, value: u32) -> Result<()> {
    write(key, name, REG_DWORD, &value.to_le_bytes())
}

pub fn read_bytes(key: PCWSTR, name: PCWSTR) -> Result<Vec<u8>> {
    let mut value = vec![0u8; 4096];
    let mut size = value.len() as u32;
    let data = Some(value.as_mut_ptr().cast());
    let (root, kind) = (HKEY_CURRENT_USER, RRF_RT_REG_BINARY);
    unsafe { RegGetValueW(root, key, name, kind, None, data, Some(&mut size)) }.ok()?;
    value.truncate(size as usize);
    Ok(value)
}

pub fn write_bytes(key: PCWSTR, name: PCWSTR, value: &[u8]) -> Result<()> {
    write(key, name, REG_BINARY, value)
}

/// Creates the key if it is missing.
fn write(key: PCWSTR, name: PCWSTR, kind: REG_VALUE_TYPE, value: &[u8]) -> Result<()> {
    let (root, data) = (HKEY_CURRENT_USER, Some(value.as_ptr().cast()));
    unsafe { RegSetKeyValueW(root, key, name, kind.0, data, value.len() as u32) }.ok()
}
