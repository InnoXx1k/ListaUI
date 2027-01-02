//! Hears the wheel of the mouse, and that a mouse or a touchpad is used at
//! all. Windows sends it to us as a copy, so nothing waits for us.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::{RI_MOUSE_WHEEL, WHEEL_DELTA};
use windows::core::Result;

/// Groups of devices and the devices in them: mice, touch screens, touchpads
/// and pens.
const DEVICES: [(u16, u16); 4] = [(0x01, 0x02), (0x0D, 0x04), (0x0D, 0x05), (0x0D, 0x02)];

/// Starts or stops listening.
pub fn listen(window: HWND, on: bool) -> Result<()> {
    let devices = DEVICES.map(|(group, device)| RAWINPUTDEVICE {
        usUsagePage: group,
        usUsage: device,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if on { window } else { HWND::default() },
    });
    unsafe { RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32) }
}

/// How far the wheel turned in the message, in its steps.
pub fn turned(message: LPARAM) -> f32 {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let head = size_of::<RAWINPUTHEADER>() as u32;
    let data = Some((&raw mut input).cast());
    let handle = HRAWINPUT(message.0 as *mut _);
    unsafe {
        // Fails for touchpads, whose messages are longer.
        if GetRawInputData(handle, RID_INPUT, data, &mut size, head) == u32::MAX
            || input.header.dwType != RIM_TYPEMOUSE.0
        {
            return 0.0;
        }
        let buttons = input.data.mouse.Anonymous.Anonymous;
        if buttons.usButtonFlags as u32 & RI_MOUSE_WHEEL == 0 {
            return 0.0;
        }
        buttons.usButtonData as i16 as f32 / WHEEL_DELTA as f32
    }
}
