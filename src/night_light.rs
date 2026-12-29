//! Night light. Windows keeps it in the registry in a format that is not
//! documented and follows every change of the value.

use crate::registry;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::core::{PCWSTR, Result, w};

const KEY: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
);
const NAME: PCWSTR = w!("Data");
/// Where the length of the inner part is; it is longer when the light is on.
const LENGTH_AT: usize = 18;
const LENGTH_ON: u8 = 0x15;

pub fn is_on() -> Result<bool> {
    match registry::read_bytes(KEY, NAME) {
        Ok(data) => Ok(data.get(LENGTH_AT) == Some(&LENGTH_ON)),
        // It has never been used.
        Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn set(on: bool) -> Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let seconds = now.expect("the clock is after 1970").as_secs();
    registry::write_bytes(KEY, NAME, &state(on, seconds))
}

fn state(on: bool, seconds: u64) -> Vec<u8> {
    /// Seconds between the years 1601 and 1970.
    const TO_1970: u64 = 11_644_473_600;
    let mut inner = vec![0x43, 0x42, 0x01, 0x00];
    if on {
        inner.extend([0x10, 0x00]);
    }
    inner.extend([0xD0, 0x0A, 0x02, 0xC6, 0x14]);
    push_number(&mut inner, (seconds + TO_1970) * 10_000_000);
    inner.push(0);

    let mut data = vec![0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06];
    push_number(&mut data, seconds);
    data.extend([0x2A, 0x2B, 0x0E, inner.len() as u8]);
    data.extend(inner);
    data.extend([0, 0, 0]);
    data
}

/// Seven bits in each byte, the lowest first.
fn push_number(data: &mut Vec<u8>, mut number: u64) {
    while number >= 0x80 {
        data.push(number as u8 | 0x80);
        number >>= 7;
    }
    data.push(number as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_same_shape_as_from_windows() {
        let (on, off) = (state(true, 1_798_500_000), state(false, 1_798_500_000));
        assert_eq!((on.len(), off.len()), (43, 41));
        assert_eq!(on[LENGTH_AT], LENGTH_ON);
        assert_eq!(off[LENGTH_AT], 0x13);
    }
}
