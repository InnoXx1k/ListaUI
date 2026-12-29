#![windows_subsystem = "windows"]

mod app;
mod apps;
mod autostart;
mod bar;
mod battery;
mod brightness;
mod calc;
mod calendar;
mod canvas;
mod clipboard;
mod desktop;
mod devices;
mod dialogs;
mod displays;
mod dragging;
mod focus;
mod gpu;
mod graphics;
mod http;
mod jump_list;
mod keyboard;
mod keys;
mod lang;
mod live;
mod media;
mod model;
mod network;
mod night_light;
mod notifications;
mod panel;
mod photos;
mod picker;
mod planner;
mod power;
mod processes;
mod quick;
mod rates;
mod registry;
mod screens;
mod settings;
mod share;
mod shelf;
mod sound;
mod spectrum;
mod stats;
mod status;
mod system;
mod taskband;
mod taskbar_pins;
mod theme;
mod thumbnail;
mod tint;
mod tray;
mod update;
mod views;
mod wallpaper;
mod weather;
mod window;
mod windows_list;

use crate::lang::t;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

fn main() {
    lang::choose(settings::Language::System);
    if window::already_running() {
        return show_error(t("ListaUI už běží."));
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
    unsafe { OleInitialize(None)? };
    window::register_class()?;
    app::App::new()?.run()
}
