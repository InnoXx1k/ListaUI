#![windows_subsystem = "windows"]

mod app;
mod apps;
mod autostart;
mod bar;
mod battery;
mod brightness;
mod calendar;
mod canvas;
mod clipboard;
mod desktop;
mod gpu;
mod graphics;
mod http;
mod jump_list;
mod keys;
mod media;
mod model;
mod network;
mod notifications;
mod panel;
mod planner;
mod processes;
mod quick;
mod screens;
mod settings;
mod sound;
mod stats;
mod status;
mod system;
mod taskbar_pins;
mod thumbnail;
mod tint;
mod tray;
mod update;
mod views;
mod wallpaper;
mod weather;
mod window;
mod windows_list;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

fn main() {
    if window::already_running() {
        return show_error("ListaUI už běží.");
    }

    // The user must never be left without a taskbar, even after a crash.
    std::panic::set_hook(Box::new(|info| {
        system::restore_taskbars();
        show_error(&info.to_string());
    }));

    let result = run();
    system::restore_taskbars();
    if let Err(error) = result {
        show_error(&error.to_string());
        std::process::exit(1);
    }
}

fn show_error(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("ListaUI"), MB_ICONERROR) };
}

fn run() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    window::register_class()?;
    app::App::new()?.run()
}
