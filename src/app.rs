//! Ties it together: one bar per screen, at most one open panel, and the main loop.

use crate::bar::{Bar, Kind, Widget};
use crate::graphics::{Graphics, Palette};
use crate::media::Media;
use crate::model::Model;
use crate::panel::Panel;
use crate::screens::{self, Screen};
use crate::settings::Settings;
use crate::stats::Processor;
use crate::status::Status;
use crate::tray::{self, Click, Tray};
use crate::views::Action;
use crate::{network, sound, system, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

const FRAME_MS: u32 = 16;
const POLL_MS: u32 = 200;
/// Processor load, networks and similar are read on every fifth poll.
const POLLS_PER_READING: u32 = 5;
const MENU_SETTINGS: usize = 1;
const MENU_QUIT: usize = 2;

pub struct App {
    graphics: Rc<Graphics>,
    media: Media,
    processor: Processor,
    model: Model,
    tray: Tray,
    polls: u32,
    screens: Vec<Screen>,
    bars: Vec<Bar>,
    panel: Option<Panel>,
}

impl App {
    pub fn new() -> Result<Self> {
        let media = Media::start();
        let mut processor = Processor::default();
        let mut settings = Settings::load()?;
        system::free_taskbar_space(&mut settings)?;
        Ok(Self {
            graphics: Rc::new(Graphics::new(Palette::read(settings.theme)?)?),
            model: Model {
                settings,
                status: Status::read(&mut processor, &media)?,
                tray: Vec::new(),
            },
            tray: Tray::new()?,
            media,
            processor,
            polls: 0,
            screens: Vec::new(),
            bars: Vec::new(),
            panel: None,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        self.poll()?;
        unsafe {
            // Timers without a window: their messages come only to this loop.
            let poll = SetTimer(None, 0, POLL_MS, None);
            let frame = SetTimer(None, 0, FRAME_MS, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_TIMER && msg.wParam.0 == poll {
                    self.poll()?;
                } else if msg.message == WM_TIMER && msg.wParam.0 == frame {
                    self.animate()?;
                } else {
                    self.handle(&msg)?;
                }
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    /// Compares everything with the current state of Windows.
    fn poll(&mut self) -> Result<()> {
        system::hide_taskbars();
        self.follow_screens()?;

        self.tray.stay_first();

        let before = self.model.clone();
        let reading = self.polls.is_multiple_of(POLLS_PER_READING);
        self.polls += 1;
        if reading {
            self.model.status = Status::read(&mut self.processor, &self.media)?;
            self.follow_colors()?;
        } else {
            self.model.status.refresh_quick(&self.media);
        }
        self.model.tray = self.tray.icons();
        let changed = self.model != before;

        let windows = windows_list::open_windows()?;
        for bar in &mut self.bars {
            bar.update(&windows, &self.model, changed)?;
        }
        if let Some(panel) = &mut self.panel {
            if reading {
                panel.reload(&self.model)?;
            } else if changed {
                panel.rebuild(&self.model)?;
            }
        }
        Ok(())
    }

    /// Light or dark look and the accent colour can change in Windows any time.
    fn follow_colors(&mut self) -> Result<()> {
        let palette = Palette::read(self.model.settings.theme)?;
        if palette != self.graphics.palette.replace(palette) {
            self.bars.iter_mut().for_each(Bar::refresh);
            if let Some(panel) = &mut self.panel {
                panel.refresh();
            }
        }
        Ok(())
    }

    /// A monitor was added, removed, moved or scaled: start over with new bars.
    fn follow_screens(&mut self) -> Result<()> {
        let screens = screens::all();
        if screens != self.screens {
            self.panel = None;
            self.screens = screens;
            self.rebuild_bars()?;
        }
        Ok(())
    }

    fn animate(&mut self) -> Result<()> {
        for bar in &mut self.bars {
            let in_use = self
                .panel
                .as_ref()
                .is_some_and(|panel| panel.keeps_bar(&bar.screen));
            bar.animate(&self.model.status, in_use)?;
        }
        if self.panel.as_ref().is_some_and(Panel::is_abandoned) {
            self.panel = None;
        }
        match &mut self.panel {
            Some(panel) => panel.animate(),
            None => Ok(()),
        }
    }

    fn handle(&mut self, msg: &MSG) -> Result<()> {
        if msg.message == WM_MOUSEMOVE {
            track_mouse_leave(msg.hwnd);
        }
        if let Some(index) = self.bars.iter().position(|bar| bar.hwnd == msg.hwnd) {
            self.handle_bar(index, msg)
        } else if self.panel.as_ref().is_some_and(|p| p.hwnd == msg.hwnd) {
            self.handle_panel(msg)
        } else {
            Ok(())
        }
    }

    fn handle_bar(&mut self, index: usize, msg: &MSG) -> Result<()> {
        let bar = &mut self.bars[index];
        let (x, _) = point(msg.lParam);
        match msg.message {
            WM_MOUSEMOVE => bar.hover(Some(x)),
            WM_MOUSELEAVE => bar.hover(None),
            WM_LBUTTONUP => match bar.kind_at(x) {
                Some(Kind::Start) => system::open_start(),
                Some(Kind::App(window)) => windows_list::toggle(window),
                Some(Kind::Widget(widget)) => self.toggle_panel(index, widget)?,
                None => {}
            },
            WM_MOUSEWHEEL => {
                // Unlike the other messages, this one has screen coordinates.
                let x = x - bar.screen.rect.left;
                if bar.kind_at(x) == Some(Kind::Widget(Widget::Sound)) {
                    self.change_volume((msg.wParam.0 >> 16) as i16);
                }
            }
            WM_RBUTTONUP => self.show_menu(index)?,
            _ => {}
        }
        Ok(())
    }

    fn handle_panel(&mut self, msg: &MSG) -> Result<()> {
        let Some(panel) = &mut self.panel else {
            return Ok(());
        };
        match msg.message {
            WM_MOUSEMOVE => panel.mouse_move(point(msg.lParam)),
            WM_MOUSELEAVE => panel.mouse_leave(),
            WM_LBUTTONDOWN => panel.mouse_down(point(msg.lParam)),
            WM_LBUTTONDBLCLK => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => tray::click(key, Click::Double)?,
                _ => panel.mouse_down(point(msg.lParam)),
            },
            WM_LBUTTONUP => {
                if let Some(action) = panel.mouse_up(point(msg.lParam)) {
                    self.perform(action)?;
                }
                self.model.status.refresh_quick(&self.media);
                if let Some(panel) = &mut self.panel {
                    panel.reload(&self.model)?;
                }
            }
            WM_RBUTTONUP => {
                if let Some(Action::Tray(key)) = panel.action_at(point(msg.lParam)) {
                    tray::click(key, Click::Right)?;
                }
            }
            WM_KEYDOWN if msg.wParam.0 == VK_ESCAPE.0 as usize => self.panel = None,
            _ => {}
        }
        Ok(())
    }

    fn perform(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Volume | Action::AppVolume(_) => {}
            Action::ToggleMute => {
                // Fails only if the device was unplugged just now.
                let _ = sound::toggle_mute();
            }
            Action::Connect(profile) => network::connect(&profile),
            Action::Open(target) => system::open(target),
            Action::Notifications => system::open_notifications(),
            Action::Media(command) => self.media.send(command),
            Action::Tray(key) => tray::click(key, Click::Left)?,
            Action::Close => self.panel = None,
            Action::ChangeMonth(step) => {
                if let Some(panel) = &mut self.panel {
                    panel.change_month(step);
                }
            }
            Action::Page(page) => {
                if let Some(panel) = &mut self.panel {
                    panel.show_page(page);
                }
            }
            Action::SetTheme(theme) => {
                self.model.settings.theme = theme;
                self.model.settings.save()?;
                self.follow_colors()?;
            }
            Action::Toggle(switch) => {
                let value = switch.of(&mut self.model.settings);
                *value = !*value;
                self.model.settings.save()?;
                self.rebuild_bars()?;
            }
        }
        Ok(())
    }

    /// A bar that hides itself reserves no space, so it has to start again.
    fn rebuild_bars(&mut self) -> Result<()> {
        self.bars.clear();
        for &screen in &self.screens {
            let autohide = self.model.settings.autohide;
            self.bars
                .push(Bar::new(self.graphics.clone(), screen, autohide)?);
        }
        Ok(())
    }

    /// The same button closes its panel, another one replaces it.
    fn toggle_panel(&mut self, index: usize, widget: Widget) -> Result<()> {
        let bar = &self.bars[index];
        let middle = bar.middle_of(Kind::Widget(widget));
        let was_open = self
            .panel
            .take()
            .is_some_and(|panel| panel.widget == widget && Some(panel.middle()) == middle);
        if let Some(middle) = middle
            && !was_open
        {
            let graphics = self.graphics.clone();
            let panel = Panel::open(graphics, bar.screen, widget, middle, &self.model)?;
            self.panel = Some(panel);
        }
        Ok(())
    }

    fn show_menu(&mut self, index: usize) -> Result<()> {
        let bar = &self.bars[index];
        match choose_from_menu(bar.hwnd)? {
            MENU_SETTINGS => {
                let graphics = self.graphics.clone();
                let panel = Panel::open(graphics, bar.screen, Widget::Settings, 0, &self.model)?;
                self.panel = Some(panel);
            }
            MENU_QUIT => unsafe { PostQuitMessage(0) },
            _ => {}
        }
        Ok(())
    }

    /// One notch of the wheel is 120 and changes the volume by 2 %.
    fn change_volume(&mut self, wheel: i16) {
        if let Some(volume) = self.model.status.volume {
            // Fails only if the device was unplugged just now.
            let _ = sound::set_volume(volume.level + wheel as f32 / 120.0 * 0.02);
            self.model.status.volume = sound::volume().ok();
        }
    }
}

fn point(lparam: LPARAM) -> (i32, i32) {
    (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32)
}

fn track_mouse_leave(hwnd: HWND) {
    let mut event = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // Fails only for a window closed just now.
    let _ = unsafe { TrackMouseEvent(&mut event) };
}

/// Returns 0 when the user chose nothing.
fn choose_from_menu(hwnd: HWND) -> Result<usize> {
    unsafe {
        let menu = CreatePopupMenu()?;
        AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("Nastavení"))?;
        AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Ukončit ListaUI"))?;
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        // Without this the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN;
        let choice = TrackPopupMenu(menu, flags, cursor.x, cursor.y, None, hwnd, None);
        DestroyMenu(menu)?;
        Ok(choice.0 as usize)
    }
}
