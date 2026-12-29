//! Downloads over HTTPS with the network code built into Windows.

use crate::lang::{fill, t};
use std::ffi::c_void;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

/// Closes itself when it is no longer needed.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Waits for the whole answer, so it is called only from background threads.
pub fn get(url: &str) -> Result<Vec<u8>> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .ok_or_else(|| Error::new(E_FAIL, fill(t("Neplatná adresa {}"), &[&url])))?;
    let path = HSTRING::from(format!("/{path}"));
    unsafe {
        let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        let session = Handle::new(WinHttpOpen(w!("ListaUI"), proxy, None, None, 0))?;
        let port = INTERNET_DEFAULT_HTTPS_PORT;
        let connection = WinHttpConnect(session.0, &HSTRING::from(host), port, 0);
        let connection = Handle::new(connection)?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let status = status(&request)?;
        if status != 200 {
            return Err(Error::new(
                E_FAIL,
                fill(t("Server odpověděl {}"), &[&status]),
            ));
        }
        read(&request)
    }
}

fn status(request: &Handle) -> Result<u32> {
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&raw mut status as *mut _),
            &mut size,
            std::ptr::null_mut(),
        )?;
    }
    Ok(status)
}

fn read(request: &Handle) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut part = vec![0u8; 64 * 1024];
    loop {
        let mut length = 0;
        let size = part.len() as u32;
        unsafe { WinHttpReadData(request.0, part.as_mut_ptr() as *mut _, size, &mut length)? };
        if length == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&part[..length as usize]);
    }
}

/// Makes text safe to use inside an address.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_czech() {
        assert_eq!(super::encode("Ústí n. L."), "%C3%9Ast%C3%AD%20n.%20L.");
    }
}
