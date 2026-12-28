//! Ties it together: one bar per screen, at most one open panel, and the main loop.

use crate::apps::{self, APPS_FOLDER, App as Program, Apps, Owner};
use crate::bar::{self, Bar, Kind, Widget};
use crate::brightness::Brightness;
use crate::clipboard::{self, Clipboard};
use crate::desktop::{self, Placement};
use crate::graphics::{Graphics, Palette};
use crate::media::Media;
use crate::model::Model;
use crate::notifications::Center;
use crate::panel::{self, Panel};
use crate::planner::{Planner, Timer};
use crate::processes::Processes;
use crate::quick::Quick;
use crate::screens::{self, Screen};
use crate::settings::{DesktopWidget, Meter, Placed, Profile, Settings, Side, Tile};
use crate::stats::Loads;
use crate::status::Status;
use crate::system::Leave;
use crate::taskbar_pins;
use crate::tint::Tint;
use crate::tray::{self, Click, Tray};
use crate::update::{Update, Updates};
use crate::views::menu::{Choice, Row};
use crate::views::{Action, Details, Page, State, Switch, Tab, quick};
use crate::wallpaper::{self, Motif, Wallpaper};
use crate::weather::Forecast;
use crate::{autostart, jump_list, keys, network, sound, system, views, window, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

const FRAME_MS: u32 = 16;
const POLL_MS: u32 = 200;
/// Processor load, networks and similar are read on every fifth poll.
const POLLS_PER_READING: u32 = 5;
/// How long a notice stays: 10 seconds.
const NOTICE_POLLS: u32 = 50;
/// An offer of a new version stays for a minute.
const OFFER_POLLS: u32 = 300;
/// How long to wait for the window to paste into: half a second.
const PASTE_FRAMES: u32 = 30;
/// How long the pointer waits over a button before a preview opens: 0.4 s.
const FRAMES_TO_PREVIEW: u32 = 25;
/// Time to move the pointer from the button to the preview.
const FRAMES_TO_LEAVE: u32 = 18;
/// How long a changed volume or brightness is shown: 1.6 seconds.
const INDICATOR_POLLS: u32 = 8;
/// How long the indicator of Windows has to appear, so that it can be hidden.
const HIDING_FRAMES: u32 = 40;

pub struct App {
    graphics: Rc<Graphics>,
    media: Media,
    loads: Loads,
    processes: Processes,
    clipboard: Clipboard,
    forecast: Forecast,
    center: Center,
    apps: Apps,
    updates: Updates,
    model: Model,
    tray: Tray,
    /// The installer is running and will close the bar.
    update_offered: bool,
    /// The button of the mouse is still down after a double click on an icon.
    double_click: bool,
    polls: u32,
    screens: Vec<Screen>,
    bars: Vec<Bar>,
    widgets: Vec<desktop::Widget>,
    panel: Option<Panel>,
    menu: Option<Panel>,
    /// A notice and the polls until it goes away.
    notice: Option<(Panel, u32)>,
    /// Volume or brightness and the polls until it goes away.
    indicator: Option<(Panel, u32)>,
    /// Frames in which the indicator of Windows is being hidden.
    hiding_frames: u32,
    /// Picture of a window, and the frames since the pointer left it.
    preview: Option<(Panel, HWND, u32)>,
    /// Window whose button is under the pointer, and for how many frames.
    hovered: Option<(HWND, u32)>,
    /// Alt+Tab is held and this is on the screen.
    switcher: Option<Panel>,
    brightness: Brightness,
    quick: Quick,
    tint: Tint,
    /// Something covers a whole screen, so the bar saves power.
    gaming: bool,
    /// Window to paste into once it is active, and the frames left for that.
    paste: Option<(HWND, u32)>,
}

impl App {
    pub fn new() -> Result<Self> {
        let media = Media::start();
        let mut loads = Loads::new();
        let mut settings = Settings::load()?;
        system::free_taskbar_space(&mut settings)?;
        let clipboard = Clipboard::load()?;
        let apps = Apps::default();
        apps.refresh();
        keys::enable(&settings);
        keys::start();
        let mut tint = Tint::default();
        let hue = settings.wallpaper_colors.then(|| tint.hue()).flatten();
        Ok(Self {
            graphics: Rc::new(Graphics::new(Palette::read(settings.theme, hue)?)?),
            forecast: Forecast::start(settings.city.clone()),
            model: Model {
                settings,
                status: Status::read(&mut loads, &media)?,
                quick: Default::default(),
                brightness: None,
                tray: Vec::new(),
                clipboard: clipboard.entries.clone(),
                weather: Default::default(),
                planner: Planner::load()?,
                timer: None,
                notifications: Default::default(),
                installed: apps.get(),
                recent: Vec::new(),
                autostart: autostart::is_on(),
                update: Update::Unknown,
                usage: Vec::new(),
            },
            clipboard,
            center: Center::start(),
            apps,
            updates: Updates::new(),
            processes: Processes::default(),
            tray: Tray::new()?,
            media,
            loads,
            update_offered: false,
            double_click: false,
            polls: 0,
            screens: Vec::new(),
            bars: Vec::new(),
            widgets: Vec::new(),
            panel: None,
            menu: None,
            notice: None,
            indicator: None,
            hiding_frames: 0,
            preview: None,
            hovered: None,
            switcher: None,
            brightness: Brightness::start(),
            quick: Quick::start(),
            tint,
            gaming: false,
            paste: None,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        self.poll()?;
        self.replace_old_wallpaper()?;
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
                    // Key presses also arrive as the letters they write.
                    let _ = TranslateMessage(&msg);
                    self.handle(&msg)?;
                }
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    /// Some motifs of older versions are gone.
    fn replace_old_wallpaper(&mut self) -> Result<()> {
        let Some(motif) = self.model.settings.motif else {
            return Ok(());
        };
        let variant = self.model.settings.variant;
        // Windows without a wallpaper has nothing to replace.
        if (Wallpaper { motif, variant })
            .is_outdated()
            .unwrap_or(false)
        {
            self.set_wallpaper(Some(motif))?;
        }
        Ok(())
    }

    /// Compares everything with the current state of Windows.
    fn poll(&mut self) -> Result<()> {
        system::hide_taskbars();
        self.follow_screens()?;

        self.tray.stay_first();

        self.gaming = self.model.settings.game_mode && self.screens.iter().any(system::is_covered);
        let before = self.model.clone();
        // Nobody watches the numbers during a game.
        let rarely = if self.gaming { 5 } else { 1 };
        let reading = self.polls.is_multiple_of(POLLS_PER_READING * rarely);
        self.polls += 1;
        if reading {
            self.model.status = Status::read(&mut self.loads, &self.media)?;
            self.read_usage()?;
            self.follow_colors()?;
            self.follow_taskbar()?;
            // Buttons on the bar can wait longer than an open panel.
            let on_bar = self.polls % 50 == 1;
            if on_bar || matches!(&self.panel, Some(panel) if panel.widget == Widget::Quick) {
                self.quick.refresh();
            }
        } else {
            self.model.status.refresh_quick(&self.media);
        }
        self.model.tray = self.tray.icons();
        self.model.quick = self.quick.get();
        self.model.brightness = self.brightness.get();
        self.clipboard.poll()?;
        self.model.clipboard.clone_from(&self.clipboard.entries);
        self.model.weather = self.forecast.weather();
        self.model.notifications = self.center.get();
        self.model.installed = self.apps.get();
        self.take_pins()?;
        self.follow_time()?;
        self.follow_updates()?;
        let changed = self.model != before;

        let windows = windows_list::open_windows()?;
        for bar in &mut self.bars {
            bar.update(&windows, &self.model, changed)?;
            if self.gaming {
                bar.jump(&self.model)?;
            }
        }
        for widget in &mut self.widgets {
            widget.update(&windows, &self.model, changed, self.gaming)?;
        }
        if let Some((_, polls)) = &mut self.indicator {
            *polls -= 1;
            if *polls == 0 {
                self.indicator = None;
            }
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

    /// The first time, pins what the user has on the Windows taskbar.
    fn take_pins(&mut self) -> Result<()> {
        let installed = self.model.installed.apps.clone();
        if self.model.settings.took_pins || installed.is_empty() {
            return Ok(());
        }
        let settings = &mut self.model.settings;
        settings.took_pins = true;
        let result = taskbar_pins::read(&installed);
        for app in result.iter().flatten() {
            if !settings.bar_pins.contains(app) {
                settings.bar_pins.push(app.clone());
            }
        }
        settings.save()?;
        if let Err(error) = result {
            self.notify(format!("Připnuté aplikace se nepřevzaly: {error}"))?;
        }
        Ok(())
    }

    /// Whoever turns off hiding in the settings of Windows wants to see the bar
    /// all the time. The space must belong to our bar, not to the hidden one.
    fn follow_taskbar(&mut self) -> Result<()> {
        if system::main_taskbar().is_none() || system::taskbar_autohides() {
            return Ok(());
        }
        system::set_taskbar_autohide(true);
        let settings = &mut self.model.settings;
        settings.taskbar_autohide = Some(false);
        let changed = std::mem::replace(&mut settings.autohide, false);
        settings.save()?;
        if changed {
            self.rebuild_bars()?;
        }
        Ok(())
    }

    /// Finds out which programs are behind the opened meter.
    fn read_usage(&mut self) -> Result<()> {
        let state = self.panel.as_ref().map(|panel| &panel.state.details);
        if let Some(Details::Meter(meter)) = state
            && *meter != Meter::Network
        {
            let shares = &self.loads.graphics_shares;
            self.model.usage = self.processes.top(*meter, shares)?;
        }
        Ok(())
    }

    /// A new version is offered once, then it waits in the settings.
    fn follow_updates(&mut self) -> Result<()> {
        if self.model.settings.update {
            self.updates.check();
        }
        self.model.update = self.updates.get();
        if let Update::Ready(download) = &self.model.update
            && self.model.settings.update
            && !self.update_offered
            && !self.gaming
            && self.notice.is_none()
        {
            self.update_offered = true;
            self.show_notice(Details::UpdateReady(download.version.clone()), OFFER_POLLS)?;
        }
        Ok(())
    }

    /// Tells the user about the end of the timer and starting events.
    fn follow_time(&mut self) -> Result<()> {
        if self.model.timer.as_mut().is_some_and(Timer::tick) {
            self.model.timer = None;
            self.notify("Čas vypršel".into())?;
        }
        if let Some(event) = self.model.planner.starting() {
            self.model.planner.save()?;
            self.notify(format!("Začíná: {event}"))?;
        }
        if let Some((_, polls)) = &mut self.notice {
            *polls -= 1;
            if *polls == 0 {
                self.notice = None;
            }
        }
        Ok(())
    }

    fn notify(&mut self, text: String) -> Result<()> {
        self.show_notice(Details::Notice(text), NOTICE_POLLS)
    }

    fn show_notice(&mut self, details: Details, polls: u32) -> Result<()> {
        // Without a screen there is nobody to tell.
        if let Some(&screen) = self.screens.first() {
            system::sound_alert();
            let graphics = self.graphics.clone();
            let widget = Widget::Notice;
            let place = middle_above_bar(&screen);
            let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
            self.notice = Some((panel, polls));
        }
        Ok(())
    }

    /// Shows the volume or brightness for a moment, on the screen with the pointer.
    fn indicate(&mut self, symbol: &'static str, value: f32) -> Result<()> {
        let details = Details::Level { symbol, value };
        if let Some((panel, polls)) = &mut self.indicator {
            *polls = INDICATOR_POLLS;
            panel.state.details = details;
            return panel.rebuild(&self.model);
        }
        if let Some(screen) = self.screen_with_pointer() {
            let graphics = self.graphics.clone();
            let widget = Widget::Indicator;
            let place = middle_above_bar(&screen);
            let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
            self.indicator = Some((panel, INDICATOR_POLLS));
        }
        Ok(())
    }

    /// Fails only when the output was unplugged just now; then nothing shows.
    fn press_volume_key(&mut self, key: u32) -> Result<()> {
        let Ok(volume) = sound::volume() else {
            return Ok(());
        };
        let _ = match key {
            keys::VOLUME_UP => sound::set_volume(volume.level + 0.02),
            keys::VOLUME_DOWN => sound::set_volume(volume.level - 0.02),
            _ => sound::toggle_mute(),
        };
        self.model.status.volume = sound::volume().ok();
        match self.model.status.volume {
            Some(volume) if volume.muted => self.indicate("\u{E74F}", volume.level),
            Some(volume) => self.indicate("\u{E767}", volume.level),
            None => Ok(()),
        }
    }

    fn show_brightness(&mut self, percent: usize) -> Result<()> {
        if !self.model.settings.own_indicator {
            return Ok(());
        }
        self.hiding_frames = HIDING_FRAMES;
        self.indicate("\u{E706}", percent as f32 / 100.0)
    }

    /// Opens a picture of the window whose button is under the pointer.
    fn follow_preview(&mut self) -> Result<()> {
        let hovered = self.bars.iter().find_map(|bar| {
            let window = bar.hovered_window()?;
            Some((bar.screen, bar.middle_of(Kind::App(window))?, window))
        });
        if !self.model.settings.previews || self.panel.is_some() || self.menu.is_some() {
            self.preview = None;
            return Ok(());
        }
        let window = hovered.map(|(_, _, window)| window);
        self.hovered = window.map(|window| match self.hovered {
            Some((known, frames)) if known == window => (known, frames.saturating_add(1)),
            // With one preview open, the others need no waiting.
            _ if self.preview.is_some() => (window, FRAMES_TO_PREVIEW),
            _ => (window, 0),
        });
        if let Some((panel, shown, left)) = &mut self.preview {
            let stays = window == Some(*shown) || panel.is_pointed_at();
            *left = if stays { 0 } else { *left + 1 };
            let closed = !unsafe { IsWindow(Some(*shown)) }.as_bool();
            if *left > FRAMES_TO_LEAVE || closed {
                self.preview = None;
            }
        }
        if let Some((screen, middle, window)) = hovered
            && matches!(self.hovered, Some((_, FRAMES_TO_PREVIEW)))
        {
            let details = Details::Preview(windows_list::describe(window));
            let graphics = self.graphics.clone();
            let widget = Widget::Preview;
            let place = (middle, panel::above_bar(&screen));
            let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
            self.preview = Some((panel, window, 0));
        }
        Ok(())
    }

    /// Alt+Tab: opens the windows or moves to the next one.
    fn switch(&mut self, step: isize) -> Result<()> {
        if self.switcher.is_none() {
            // Windows lists them from the one used last.
            let windows = windows_list::open_windows()?;
            let Some(screen) = self.screen_with_pointer() else {
                return Ok(());
            };
            if windows.is_empty() {
                return Ok(());
            }
            let first_is_active = windows_list::is_active(windows[0]);
            let windows = windows.into_iter().map(windows_list::describe).collect();
            let size = |from, to| (to - from) as f32 / screen.scale;
            let rect = screen.rect;
            let space = (size(rect.left, rect.right), size(rect.top, rect.bottom));
            let details = Details::Switcher { windows, space };
            let graphics = self.graphics.clone();
            let widget = Widget::Switcher;
            let place = middle_above_bar(&screen);
            let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
            self.preview = None;
            self.switcher = Some(panel);
            keys::set_switching(true);
            if !first_is_active && step > 0 {
                return Ok(());
            }
        }
        if let Some(panel) = &mut self.switcher
            && let Details::Switcher { windows, .. } = &panel.state.details
        {
            let selected = panel.state.selected as isize + step;
            panel.state.selected = selected.rem_euclid(windows.len() as isize) as usize;
            panel.rebuild(&self.model)?;
        }
        Ok(())
    }

    /// Releasing Alt chooses the window.
    fn finish_switching(&mut self) {
        if let Some(panel) = self.close_switcher()
            && let Details::Switcher { windows, .. } = &panel.state.details
        {
            windows_list::activate(windows[panel.state.selected].hwnd);
        }
    }

    fn close_switcher(&mut self) -> Option<Panel> {
        keys::set_switching(false);
        self.switcher.take()
    }

    /// Light or dark look, the accent colour and the wallpaper can change any time.
    fn follow_colors(&mut self) -> Result<()> {
        let settings = &self.model.settings;
        let hue = settings.wallpaper_colors.then(|| self.tint.hue()).flatten();
        let palette = Palette::read(settings.theme, hue)?;
        if palette != self.graphics.palette.replace(palette) {
            self.bars.iter_mut().for_each(Bar::refresh);
            self.widgets.iter_mut().for_each(desktop::Widget::refresh);
            if let Some(panel) = &mut self.panel {
                panel.refresh();
            }
            if let Some(menu) = &mut self.menu {
                menu.refresh();
            }
        }
        Ok(())
    }

    /// A monitor was added, removed, moved or scaled: start over with new bars.
    fn follow_screens(&mut self) -> Result<()> {
        let screens = screens::all();
        if screens != self.screens {
            self.panel = None;
            self.menu = None;
            self.preview = None;
            self.indicator = None;
            self.close_switcher();
            self.screens = screens;
            self.rebuild_bars()?;
            self.rebuild_widgets()?;
        }
        Ok(())
    }

    fn animate(&mut self) -> Result<()> {
        if self.switcher.is_some() && !keys::is_held(VK_MENU) {
            self.finish_switching();
        }
        if self.hiding_frames > 0 {
            self.hiding_frames -= 1;
            system::hide_windows_indicator();
        }
        if !self.gaming {
            self.animate_bars()?;
            self.follow_preview()?;
        }
        if self.menu.as_mut().is_some_and(Panel::is_abandoned) {
            self.menu = None;
        }
        // Start stays open under its menu.
        if self.menu.is_none() && self.panel.as_mut().is_some_and(Panel::is_abandoned) {
            self.panel = None;
        }
        self.paste_when_ready();
        let passing = self.notice.iter_mut().chain(&mut self.indicator);
        let passing = passing.map(|(panel, _)| panel);
        let preview = self.preview.iter_mut().map(|(panel, ..)| panel);
        let panels = self.panel.iter_mut().chain(&mut self.menu);
        for panel in panels
            .chain(passing)
            .chain(preview)
            .chain(&mut self.switcher)
        {
            panel.animate()?;
        }
        Ok(())
    }

    fn animate_bars(&mut self) -> Result<()> {
        for bar in &mut self.bars {
            let preview = self.preview.iter().map(|(panel, ..)| panel);
            let mut opened = self.panel.iter().chain(&self.menu).chain(preview);
            let in_use = opened.any(|panel| panel.keeps_bar(&bar.screen));
            bar.animate(&self.model, in_use)?;
        }
        for widget in &mut self.widgets {
            widget.animate()?;
        }
        Ok(())
    }

    /// The window that was active before the clipboard panel needs a moment
    /// to become active again.
    fn paste_when_ready(&mut self) {
        if let Some((window, frames)) = self.paste.take() {
            if unsafe { GetForegroundWindow() } == window {
                system::paste();
            } else if frames > 0 {
                self.paste = Some((window, frames - 1));
            }
        }
    }

    fn handle(&mut self, msg: &MSG) -> Result<()> {
        if msg.message == WM_MOUSEMOVE {
            track_mouse_leave(msg.hwnd);
            let widget = self.widgets.iter().find(|widget| widget.hwnd == msg.hwnd);
            let shape = widget.map(|widget| widget.pointer(point(msg.lParam)));
            window::point_with(shape.unwrap_or(IDC_ARROW));
        }
        if msg.hwnd.is_invalid() {
            return match msg.message {
                keys::OPEN_START => self.open_from_keyboard(Widget::Start),
                keys::OPEN_CLIPBOARD => self.open_from_keyboard(Widget::Clipboard),
                keys::SWITCH_NEXT => self.switch(1),
                keys::SWITCH_BACK => self.switch(-1),
                keys::SWITCH_CANCEL => {
                    self.close_switcher();
                    Ok(())
                }
                key @ (keys::VOLUME_UP | keys::VOLUME_DOWN | keys::MUTE) => {
                    self.press_volume_key(key)
                }
                keys::BRIGHTNESS => self.show_brightness(msg.wParam.0),
                _ => Ok(()),
            };
        }
        let passing = self.notice.iter_mut().chain(&mut self.indicator);
        let passing = passing.map(|(panel, _)| panel);
        let preview = self.preview.iter_mut().map(|(panel, ..)| panel);
        let mut passing = passing.chain(preview).chain(&mut self.switcher);
        if let Some(panel) = passing.find(|panel| panel.hwnd == msg.hwnd) {
            match msg.message {
                WM_MOUSEMOVE => panel.mouse_move(point(msg.lParam), &self.brightness),
                WM_MOUSELEAVE => panel.mouse_leave(),
                WM_LBUTTONUP => {
                    let (widget, action) = (panel.widget, panel.action_at(point(msg.lParam)));
                    self.close_passing(widget);
                    // Closing the panel is all that some of its buttons do.
                    if let Some(action) = action.filter(|action| *action != Action::Close) {
                        self.perform(action)?;
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if self.menu.as_ref().is_some_and(|menu| menu.hwnd == msg.hwnd) {
            return self.handle_menu(msg);
        }
        if msg.message == WM_LBUTTONDOWN {
            self.double_click = false;
            self.menu = None;
        }
        if let Some(index) = self.bars.iter().position(|bar| bar.hwnd == msg.hwnd) {
            self.handle_bar(index, msg)
        } else if self.panel.as_ref().is_some_and(|p| p.hwnd == msg.hwnd) {
            self.handle_panel(msg)
        } else if let Some(index) = self.widgets.iter().position(|w| w.hwnd == msg.hwnd) {
            self.handle_widget(index, msg)
        } else {
            Ok(())
        }
    }

    /// Closes a panel that appears by itself.
    fn close_passing(&mut self, widget: Widget) {
        match widget {
            Widget::Notice => self.notice = None,
            Widget::Indicator => self.indicator = None,
            Widget::Preview => self.preview = None,
            _ => {
                self.close_switcher();
            }
        }
    }

    fn handle_bar(&mut self, index: usize, msg: &MSG) -> Result<()> {
        if matches!(msg.message, WM_LBUTTONUP | WM_RBUTTONUP) {
            // After a click the preview waits until the pointer comes again.
            self.preview = None;
            if let Some((_, frames)) = &mut self.hovered {
                *frames = FRAMES_TO_PREVIEW + 1;
            }
        }
        let bar = &mut self.bars[index];
        let (x, _) = point(msg.lParam);
        if let Some(kind @ Kind::Tray(key)) = bar.kind_at(x) {
            let click = match msg.message {
                WM_LBUTTONUP if std::mem::take(&mut self.double_click) => return Ok(()),
                WM_LBUTTONUP => Some(Click::Left),
                WM_LBUTTONDBLCLK => Some(Click::Double),
                WM_RBUTTONUP => Some(Click::Right),
                _ => None,
            };
            if let Some(click) = click {
                self.double_click = click == Click::Double;
                return tray::click(key, click, bar.place_of(kind));
            }
        }
        match msg.message {
            WM_MOUSEMOVE => bar.hover(Some(x)),
            WM_MOUSELEAVE => bar.hover(None),
            WM_LBUTTONUP => match bar.kind_at(x) {
                Some(Kind::App(window)) => windows_list::toggle(window),
                Some(Kind::Pinned(number)) => {
                    if let Some(app) = self.pinned(number) {
                        system::open(&app.path);
                    }
                }
                // Handled above.
                Some(Kind::Tray(_)) => {}
                Some(Kind::Widget(widget)) => {
                    let middle = bar.middle_of(Kind::Widget(widget));
                    self.toggle_panel(index, widget, middle)?;
                }
                Some(kind @ Kind::Tile(tile)) => {
                    let (screen, middle) = (bar.screen, bar.middle_of(kind));
                    self.click_tile(tile, screen, middle)?;
                }
                None => {}
            },
            WM_MOUSEWHEEL => {
                // Unlike the other messages, this one has screen coordinates.
                let x = x - bar.screen.rect.left;
                if bar.kind_at(x) == Some(Kind::Widget(Widget::Sound)) {
                    self.change_volume((msg.wParam.0 >> 16) as i16);
                }
            }
            WM_RBUTTONUP => {
                let kind = bar.kind_at(x);
                self.show_menu(index, kind)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Wi-Fi and Bluetooth open their list, the rest does the same as in the
    /// quick settings.
    fn click_tile(&mut self, tile: Tile, screen: Screen, middle: Option<i32>) -> Result<()> {
        let page = match tile {
            Tile::Wifi => quick::Page::Wifi,
            Tile::Bluetooth => quick::Page::Bluetooth,
            _ => return self.perform(quick::look(tile, &self.model).action),
        };
        self.panel = None;
        if let Some(middle) = middle {
            self.open_panel(screen, Widget::Quick, middle)?;
            self.perform(Action::ShowQuick(page))?;
            if let Some(panel) = &mut self.panel {
                panel.reload(&self.model)?;
            }
        }
        Ok(())
    }

    fn handle_widget(&mut self, index: usize, msg: &MSG) -> Result<()> {
        let widget = &mut self.widgets[index];
        let point = point(msg.lParam);
        match msg.message {
            WM_MOUSEMOVE => {
                widget.mouse_move(point, &self.model)?;
            }
            WM_MOUSELEAVE => widget.mouse_leave(),
            WM_LBUTTONDOWN => widget.mouse_down(point),
            WM_LBUTTONUP => match widget.mouse_up(point) {
                desktop::Click::Placed(new) => {
                    let mut desktop = self.model.settings.desktop.iter_mut();
                    if let Some(placed) = desktop.find(|placed| placed.kind == new.kind) {
                        *placed = new;
                    }
                    self.arrange_widgets()?;
                }
                desktop::Click::On(Some(action)) => self.perform(action)?,
                desktop::Click::On(None) => {}
            },
            WM_RBUTTONUP => {
                let (screen, rows) = (
                    widget.screen,
                    views::desktop::menu(widget.kind, widget.side),
                );
                self.panel.take_if(|panel| !panel.is_window());
                self.open_menu_at_pointer(screen, rows)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_menu(&mut self, msg: &MSG) -> Result<()> {
        let Some(menu) = &mut self.menu else {
            return Ok(());
        };
        let action = match msg.message {
            WM_MOUSEMOVE => {
                menu.mouse_move(point(msg.lParam), &self.brightness);
                None
            }
            WM_MOUSELEAVE => {
                menu.mouse_leave();
                None
            }
            WM_LBUTTONUP => menu.mouse_up(point(msg.lParam)),
            WM_KEYDOWN => {
                let action = menu.key_down(VIRTUAL_KEY(msg.wParam.0 as u16));
                menu.rebuild(&self.model)?;
                action
            }
            _ => None,
        };
        let Some(action) = action else {
            return Ok(());
        };
        let screen = menu.screen;
        // While the menu is still active, Windows lets us activate the panel.
        if let Some(panel) = &self.panel
            && !panel.is_window()
        {
            system::bring_to_front(panel.hwnd);
        }
        self.menu = None;
        if let Action::Choose(choice) = action
            && let Err(error) = self.choose(choice, screen)
        {
            self.notify(format!("Nepovedlo se: {error}"))?;
        }
        self.rebuild_panel()
    }

    fn handle_panel(&mut self, msg: &MSG) -> Result<()> {
        let Some(panel) = &mut self.panel else {
            return Ok(());
        };
        match msg.message {
            WM_MOUSEMOVE => panel.mouse_move(point(msg.lParam), &self.brightness),
            WM_MOUSELEAVE => panel.mouse_leave(),
            WM_LBUTTONDOWN => panel.mouse_down(point(msg.lParam), &self.brightness),
            WM_LBUTTONDBLCLK => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => {
                    self.double_click = true;
                    self.click_in_panel(key, Click::Double)?;
                }
                _ => panel.mouse_down(point(msg.lParam), &self.brightness),
            },
            WM_LBUTTONUP if std::mem::take(&mut self.double_click) => {}
            WM_LBUTTONUP => {
                if let Some(action) = panel.mouse_up(point(msg.lParam)) {
                    self.perform(action)?;
                }
                self.model.status.refresh_quick(&self.media);
                if let Some(panel) = &mut self.panel {
                    panel.reload(&self.model)?;
                }
            }
            WM_RBUTTONUP => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => self.click_in_panel(key, Click::Right)?,
                Some(Action::Launch(path)) => self.show_program_menu(&path)?,
                _ => {}
            },
            WM_MOUSEWHEEL => {
                let notches = (msg.wParam.0 >> 16) as i16 / 120;
                panel.scroll(-notches as i32);
                panel.rebuild(&self.model)?;
            }
            WM_KEYDOWN => {
                let action = panel.key_down(VIRTUAL_KEY(msg.wParam.0 as u16));
                if let Some(action) = action {
                    self.perform(action)?;
                }
                self.rebuild_panel()?;
            }
            WM_CHAR => {
                if let Some(letter) = char::from_u32(msg.wParam.0 as u32) {
                    panel.type_letter(letter);
                    panel.rebuild(&self.model)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A failed action is told to the user, the bar goes on.
    fn perform(&mut self, action: Action) -> Result<()> {
        match self.try_to_perform(action) {
            Ok(()) => Ok(()),
            Err(error) => self.notify(format!("Nepovedlo se: {error}")),
        }
    }

    fn try_to_perform(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Volume | Action::AppVolume(_) | Action::Brightness => {}
            Action::UseOutput(id) => sound::use_output(&id)?,
            Action::ShowQuick(page) => {
                if page == quick::Page::Wifi {
                    network::scan();
                }
                if let Some(panel) = &mut self.panel {
                    panel.state.change(action);
                }
            }
            Action::SetWireless(what, on) => {
                self.quick.set(what, on);
                self.model.quick = self.quick.get();
            }
            Action::PinTile(tile) => {
                let tiles = &mut self.model.settings.tiles;
                if tiles.contains(&tile) {
                    tiles.retain(|pinned| *pinned != tile);
                } else {
                    // In the same order as in the panel.
                    *tiles = Tile::ALL
                        .into_iter()
                        .filter(|one| *one == tile || tiles.contains(one))
                        .collect();
                }
                self.model.settings.save()?;
            }
            Action::ShowPanel(widget) => {
                if let Some(panel) = self.panel.take() {
                    self.open_panel(panel.screen, widget, panel.middle())?;
                }
            }
            Action::ShowWindow(window) => windows_list::activate(window),
            Action::CloseWindow(window) => windows_list::close(window),
            Action::ShowWaysToLeave => self.show_ways_to_leave()?,
            Action::UseProfile(index) => self.use_profile(index)?,
            Action::DeleteProfile(index) => {
                self.model.settings.delete_profile(index);
                self.model.settings.save()?;
            }
            Action::ToggleMute => {
                // Fails only if the device was unplugged just now.
                let _ = sound::toggle_mute();
            }
            Action::Connect(profile) => network::connect(&profile),
            Action::Open(target) => system::open(&target),
            Action::Media(command) => self.media.send(command),
            Action::Tray(key) => self.click_in_panel(key, Click::Left)?,
            Action::PinTray(program) => {
                let pins = &mut self.model.settings.tray_pins;
                if pins.contains(&program) {
                    pins.retain(|pinned| *pinned != program);
                } else {
                    pins.push(program);
                }
                self.model.settings.save()?;
            }
            Action::Close => self.panel = None,
            Action::SetTheme(theme) => {
                self.model.settings.theme = theme;
                self.model.settings.save()?;
                self.follow_colors()?;
            }
            Action::Toggle(switch) => {
                let value = switch.of(&mut self.model.settings);
                *value = !*value;
                self.model.settings.save()?;
                keys::enable(&self.model.settings);
                self.follow_colors()?;
                if switch == Switch::Autohide {
                    self.rebuild_bars()?;
                }
            }
            Action::InstallUpdate => {
                if let Update::Ready(download) = &self.model.update {
                    download.install()?;
                }
            }
            Action::ToggleAutostart => {
                autostart::set(!self.model.autostart)?;
                self.model.autostart = autostart::is_on();
            }
            Action::ToggleMeter(meter) => {
                let meters = &mut self.model.settings.meters;
                if meters.contains(&meter) {
                    meters.retain(|shown| *shown != meter);
                } else {
                    // In the same order as in the settings.
                    *meters = Meter::ALL
                        .into_iter()
                        .filter(|one| *one == meter || meters.contains(one))
                        .collect();
                }
                self.model.settings.save()?;
            }
            Action::ToggleDesktop(kind) => {
                let desktop = &mut self.model.settings.desktop;
                let count = desktop.len();
                desktop.retain(|placed| placed.kind != kind);
                if desktop.len() == count {
                    desktop.push(Placed {
                        kind,
                        position: None,
                        size: None,
                        side: None,
                    });
                }
                self.model.settings.save()?;
                self.rebuild_widgets()?;
            }
            Action::SetWallpaper(motif) => self.set_wallpaper(motif)?,
            Action::ShuffleWallpapers => {
                self.model.settings.variant = wallpaper::random_variant();
                match self.model.settings.motif {
                    // The desktop changes too.
                    Some(motif) => self.set_wallpaper(Some(motif))?,
                    None => self.model.settings.save()?,
                }
            }
            Action::StartTimer => {
                if let Some(Details::Home { minutes, .. }) = self.details() {
                    self.model.timer = Some(Timer::start(*minutes as u64));
                }
            }
            Action::StopTimer => self.model.timer = None,
            Action::ToggleTodo(index) => {
                let todo = &mut self.model.planner.todos[index];
                todo.done = !todo.done;
                self.model.planner.save()?;
            }
            Action::DeleteTodo(index) => {
                self.model.planner.todos.remove(index);
                self.model.planner.save()?;
            }
            Action::DeleteEvent(index) => {
                self.model.planner.events.remove(index);
                self.model.planner.save()?;
            }
            Action::DismissNotifications(ids) => {
                self.center.remove(ids);
                self.model.notifications = self.center.get();
            }
            Action::Submit => self.submit()?,
            Action::ChooseCity(city) => {
                self.forecast.show(city.clone());
                self.model.settings.city = Some(city);
                self.model.settings.save()?;
                self.model.weather = self.forecast.weather();
                self.clear_input();
            }
            Action::ForgetCity => {
                self.model.settings.city = None;
                self.model.settings.save()?;
            }
            Action::Launch(target) => {
                self.panel = None;
                system::open(&target);
            }
            Action::Leave(how) => {
                self.panel = None;
                system::leave(how)?;
            }
            Action::OpenSettings => {
                if let Some(screen) = self.panel.take().map(|panel| panel.screen) {
                    self.open_panel(screen, Widget::Settings, 0)?;
                }
            }
            Action::Paste(id) => {
                if let Some(previous) = self.copy(id)? {
                    system::bring_to_front(previous);
                    self.paste = Some((previous, PASTE_FRAMES));
                }
            }
            Action::Copy(id) => {
                self.copy(id)?;
            }
            Action::Pin(id) => self.clipboard.toggle_pin(id)?,
            Action::Delete(id) => self.clipboard.delete(id)?,
            // The rest only changes what the open panel shows.
            action => {
                if let Some(panel) = &mut self.panel {
                    panel.state.change(action);
                }
                self.read_usage()?;
            }
        }
        self.model.clipboard.clone_from(&self.clipboard.entries);
        Ok(())
    }

    fn details(&self) -> Option<&Details> {
        self.panel.as_ref().map(|panel| &panel.state.details)
    }

    fn rebuild_panel(&mut self) -> Result<()> {
        match &mut self.panel {
            Some(panel) => panel.rebuild(&self.model),
            None => Ok(()),
        }
    }

    fn clear_input(&mut self) {
        if let Some(panel) = &mut self.panel {
            panel.state.input.clear();
        }
    }

    /// Adds or finds what the user wrote, depending on the panel.
    fn submit(&mut self) -> Result<()> {
        let Some(State { details, input, .. }) = self.panel.as_ref().map(|panel| &panel.state)
        else {
            return Ok(());
        };
        let text = input.trim();
        if text.is_empty() {
            return Ok(());
        }
        match details {
            Details::Home {
                tab: Tab::Todos, ..
            } => self.model.planner.add_todo(text),
            Details::Home { day, .. } => self.model.planner.add_event(*day, text),
            Details::Page(_) => {
                let profile = Profile::new(text);
                self.model.settings.profiles.push(profile);
                self.clear_input();
                return self.model.settings.save();
            }
            _ => {
                self.forecast.search(text.to_string());
                return Ok(());
            }
        }
        self.clear_input();
        self.model.planner.save()
    }

    /// Copies an entry of the history and closes the panel. Returns the window
    /// that was active before it.
    fn copy(&mut self, id: u64) -> Result<Option<HWND>> {
        let (Some(panel), Some(entry)) = (&self.panel, self.clipboard.get(id)) else {
            return Ok(None);
        };
        clipboard::write(panel.hwnd, &entry.content)?;
        let previous = panel.previous;
        self.panel = None;
        Ok(Some(previous))
    }

    fn rebuild_widgets(&mut self) -> Result<()> {
        self.widgets.clear();
        for placed in &self.model.settings.desktop {
            let graphics = self.graphics.clone();
            self.widgets
                .extend(desktop::Widget::new(graphics, &self.screens, placed)?);
        }
        self.arrange_widgets()
    }

    /// Moves the aligned widgets to their sides, next to all the others.
    fn arrange_widgets(&mut self) -> Result<()> {
        let mut placed: Vec<Placement> = Vec::new();
        // Those placed by hand stay, the aligned ones avoid them.
        self.widgets.sort_by_key(|widget| widget.side.is_some());
        for widget in &mut self.widgets {
            if let Some(side) = widget.side {
                let position = desktop::aligned(side, widget.pixels(), &widget.screen, &placed);
                widget.move_to(position, &self.model)?;
            }
            placed.push(widget.place());
        }
        for widget in &self.widgets {
            let mut desktop = self.model.settings.desktop.iter_mut();
            if let Some(placed) = desktop.find(|placed| placed.kind == widget.kind) {
                *placed = widget.placed();
            }
        }
        self.model.settings.save()
    }

    fn align_widget(&mut self, kind: DesktopWidget, side: Side) -> Result<()> {
        let mut widgets = self.widgets.iter_mut();
        if let Some(widget) = widgets.find(|widget| widget.kind == kind) {
            widget.side = Some(side);
        }
        self.arrange_widgets()
    }

    fn set_wallpaper(&mut self, chosen: Option<Motif>) -> Result<()> {
        let settings = &mut self.model.settings;
        match chosen {
            Some(motif) => {
                if settings.original_wallpaper.is_none() {
                    settings.original_wallpaper = Some(wallpaper::current()?);
                }
                // The largest screen decides, smaller ones scale the picture.
                let sizes = self.screens.iter().map(|screen| {
                    let rect = screen.rect;
                    (rect.right - rect.left, rect.bottom - rect.top)
                });
                if let Some((width, height)) = sizes.max_by_key(|(width, _)| *width) {
                    let variant = settings.variant;
                    let wallpaper = Wallpaper { motif, variant };
                    wallpaper.use_on_desktop(width as usize, height as usize);
                }
            }
            None => {
                if let Some(original) = settings.original_wallpaper.take() {
                    wallpaper::set(&original)?;
                }
            }
        }
        settings.motif = chosen;
        settings.save()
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

    /// Programs on the bar follow with the next poll.
    fn use_profile(&mut self, index: usize) -> Result<()> {
        self.model.settings.use_profile(index);
        self.model.settings.save()?;
        self.rebuild_widgets()
    }

    /// The same button closes its panel, another one replaces it.
    /// `middle` is None for a panel without a button on the bar.
    fn toggle_panel(&mut self, index: usize, widget: Widget, middle: Option<i32>) -> Result<()> {
        let screen = self.bars[index].screen;
        let middle = middle.unwrap_or((screen.rect.left + screen.rect.right) / 2);
        let was_open = self
            .panel
            .take()
            .is_some_and(|panel| panel.widget == widget && panel.middle() == middle);
        if was_open {
            return Ok(());
        }
        self.open_panel(screen, widget, middle)
    }

    fn open_panel(&mut self, screen: Screen, widget: Widget, middle: i32) -> Result<()> {
        match widget {
            Widget::Start | Widget::Search => {
                self.model.recent = apps::recent_files()?;
                self.apps.refresh();
            }
            Widget::Clock => self.center.refresh(),
            Widget::Quick => self.quick.refresh(),
            Widget::System => self.model.usage.clear(),
            _ => {}
        }
        let details = Details::first(widget, &self.model);
        let graphics = self.graphics.clone();
        let place = (middle, panel::above_bar(&screen));
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.panel = Some(panel);
        Ok(())
    }

    fn screen_with_pointer(&self) -> Option<Screen> {
        let cursor = system::cursor()?;
        let holds = |screen: &&Screen| {
            let rect = screen.rect;
            (rect.left..rect.right).contains(&cursor.x)
                && (rect.top..rect.bottom).contains(&cursor.y)
        };
        self.screens.iter().find(holds).copied()
    }

    /// Opens on the screen with the pointer.
    fn open_from_keyboard(&mut self, widget: Widget) -> Result<()> {
        let screen = self.screen_with_pointer();
        let index = self.bars.iter().position(|bar| Some(bar.screen) == screen);
        let Some(index) = index else {
            return Ok(());
        };
        let middle = self.bars[index].middle_of(Kind::Widget(widget));
        self.toggle_panel(index, widget, middle)
    }

    fn pinned(&self, number: u64) -> Option<&Program> {
        let mut pins = self.model.settings.bar_pins.iter();
        pins.find(|app| bar::pin_number(app) == number)
    }

    fn click_in_panel(&mut self, key: tray::Key, click: Click) -> Result<()> {
        let Some(panel) = &mut self.panel else {
            return Ok(());
        };
        panel.wait_for_program();
        tray::click(key, click, panel.place_of(&Action::Tray(key)))
    }

    /// The menu of the bar or of a program on it.
    fn show_menu(&mut self, index: usize, kind: Option<Kind>) -> Result<()> {
        let bar = &self.bars[index];
        let screen = bar.screen;
        let rows = match kind {
            Some(Kind::App(window)) => {
                let owner = bar.owner_of(window);
                let mut rows = self.program_rows(self.program(&owner), &owner.id);
                rows.push(Row::Choice(Choice::CloseWindow(window)));
                rows
            }
            Some(Kind::Pinned(number)) => {
                let Some(app) = self.pinned(number).cloned() else {
                    return Ok(());
                };
                let id = app.id().unwrap_or_default().to_string();
                self.program_rows(app, &id)
            }
            _ => self.bar_rows(),
        };
        self.panel.take_if(|panel| !panel.is_window());
        self.open_menu_at_pointer(screen, rows)
    }

    fn bar_rows(&self) -> Vec<Row> {
        let settings = &self.model.settings;
        let mut rows = Vec::new();
        if settings.profiles.len() > 1 {
            rows.push(Row::Heading("Profil".into()));
            for (index, profile) in settings.profiles.iter().enumerate() {
                rows.push(Row::Choice(Choice::Profile {
                    index,
                    name: profile.name.clone(),
                    used: index == settings.profile,
                }));
            }
            rows.push(Row::Line);
        }
        rows.extend([Choice::Settings, Choice::Quit].map(Row::Choice));
        rows
    }

    /// A small menu above the button in Start, as in Windows.
    fn show_ways_to_leave(&mut self) -> Result<()> {
        let Some(panel) = &self.panel else {
            return Ok(());
        };
        let Some(button) = panel.place_of(&Action::ShowWaysToLeave) else {
            return Ok(());
        };
        let ways = [
            Leave::Sleep,
            Leave::SignOut,
            Leave::Restart,
            Leave::ShutDown,
        ];
        let screen = panel.screen;
        let place = (
            (button.left + button.right) / 2,
            button.top - screen.pixels(6.0),
        );
        let rows = ways.map(|way| Row::Choice(Choice::Leave(way)));
        self.open_menu(screen, rows.into(), place)
    }

    /// What the program offers, as on the Windows taskbar.
    fn program_rows(&self, app: Program, id: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        if !id.is_empty() {
            match jump_list::read(id) {
                Ok(sections) => {
                    for section in sections {
                        rows.push(Row::Heading(section.name));
                        let entries = section.entries.into_iter().map(Choice::Open);
                        rows.extend(entries.map(Row::Choice));
                    }
                }
                Err(error) => {
                    let text = format!("Nabídka se nenačetla: {}", error.message());
                    rows.push(Row::Heading(text));
                }
            }
            if !rows.is_empty() {
                rows.push(Row::Line);
            }
        }
        // Nothing can be done with a program that hides its file.
        if !app.path.is_empty() {
            rows.push(Row::Choice(Choice::Launch(app.clone())));
            rows.push(Row::Choice(self.pin_to_bar(app)));
        }
        rows
    }

    /// The menu of a program in Start.
    fn show_program_menu(&mut self, path: &str) -> Result<()> {
        let Some(screen) = self.panel.as_ref().map(|panel| panel.screen) else {
            return Ok(());
        };
        let id = path.strip_prefix(APPS_FOLDER).unwrap_or_default().into();
        let path = path.to_string();
        let app = self.program(&Owner { path, id });
        let in_start = if self.model.settings.pinned.contains(&app) {
            Choice::UnpinFromStart(app.clone())
        } else {
            Choice::PinToStart(app.clone())
        };
        let choices = [in_start, self.pin_to_bar(app)];
        self.open_menu_at_pointer(screen, choices.map(Row::Choice).into())
    }

    fn pin_to_bar(&self, app: Program) -> Choice {
        if self.model.settings.bar_pins.contains(&app) {
            Choice::UnpinFromBar(app)
        } else {
            Choice::PinToBar(app)
        }
    }

    fn open_menu_at_pointer(&mut self, screen: Screen, rows: Vec<Row>) -> Result<()> {
        // Without a pointer there was no click.
        let Some(cursor) = system::cursor() else {
            return Ok(());
        };
        let bottom = cursor.y.min(panel::above_bar(&screen));
        self.open_menu(screen, rows, (cursor.x, bottom))
    }

    /// The menu ends at the `place`: its middle and its lower edge.
    fn open_menu(&mut self, screen: Screen, rows: Vec<Row>, place: (i32, i32)) -> Result<()> {
        let details = Details::Menu(rows);
        let graphics = self.graphics.clone();
        let widget = Widget::Menu;
        let menu = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.menu = Some(menu);
        Ok(())
    }

    fn choose(&mut self, choice: Choice, screen: Screen) -> Result<()> {
        let settings = &mut self.model.settings;
        match choice {
            Choice::Open(entry) => {
                self.panel = None;
                entry.open()?;
            }
            Choice::Launch(app) => {
                self.panel = None;
                system::open(&app.path);
            }
            Choice::PinToBar(app) => settings.bar_pins.push(app),
            Choice::UnpinFromBar(app) => settings.bar_pins.retain(|pinned| *pinned != app),
            Choice::PinToStart(app) => settings.pinned.push(app),
            Choice::UnpinFromStart(app) => settings.pinned.retain(|pinned| *pinned != app),
            Choice::CloseWindow(window) => windows_list::close(window),
            Choice::Leave(how) => {
                self.panel = None;
                return system::leave(how);
            }
            Choice::Profile { index, .. } => return self.use_profile(index),
            Choice::City => {
                let middle = (screen.rect.left + screen.rect.right) / 2;
                return self.open_panel(screen, Widget::Weather, middle);
            }
            Choice::FirstSize(kind) => {
                let mut widgets = self.widgets.iter_mut();
                if let Some(widget) = widgets.find(|widget| widget.kind == kind) {
                    widget.use_first_size(&self.model)?;
                }
                return self.arrange_widgets();
            }
            Choice::Align(kind, side) => return self.align_widget(kind, side),
            Choice::WidgetSettings => {
                self.open_panel(screen, Widget::Settings, 0)?;
                if let Some(panel) = &mut self.panel {
                    panel.state.details = Details::Page(Page::Desktop);
                    panel.rebuild(&self.model)?;
                }
                return Ok(());
            }
            Choice::HideWidget(kind) => {
                return self.try_to_perform(Action::ToggleDesktop(kind));
            }
            Choice::Settings => return self.open_panel(screen, Widget::Settings, 0),
            Choice::Quit => unsafe { PostQuitMessage(0) },
        }
        self.model.settings.save()
    }

    /// The program that the window belongs to.
    fn program(&self, owner: &Owner) -> Program {
        let settings = &self.model.settings;
        let installed = &self.model.installed.apps;
        let known = settings.bar_pins.iter().chain(&settings.pinned);
        let mut all = known.chain(installed.iter());
        if let Some(app) = all.find(|app| app.owns(owner, installed)) {
            return app.clone();
        }
        let path = &owner.path;
        let name = path.rsplit('\\').next().unwrap_or(path);
        Program {
            name: name.trim_end_matches(".exe").to_string(),
            path: path.clone(),
            exe: path.clone(),
        }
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

fn middle_above_bar(screen: &Screen) -> (i32, i32) {
    let middle = (screen.rect.left + screen.rect.right) / 2;
    (middle, panel::above_bar(screen))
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
