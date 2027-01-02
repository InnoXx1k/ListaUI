#![windows_subsystem = "windows"]

mod app;
mod apps;
mod autostart;
mod backup;
mod bar;
mod battery;
mod bin;
mod brightness;
mod calc;
mod calendar;
mod call;
mod canvas;
mod clipboard;
mod crash;
mod custom;
mod desktop;
mod desktop_menu;
mod devices;
mod dialogs;
mod displays;
mod downloads;
mod dragging;
mod field;
mod focus;
mod fox;
mod gpu;
mod graphics;
mod http;
mod island;
mod jump_list;
mod keyboard;
mod keys;
mod lang;
mod layouts;
mod live;
mod media;
mod model;
mod network;
mod night_light;
mod notifications;
mod panel;
mod peek;
mod photos;
mod picker;
mod planner;
mod pointer;
mod power;
mod privacy;
mod processes;
mod quick;
mod rates;
mod registry;
mod routes;
mod screen_time;
mod screens;
mod settings;
mod share;
mod shelf;
mod sound;
mod spectrum;
mod stats;
mod status;
mod style;
mod system;
mod taskband;
mod taskbar_pins;
mod temperature;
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
    let mut arguments = std::env::args().skip(1);
    if let Some(process) = crash::watched(&mut arguments) {
        return crash::watch(process);
    }
    if desktop_menu::was_chosen() {
        // Only a bar that has crashed leaves the line behind.
        let _ = desktop_menu::pass_on();
        return;
    }
    if window::running().is_ok() {
        return show_error(t("ListaUI už běží."));
    }

    // The user must never be left without a taskbar, even after a crash.
    std::panic::set_hook(Box::new(|info| {
        crash::remember(&info.to_string());
        system::restore_windows();
        std::process::exit(crash::EXIT_CODE);
    }));

    let result = crash::start_watching().and_then(|()| run());
    system::restore_windows();
    if let Err(error) = result {
        crash::remember(&error.to_string());
        std::process::exit(crash::EXIT_CODE);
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
