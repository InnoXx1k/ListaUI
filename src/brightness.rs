//! Brightness of the built-in display. Windows offers it through WMI, whose
//! answers take a moment, so all the talking happens on other threads.

use crate::keys;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::*;
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, Error, PCWSTR, Result, w};

const UNKNOWN: u8 = u8::MAX;
static PERCENT: AtomicU8 = AtomicU8::new(UNKNOWN);

pub struct Brightness {
    wanted: Sender<u8>,
}

impl Brightness {
    /// On a computer without a built-in display both threads end.
    pub fn start() -> Self {
        std::thread::spawn(watch);
        let (wanted, received) = channel::<u8>();
        std::thread::spawn(move || -> Result<()> {
            let service = connect()?;
            while let Ok(mut percent) = received.recv() {
                // Only the last place of a moving slider matters.
                while let Ok(newer) = received.try_recv() {
                    percent = newer;
                }
                set(&service, percent)?;
            }
            Ok(())
        });
        Self { wanted }
    }

    /// Percent, None without a built-in display.
    pub fn get(&self) -> Option<u8> {
        Some(PERCENT.load(Relaxed)).filter(|percent| *percent != UNKNOWN)
    }

    pub fn set(&self, percent: u8) {
        PERCENT.store(percent, Relaxed);
        // Without a display nobody receives it and nothing should happen.
        let _ = self.wanted.send(percent);
    }
}

fn watch() -> Result<()> {
    let service = connect()?;
    let now = first(&service, "WmiMonitorBrightness")?;
    PERCENT.store(number(&now, w!("CurrentBrightness"))?, Relaxed);
    let flags = WBEM_FLAG_RETURN_IMMEDIATELY | WBEM_FLAG_FORWARD_ONLY;
    let query = "SELECT * FROM WmiMonitorBrightnessEvent".into();
    let changes = unsafe { service.ExecNotificationQuery(&"WQL".into(), &query, flags, None)? };
    loop {
        let percent = number(&next(&changes)?, w!("Brightness"))?;
        // Moving our own slider needs no indicator.
        if PERCENT.swap(percent, Relaxed) != percent {
            keys::tell(keys::BRIGHTNESS, percent as usize);
        }
    }
}

fn set(service: &IWbemServices, percent: u8) -> Result<()> {
    const CLASS: &str = "WmiMonitorBrightnessMethods";
    const METHOD: PCWSTR = w!("WmiSetBrightness");
    unsafe {
        let display = first(service, CLASS)?;
        let mut path = VARIANT::default();
        display.Get(w!("__PATH"), 0, &mut path, None, None)?;
        let mut class = None;
        let flags = WBEM_GENERIC_FLAG_TYPE(0);
        service.GetObject(&CLASS.into(), flags, None, Some(&mut class), None)?;
        let class = class.ok_or(Error::from(E_FAIL))?;
        let mut input = None;
        class.GetMethod(METHOD, 0, &mut input, std::ptr::null_mut())?;
        let input = input.ok_or(Error::from(E_FAIL))?.SpawnInstance(0)?;
        // WMI expects 32-bit numbers as signed ones.
        input.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0)?;
        input.Put(w!("Brightness"), 0, &VARIANT::from(percent), 0)?;
        let path = BSTR::try_from(&path)?;
        let method = BSTR::from_wide(METHOD.as_wide());
        service.ExecMethod(&path, &method, flags, None, &input, None, None)
    }
}

fn connect() -> Result<IWbemServices> {
    let empty = BSTR::new();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let place = "root\\WMI".into();
        let service = locator.ConnectServer(&place, &empty, &empty, &empty, 0, &empty, None)?;
        CoSetProxyBlanket(
            &service,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(service)
    }
}

/// The first display; computers have at most one that is built in.
fn first(service: &IWbemServices, class: &str) -> Result<IWbemClassObject> {
    let query = BSTR::from(format!("SELECT * FROM {class}"));
    let flags = WBEM_FLAG_RETURN_IMMEDIATELY | WBEM_FLAG_FORWARD_ONLY;
    next(&unsafe { service.ExecQuery(&"WQL".into(), &query, flags, None)? })
}

/// Waits for the next object; an error when there are no more.
fn next(objects: &IEnumWbemClassObject) -> Result<IWbemClassObject> {
    let (mut object, mut count) = ([None], 0);
    unsafe { objects.Next(WBEM_INFINITE, &mut object, &mut count).ok()? };
    let [object] = object;
    object.ok_or(Error::from(E_FAIL))
}

fn number(object: &IWbemClassObject, name: PCWSTR) -> Result<u8> {
    let mut value = VARIANT::default();
    unsafe { object.Get(name, 0, &mut value, None, None)? };
    Ok(u32::try_from(&value)?.min(100) as u8)
}
