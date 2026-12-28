//! Ties it together: one bar per screen, at most one open panel, and the main loop.

use crate::apps::{self, App as Program, Apps};
use crate::bar::{self, Bar, Kind, Widget};
use crate::clipboard::{self, Clipboard};
use crate::desktop;
use crate::graphics::{Graphics, Palette};
use crate::media::Media;
use crate::model::Model;
use crate::notifications::Center;
use crate::panel::Panel;
use crate::planner::{Planner, Timer};
use crate::processes::Processes;
use crate::screens::{self, Screen};
use crate::settings::{Meter, Placed, Settings};
use crate::stats::Loads;
use crate::status::Status;
use crate::taskbar_pins;
use crate::tray::{self, Click, Tray};
use crate::update::{self, Update, Updates};
use crate::views::{Action, Details, State, Tab};
use crate::wallpaper::{self, Wallpaper};
use crate::weather::Forecast;
use crate::{autostart, keys, network, sound, system, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result};

const FRAME_MS: u32 = 16;
const POLL_MS: u32 = 200;
/// Processor load, networks and similar are read on every fifth poll.
const POLLS_PER_READING: u32 = 5;
/// How long a notice stays: 10 seconds.
const NOTICE_POLLS: u32 = 50;
/// How long to wait for the window to paste into: half a second.
const PASTE_FRAMES: u32 = 30;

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
    updating: bool,
    polls: u32,
    screens: Vec<Screen>,
    bars: Vec<Bar>,
    widgets: Vec<desktop::Widget>,
    panel: Option<Panel>,
    /// A notice and the polls until it goes away.
    notice: Option<(Panel, u32)>,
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
        keys::enable(settings.take_keys);
        keys::start();
        Ok(Self {
            graphics: Rc::new(Graphics::new(Palette::read(settings.theme)?)?),
            forecast: Forecast::start(settings.city.clone()),
            model: Model {
                settings,
                status: Status::read(&mut loads, &media)?,
                tray: Vec::new(),
                clipboard: clipboard.entries.clone(),
                weather: Default::default(),
                planner: Planner::load()?,
                timer: None,
                notifications: Default::default(),
                installed: apps.get(),
                recent: Vec::new(),
                autostart: autostart::is_on(),
                update: Update::Checking,
                usage: Vec::new(),
            },
            clipboard,
            center: Center::start(),
            apps,
            updates: Updates::start(),
            processes: Processes::default(),
            tray: Tray::new()?,
            media,
            loads,
            updating: false,
            polls: 0,
            screens: Vec::new(),
            bars: Vec::new(),
            widgets: Vec::new(),
            panel: None,
            notice: None,
            paste: None,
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
                    // Key presses also arrive as the letters they write.
                    let _ = TranslateMessage(&msg);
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
            self.model.status = Status::read(&mut self.loads, &self.media)?;
            self.read_usage()?;
            self.follow_colors()?;
        } else {
            self.model.status.refresh_quick(&self.media);
        }
        self.model.tray = self.tray.icons();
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
        }
        for widget in &mut self.widgets {
            widget.update(&windows, &self.model, changed)?;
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

    /// Finds out which programs are behind the opened meter.
    fn read_usage(&mut self) -> Result<()> {
        let state = self.panel.as_ref().map(|panel| &panel.state.details);
        if let Some(Details::Meter(meter)) = state
            && *meter != Meter::Download
        {
            let shares = &self.loads.graphics_shares;
            self.model.usage = self.processes.top(*meter, shares)?;
        }
        Ok(())
    }

    /// Waits until the user is not in the middle of something.
    fn follow_updates(&mut self) -> Result<()> {
        self.model.update = self.updates.get();
        if let Update::Ready(installer) = &self.model.update
            && self.model.settings.update
            && !self.updating
            && self.panel.is_none()
        {
            self.updating = true;
            if let Err(error) = update::install(installer) {
                self.notify(format!("Aktualizace se nespustila: {error}"))?;
            }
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
        // Without a screen there is nobody to tell.
        if let Some(&screen) = self.screens.first() {
            system::sound_alert();
            let middle = (screen.rect.left + screen.rect.right) / 2;
            let details = Details::Notice(text);
            let graphics = self.graphics.clone();
            let widget = Widget::Notice;
            let panel = Panel::open(graphics, screen, widget, middle, details, &self.model)?;
            self.notice = Some((panel, NOTICE_POLLS));
        }
        Ok(())
    }

    /// Light or dark look and the accent colour can change in Windows any time.
    fn follow_colors(&mut self) -> Result<()> {
        let palette = Palette::read(self.model.settings.theme)?;
        if palette != self.graphics.palette.replace(palette) {
            self.bars.iter_mut().for_each(Bar::refresh);
            self.widgets.iter_mut().for_each(desktop::Widget::refresh);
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
            self.rebuild_widgets()?;
        }
        Ok(())
    }

    fn animate(&mut self) -> Result<()> {
        for bar in &mut self.bars {
            let in_use = self
                .panel
                .as_ref()
                .is_some_and(|panel| panel.keeps_bar(&bar.screen));
            bar.animate(&self.model, in_use)?;
        }
        if self.panel.as_ref().is_some_and(Panel::is_abandoned) {
            self.panel = None;
        }
        for widget in &mut self.widgets {
            widget.animate()?;
        }
        self.paste_when_ready();
        if let Some((notice, _)) = &mut self.notice {
            notice.animate()?;
        }
        match &mut self.panel {
            Some(panel) => panel.animate(),
            None => Ok(()),
        }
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
        }
        if msg.hwnd.is_invalid() {
            return match msg.message {
                keys::OPEN_START => self.open_from_keyboard(Widget::Start),
                keys::OPEN_CLIPBOARD => self.open_from_keyboard(Widget::Clipboard),
                _ => Ok(()),
            };
        }
        if let Some((notice, _)) = &self.notice
            && notice.hwnd == msg.hwnd
        {
            // Its only button closes it, so a click anywhere does the same.
            if msg.message == WM_LBUTTONUP {
                self.notice = None;
            }
            return Ok(());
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

    fn handle_bar(&mut self, index: usize, msg: &MSG) -> Result<()> {
        let bar = &mut self.bars[index];
        let (x, _) = point(msg.lParam);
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
                Some(Kind::Widget(widget)) => {
                    let middle = bar.middle_of(Kind::Widget(widget));
                    self.toggle_panel(index, widget, middle)?;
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

    fn handle_widget(&mut self, index: usize, msg: &MSG) -> Result<()> {
        let widget = &mut self.widgets[index];
        let point = point(msg.lParam);
        match msg.message {
            WM_MOUSEMOVE => widget.mouse_move(point),
            WM_MOUSELEAVE => widget.mouse_leave(),
            WM_LBUTTONDOWN => widget.mouse_down(point),
            WM_LBUTTONUP => match widget.mouse_up(point) {
                desktop::Click::Moved(position) => {
                    let kind = widget.kind;
                    let mut desktop = self.model.settings.desktop.iter_mut();
                    if let Some(placed) = desktop.find(|placed| placed.kind == kind) {
                        placed.position = Some(position);
                    }
                    self.model.settings.save()?;
                }
                desktop::Click::On(Some(action)) => self.perform(action)?,
                desktop::Click::On(None) => {}
            },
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
            WM_RBUTTONUP => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => tray::click(key, Click::Right)?,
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
            Action::Volume | Action::AppVolume(_) => {}
            Action::ToggleMute => {
                // Fails only if the device was unplugged just now.
                let _ = sound::toggle_mute();
            }
            Action::Connect(profile) => network::connect(&profile),
            Action::Open(target) => system::open(&target),
            Action::Media(command) => self.media.send(command),
            Action::Tray(key) => tray::click(key, Click::Left)?,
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
                keys::enable(self.model.settings.take_keys);
                self.rebuild_bars()?;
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
                    let position = None;
                    desktop.push(Placed { kind, position });
                }
                self.model.settings.save()?;
                self.rebuild_widgets()?;
            }
            Action::SetWallpaper(wallpaper) => self.set_wallpaper(wallpaper)?,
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
        Ok(())
    }

    fn set_wallpaper(&mut self, chosen: Option<Wallpaper>) -> Result<()> {
        let settings = &mut self.model.settings;
        match chosen {
            Some(chosen) => {
                if settings.wallpaper.is_none() {
                    settings.original_wallpaper = Some(wallpaper::current()?);
                }
                // The largest screen decides, smaller ones scale the picture.
                let sizes = self.screens.iter().map(|screen| {
                    let rect = screen.rect;
                    (rect.right - rect.left, rect.bottom - rect.top)
                });
                if let Some((width, height)) = sizes.max_by_key(|(width, _)| *width) {
                    chosen.use_on_desktop(width as usize, height as usize);
                }
            }
            None => {
                if let Some(original) = settings.original_wallpaper.take() {
                    wallpaper::set(&original)?;
                }
            }
        }
        settings.wallpaper = chosen;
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
            Widget::System => self.model.usage.clear(),
            _ => {}
        }
        let details = Details::first(widget, &self.model);
        let graphics = self.graphics.clone();
        let panel = Panel::open(graphics, screen, widget, middle, details, &self.model)?;
        self.panel = Some(panel);
        Ok(())
    }

    /// Opens on the screen with the pointer.
    fn open_from_keyboard(&mut self, widget: Widget) -> Result<()> {
        let index = self.bars.iter().position(|bar| {
            let rect = bar.screen.rect;
            system::cursor().is_some_and(|cursor| {
                (rect.left..rect.right).contains(&cursor.x)
                    && (rect.top..rect.bottom).contains(&cursor.y)
            })
        });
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

    fn show_menu(&mut self, index: usize, kind: Option<Kind>) -> Result<()> {
        let bar = &self.bars[index];
        let (hwnd, screen) = (bar.hwnd, bar.screen);
        let mut entries = Vec::new();
        let app = match kind {
            Some(Kind::App(window)) => {
                entries.push((Choice::CloseWindow(window), "Zavřít okno"));
                Some(self.program(bar.path_of(window)))
            }
            Some(Kind::Pinned(number)) => self.pinned(number).cloned(),
            _ => None,
        };
        if let Some(app) = app.filter(|app| !app.path.is_empty()) {
            let pinned = self.model.settings.bar_pins.contains(&app);
            let name = if pinned {
                "Odepnout z lišty"
            } else {
                "Připnout na lištu"
            };
            entries.insert(0, (Choice::PinToBar(app), name));
        }
        entries.push((Choice::Settings, "Nastavení"));
        entries.push((Choice::Quit, "Ukončit ListaUI"));
        match choose_from_menu(hwnd, entries)? {
            Some(Choice::Settings) => self.open_panel(screen, Widget::Settings, 0)?,
            Some(choice) => self.choose(choice)?,
            None => {}
        }
        Ok(())
    }

    /// The menu of a program in Start.
    fn show_program_menu(&mut self, path: &str) -> Result<()> {
        let Some(hwnd) = self.panel.as_ref().map(|panel| panel.hwnd) else {
            return Ok(());
        };
        let app = self.program(path);
        let settings = &self.model.settings;
        let in_start = if settings.pinned.contains(&app) {
            "Odepnout ze Startu"
        } else {
            "Připnout do Startu"
        };
        let on_bar = if settings.bar_pins.contains(&app) {
            "Odepnout z lišty"
        } else {
            "Připnout na lištu"
        };
        let entries = vec![
            (Choice::PinToStart(app.clone()), in_start),
            (Choice::PinToBar(app), on_bar),
        ];
        if let Some(choice) = choose_from_menu(hwnd, entries)? {
            self.choose(choice)?;
        }
        self.rebuild_panel()
    }

    fn choose(&mut self, choice: Choice) -> Result<()> {
        let settings = &mut self.model.settings;
        match choice {
            Choice::PinToBar(app) => toggle(&mut settings.bar_pins, app),
            Choice::PinToStart(app) => toggle(&mut settings.pinned, app),
            Choice::CloseWindow(window) => windows_list::close(window),
            Choice::Quit => unsafe { PostQuitMessage(0) },
            Choice::Settings => {}
        }
        self.model.settings.save()
    }

    /// The program behind a path of its window or its entry in Start.
    fn program(&self, path: &str) -> Program {
        let settings = &self.model.settings;
        let known = settings.bar_pins.iter().chain(&settings.pinned);
        let mut all = known.chain(self.model.installed.apps.iter());
        if let Some(app) = all.find(|app| app.owns(path)) {
            return app.clone();
        }
        let name = path.rsplit('\\').next().unwrap_or(path);
        Program {
            name: name.trim_end_matches(".exe").to_string(),
            path: path.to_string(),
            exe: path.to_string(),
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

fn toggle(pins: &mut Vec<Program>, app: Program) {
    match pins.iter().position(|pinned| *pinned == app) {
        Some(index) => {
            pins.remove(index);
        }
        None => pins.push(app),
    }
}

/// What the menus offer.
enum Choice {
    PinToBar(Program),
    PinToStart(Program),
    CloseWindow(HWND),
    Settings,
    Quit,
}

/// Returns None when the user chose nothing.
fn choose_from_menu(hwnd: HWND, mut entries: Vec<(Choice, &str)>) -> Result<Option<Choice>> {
    unsafe {
        let menu = CreatePopupMenu()?;
        for (index, (_, name)) in entries.iter().enumerate() {
            AppendMenuW(menu, MF_STRING, index + 1, &HSTRING::from(*name))?;
        }
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        // Without this the menu would not close when clicking elsewhere.
        system::bring_to_front(hwnd);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN;
        let choice = TrackPopupMenu(menu, flags, cursor.x, cursor.y, None, hwnd, None);
        DestroyMenu(menu)?;
        // Zero means nothing.
        Ok((choice.0 > 0).then(|| entries.swap_remove(choice.0 as usize - 1).0))
    }
}
