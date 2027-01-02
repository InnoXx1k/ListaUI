//! Ties it together: one bar per screen, at most one open panel, and the main loop.

use crate::apps::{self, APPS_FOLDER, App as Program, Apps, Owner};
use crate::bar::{self, Bar, Kind, Widget};
use crate::bin::Bin;
use crate::brightness::Brightness;
use crate::call::Call;
use crate::clipboard::{self, Clipboard, Content};
use crate::desktop::{self, Placement};
use crate::dialogs::{Dialogs, Question};
use crate::downloads::Downloads;
use crate::dragging::{self, Event};
use crate::field::Field;
use crate::fox::{Fox, Perch};
use crate::graphics::{self, Font, Graphics};
use crate::island::{self, Island, Shown, Topics};
use crate::keys::Keys;
use crate::lang::{fill, t};
use crate::layouts::{self, Arranger, Layout};
use crate::live::Snowfall;
use crate::media::{Command, Media};
use crate::model::Model;
use crate::notifications::{Center, Notification};
use crate::panel::{Panel, Place};
use crate::photos::Photos;
use crate::picker::Picker;
use crate::planner::{Planned, Planner, Timer};
use crate::pointer::{self, Pointer};
use crate::processes::Processes;
use crate::quick::{Part, Quick};
use crate::rates::Exchange;
use crate::screen_time::{self, ScreenTime, Watch};
use crate::screens::{self, Screen};
use crate::settings::{
    BarSpot, Countdown, DesktopWidget, Does, Glide, ISLAND_AT, IslandPlace, Meter, Placed, Profile,
    Settings, Side, Speed, Topic, WidgetLook,
};
use crate::shelf::Shelf;
use crate::sound::Output;
use crate::spectrum::Spectrum;
use crate::stats::Loads;
use crate::status::Status;
use crate::system::Leave;
use crate::taskband::{self, Taskband};
use crate::taskbar_pins;
use crate::tint::{CoverTint, Tint};
use crate::tray::{self, Click, Tray};
use crate::update::{Update, Updates};
use crate::views::menu::{Choice, Row, island_rows, part_rows, pauses};
use crate::views::notifications::Pause;
use crate::views::{Action, Details, Page, Slide, State, Switch, Tab, quick, search, tips};
use crate::wallpaper::{self, Motif, Wallpaper};
use crate::weather::Forecast;
use crate::windows_list::Window;
use crate::{
    autostart, backup, calc, crash, custom, desktop_menu, focus, jump_list, keyboard, keys, lang,
    network, peek, privacy, share, sound, system, temperature, views, window, windows_list,
};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_SHIFT,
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
/// How long the news after an update stay: 20 seconds.
const NEWS_POLLS: u32 = 100;
/// How long a notification stays: 6 seconds.
const BANNER_POLLS: u32 = 30;
/// Older notifications do not pop up any more, in seconds.
const BANNER_AGE: u64 = 30;
const MOST_BANNERS: usize = 3;
/// How long the pointer waits over a button before it is explained: 0.6 s.
const FRAMES_TO_TIP: u32 = 38;
/// How many changes of the settings can be taken back.
const MOST_CHANGES: usize = 20;
/// How long to wait for the window to paste into: half a second.
const PASTE_FRAMES: u32 = 30;
/// How long the pointer waits over a button before a preview opens: 0.4 s.
const FRAMES_TO_PREVIEW: u32 = 25;
/// Time to move the pointer from the button to the preview.
const FRAMES_TO_LEAVE: u32 = 18;
/// How long a changed volume or brightness is shown: 1.6 seconds.
const INDICATOR_POLLS: u32 = 8;
/// How long something removed can be taken back, also under the pointer.
const OFFER: Duration = Duration::from_secs(5);
/// How long the indicator of Windows has to appear, so that it can be hidden.
const HIDING_FRAMES: u32 = 40;

/// What was before the user removed something.
enum Lost {
    Settings(Box<Settings>),
    Planner(Planner),
    Notifications(Vec<u32>),
}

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
    /// Goes before the window that it writes to.
    _taskband: Taskband,
    tray: Tray,
    exchange: Exchange,
    dialogs: Dialogs,
    bin: Bin,
    photos: Photos,
    spectrum: Spectrum,
    snowfall: Snowfall,
    picker: Option<Picker>,
    pointer: Pointer,
    call: Call,
    /// The light of our wallpaper.
    /// The last one that our settings asked for.
    wallpaper: Option<Wallpaper>,
    /// The installer is running and will close the bar.
    update_offered: bool,
    /// The button of the mouse is still down after a double click on an icon.
    double_click: bool,
    polls: u32,
    frames: u32,
    screens: Vec<Screen>,
    bars: Vec<Bar>,
    /// One above each bar, none when it is turned off.
    islands: Vec<Island>,
    topics: Topics,
    /// On the first screen.
    privacy: privacy::Watch,
    fox: Option<Fox>,
    /// What the fox says and the polls until it stops.
    speech: Option<(Panel, u32)>,
    /// A window dropped into the island and the frames until it gets small.
    dropped: Option<(HWND, u32)>,
    /// The user holds it over the island.
    held_window: Option<HWND>,
    widgets: Vec<desktop::Widget>,
    panel: Option<Panel>,
    /// List next to the panel, opened by an arrow in it.
    side: Option<Panel>,
    /// The user works in the list and not in the panel.
    in_side: bool,
    menu: Option<Panel>,
    /// Number of the desktop widget whose menu was opened last.
    menu_widget: Option<usize>,
    /// A notice and the polls until it goes away.
    notice: Option<(Panel, u32)>,
    /// Volume or brightness and the polls until it goes away.
    indicator: Option<(Panel, u32)>,
    /// Offers what was just removed, since when.
    removed: Option<(Panel, Instant)>,
    lost: Option<Lost>,
    /// Notifications that the user has removed, Windows may still have them.
    dismissed: Vec<u32>,
    /// Frames in which the indicator of Windows is being hidden.
    hiding_frames: u32,
    /// Notifications that have just come, and the polls until they go away.
    banner: Option<(Panel, u32)>,
    /// Notifications that Windows had the last time.
    known_notifications: Vec<u32>,
    /// What is under the pointer.
    tip: Option<Tip>,
    /// Settings before the last changes, for taking them back.
    changes: Vec<Settings>,
    /// Settings when the user pressed the button of the mouse.
    pressed_settings: Option<Settings>,
    preview: Option<Preview>,
    /// Window whose button is under the pointer, and for how many frames.
    hovered: Option<(HWND, u32)>,
    /// Alt+Tab is held and this is on the screen.
    switcher: Option<Panel>,
    brightness: Brightness,
    quick: Quick,
    tint: Tint,
    cover_tint: CoverTint,
    /// Something covers a whole screen, so the bar saves power.
    gaming: bool,
    /// Window to paste into once it is active, and the frames left for that.
    paste: Option<(HWND, u32)>,
    /// A layout whose programs are starting.
    arranger: Option<Arranger>,
    /// The profile whose program runs; None before the first look.
    triggered: Option<Option<usize>>,
    /// Where the mouse is held without moving, and for how many frames.
    held: Option<(HWND, POINT, u32)>,
    /// Where the last menu was, its panels open there.
    menu_place: Option<Place>,
    /// The battery feeds the computer and the user wants to save it.
    saving: bool,
    downloads: Downloads,
    watch: Watch,
    /// Numbers in the corner of a game.
    overlay: Option<Panel>,
    /// Preview of the file selected in Explorer.
    peek: Option<Panel>,
}

/// Pictures of the windows of one button.
struct Preview {
    panel: Panel,
    /// Opened by a click, another one closes it.
    asked: bool,
    /// Frames since the pointer left it.
    left: u32,
}

impl Preview {
    fn windows(&self) -> &[Window] {
        match &self.panel.state.details {
            Details::Preview { windows, .. } => windows,
            _ => unreachable!("a preview shows windows"),
        }
    }

    fn shows(&self, window: HWND) -> bool {
        self.windows().iter().any(|shown| shown.hwnd == window)
    }
}

/// Explains what is under the pointer once it rests there.
struct Tip {
    place: Place,
    text: String,
    /// Frames without a move to something else.
    frames: u32,
    panel: Option<Panel>,
}

impl App {
    pub fn new() -> Result<Self> {
        let media = Media::start();
        let mut loads = Loads::new();
        let mut settings = Settings::load()?;
        // Older versions had no guide, but they took over the pinned apps.
        settings.guide_seen |= settings.took_pins;
        settings.add_news();
        system::free_taskbar_space(&mut settings)?;
        lang::choose(settings.language);
        desktop_menu::add()?;
        custom::choose(&settings.custom);
        let clipboard = Clipboard::load()?;
        let tray = Tray::new()?;
        let apps = Apps::default();
        apps.refresh();
        keys::enable(&settings);
        keys::start();
        let mut tint = Tint::default();
        let hue = settings.wallpaper_colors.then(|| tint.hue()).flatten();
        bar::set_speed(settings.speed);
        Ok(Self {
            graphics: Rc::new(Graphics::new(graphics::palette(&settings, hue, None)?)?),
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
                planned: None,
                sensors: Vec::new(),
                microphone_muted: false,
                recording: None,
                bin: Default::default(),
                windows: Vec::new(),
                notifications: Default::default(),
                installed: apps.get(),
                marks: Vec::new(),
                slots: Vec::new(),
                shelf: Shelf::load()?,
                keyboard: None,
                awake: false,
                playing: false,
                rates: Default::default(),
                photo: None,
                spectrum: Vec::new(),
                recent: Vec::new(),
                autostart: autostart::is_on(),
                update: Update::Unknown,
                usage: Vec::new(),
                can_undo: false,
                editing: false,
                temperature: None,
                time: ScreenTime::load()?,
                downloads: None,
            },
            clipboard,
            center: Center::start(),
            apps,
            updates: Updates::new(),
            processes: Processes::default(),
            _taskband: Taskband::new(&tray)?,
            tray,
            exchange: Exchange::default(),
            dialogs: Dialogs::default(),
            bin: Bin::start(),
            photos: Photos::default(),
            spectrum: Spectrum::default(),
            snowfall: Snowfall::default(),
            picker: None,
            pointer: Pointer::start(),
            call: Call::start(),
            wallpaper: None,
            media,
            loads,
            update_offered: false,
            double_click: false,
            polls: 0,
            frames: 0,
            screens: Vec::new(),
            bars: Vec::new(),
            islands: Vec::new(),
            topics: Topics::default(),
            privacy: privacy::Watch::start(),
            fox: None,
            speech: None,
            dropped: None,
            held_window: None,
            widgets: Vec::new(),
            panel: None,
            side: None,
            in_side: false,
            menu: None,
            menu_widget: None,
            notice: None,
            indicator: None,
            removed: None,
            lost: None,
            dismissed: Vec::new(),
            hiding_frames: 0,
            banner: None,
            known_notifications: Vec::new(),
            tip: None,
            changes: Vec::new(),
            pressed_settings: None,
            preview: None,
            hovered: None,
            switcher: None,
            brightness: Brightness::start(),
            quick: Quick::start(),
            tint,
            cover_tint: CoverTint::default(),
            gaming: false,
            paste: None,
            arranger: None,
            triggered: None,
            held: None,
            menu_place: None,
            saving: false,
            downloads: Downloads::default(),
            watch: Watch::start(),
            overlay: None,
            peek: None,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        self.poll()?;
        self.welcome()?;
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

    /// The first start shows the guide, the first one after an update tells
    /// about it.
    fn welcome(&mut self) -> Result<()> {
        const VERSION: &str = env!("CARGO_PKG_VERSION");
        let settings = &mut self.model.settings;
        let is_new = settings.version != VERSION;
        let crashed = crash::is_new()?;
        let first = !settings.guide_seen;
        settings.version = VERSION.into();
        settings.guide_seen = true;
        settings.save()?;
        if first && let Some(&screen) = self.screens.first() {
            self.open_panel(screen, Widget::Guide, Place::Center)
        } else if is_new {
            self.show_notice(Details::Updated, NEWS_POLLS)
        } else if crashed {
            self.show_notice(Details::Crashed, NEWS_POLLS)
        } else {
            Ok(())
        }
    }

    /// Compares everything with the current state of Windows.
    fn poll(&mut self) -> Result<()> {
        system::hide_taskbars();
        self.follow_screens()?;

        self.tray.stay_first();

        let covered = self.screens.iter().any(system::is_covered);
        self.gaming = self.model.playing || self.model.settings.game_mode && covered;
        let before = self.model.clone();
        // Nobody watches the numbers during a game, unless they are over it.
        let rarely = match (self.gaming, self.saving) {
            _ if self.overlay.is_some() => 1,
            (true, _) => 5,
            (false, true) => 3,
            (false, false) => 1,
        };
        let reading = self.polls.is_multiple_of(POLLS_PER_READING * rarely);
        self.polls += 1;
        if reading {
            self.model.status = Status::read(&mut self.loads, &self.media)?;
            self.keep_silence();
            self.model.sensors = self.privacy.read(&self.model.installed.apps);
            // Fails on a computer without a microphone.
            self.model.microphone_muted = matches!(sound::is_microphone_on(), Ok(false));
            self.read_usage()?;
            self.follow_time_spent()?;
            self.follow_power();
            self.follow_colors()?;
            self.follow_taskbar()?;
            self.follow_wallpaper()?;
            self.follow_profiles()?;
            // Buttons on the bar can wait longer than an open panel.
            let on_bar = self.polls % 50 == 1;
            if on_bar || self.panels().any(Panel::shows_quick) {
                self.quick.refresh();
            }
        } else {
            self.model.status.refresh_quick(&self.media);
        }
        self.model.tray = self.tray.icons();
        self.model.marks = taskband::marks();
        self.model.keyboard = keyboard::language();
        self.model.rates = self.exchange.get();
        self.model.bin = self.bin.get();
        if let Some(error) = self.bin.take_error() {
            self.notify(fill(t("Nepovedlo se: {}"), &[&error]))?;
        }
        self.model.photo = self.photos.current(self.model.settings.photos.as_ref());
        self.take_answers()?;
        self.model.quick = self.quick.get();
        self.follow_focus()?;
        self.model.brightness = self.brightness.get();
        self.clipboard.poll()?;
        self.model.clipboard.clone_from(&self.clipboard.entries);
        self.model.weather = self.forecast.weather();
        self.read_notifications();
        self.follow_notifications()?;
        self.model.installed = self.apps.get();
        self.take_pins()?;
        self.follow_time()?;
        self.follow_updates()?;
        self.follow_layout()?;
        self.model.downloads = self.downloads.get();
        self.follow_overlay()?;
        self.follow_peek()?;
        let changed = self.model != before;
        self.follow_island()?;
        self.follow_pointer();

        let windows = windows_list::open_windows()?;
        self.follow_fox(&windows)?;
        for bar in &mut self.bars {
            bar.update(&windows, &self.model, changed)?;
            if self.gaming {
                bar.jump(&self.model)?;
            }
        }
        for widget in &mut self.widgets {
            let raised = widget.raised;
            widget.update(&windows, &self.model, changed, self.gaming)?;
            if let Some(fox) = self.fox.as_ref().filter(|_| widget.raised && !raised) {
                fox.come_forward()?;
            }
        }
        self.snowfall.update(
            &self.screens,
            &windows,
            &self.model,
            self.gaming || self.saving,
        )?;
        if let Some((_, polls)) = &mut self.indicator {
            *polls -= 1;
            if *polls == 0 {
                self.indicator = None;
            }
        }
        if matches!(&self.removed, Some((_, opened)) if opened.elapsed() >= OFFER) {
            self.forget_removed();
        }
        for panel in self.panel.iter_mut().chain(&mut self.side) {
            if reading {
                panel.reload(&self.model)?;
            } else if changed {
                panel.rebuild(&self.model)?;
            }
        }
        Ok(())
    }

    /// Counts the time in the active program and the played songs.
    fn follow_time_spent(&mut self) -> Result<()> {
        /// How often it is saved, in seconds.
        const SAVED: u32 = 60;
        let seconds = self.watch.seconds();
        if !self.model.settings.screen_time || seconds == 0 {
            return Ok(());
        }
        let track = self
            .model
            .status
            .track()
            .cloned()
            .filter(|track| track.playing);
        if let Some(track) = &track {
            self.model.time.listen(track, seconds);
        }
        let window = unsafe { GetForegroundWindow() };
        // Who watches a video does not touch anything.
        let away = screen_time::is_idle() && track.is_none();
        if !away && windows_list::belongs_on_bar(window) {
            let app = self.program(&windows_list::owner(window));
            if !app.name.is_empty() && windows_list::process(window) != std::process::id() {
                self.model.time.work(&app, seconds);
            }
        }
        if self.polls.is_multiple_of(SAVED * 1000 / POLL_MS) {
            self.model.time.save()?;
        }
        Ok(())
    }

    /// Without the charger nothing moves.
    fn follow_power(&mut self) {
        let battery = self.model.status.battery;
        let saving =
            self.model.settings.save_power && battery.is_some_and(|battery| battery.saving);
        if self.saving != saving {
            self.saving = saving;
            self.use_speed();
        }
    }

    fn use_speed(&self) {
        let speed = self.model.settings.speed;
        bar::set_speed(if self.saving { Speed::None } else { speed });
    }

    /// The pointer lives on its own thread and only learns what to look like.
    fn follow_pointer(&self) {
        let model = &self.model;
        let settings = &model.settings;
        let still = self.saving || settings.speed == Speed::None;
        let mut listened = model.sensors.iter();
        let listened = listened.any(|one| one.sensor == privacy::Sensor::Microphone);
        let badges = settings.pointer && settings.pointer_badges;
        self.call.want(badges && settings.pointer_calls);
        self.pointer.wish(pointer::Wish {
            on: settings.pointer,
            look: settings.pointer_material,
            palette: self.graphics.palette(),
            glide: if still {
                Glide::None
            } else {
                settings.pointer_feel
            },
            own: (
                settings.pointer_hue,
                settings.pointer_saturation,
                settings.pointer_lightness,
            ),
            amount: settings.pointer_amount,
            exact: settings.pointer_exact,
            dot: settings.pointer_dot,
            bends: settings.pointer_bends,
            drops: settings.pointer_drops,
            clicks: settings.pointer_clicks,
            calm: settings.pointer_calm,
            timer: model
                .timer
                .as_ref()
                .filter(|_| settings.pointer_timer)
                .map(Timer::part_left),
            size: settings.pointer_size,
            shake: settings.pointer_shake,
            badges: settings.pointer_badges,
            muted: model.microphone_muted && listened || self.call.is_muted(),
        });
    }

    /// Numbers over a game, on the same screen.
    fn follow_overlay(&mut self) -> Result<()> {
        let covered = self
            .screens
            .iter()
            .find(|screen| system::is_covered(screen));
        let Some(&screen) = covered.filter(|_| self.model.settings.overlay) else {
            self.overlay = None;
            return Ok(());
        };
        if self.polls.is_multiple_of(POLLS_PER_READING) || self.overlay.is_none() {
            self.model.temperature = temperature::graphics();
        }
        match &mut self.overlay {
            Some(panel) if panel.screen == screen => {
                panel.rebuild(&self.model)?;
                panel.animate()
            }
            _ => {
                let graphics = self.graphics.clone();
                let (widget, place) = (Widget::Overlay, Place::Corner);
                let details = Details::None;
                let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
                self.overlay = Some(panel);
                Ok(())
            }
        }
    }

    /// The preview shows what the user selects by arrows.
    fn follow_peek(&mut self) -> Result<()> {
        let Some(panel) = &mut self.peek else {
            return Ok(());
        };
        let file = if peek::is_in_files() {
            peek::selected().ok()
        } else {
            None
        };
        match file {
            Some(file) => {
                let details = Details::Peek(file);
                if panel.state.details != details {
                    panel.state.details = details;
                    panel.rebuild(&self.model)?;
                }
            }
            None => self.close_peek(),
        }
        Ok(())
    }

    fn close_peek(&mut self) {
        self.peek = None;
        keys::set_peeking(false);
    }

    fn open_peek(&mut self) -> Result<()> {
        // Nothing is selected, or it is no file, such as This PC.
        let (Ok(file), Some(screen)) = (peek::selected(), self.screen_with_pointer()) else {
            return Ok(());
        };
        let graphics = self.graphics.clone();
        let (widget, place) = (Widget::Peek, Place::Center);
        let details = Details::Peek(file);
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.peek = Some(panel);
        keys::set_peeking(true);
        Ok(())
    }

    /// Puts windows of a layout in their places as they open.
    fn follow_layout(&mut self) -> Result<()> {
        if let Some(arranger) = &mut self.arranger {
            let installed = &self.model.installed.apps;
            match arranger.follow(&layouts::others()?, installed) {
                Ok(false) => {}
                Ok(true) => self.arranger = None,
                Err(error) => {
                    self.arranger = None;
                    self.notify_failure(&error)?;
                }
            }
        }
        Ok(())
    }

    /// A profile turns itself on while its program runs. What the user chooses
    /// meanwhile stays.
    fn follow_profiles(&mut self) -> Result<()> {
        let settings = &self.model.settings;
        let waits = |profile: &Profile| profile.full_screen || !profile.apps.is_empty();
        let mut wanted = None;
        if settings.profiles.iter().any(waits) {
            let installed = &self.model.installed.apps;
            let windows = layouts::others()?;
            let covered = self.screens.iter().any(system::is_covered);
            wanted = settings.profiles.iter().position(|profile| {
                let runs = |app: &Program| {
                    let mut windows = windows.iter();
                    windows.any(|(_, owner)| app.owns(owner, installed))
                };
                profile.full_screen && covered || profile.apps.iter().any(runs)
            });
        }
        if self.triggered.replace(wanted) == Some(wanted) {
            return Ok(());
        }
        let used = settings.profile;
        let before = settings.profile_before;
        match wanted {
            Some(index) if index != used => {
                self.use_profile(index)?;
                self.model.settings.profile_before = before.or(Some(used));
                self.model.settings.save()
            }
            Some(_) => Ok(()),
            None => match before {
                Some(before) => self.use_profile(before),
                None => Ok(()),
            },
        }
    }

    fn follow_island(&mut self) -> Result<()> {
        if self.model.settings.island == IslandPlace::Off {
            return Ok(());
        }
        for island in &self.islands {
            island.keep(&mut self.topics);
        }
        self.topics.follow(&self.model);
        self.update_islands()
    }

    fn follow_fox(&mut self, windows: &[HWND]) -> Result<()> {
        /// How long it speaks: 5 seconds.
        const SPEECH: u32 = 25;
        if let Some((_, polls)) = &mut self.speech {
            *polls -= 1;
            if *polls == 0 {
                self.speech = None;
            }
        }
        if !self.model.settings.show_fox {
            self.fox = None;
            return Ok(());
        }
        let Some(bar) = self.bars.first() else {
            return Ok(());
        };
        if self.fox.is_none() {
            self.fox = Some(Fox::new(self.graphics.clone(), bar)?);
        }
        self.give_perches(windows);
        if let Some(fox) = &mut self.fox {
            let covered = self.gaming || system::is_covered(&fox.screen);
            if let Some(text) = fox.follow(&self.model, covered) {
                let size = self.graphics.measure(text, Font::Body, tips::LONGEST)?;
                let text = text.into();
                let details = Details::Tip { text, size };
                let place = Place::Above(fox.rect());
                let graphics = self.graphics.clone();
                let screen = fox.screen;
                let panel =
                    Panel::open(graphics, screen, Widget::Tip, place, details, &self.model)?;
                self.speech = Some((panel, SPEECH));
            }
        }
        Ok(())
    }

    /// The widgets on the screen of the fox that no window covers.
    fn give_perches(&mut self, windows: &[HWND]) {
        let Some(fox) = &mut self.fox else {
            return;
        };
        let (screen, height) = (fox.screen, fox.height());
        let windows = windows_list::places(windows);
        let perches = self
            .widgets
            .iter()
            .filter(|widget| widget.screen == screen)
            .map(|widget| Perch::new(widget.kind, widget.place(), &screen, height))
            .filter(|perch| !windows.iter().any(|window| perch.is_under(window, height)))
            .collect();
        fox.use_perches(perches);
    }

    /// The user has carried the fox somewhere, maybe to another screen.
    fn drop_fox(&mut self) -> Result<()> {
        let cursor = system::cursor();
        let bar = self.bars.iter().position(|bar| {
            cursor.is_some_and(|cursor| system::contains(&bar.screen.rect, cursor))
        });
        let (Some(fox), Some(index)) = (&mut self.fox, bar) else {
            return Ok(());
        };
        let bar = &self.bars[index];
        if bar.screen != fox.screen {
            *fox = fox.moved_to(self.graphics.clone(), bar)?;
        }
        self.give_perches(&windows_list::open_windows()?);
        if let Some(fox) = &mut self.fox {
            fox.fall(&self.bars[index], self.model.settings.edge);
        }
        Ok(())
    }

    fn handle_fox(&mut self, msg: &MSG) -> Result<()> {
        let Some(fox) = &mut self.fox else {
            return Ok(());
        };
        match msg.message {
            // The second click of two quick ones is a stroke too.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => fox.press(),
            WM_MOUSEMOVE => fox.carry(&self.model)?,
            WM_LBUTTONUP if fox.release() => self.drop_fox()?,
            WM_LBUTTONUP => {
                fox.rejoice();
                self.model.time.stroke();
            }
            WM_RBUTTONUP => {
                let (screen, place) = (fox.screen, Place::Above(fox.rect()));
                let switches = [Switch::FoxOutfits, Switch::ShowFox];
                let rows = switches.map(|switch| {
                    let on = *switch.of(&mut self.model.settings.clone());
                    Row::Choice(Choice::Part { switch, on })
                });
                self.close_passing_panels();
                self.open_menu(screen, rows.into(), place)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn update_islands(&mut self) -> Result<()> {
        for (island, bar) in self.islands.iter_mut().zip(&mut self.bars) {
            let covered = system::is_covered(&island.screen);
            let length = island.update(&self.topics, &self.model, covered)?;
            bar.make_room(length);
        }
        Ok(())
    }

    /// Shows something in the island for a moment. Returns false when it is
    /// turned off, does not show this or cannot be seen.
    fn show_in_island(&mut self, topic: Topic, shown: Shown, polls: u32) -> Result<bool> {
        let visible = self.islands.iter().any(Island::is_present);
        if !self.model.settings.island_shows(topic) || !visible {
            return Ok(false);
        }
        self.topics.flash(shown, polls);
        self.update_islands()?;
        Ok(true)
    }

    /// A window dropped into the island gets small.
    fn follow_moved_window(&mut self) -> Result<()> {
        /// Windows needs a moment to finish the move.
        const FRAMES: u32 = 8;
        if self.islands.is_empty() {
            return Ok(());
        }
        if let Some((window, frames)) = &mut self.dropped {
            *frames -= 1;
            if *frames == 0 {
                let window = *window;
                self.dropped = None;
                return self.put_in_corner(window);
            }
            return Ok(());
        }
        let moved = island::moved_window().filter(|window| windows_list::belongs_on_bar(*window));
        let cursor = system::cursor();
        let near = moved.is_some()
            && cursor.is_some_and(|at| self.islands.iter().any(|island| island.is_near(at)));
        if near == self.topics.catches {
            self.held_window = moved.or(self.held_window).filter(|_| near);
            return Ok(());
        }
        self.topics.catches = near;
        if moved.is_none() {
            self.dropped = self.held_window.take().map(|window| (window, FRAMES));
        }
        self.held_window = moved;
        self.update_islands()
    }

    fn put_in_corner(&mut self, window: HWND) -> Result<()> {
        self.leave_corner()?;
        let settings = &self.model.settings;
        let mut screens = self.screens.iter();
        let Some(screen) = screens.find(|screen| screen.contains_window(window)) else {
            return Ok(());
        };
        let free = bar::free_space(screen, settings.dock());
        match island::put_in_corner(window, free) {
            Ok(size) => {
                self.topics.corner = Some((window, size));
                self.follow_island()
            }
            Err(error) => self.notify_failure(&error),
        }
    }

    /// The small window gets its size back.
    fn leave_corner(&mut self) -> Result<()> {
        let Some((window, size)) = self.topics.corner.take() else {
            return Ok(());
        };
        let mut screens = self.screens.iter();
        if let Some(screen) = screens.find(|screen| screen.contains_window(window)) {
            let free = bar::free_space(screen, self.model.settings.dock());
            island::take_from_corner(window, size, free)?;
        }
        self.follow_island()
    }

    fn handle_island(&mut self, index: usize, msg: &MSG) -> Result<()> {
        let island = &mut self.islands[index];
        let point = point(msg.lParam);
        if island.is_second(msg.hwnd) {
            if msg.message == WM_LBUTTONUP {
                self.topics.bring_second();
                return self.update_islands();
            }
            if msg.message != WM_RBUTTONUP {
                return Ok(());
            }
        }
        if msg.message == WM_MOUSEMOVE && island.is_carried() {
            return self.carry_island(index);
        }
        if msg.message == WM_LBUTTONUP && island.release() {
            return self.model.settings.save();
        }
        let volume = match msg.message {
            WM_MOUSEMOVE => island.mouse_move(point),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => island.mouse_down(point),
            _ => None,
        };
        if let Some(volume) = volume {
            // Fails only if the device was unplugged just now.
            let _ = sound::set_volume(volume);
        }
        match msg.message {
            WM_MOUSELEAVE => island.mouse_leave(),
            WM_LBUTTONUP => {
                let action = island.mouse_up(point);
                if matches!(
                    action,
                    Some(Action::OpenNotification(_) | Action::HideBanner(_) | Action::Close)
                ) {
                    self.topics.end_flash();
                }
                if matches!(
                    action,
                    Some(
                        Action::OpenNotification(_)
                            | Action::HideBanner(_)
                            | Action::Close
                            | Action::Timer(_)
                            | Action::StopTimer
                            | Action::CancelLeaving
                            | Action::LeaveCorner
                            | Action::CloseWindow(_)
                            | Action::ShowWindow(_)
                    )
                ) {
                    island.close();
                }
                self.close_passing_panels();
                // Closing is all that this one does.
                if let Some(action) = action.filter(|action| *action != Action::Close) {
                    self.perform(action)?;
                }
                self.follow_island()?;
            }
            WM_MBUTTONUP => self.toggle_music(),
            WM_MOUSEWHEEL => {
                self.change_volume((msg.wParam.0 >> 16) as i16);
                self.model.status.volume = sound::volume().ok();
                self.show_volume()?;
            }
            WM_RBUTTONUP => {
                let (screen, place) = (island.screen, island.rect());
                let mut rows = island_rows(&self.model.settings);
                rows.push(Row::Line);
                rows.push(Row::Choice(Choice::Settings));
                self.close_passing_panels();
                let screens = &mut self.screens.iter();
                if let Some(&screen) = screens.find(|one| one.monitor == screen.monitor) {
                    self.open_menu(screen, rows, Place::Above(place))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The held island goes along the bar, or over the desktop when it is
    /// pulled away.
    fn carry_island(&mut self, index: usize) -> Result<()> {
        let Some(cursor) = system::cursor() else {
            return Ok(());
        };
        let is_there = self.model.settings.island == IslandPlace::Bar;
        let on_bar = self.bars[index].takes_island(cursor, is_there);
        if on_bar != is_there {
            self.model.settings.island = if on_bar {
                IslandPlace::Bar
            } else {
                IslandPlace::Top
            };
            self.update_islands()?;
        }
        let (island, bar) = (&mut self.islands[index], &mut self.bars[index]);
        let settings = &mut self.model.settings;
        if on_bar {
            settings.island_spot = bar.move_island(island.carry_on_bar(cursor));
            if settings.island_spot == BarSpot::Among {
                self.model.settings.bar_order = bar.names(&self.model);
            }
        } else {
            settings.island_at = island.carry_on_desktop(cursor);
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
            let text = t("Připnuté aplikace se nepřevzaly: {}");
            self.notify(fill(text, &[&error.message()]))?;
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
            if self.show_in_island(Topic::Timer, Shown::TimeUp, NOTICE_POLLS)? {
                system::sound_alert();
            } else {
                self.notify(t("Čas vypršel").into())?;
            }
        }
        if let Some(event) = self.model.planner.starting() {
            self.model.planner.save()?;
            let text = if event.reminder {
                t("Připomínka: {}")
            } else {
                t("Začíná: {}")
            };
            self.notify(fill(text, &[&event.text]))?;
        }
        self.follow_plan()?;
        if let Some((_, polls)) = &mut self.notice {
            *polls -= 1;
            if *polls == 0 {
                self.notice = None;
            }
        }
        Ok(())
    }

    /// Turns the computer off when it was ordered, and warns before it.
    fn follow_plan(&mut self) -> Result<()> {
        const WARNING: u64 = 60;
        let Some(planned) = &mut self.model.planned else {
            return Ok(());
        };
        let before = planned.timer.left;
        let how = planned.how;
        if planned.timer.tick() {
            self.model.planned = None;
            self.notice = None;
            return system::leave(how);
        }
        if before > WARNING && planned.timer.left <= WARNING {
            self.show_notice(Details::Leaving, WARNING as u32 * 5)?;
        }
        if let Some((panel, _)) = &mut self.notice
            && panel.state.details == Details::Leaving
        {
            panel.rebuild(&self.model)?;
        }
        Ok(())
    }

    fn notify(&mut self, text: String) -> Result<()> {
        self.show_notice(Details::Notice(text), NOTICE_POLLS)
    }

    fn show_notice(&mut self, details: Details, polls: u32) -> Result<()> {
        // Without a screen there is nobody to tell.
        if let Some(bar) = self.bars.first() {
            // The update is announced without a sound.
            if !matches!(details, Details::Updated) {
                system::sound_alert();
            }
            let graphics = self.graphics.clone();
            let (screen, place) = (bar.screen, Place::Bar(bar.middle()));
            let panel = Panel::open(
                graphics,
                screen,
                Widget::Notice,
                place,
                details,
                &self.model,
            )?;
            self.notice = Some((panel, polls));
        }
        Ok(())
    }

    /// Shows the volume or brightness for a moment, on the screen with the pointer.
    fn indicate(&mut self, symbol: &'static str, value: f32) -> Result<()> {
        self.show_indicator(Details::Level { symbol, value })
    }

    /// Tells what a shortcut has done.
    fn say(&mut self, symbol: &'static str, text: String) -> Result<()> {
        self.show_indicator(Details::Said { symbol, text })
    }

    fn show_indicator(&mut self, details: Details) -> Result<()> {
        let shown = match &details {
            Details::Level { symbol, value } => Shown::Level {
                symbol,
                value: *value,
            },
            Details::Said { symbol, text } => Shown::Said {
                symbol,
                text: text.clone(),
            },
            _ => unreachable!("the indicator shows a level or a text"),
        };
        if self.show_in_island(Topic::Volume, shown, INDICATOR_POLLS)? {
            return Ok(());
        }
        match self.bar_with_pointer() {
            Some(index) => {
                let place = self.bars[index].middle();
                self.open_indicator(details, index, place)
            }
            None => Ok(()),
        }
    }

    /// The volume changed over its button shows right there.
    fn show_volume_at_button(&mut self, index: usize) -> Result<()> {
        self.model.status.volume = sound::volume().ok();
        // An open panel is at the same place and has its own slider.
        if self.panel.is_some() {
            return self.rebuild_panel();
        }
        let button = self.bars[index].place_of(Kind::Widget(Widget::Sound));
        let (Some(volume), Some(button)) = (self.model.status.volume, button) else {
            return Ok(());
        };
        let symbol = if volume.muted { "\u{E74F}" } else { "\u{E767}" };
        let value = volume.level;
        self.open_indicator(Details::Level { symbol, value }, index, button)
    }

    fn open_indicator(&mut self, details: Details, index: usize, place: RECT) -> Result<()> {
        let place = Place::Bar(place);
        if let Some((panel, polls)) = &mut self.indicator
            && panel.place == place
        {
            *polls = INDICATOR_POLLS;
            panel.state.details = details;
            return panel.rebuild(&self.model);
        }
        let graphics = self.graphics.clone();
        let screen = self.bars[index].screen;
        let widget = Widget::Indicator;
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.indicator = Some((panel, INDICATOR_POLLS));
        Ok(())
    }

    /// One of the shortcuts that the user has chosen.
    fn press_shortcut(&mut self, index: usize) -> Result<()> {
        // It may have been removed just now.
        let Some(shortcut) = self.model.settings.shortcuts.get(index) else {
            return Ok(());
        };
        let toggled = |part| self.model.quick.of(part).map(|on| !on);
        match shortcut.does.clone() {
            Does::Microphone => {
                // What is said must be true, so it does not wait for the tile.
                let Ok(before) = sound::is_microphone_on() else {
                    return self.say("\u{EC54}", t("Počítač nemá mikrofon").into());
                };
                let result = sound::set_microphone(!before);
                self.quick.refresh();
                if let Err(error) = result {
                    return self.notify_failure(&error);
                }
                if !before {
                    self.say("\u{E720}", t("Mikrofon je zapnutý").into())
                } else {
                    self.say("\u{EC54}", t("Mikrofon je ztlumený").into())
                }
            }
            Does::OnTop => {
                let window = unsafe { GetForegroundWindow() };
                if window.is_invalid() || !windows_list::belongs_on_bar(window) {
                    return Ok(());
                }
                self.keep_on_top(window, !windows_list::is_on_top(window))
            }
            Does::Search => self.open_from_keyboard(Widget::Search),
            Does::Quick => self.open_from_keyboard(Widget::Quick),
            Does::Notifications => self.open_from_keyboard(Widget::Notifications),
            Does::Picker => self.perform(Action::PickColor),
            Does::Dark => match toggled(Part::Dark) {
                Some(on) => self.perform(Action::SetPart(Part::Dark, on)),
                None => Ok(()),
            },
            Does::Quiet => {
                self.perform(Action::ToggleQuiet)?;
                let name = views::notifications::quiet_name(&self.model);
                if self.model.settings.is_quiet() {
                    self.say("\u{E7ED}", name)
                } else {
                    self.say("\u{EA8F}", t("Oznámení zase vyskakují").into())
                }
            }
            Does::Overlay => {
                self.perform(Action::Toggle(Switch::Overlay))?;
                if self.model.settings.overlay {
                    self.say("\u{E9D9}", t("Ukazatel ve hře je zapnutý").into())
                } else {
                    self.say("\u{E9D9}", t("Ukazatel ve hře je vypnutý").into())
                }
            }
            Does::Pointer => self.perform(Action::Toggle(Switch::Pointer)),
            Does::PointerLarger | Does::PointerSmaller => {
                const STEP: f32 = 0.05;
                let larger = shortcut.does == Does::PointerLarger;
                let step = if larger { STEP } else { -STEP };
                let value = Slide::PointerSize.get(&self.model.settings) + step;
                self.set_slide(Slide::PointerSize, value.clamp(0.0, 1.0))
            }
            Does::Timer => {
                const MINUTES: u64 = 25;
                if self.model.timer.take().is_some() {
                    return self.say("\u{E916}", t("Odpočet je zrušený").into());
                }
                self.model.timer = Some(Timer::start(MINUTES));
                let text = fill(t("Odpočet na {} minut"), &[&MINUTES]);
                self.say("\u{E916}", text)
            }
            Does::Settings => self.perform(Action::OpenSettings),
            Does::Open(app) => {
                system::open(&app.path);
                Ok(())
            }
        }
    }

    fn keep_on_top(&mut self, window: HWND, on: bool) -> Result<()> {
        if let Err(error) = windows_list::keep_on_top(window, on) {
            return self.notify_failure(&error);
        }
        if on {
            self.say("\u{E840}", t("Okno zůstane navrchu").into())
        } else {
            self.say("\u{E77A}", t("Okno už není navrchu").into())
        }
    }

    /// The user has pressed the keys for a shortcut.
    fn take_keys(&mut self, keys: Option<Keys>) -> Result<()> {
        if let (Some(does), Some(keys)) = (self.model.recording.take(), keys) {
            self.model.settings.set_keys(does, Some(keys));
            self.model.settings.save()?;
            keys::enable(&self.model.settings);
        }
        self.rebuild_panel()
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
        self.show_volume()
    }

    fn show_volume(&mut self) -> Result<()> {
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

    /// While our notifications pop up, those of Windows are silent.
    fn follow_focus(&mut self) -> Result<()> {
        let Some(on) = self.model.quick.of(Part::Focus) else {
            return Ok(());
        };
        let settings = &mut self.model.settings;
        let ours = settings.own_banners && self.model.notifications.allowed;
        let wanted = match settings.windows_quiet {
            None if ours => {
                settings.windows_quiet = Some(on);
                if on {
                    settings.quiet_until = Some(u64::MAX);
                }
                true
            }
            Some(before) if !ours => {
                settings.windows_quiet = None;
                before
            }
            Some(_) if !on => true,
            _ => return Ok(()),
        };
        settings.save()?;
        self.quick.set(Part::Focus, wanted);
        Ok(())
    }

    /// After a restart Windows turns our silence into its own do not disturb,
    /// which still shows notifications of some programs.
    fn keep_silence(&mut self) {
        if self.model.settings.windows_quiet.is_some() && matches!(focus::lets_some_in(), Ok(true))
        {
            self.quick.set(Part::Focus, true);
        }
    }

    /// New notifications pop up next to the clock.
    fn follow_notifications(&mut self) -> Result<()> {
        let list = &self.model.notifications.list;
        let known = list.iter().map(|one| one.id).collect();
        let known = std::mem::replace(&mut self.known_notifications, known);
        // The user is looking at the list.
        let reads = |panel: &Panel| {
            let details = &panel.state.details;
            matches!(details, Details::Home { tab, .. } if *tab == Tab::Notifications)
        };
        let reads = self.panels().any(reads);
        let list = &self.model.notifications.list;
        let newest = list.first().map_or(0, |one| one.time);
        let settings = &mut self.model.settings;
        if reads && newest > settings.seen_until {
            settings.seen_until = newest;
            settings.save()?;
        }
        if let Some((_, polls)) = &mut self.banner
            && self.menu.is_none()
        {
            *polls -= 1;
        }
        if self.banner.as_ref().is_some_and(|(_, polls)| *polls == 0) {
            self.banner = None;
        }
        if let Some((panel, polls)) = &mut self.banner
            && panel.is_pointed_at()
        {
            *polls = BANNER_POLLS;
        }
        let settings = &self.model.settings;
        let now = clipboard::now();
        if settings.windows_quiet.is_none() || settings.is_quiet() || self.gaming || reads {
            return Ok(());
        }
        let new: Vec<Notification> = list
            .iter()
            .filter(|one| !known.contains(&one.id) && one.time + BANNER_AGE > now)
            // Windows shows alarms even when it is silent.
            .filter(|one| !one.path.contains("Microsoft.WindowsAlarms"))
            .filter(|one| !settings.silent_apps.contains(&one.path))
            .cloned()
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        // Asked just now: when Windows is not silent, it shows them itself.
        if !matches!(focus::is_on(), Ok(true)) {
            // It should be silent again, that is up to `follow_focus`.
            self.quick.refresh();
            return Ok(());
        }
        if settings.banner_sound {
            system::sound_notification();
        }
        self.show_banners(new)
    }

    fn show_banners(&mut self, mut banners: Vec<Notification>) -> Result<()> {
        let shown = Shown::News(banners[0].clone());
        if self.show_in_island(Topic::Notification, shown, BANNER_POLLS)? {
            return Ok(());
        }
        if let Some((panel, polls)) = &mut self.banner {
            banners.append(&mut banners_in(panel).to_vec());
            banners.truncate(MOST_BANNERS);
            *polls = BANNER_POLLS;
            panel.state.details = Details::Banners(banners);
            return panel.rebuild(&self.model);
        }
        banners.truncate(MOST_BANNERS);
        let Some(bar) = self.bars.first() else {
            return Ok(());
        };
        let clock = bar.place_of(Kind::Widget(Widget::Clock));
        let place = Place::Bar(clock.unwrap_or(bar.middle()));
        let details = Details::Banners(banners);
        let graphics = self.graphics.clone();
        let (screen, widget) = (bar.screen, Widget::Banner);
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.banner = Some((panel, BANNER_POLLS));
        Ok(())
    }

    /// Closes the banners that fail the test.
    fn keep_banners(&mut self, stays: impl Fn(&Notification) -> bool) -> Result<()> {
        if self.topics.news().is_some_and(|one| !stays(one)) {
            self.topics.end_flash();
        }
        if let Some((panel, _)) = &mut self.banner {
            let mut banners = banners_in(panel).to_vec();
            banners.retain(stays);
            if banners.is_empty() {
                self.banner = None;
            } else {
                panel.state.details = Details::Banners(banners);
                panel.rebuild(&self.model)?;
            }
        }
        Ok(())
    }

    /// Opens pictures of the windows whose button is under the pointer.
    fn follow_preview(&mut self) -> Result<()> {
        let hovered = self.bars.iter().enumerate().find_map(|(index, bar)| {
            let window = match bar.hovered()? {
                Kind::App(window) => window,
                _ => return None,
            };
            Some((index, window))
        });
        let window = hovered.map(|(_, window)| window);
        let moving = self.bars.iter().any(Bar::is_moving);
        let panel = self.panel.as_ref();
        let busy = panel.is_some_and(|panel| !panel.is_window()) || self.menu.is_some() || moving;
        if busy {
            self.preview = None;
            return Ok(());
        }
        self.hovered = window.map(|window| match self.hovered {
            Some((known, frames)) if known == window => (known, frames.saturating_add(1)),
            // With one preview open, the others need no waiting.
            _ if self.preview.is_some() => (window, FRAMES_TO_PREVIEW),
            _ => (window, 0),
        });
        self.follow_open_preview(window)?;
        if let Some((index, window)) = hovered
            && self.model.settings.previews
            && matches!(self.hovered, Some((_, FRAMES_TO_PREVIEW)))
            && !self.preview.as_ref().is_some_and(|one| one.shows(window))
        {
            self.open_preview(index, window, false)?;
        }
        Ok(())
    }

    /// Closes the preview once the pointer has left it or no window remains.
    fn follow_open_preview(&mut self, hovered: Option<HWND>) -> Result<()> {
        let Some(preview) = &mut self.preview else {
            return Ok(());
        };
        let stays =
            hovered.is_some_and(|window| preview.shows(window)) || preview.panel.is_pointed_at();
        preview.left = if stays { 0 } else { preview.left + 1 };
        let open = preview.windows().iter();
        let open = open.filter(|one| windows_list::belongs_on_bar(one.hwnd));
        let open: Vec<Window> = open.cloned().collect();
        if preview.left > FRAMES_TO_LEAVE || open.is_empty() {
            self.preview = None;
        } else if open.len() < preview.windows().len()
            && let Details::Preview { windows, .. } = &mut preview.panel.state.details
        {
            *windows = open;
            preview.panel.rebuild(&self.model)?;
        }
        Ok(())
    }

    fn open_preview(&mut self, index: usize, window: HWND, asked: bool) -> Result<()> {
        let (bar, kind) = (&self.bars[index], Kind::App(window));
        let Some(button) = bar.place_of(kind) else {
            return Ok(());
        };
        let windows = bar.windows_of(kind).iter().copied();
        let details = Details::Preview {
            windows: windows.map(windows_list::describe).collect(),
            space: bar.screen.size(),
        };
        let graphics = self.graphics.clone();
        let (screen, widget) = (bar.screen, Widget::Preview);
        let place = Place::Bar(button);
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.preview = Some(Preview {
            panel,
            asked,
            left: 0,
        });
        Ok(())
    }

    /// As on the Windows taskbar: one window comes and goes, more of them are
    /// shown to choose from.
    fn click_program(&mut self, index: usize, window: HWND) -> Result<()> {
        let windows = self.bars[index].windows_of(Kind::App(window)).to_vec();
        let preview = self.preview.as_mut().filter(|one| one.shows(window));
        if keys::is_held(VK_SHIFT) {
            self.preview = None;
            self.open_again(index, window);
        } else if keys::is_held(VK_CONTROL) || windows.len() < 2 {
            self.preview = None;
            show_next(&windows);
        } else if let Some(preview) = preview {
            // The first click only keeps what the pointer has opened.
            if std::mem::replace(&mut preview.asked, true) {
                self.preview = None;
            }
        } else {
            self.close_passing_panels();
            self.open_preview(index, window, true)?;
        }
        Ok(())
    }

    /// Explains the button under the pointer once it rests there.
    fn follow_tip(&mut self) -> Result<()> {
        let wanted = self.model.settings.tips && self.menu.is_none() && !self.gaming;
        let Some((screen, place, text)) = wanted.then(|| self.pointed_at()).flatten() else {
            self.tip = None;
            return Ok(());
        };
        let known = self.tip.as_mut();
        let Some(tip) = known.filter(|tip| tip.place == place && tip.text == text) else {
            self.tip = Some(Tip {
                place,
                text,
                frames: 0,
                panel: None,
            });
            return Ok(());
        };
        tip.frames = tip.frames.saturating_add(1);
        if tip.frames == FRAMES_TO_TIP {
            let size = self
                .graphics
                .measure(&tip.text, Font::Body, tips::LONGEST)?;
            let details = Details::Tip { text, size };
            let graphics = self.graphics.clone();
            let widget = Widget::Tip;
            let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
            tip.panel = Some(panel);
        }
        Ok(())
    }

    /// What is under the pointer and needs a name.
    fn pointed_at(&self) -> Option<(Screen, Place, String)> {
        let banner = self.banner.iter().map(|(panel, _)| panel);
        let of_panel = |panel: &Panel| {
            let (place, text) = panel.tip()?;
            Some((panel.screen, place, text))
        };
        if let Some(found) = self
            .side
            .iter()
            .chain(&self.panel)
            .chain(banner)
            .find_map(of_panel)
        {
            return Some(found);
        }
        self.bars
            .iter()
            .filter(|bar| !bar.is_moving())
            .find_map(|bar| {
                let kind = bar.hovered()?;
                // The name would cover the panel that the button has opened.
                let place = Place::Bar(bar.place_of(kind)?);
                if self
                    .panel
                    .as_ref()
                    .is_some_and(|panel| panel.place == place)
                {
                    return None;
                }
                Some((bar.screen, place, tips::of_button(kind, &self.model)?))
            })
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
            let space = screen.size();
            let details = Details::Switcher { windows, space };
            let graphics = self.graphics.clone();
            let widget = Widget::Switcher;
            let place = Place::Center;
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

    /// Windows that have closed leave it, the one after them is then chosen.
    fn follow_switcher(&mut self) -> Result<()> {
        let Some(panel) = &mut self.switcher else {
            return Ok(());
        };
        let Details::Switcher { windows, .. } = &mut panel.state.details else {
            return Ok(());
        };
        let count = windows.len();
        let is_open = |window: &Window| windows_list::belongs_on_bar(window.hwnd);
        let before = &windows[..panel.state.selected];
        let before = before.iter().filter(|one| is_open(one)).count();
        windows.retain(is_open);
        if windows.is_empty() {
            self.close_switcher();
        } else if windows.len() < count {
            panel.state.selected = before.min(windows.len() - 1);
            panel.rebuild(&self.model)?;
        }
        Ok(())
    }

    /// Delete closes the chosen window. Its program can still ask about
    /// unsaved work.
    fn close_chosen(&self) {
        if let Some(panel) = &self.switcher
            && let Details::Switcher { windows, .. } = &panel.state.details
        {
            windows_list::close(windows[panel.state.selected].hwnd);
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
        let track = self.model.status.track();
        let cover = track.filter(|track| track.playing && settings.cover_colors);
        let cover = cover.and_then(|track| track.cover.as_ref());
        let cover = cover.and_then(|cover| self.cover_tint.hue(cover));
        if self
            .graphics
            .use_palette(graphics::palette(settings, hue, cover)?)?
        {
            self.bars.iter_mut().for_each(Bar::refresh);
            self.islands.iter_mut().for_each(Island::refresh);
            self.widgets.iter_mut().for_each(desktop::Widget::refresh);
            let panels = self.panel.iter_mut().chain(&mut self.side);
            panels.chain(&mut self.menu).for_each(Panel::refresh);
        }
        Ok(())
    }

    /// A monitor was added, removed, moved or scaled: start over with new bars.
    fn follow_screens(&mut self) -> Result<()> {
        let screens = screens::all();
        if screens != self.screens {
            self.close_panels();
            self.menu = None;
            self.preview = None;
            self.indicator = None;
            self.banner = None;
            self.tip = None;
            self.close_switcher();
            self.fox = None;
            self.speech = None;
            self.screens = screens;
            self.rebuild_bars()?;
            self.rebuild_widgets()?;
        }
        Ok(())
    }

    /// Holding a part of the bar or a widget starts the editing.
    fn follow_holding(&mut self) -> Result<()> {
        /// 0.7 seconds.
        const FRAMES: u32 = 44;
        const FAR: i32 = 5;
        let Some((window, start, frames)) = &mut self.held else {
            return Ok(());
        };
        let near =
            |cursor: POINT| (cursor.x - start.x).abs() < FAR && (cursor.y - start.y).abs() < FAR;
        if self.model.editing || !system::cursor().is_some_and(near) {
            self.held = None;
            return Ok(());
        }
        *frames += 1;
        if *frames < FRAMES {
            return Ok(());
        }
        let window = *window;
        self.held = None;
        if let Some(bar) = self.bars.iter_mut().find(|bar| bar.hwnd == window) {
            bar.forget_press();
        }
        self.start_editing(None)
    }

    /// The middle button stops the first of the players.
    fn toggle_music(&self) {
        if let Some(track) = self.model.status.track() {
            self.media.send(track.player.clone(), Command::PlayPause);
        }
    }

    /// Without a place the panel opens in the middle of the bar.
    fn start_editing(&mut self, place: Option<Place>) -> Result<()> {
        match self.bar_with_pointer() {
            Some(index) => {
                let bar = &self.bars[index];
                let (screen, middle) = (bar.screen, Place::Bar(bar.middle()));
                self.open_panel(screen, Widget::Edit, place.unwrap_or(middle))
            }
            None => Ok(()),
        }
    }

    /// The crosses are there as long as the panel is open.
    fn follow_editing(&mut self) -> Result<()> {
        let editing = self
            .panel
            .as_ref()
            .is_some_and(|panel| panel.widget == Widget::Edit);
        if self.model.editing != editing {
            self.model.editing = editing;
            self.bars.iter_mut().for_each(Bar::refresh);
            self.refresh_widgets()?;
        }
        Ok(())
    }

    fn animate(&mut self) -> Result<()> {
        self.follow_switcher()?;
        if self.switcher.is_some() && !keys::is_held(VK_MENU) {
            self.finish_switching();
        }
        if self.hiding_frames > 0 {
            self.hiding_frames -= 1;
            system::hide_windows_indicator();
        }
        if !self.gaming {
            self.follow_moved_window()?;
            self.animate_bars()?;
            self.follow_preview()?;
        }
        // In a game all the rest stands still, but the user can still move things.
        for bar in self
            .bars
            .iter_mut()
            .filter(|bar| self.gaming && bar.is_moving())
        {
            bar.animate(&self.model, true)?;
        }
        self.animate_islands()?;
        self.follow_tip()?;
        self.follow_files()?;
        self.follow_picker()?;
        self.follow_holding()?;
        self.close_abandoned();
        self.follow_editing()?;
        self.paste_when_ready();
        let passing = self.notice.iter_mut().chain(&mut self.indicator);
        let passing = passing.chain(&mut self.banner).map(|(panel, _)| panel);
        let passing = passing.chain(self.removed.iter_mut().map(|(panel, _)| panel));
        let preview = self.preview.iter_mut().map(|preview| &mut preview.panel);
        let tip = self.tip.iter_mut().filter_map(|tip| tip.panel.as_mut());
        let tip = tip.chain(self.speech.iter_mut().map(|(panel, _)| panel));
        let panels = self.panel.iter_mut().chain(&mut self.side);
        let panels = panels.chain(&mut self.menu);
        for panel in panels
            .chain(passing)
            .chain(preview)
            .chain(tip)
            .chain(&mut self.switcher)
            .chain(&mut self.peek)
        {
            panel.animate()?;
        }
        Ok(())
    }

    /// A click elsewhere closes what is open. A list belongs to its panel and a
    /// menu to both, so work in one of them keeps the others.
    fn close_abandoned(&mut self) {
        let active = unsafe { GetForegroundWindow() };
        if self.menu.as_mut().is_some_and(Panel::is_abandoned) {
            self.menu = None;
        }
        let in_ours = self.panels().any(|panel| panel.hwnd == active);
        if self.menu.is_none() && !in_ours && self.panel.as_mut().is_some_and(Panel::is_abandoned) {
            self.close_panels();
        }
    }

    /// The open panel and the list next to it.
    fn panels(&self) -> impl Iterator<Item = &Panel> {
        self.panel.iter().chain(&self.side)
    }

    fn close_panels(&mut self) {
        self.side = None;
        self.panel = None;
        self.in_side = false;
    }

    /// Closes only the list, so that the panel can be used further.
    fn close_side(&mut self) {
        if let Some(panel) = &self.panel {
            // Allowed while our list is still active.
            system::bring_to_front(panel.hwnd);
        }
        self.side = None;
        self.in_side = false;
    }

    /// The panel that the user works in.
    fn current(&mut self) -> &mut Option<Panel> {
        if self.in_side {
            &mut self.side
        } else {
            &mut self.panel
        }
    }

    fn animate_bars(&mut self) -> Result<()> {
        for (index, bar) in self.bars.iter_mut().enumerate() {
            let preview = self.preview.iter().map(|preview| &preview.panel);
            let panels = self.panel.iter().chain(&self.side);
            let mut opened = panels.chain(&self.menu).chain(preview);
            let island = self.islands.get(index);
            let in_use = opened.any(|panel| panel.keeps_bar(&bar.screen))
                || island.is_some_and(Island::holds_bar);
            bar.animate(&self.model, in_use)?;
        }
        if let Some(fox) = &mut self.fox
            && let Some(bar) = self.bars.iter().find(|bar| bar.screen == fox.screen)
        {
            if self.saving {
                fox.rest(bar, &self.model)?;
            } else {
                fox.animate(bar, &self.model, self.frames, self.spectrum.beats())?;
            }
        }
        // The bars of the music widget move with every second frame.
        self.frames = self.frames.wrapping_add(1);
        let even = self.frames.is_multiple_of(2);
        let plays =
            |widget: &desktop::Widget| widget.kind == DesktopWidget::Visualizer && widget.is_live();
        let fox = self.fox.as_ref();
        let listens = fox.is_some_and(|fox| fox.listens(&self.model));
        self.spectrum
            .want(!self.saving && (listens || self.widgets.iter().any(plays)));
        for widget in &mut self.widgets {
            if even && plays(widget) {
                self.model.spectrum = self.spectrum.get();
                widget.rebuild(&self.model)?;
            }
            widget.animate()?;
        }
        if even {
            self.snowfall.draw()?;
        }
        Ok(())
    }

    /// To its usual place, where it shows itself for a moment.
    fn return_island(&mut self) -> Result<()> {
        let place = match self.model.settings.island {
            IslandPlace::Off => IslandPlace::Bar,
            place => place,
        };
        self.perform(Action::SetIsland(place))?;
        self.topics.refresh();
        Ok(())
    }

    fn animate_islands(&mut self) -> Result<()> {
        let clicks = self.menu.is_none();
        let closed = self
            .islands
            .iter_mut()
            .filter(|_| clicks)
            .fold(false, |closed, island| island.close_when_left() | closed);
        if closed {
            self.update_islands()?;
        }
        for (island, bar) in self.islands.iter_mut().zip(&self.bars) {
            let slot = bar.place_of(Kind::Widget(Widget::Island));
            island.animate(slot, bar.hidden(), &self.topics, &self.model, self.gaming)?;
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
                keys::OPEN_NUMBER => self.open_number(msg.wParam.0),
                keys::SWITCH_NEXT => self.switch(1),
                keys::SWITCH_BACK => self.switch(-1),
                keys::SWITCH_CLOSE => {
                    self.close_chosen();
                    Ok(())
                }
                keys::SWITCH_CANCEL => {
                    self.close_switcher();
                    Ok(())
                }
                key @ (keys::VOLUME_UP | keys::VOLUME_DOWN | keys::MUTE) => {
                    self.press_volume_key(key)
                }
                keys::SHORTCUT => self.press_shortcut(msg.wParam.0),
                keys::RECORDED => self.take_keys(Keys::unpacked(msg.wParam.0)),
                keys::ISLAND_BACK => self.return_island(),
                keys::PEEK => self.open_peek(),
                keys::PEEK_CLOSE => {
                    self.close_peek();
                    Ok(())
                }
                keys::BRIGHTNESS => self.show_brightness(msg.wParam.0),
                _ => Ok(()),
            };
        }
        if matches!(
            msg.message,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL
        ) && let Some(tip) = &mut self.tip
        {
            // Who clicks already knows.
            tip.panel = None;
            tip.frames = FRAMES_TO_TIP + 1;
        }
        let passing = self.notice.iter_mut().chain(&mut self.indicator);
        let passing = passing.chain(&mut self.banner).map(|(panel, _)| panel);
        let passing = passing.chain(self.removed.iter_mut().map(|(panel, _)| panel));
        let preview = self.preview.iter_mut().map(|preview| &mut preview.panel);
        let mut passing = passing.chain(preview).chain(&mut self.switcher);
        if self
            .peek
            .as_ref()
            .is_some_and(|panel| panel.hwnd == msg.hwnd)
        {
            if msg.message == WM_LBUTTONUP {
                self.peek = None;
                keys::set_peeking(false);
            }
            return Ok(());
        }
        if let Some(panel) = passing.find(|panel| panel.hwnd == msg.hwnd) {
            match msg.message {
                WM_MOUSEMOVE => panel.mouse_move(point(msg.lParam), &self.brightness),
                WM_MOUSELEAVE => panel.mouse_leave(),
                // The middle button closes the window in the preview.
                WM_MBUTTONUP => {
                    let action = panel.action_at(point(msg.lParam));
                    if let Some(Action::ShowWindow(window)) = action {
                        windows_list::close(window);
                    }
                }
                WM_RBUTTONUP => {
                    if let Some(Action::OpenNotification(id)) = panel.action_at(point(msg.lParam)) {
                        self.show_notification_menu(id)?;
                    }
                }
                WM_LBUTTONUP => {
                    let (widget, action) = (panel.widget, panel.action_at(point(msg.lParam)));
                    // The others may stay.
                    if !matches!(action, Some(Action::CloseWindow(_))) && widget != Widget::Banner {
                        self.close_passing(widget);
                    }
                    // Closing the panel is all that some of its buttons do.
                    if let Some(action) = action.filter(|action| *action != Action::Close) {
                        self.perform(action)?;
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if self.picker.as_ref().is_some_and(|one| one.hwnd == msg.hwnd) {
            return self.handle_picker(msg);
        }
        if self.menu.as_ref().is_some_and(|menu| menu.hwnd == msg.hwnd) {
            return self.handle_menu(msg);
        }
        if msg.message == WM_LBUTTONDOWN {
            self.double_click = false;
            self.menu = None;
        }
        match msg.message {
            WM_LBUTTONDOWN => {
                let ours = self.bars.iter().any(|bar| bar.hwnd == msg.hwnd)
                    || self.widgets.iter().any(|widget| widget.hwnd == msg.hwnd);
                let cursor = system::cursor().filter(|_| ours);
                self.held = cursor.map(|cursor| (msg.hwnd, cursor, 0));
            }
            WM_LBUTTONUP => self.held = None,
            _ => {}
        }
        if self.fox.as_ref().is_some_and(|fox| fox.hwnd == msg.hwnd) {
            return self.handle_fox(msg);
        }
        if let Some(index) = self.islands.iter().position(|one| one.owns(msg.hwnd)) {
            self.handle_island(index, msg)
        } else if let Some(index) = self.bars.iter().position(|bar| bar.hwnd == msg.hwnd) {
            self.handle_bar(index, msg)
        } else if self.panels().any(|panel| panel.hwnd == msg.hwnd) {
            self.in_side = self.side.as_ref().is_some_and(|p| p.hwnd == msg.hwnd);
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
            // Goes away with its button or after a while.
            Widget::TakeBack => {}
            _ => {
                self.close_switcher();
            }
        }
    }

    fn handle_bar(&mut self, index: usize, msg: &MSG) -> Result<()> {
        if matches!(msg.message, WM_LBUTTONUP | WM_RBUTTONUP) {
            // After a click the preview waits until the pointer comes again.
            if msg.message == WM_RBUTTONUP {
                self.preview = None;
            }
            if let Some((_, frames)) = &mut self.hovered {
                *frames = FRAMES_TO_PREVIEW + 1;
            }
        }
        let bar = &mut self.bars[index];
        let point = point(msg.lParam);
        if msg.message == WM_MOUSEMOVE && bar.drag(point) {
            self.model.slots = bar.slots(&self.model);
            self.model.settings.bar_order = bar.names(&self.model);
            return Ok(());
        }
        if msg.message == WM_LBUTTONUP {
            let _ = unsafe { ReleaseCapture() };
            if bar.release() {
                return self.keep_order(index);
            }
            if !bar.is_click(point) {
                return Ok(());
            }
        }
        if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
            bar.press(point);
            unsafe { SetCapture(msg.hwnd) };
        }
        let kind = bar.kind_at(point);
        if self.model.editing {
            if msg.message == WM_LBUTTONUP
                && let Some(choice) = kind.and_then(|kind| bar.removal(kind, &self.model))
            {
                let screen = bar.screen;
                self.choose(choice, screen)?;
                return self.rebuild_panel();
            }
            if msg.message != WM_MOUSEMOVE && msg.message != WM_MOUSELEAVE {
                return Ok(());
            }
        }
        if let Some(kind @ Kind::Tray(key)) = kind {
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
            WM_MOUSEMOVE => bar.hover(Some(point)),
            WM_MOUSELEAVE => bar.hover(None),
            WM_LBUTTONUP => match kind {
                Some(Kind::App(window)) => self.click_program(index, window)?,
                Some(kind @ Kind::Pinned(number)) if self.is_group(number) => {
                    self.toggle_panel(index, Widget::Group(number), kind)?;
                }
                Some(Kind::Pinned(number)) => self.open_pinned(number),
                // Handled above.
                Some(Kind::Tray(_)) => {}
                Some(Kind::Widget(Widget::Corner)) => system::show_desktop(),
                Some(Kind::Widget(Widget::Keyboard)) => keyboard::next(),
                Some(kind @ Kind::Widget(widget)) => self.toggle_panel(index, widget, kind)?,
                Some(kind @ Kind::Tile(tile)) => {
                    let look = quick::look(tile, &self.model);
                    match quick::panel_of(&look) {
                        Some(widget) => self.toggle_panel(index, widget, kind)?,
                        None => self.perform(look.action)?,
                    }
                }
                None => {}
            },
            WM_MBUTTONUP => match kind {
                Some(Kind::App(window)) => self.open_again(index, window),
                Some(Kind::Pinned(number)) => self.open_pinned(number),
                Some(Kind::Widget(Widget::Sound)) => {
                    if let Err(error) = self.use_next_output(index) {
                        self.notify_failure(&error)?;
                    }
                }
                Some(Kind::Widget(Widget::Music)) => {
                    self.toggle_music();
                }
                _ => {}
            },
            WM_MOUSEWHEEL => {
                // Unlike the other messages, this one has screen coordinates.
                let origin = bar.rect();
                let point = (point.0 - origin.left, point.1 - origin.top);
                if bar.kind_at(point) == Some(Kind::Widget(Widget::Sound)) {
                    self.change_volume((msg.wParam.0 >> 16) as i16);
                    self.show_volume_at_button(index)?;
                }
            }
            WM_RBUTTONUP => self.show_menu(index, kind)?,
            _ => {}
        }
        Ok(())
    }

    /// Remembers how the user arranged the buttons. All bars look the same.
    fn keep_order(&mut self, index: usize) -> Result<()> {
        let bar = &self.bars[index];
        let (slots, names) = (bar.slots(&self.model), bar.names(&self.model));
        let settings = &mut self.model.settings;
        settings.bar_order = names;
        settings.bar_pins.sort_by_key(|app| {
            let program = bar::pin_number(app);
            slots.iter().position(|slot| slot.program == program)
        });
        self.model.slots = slots;
        self.model.settings.save()
    }

    /// Another window of a running program.
    fn open_again(&self, index: usize, window: HWND) {
        let owner = self.bars[index].owner_of(window);
        system::open(&self.program(&owner).path);
    }

    fn is_group(&self, number: u64) -> bool {
        self.pinned(number).is_some_and(Program::is_group)
    }

    fn open_pinned(&self, number: u64) {
        if let Some(app) = self.pinned(number).filter(|app| !app.is_group()) {
            system::open(&app.path);
        }
    }

    /// Windows and a digit: the first nine programs on the bar.
    fn open_number(&mut self, number: usize) -> Result<()> {
        let Some(bar) = self.bars.first() else {
            return Ok(());
        };
        let mut programs: Vec<(u64, Vec<HWND>)> = Vec::new();
        for slot in bar.slots(&self.model) {
            let windows = bar.windows_of(slot.kind);
            // Its windows can have a button each.
            match programs.last_mut() {
                Some((program, known)) if *program == slot.program => known.extend(windows),
                _ => programs.push((slot.program, windows.to_vec())),
            }
        }
        match programs.get(number) {
            Some(&(group, _)) if self.is_group(group) => {
                let (widget, button) = (Widget::Group(group), Kind::Pinned(group));
                self.toggle_panel(0, widget, button)?;
            }
            Some((program, windows)) if windows.is_empty() => self.open_pinned(*program),
            Some((_, windows)) => show_next(windows),
            None => {}
        }
        Ok(())
    }

    /// Files dragged over the bar or dropped on it.
    fn follow_files(&mut self) -> Result<()> {
        for event in dragging::events() {
            match event {
                Event::Over(window, point) => {
                    self.model.shelf.offered = true;
                    for bar in &mut self.bars {
                        let kind = (bar.hwnd == window).then(|| bar.kind_on_screen(point));
                        bar.aim(kind.flatten().filter(|kind| takes_files(*kind)));
                    }
                }
                Event::Left => {
                    self.model.shelf.offered = false;
                    self.bars.iter_mut().for_each(|bar| bar.aim(None));
                }
                Event::Dropped(window, point, files) => self.drop_files(window, point, files)?,
            }
        }
        Ok(())
    }

    fn drop_files(&mut self, window: HWND, point: (i32, i32), files: Vec<String>) -> Result<()> {
        let bar = self.bars.iter().find(|bar| bar.hwnd == window);
        let kind = bar.and_then(|bar| Some((bar, bar.kind_on_screen(point)?)));
        if matches!(kind, Some((_, Kind::Widget(Widget::Bin)))) {
            self.bin.add(files);
            return Ok(());
        }
        let program = match kind {
            Some((bar, Kind::App(window))) => Some(self.program(&bar.owner_of(window))),
            Some((_, Kind::Pinned(number))) => self.pinned(number).cloned(),
            _ => None,
        };
        let program = program.filter(|program| !program.is_group());
        let result = match program {
            Some(program) => program.open_files(&files),
            // Anywhere else they wait on the shelf.
            None => {
                self.model.shelf.add(files);
                self.model.shelf.save()
            }
        };
        match result {
            Ok(()) => Ok(()),
            Err(error) => self.notify_failure(&error),
        }
    }

    fn notify_failure(&mut self, error: &windows::core::Error) -> Result<()> {
        self.notify(fill(t("Nepovedlo se: {}"), &[&error.message()]))
    }

    /// What the user chose in dialogs of Windows.
    fn take_answers(&mut self) -> Result<()> {
        for (question, path) in self.dialogs.answers() {
            let result = match question {
                Question::PhotoFolder => {
                    self.model.settings.photos = Some(path);
                    self.model.settings.save()
                }
                Question::SaveTheme => share::save(&self.model.settings, &path),
                Question::OpenTheme => self.use_theme(&path),
                Question::SaveAll => {
                    let Model {
                        settings,
                        planner,
                        time,
                        ..
                    } = &self.model;
                    backup::save(settings, planner, time, &path)
                }
                Question::OpenAll => self.use_backup(&path),
                Question::Picture(app) => custom::keep(&path).and_then(|picture| {
                    self.model.settings.use_picture(&app, picture);
                    self.use_custom()
                }),
            };
            if let Err(error) = result {
                self.notify_failure(&error)?;
            }
        }
        Ok(())
    }

    fn use_backup(&mut self, path: &str) -> Result<()> {
        let backup = backup::load(path)?;
        self.model.planner = backup.planner;
        self.model.planner.save()?;
        self.model.time = backup.time;
        self.model.time.save()?;
        self.use_settings(backup.settings)?;
        self.use_custom()
    }

    /// New names and icons show at once.
    fn use_custom(&mut self) -> Result<()> {
        custom::choose(&self.model.settings.custom);
        self.model.settings.save()?;
        self.apps.refresh();
        self.rebuild_bars()?;
        self.model.installed = self.apps.get();
        self.close_panels();
        Ok(())
    }

    fn use_theme(&mut self, path: &str) -> Result<()> {
        let motif = share::load(&mut self.model.settings, path)?;
        self.model.settings.save()?;
        if let Some(motif) = motif {
            self.set_wallpaper(Some(motif))?;
        }
        self.follow_colors()?;
        self.rebuild_bars()?;
        self.rebuild_widgets()
    }

    /// Our wallpaper changes with the time and the weather, and when a new
    /// version draws it in another way.
    fn follow_wallpaper(&mut self) -> Result<()> {
        let Some(motif) = self.model.settings.motif else {
            return Ok(());
        };
        let weather = &self.model.weather;
        let loads = weather.report.is_none() && weather.error.is_none();
        let settings = &self.model.settings;
        if settings.weather_wallpaper && settings.city.is_some() && loads {
            return Ok(());
        }
        let wanted = self.model.wallpaper(motif);
        if self.wallpaper.replace(wanted) == Some(wanted) {
            return Ok(());
        }
        // The user may have chosen another picture in Windows, or none.
        if wanted.is_outdated().unwrap_or(false) {
            self.set_wallpaper(Some(motif))?;
        }
        Ok(())
    }

    /// The picker shows the colour under the pointer.
    fn follow_picker(&mut self) -> Result<()> {
        match &mut self.picker {
            Some(picker) => picker.follow(&self.model),
            None => Ok(()),
        }
    }

    fn handle_picker(&mut self, msg: &MSG) -> Result<()> {
        let escape = msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE.0 as usize;
        match msg.message {
            WM_LBUTTONUP => {
                if let Some(picker) = self.picker.take() {
                    let text = quick::hex(picker.color());
                    clipboard::write(picker.hwnd, &Content::Text(text.clone()))?;
                    self.notify(fill(t("Zkopírováno: {}"), &[&text]))?;
                }
            }
            WM_RBUTTONUP => self.picker = None,
            _ if escape => self.picker = None,
            _ => {}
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
                desktop::Click::Placed => self.arrange_widgets()?,
                desktop::Click::On(Some(action))
                    if self.model.editing && !matches!(action, Action::ToggleDesktop(_)) => {}
                desktop::Click::On(Some(action)) => self.perform(action)?,
                desktop::Click::On(None) => {}
            },
            WM_RBUTTONUP => {
                let (screen, rows) = (
                    widget.screen,
                    views::desktop::menu(widget.kind, widget.side, &self.model.settings),
                );
                self.close_passing_panels();
                self.menu_widget = Some(index);
                self.open_menu_at_pointer(screen, rows)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Settings stay open like any window.
    fn close_passing_panels(&mut self) {
        if self.panel.as_ref().is_some_and(|panel| !panel.is_window()) {
            self.close_panels();
        }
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
        self.menu_place = Some(menu.place);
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
            self.notify_failure(&error)?;
        }
        self.rebuild_panel()
    }

    fn handle_panel(&mut self, msg: &MSG) -> Result<()> {
        let panel = if self.in_side {
            &mut self.side
        } else {
            &mut self.panel
        };
        let Some(panel) = panel else {
            return Ok(());
        };
        match msg.message {
            WM_MOUSEMOVE => {
                panel.mouse_move(point(msg.lParam), &self.brightness);
                let (slide, moved) = (
                    panel.slide_of_setting(),
                    panel.moved_tiles(point(msg.lParam)),
                );
                if let Some((tile, other)) = moved {
                    tile.move_to(other, &mut self.model.settings.quick_tiles);
                    self.model.settings.save()?;
                    panel.rebuild(&self.model)?;
                    // The held tile has a new place to return to.
                    panel.mouse_move(point(msg.lParam), &self.brightness);
                }
                if let Some((slide, value)) = slide {
                    return self.set_slide(slide, value);
                }
                if let Some(file) = panel.pulled_out(point(msg.lParam)) {
                    // Waits until the user drops the file somewhere.
                    if let Err(error) = dragging::drag_out(msg.hwnd, &file) {
                        self.notify_failure(&error)?;
                    }
                }
            }
            WM_MOUSELEAVE => panel.mouse_leave(),
            WM_LBUTTONDOWN => {
                self.pressed_settings = Some(self.model.settings.clone());
                panel.mouse_down(point(msg.lParam), &self.brightness);
                if let Some((slide, value)) = panel.slide_of_setting() {
                    return self.set_slide(slide, value);
                }
            }
            WM_LBUTTONDBLCLK => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => {
                    self.double_click = true;
                    self.click_in_panel(key, Click::Double)?;
                }
                _ => {
                    panel.mouse_down(point(msg.lParam), &self.brightness);
                    panel.select_word();
                }
            },
            WM_LBUTTONUP if std::mem::take(&mut self.double_click) => {}
            WM_LBUTTONUP => {
                if let Some(action) = panel.mouse_up(point(msg.lParam)) {
                    self.perform(action)?;
                }
                self.remember_change();
                self.model.status.refresh_quick(&self.media);
                for panel in self.panel.iter_mut().chain(&mut self.side) {
                    panel.reload(&self.model)?;
                }
            }
            WM_RBUTTONUP => match panel.action_at(point(msg.lParam)) {
                Some(Action::Tray(key)) => self.click_in_panel(key, Click::Right)?,
                Some(Action::Launch(path) | Action::DragOut(path)) => {
                    self.show_program_menu(&path)?;
                }
                Some(Action::OpenNotification(id)) => self.show_notification_menu(id)?,
                Some(Action::UseOutput(id)) => self.show_output_menu(id)?,
                Some(Action::OpenApp(app)) => {
                    let screen = panel.screen;
                    let rows = [
                        Choice::Launch(app.clone()),
                        Choice::OutOfGroup(app.clone()),
                        Choice::Rename(app),
                    ];
                    self.open_menu_at_pointer(screen, rows.map(Row::Choice).into())?;
                }
                _ => {}
            },
            WM_MOUSEWHEEL => {
                let notches = (msg.wParam.0 >> 16) as i16 / 120;
                panel.scroll(-notches as i32);
                panel.rebuild(&self.model)?;
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(msg.wParam.0 as u16);
                if let Some(changed) = panel.nudge(key, &self.brightness) {
                    if let Some((slide, value)) = changed {
                        self.set_slide(slide, value)?;
                    }
                    self.model.status.refresh_quick(&self.media);
                    return self.reload_panels();
                }
                if let Some(action) = panel.key_down(key) {
                    self.perform(action)?;
                    self.model.status.refresh_quick(&self.media);
                    self.reload_panels()?;
                }
                self.rebuild_panel()?;
            }
            WM_CHAR => {
                if let Some(letter) = char::from_u32(msg.wParam.0 as u32) {
                    panel.type_letter(letter);
                    if calc::needs_rates(&panel.state.input) {
                        self.exchange.refresh();
                        self.model.rates = self.exchange.get();
                    }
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
            Err(error) => self.notify_failure(&error),
        }
    }

    fn try_to_perform(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Volume | Action::AppVolume(_) | Action::Brightness | Action::Slide(_) => {}
            Action::UseOutput(id) => sound::use_output(&id)?,
            Action::SetPart(part, on) => {
                self.quick.set(part, on);
                self.model.quick = self.quick.get();
            }
            Action::SetRate(rate) => self.quick.set_rate(rate),
            Action::Project(projection) => self.quick.project(projection),
            Action::ToggleAwake => {
                self.model.awake = !self.model.awake;
                system::keep_awake(self.model.awake);
            }
            Action::TogglePlaying => self.model.playing = !self.model.playing,
            Action::PickColor => {
                self.close_panels();
                self.picker = Some(Picker::open(self.graphics.clone(), &self.model)?);
            }
            Action::ShowDesktop => {
                self.close_panels();
                system::show_desktop();
            }
            Action::PinTile(tile) => {
                tile.toggle(&mut self.model.settings.tiles);
                self.model.settings.save()?;
            }
            Action::ChooseTile(tile) => {
                tile.toggle(&mut self.model.settings.quick_tiles);
                self.model.settings.save()?;
            }
            Action::ShowPanel(widget) => self.toggle_side(widget)?,
            Action::DragOut(path) => system::open(&path),
            Action::TakeFromShelf(index) => {
                self.model.shelf.files.remove(index);
                self.model.shelf.save()?;
            }
            Action::ClearShelf => {
                self.model.shelf.files.clear();
                self.model.shelf.save()?;
            }
            Action::SetEdge(edge) => {
                self.model.settings.edge = edge;
                self.model.settings.save()?;
                self.rebuild_bars()?;
                self.arrange_widgets()?;
            }
            Action::SetLanguage(language) => {
                self.model.settings.language = language;
                self.model.settings.save()?;
                lang::choose(language);
                desktop_menu::add()?;
                self.rebuild_widgets()?;
            }
            Action::SetLive(live) => {
                self.model.settings.live = live;
                self.model.settings.save()?;
            }
            Action::ShowYear => {
                if let Some(screen) = self.screen_with_pointer() {
                    self.open_panel(screen, Widget::Year, Place::Center)?;
                }
            }
            Action::SaveAll => self.dialogs.ask(Question::SaveAll),
            Action::LoadAll => self.dialogs.ask(Question::OpenAll),
            Action::BinDownloads => {
                if let Some(Details::Downloads(chosen)) = self.details() {
                    self.bin.add(chosen);
                    self.close_panels();
                }
            }
            Action::SaveTheme => self.dialogs.ask(Question::SaveTheme),
            Action::LoadTheme => self.dialogs.ask(Question::OpenTheme),
            Action::ChoosePhotos => self.dialogs.ask(Question::PhotoFolder),
            Action::OpenWidget(kind) => {
                self.menu_widget = self.widgets.iter().position(|widget| widget.kind == kind);
                if let Some(widget) = views::extras::panel_of(kind) {
                    self.open_beside_widget(widget)?;
                }
            }
            Action::ShowGuide => {
                if let Some(screen) = self.screen_with_pointer() {
                    self.close_panels();
                    self.open_panel(screen, Widget::Guide, Place::Center)?;
                }
            }
            Action::ChooseDate(date) => {
                let text = self.input().trim().to_string();
                let settings = &mut self.model.settings;
                let old = settings.countdown.take().map(|countdown| countdown.name);
                let name = if text.is_empty() {
                    old.unwrap_or_default()
                } else {
                    text
                };
                settings.countdown = Some(Countdown { name, date });
                settings.save()?;
                self.refresh_widgets()?;
            }
            Action::DeleteNote(index) => {
                self.model.planner.notes.remove(index);
                self.model.planner.save()?;
                self.refresh_widgets()?;
            }
            Action::PinApp(app) => {
                let pinned = &mut self.model.settings.pinned;
                if pinned.contains(&app) {
                    pinned.retain(|known| *known != app);
                } else {
                    pinned.push(app);
                }
                self.model.settings.save()?;
            }
            Action::CopyText(text) => {
                if let Some(panel) = &self.panel {
                    clipboard::write(panel.hwnd, &Content::Text(text))?;
                }
                self.close_panels();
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
            Action::Record(does) => {
                let again = self.model.recording.as_ref() == Some(&does);
                self.model.recording = (!again).then_some(does);
                keys::record(!again);
            }
            Action::ForgetKeys(does) => {
                self.model.settings.set_keys(does, None);
                self.model.settings.save()?;
                keys::enable(&self.model.settings);
            }
            Action::ShowOutputs(app) => self.show_outputs(app)?,
            Action::ShowOutputMenu(id) => self.show_output_menu(id)?,
            Action::ReturnOutput(id) => {
                let settings = &mut self.model.settings;
                settings.change_output(&id, |own| own.hidden = false);
                settings.save()?;
            }
            Action::ForgetOutputName(id) => self.name_output(&id, "")?,
            Action::MuteApp(app, mute) => sound::mute_app(&app, mute)?,
            Action::TakeBack => self.take_back()?,
            Action::Connect(profile) => network::connect(&profile),
            Action::Open(target) => system::open(&target),
            Action::Media(player, command) => self.media.send(player, command),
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
            Action::Close if self.in_side => self.close_side(),
            Action::Close => self.close_panels(),
            Action::SetTheme(theme) => {
                self.model.settings.theme = theme;
                self.model.settings.save()?;
                self.follow_colors()?;
            }
            Action::SetStyle(style) => {
                let settings = &mut self.model.settings;
                settings.style = style;
                settings.save()?;
                let motif = style.motif().filter(|_| settings.style_wallpaper);
                self.follow_colors()?;
                if motif.is_some() {
                    self.set_wallpaper(motif)?;
                }
            }
            Action::SetTypeface(typeface) => {
                self.model.settings.own_style.typeface = typeface;
                self.model.settings.save()?;
                self.follow_colors()?;
            }
            Action::SetSpeed(speed) => {
                self.model.settings.speed = speed;
                self.model.settings.save()?;
                self.use_speed();
            }
            Action::SetPointerLook(look) => {
                self.model.settings.pointer_material = look;
                self.model.settings.save()?;
                self.follow_pointer();
            }
            Action::SetGlide(glide) => {
                self.model.settings.pointer_feel = glide;
                self.model.settings.save()?;
                self.follow_pointer();
            }
            Action::SetBars(kind, bars) => {
                let settings = &mut self.model.settings;
                settings.change_widget(kind, |look| look.bars = bars);
                settings.save()?;
                self.refresh_widgets()?;
            }
            Action::ResetWidget(kind) => {
                let settings = &mut self.model.settings;
                settings.change_widget(kind, |look| *look = WidgetLook::default());
                settings.save()?;
                self.refresh_widgets()?;
            }
            Action::Toggle(switch) => {
                let value = switch.of(&mut self.model.settings);
                *value = !*value;
                self.model.settings.save()?;
                keys::enable(&self.model.settings);
                self.follow_colors()?;
                self.follow_wallpaper()?;
                if matches!(switch, Switch::Autohide | Switch::ShowCorner) {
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
                        look: WidgetLook::default(),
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
                    self.model.timer = Some(Timer::start(minutes as u64));
                }
            }
            Action::StopTimer => self.model.timer = None,
            Action::PauseTimer => {
                if let Some(timer) = &mut self.model.timer {
                    timer.pause();
                }
            }
            Action::AddMinute => {
                if let Some(timer) = &mut self.model.timer {
                    timer.add_minute();
                }
            }
            Action::LeaveCorner => self.leave_corner()?,
            Action::ShowTopic(topic) => {
                let hides = &mut self.model.settings.island_hides;
                if hides.contains(&topic) {
                    hides.retain(|one| *one != topic);
                } else {
                    hides.push(topic);
                }
                self.model.settings.save()?;
                self.follow_island()?;
            }
            Action::SetIsland(place) => {
                let settings = &mut self.model.settings;
                settings.island = place;
                (settings.island_spot, settings.island_at) = (BarSpot::USUAL, ISLAND_AT);
                settings.save()?;
                self.topics.end_flash();
                self.rebuild_bars()?;
            }
            Action::Timer(minutes) => {
                self.close_panels();
                self.model.timer = Some(Timer::start(minutes as u64));
            }
            Action::Remind(text, minutes) => {
                self.close_panels();
                self.model.planner.remind(search::moment(minutes), text);
                self.model.planner.save()?;
            }
            Action::PlanLeaving(how @ (Leave::Lock | Leave::Sleep), 0) => {
                self.close_panels();
                system::leave(how)?;
            }
            Action::PlanLeaving(how, minutes) => {
                // Time to change one's mind.
                const SECONDS: u64 = 10;
                self.close_panels();
                let timer = Timer::of_seconds((minutes as u64 * 60).max(SECONDS));
                self.model.planned = Some(Planned { how, timer });
                self.show_notice(Details::Leaving, NOTICE_POLLS)?;
            }
            Action::CancelLeaving => {
                self.close_panels();
                self.model.planned = None;
                self.notice = None;
            }
            Action::LeaveNow => {
                if let Some(planned) = self.model.planned.take() {
                    system::leave(planned.how)?;
                }
            }
            Action::SetVolume(level) => {
                self.close_panels();
                sound::set_volume(level)?;
            }
            Action::EmptyBin => {
                self.bin.empty();
                self.close_panels();
            }
            Action::ToggleTodo(index) => {
                let todo = &mut self.model.planner.todos[index];
                todo.done = !todo.done;
                self.model.planner.save()?;
            }
            Action::DeleteTodo(index) => {
                let before = self.model.planner.clone();
                self.model.planner.todos.remove(index);
                self.model.planner.save()?;
                self.offer_back(t("Úkol je smazaný"), Lost::Planner(before))?;
            }
            Action::DeleteEvent(index) => {
                let before = self.model.planner.clone();
                self.model.planner.events.remove(index);
                self.model.planner.save()?;
                self.offer_back(t("Událost je smazaná"), Lost::Planner(before))?;
            }
            Action::DismissNotifications(ids) => {
                self.keep_banners(|one| !ids.contains(&one.id))?;
                self.dismissed.extend(&ids);
                self.read_notifications();
                self.offer_back(t("Oznámení jsou smazaná"), Lost::Notifications(ids))?;
            }
            Action::OpenNotification(id) => {
                let list = &self.model.notifications.list;
                let path = list.iter().find(|one| one.id == id);
                let path = path.map(|one| one.path.clone());
                self.dismiss(vec![id])?;
                self.close_panels();
                // The program may have taken it back just now.
                if let Some(path) = path {
                    system::open(&path);
                }
            }
            Action::HideBanner(id) => self.keep_banners(|one| one.id != id)?,
            Action::ShowPauses => {
                let panel = self.current().as_ref();
                let button = panel
                    .and_then(|panel| Some((panel.screen, panel.place_of(&Action::ShowPauses)?)));
                if let Some((screen, button)) = button {
                    let rows = pauses(&self.model);
                    self.open_menu(screen, rows, Place::Above(button))?;
                }
            }
            Action::ToggleQuiet => {
                let quiet = self.model.settings.is_quiet();
                let pause = if quiet { Pause::Off } else { Pause::Always };
                self.pause(pause)?;
            }
            Action::AllowApp(path) => {
                self.model.settings.silent_apps.retain(|one| *one != path);
                self.model.settings.save()?;
            }
            Action::Undo => {
                if let Some(settings) = self.changes.pop() {
                    self.use_settings(settings)?;
                }
                // This must not count as another change.
                self.pressed_settings = None;
                self.model.can_undo = !self.changes.is_empty();
            }
            Action::ResetSettings => self.use_settings(self.model.settings.reset())?,
            Action::ReportBug => system::open(&crash::report()?),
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
                self.close_panels();
                system::open(&target);
            }
            Action::OpenApp(app) => {
                self.close_panels();
                let installed = &self.model.installed.apps;
                let mut windows = layouts::others()?.into_iter();
                match windows.find(|(_, owner)| app.owns(owner, installed)) {
                    Some((window, _)) => windows_list::activate(window),
                    None => system::open(&app.path),
                }
            }
            Action::ChoosePicture(app) => self.dialogs.ask(Question::Picture(app)),
            Action::ForgetCustom(app) => {
                self.model.settings.forget_custom(&app);
                self.use_custom()?;
            }
            Action::UseLayout(index) => {
                self.close_panels();
                let layout = &self.model.settings.layouts[index];
                let installed = &self.model.installed.apps;
                let arranger = Arranger::start(layout, &layouts::others()?, installed)?;
                self.arranger = Some(arranger);
            }
            Action::DeleteLayout(index) => {
                self.model.settings.layouts.remove(index);
                self.model.settings.save()?;
            }
            Action::ShowTriggers(index) => self.show_triggers(index)?,
            Action::Leave(how) => {
                self.close_panels();
                system::leave(how)?;
            }
            Action::OpenSettings => {
                if let Some(screen) = self.screen_with_pointer() {
                    self.close_panels();
                    self.open_panel(screen, Widget::Settings, Place::Center)?;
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
                if matches!(action, Action::ChooseTiles(_)) {
                    self.close_side();
                }
                if let Some(panel) = self.current() {
                    panel.state.change(action);
                }
                self.read_usage()?;
            }
        }
        self.model.clipboard.clone_from(&self.clipboard.entries);
        Ok(())
    }

    fn details(&mut self) -> Option<Details> {
        let panel = self.current().as_ref();
        panel.map(|panel| panel.state.details.clone())
    }

    fn input(&mut self) -> &str {
        let panel = self.current().as_ref();
        panel.map_or("", |panel| &panel.state.input)
    }

    fn rebuild_panel(&mut self) -> Result<()> {
        for panel in self.panel.iter_mut().chain(&mut self.side) {
            panel.rebuild(&self.model)?;
        }
        Ok(())
    }

    fn clear_input(&mut self) {
        if let Some(panel) = self.current() {
            panel.state.input.clear();
        }
    }

    /// The widgets show what the user wrote at once.
    fn refresh_widgets(&mut self) -> Result<()> {
        for widget in &mut self.widgets {
            widget.rebuild(&self.model)?;
        }
        Ok(())
    }

    /// Adds or finds what the user wrote, depending on the panel.
    fn submit(&mut self) -> Result<()> {
        let Some(panel) = self.current() else {
            return Ok(());
        };
        let State { details, input, .. } = &panel.state;
        let (widget, details, input) = (panel.widget, details.clone(), input.clone());
        let text = input.trim();
        if text.is_empty() {
            return Ok(());
        }
        match &details {
            _ if widget == Widget::Notes => {
                self.model.planner.notes.push(text.to_string());
                self.refresh_widgets()?;
            }
            Details::Countdown { .. } => {
                let settings = &mut self.model.settings;
                let date = settings.countdown.as_ref().map(|countdown| countdown.date);
                let name = text.to_string();
                let date = date.unwrap_or_else(crate::calendar::next_new_year);
                settings.countdown = Some(Countdown { name, date });
                settings.save()?;
                self.clear_input();
                return self.refresh_widgets();
            }
            Details::Home {
                tab: Tab::Todos, ..
            } => self.model.planner.add_todo(text),
            Details::Home { day, .. } => self.model.planner.add_event(*day, text),
            Details::Naming(app) => {
                self.model.settings.rename(app, text);
                return self.use_custom();
            }
            Details::NamingOutput(output) => return self.name_output(&output.id, text),
            _ if widget == Widget::Layouts => {
                let windows = layouts::others()?.into_iter();
                let spots = windows.filter_map(|(window, owner)| {
                    let app = self.program(&owner);
                    // Nothing could open it again.
                    layouts::spot(window, app).filter(|spot| !spot.app.path.is_empty())
                });
                let (name, windows) = (text.to_string(), spots.collect());
                let layout = Layout { name, windows };
                self.model.settings.layouts.push(layout);
                self.clear_input();
                return self.model.settings.save();
            }
            Details::Page(Page::Profiles) => {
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
        self.close_panels();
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
                let free = bar::free_space(&widget.screen, self.model.settings.dock());
                let position =
                    desktop::aligned(side, widget.pixels(), free, &widget.screen, &placed);
                widget.move_to(position, &self.model)?;
            }
            placed.push(widget.place());
        }
        for widget in &self.widgets {
            widget.remember(&mut self.model.settings.desktop);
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
        let wallpaper = chosen.map(|motif| self.model.wallpaper(motif));
        let settings = &mut self.model.settings;
        match wallpaper {
            Some(wallpaper) => {
                if settings.original_wallpaper.is_none() {
                    settings.original_wallpaper = Some(wallpaper::current()?);
                }
                // The largest screen decides, smaller ones scale the picture.
                let sizes = self.screens.iter().map(|screen| {
                    let rect = screen.rect;
                    (rect.right - rect.left, rect.bottom - rect.top)
                });
                if let Some((width, height)) = sizes.max_by_key(|(width, _)| *width) {
                    wallpaper.use_on_desktop(width as usize, height as usize);
                    self.wallpaper = Some(wallpaper);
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

    /// Everything changes while the user moves the slider.
    fn set_slide(&mut self, slide: Slide, value: f32) -> Result<()> {
        let settings = &mut self.model.settings;
        if value == slide.get(settings) {
            return Ok(());
        }
        slide.set(settings, value);
        settings.save()?;
        match slide {
            Slide::BarSize => {
                self.rebuild_bars()?;
                self.arrange_widgets()?;
            }
            Slide::WidgetOpacity(_) | Slide::WidgetHue(_) => self.refresh_widgets()?,
            Slide::PointerSize
            | Slide::PointerAmount
            | Slide::PointerHue
            | Slide::PointerSaturation
            | Slide::PointerLightness => self.follow_pointer(),
            _ => self.follow_colors()?,
        }
        self.rebuild_panel()
    }

    /// Keeps the settings from before the click if it has changed them.
    fn remember_change(&mut self) {
        let settings = &self.model.settings;
        let in_settings = self.panel.as_ref().is_some_and(Panel::is_window);
        if let Some(before) = self.pressed_settings.take()
            && in_settings
            && before.clone().with_memory_of(settings) != *settings
        {
            self.changes.push(before);
            if self.changes.len() > MOST_CHANGES {
                self.changes.remove(0);
            }
            self.model.can_undo = true;
        }
    }

    /// Replaces everything that the user can choose.
    fn use_settings(&mut self, settings: Settings) -> Result<()> {
        let settings = settings.with_memory_of(&self.model.settings);
        let old = std::mem::replace(&mut self.model.settings, settings);
        let settings = &self.model.settings;
        settings.save()?;
        lang::choose(settings.language);
        desktop_menu::add()?;
        keys::enable(settings);
        self.use_speed();
        let settings = &self.model.settings;
        let look = |settings: &Settings| {
            let light = (settings.time_of_day, settings.weather_wallpaper);
            (settings.motif, settings.variant, light)
        };
        if look(settings) != look(&old) {
            self.set_wallpaper(self.model.settings.motif)?;
        }
        self.follow_colors()?;
        self.rebuild_bars()?;
        self.rebuild_widgets()
    }

    fn dismiss(&mut self, ids: Vec<u32>) -> Result<()> {
        self.keep_banners(|one| !ids.contains(&one.id))?;
        self.center.remove(ids);
        self.read_notifications();
        Ok(())
    }

    fn read_notifications(&mut self) {
        self.model.notifications = self.center.get();
        let list = &mut self.model.notifications.list;
        let dismissed = &mut self.dismissed;
        dismissed.retain(|id| list.iter().any(|one| one.id == *id));
        list.retain(|one| !dismissed.contains(&one.id));
    }

    /// Lets the user return for a while what was just removed.
    fn offer_back(&mut self, text: &'static str, lost: Lost) -> Result<()> {
        self.forget_removed();
        self.lost = Some(lost);
        let (Some(screen), Some(cursor)) = (self.screen_with_pointer(), system::cursor()) else {
            return Ok(());
        };
        let (graphics, place) = (self.graphics.clone(), Place::point(cursor));
        let (widget, details) = (Widget::TakeBack, Details::TakeBack(text));
        let panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.removed = Some((panel, Instant::now()));
        Ok(())
    }

    fn take_back(&mut self) -> Result<()> {
        self.removed = None;
        match self.lost.take() {
            Some(Lost::Settings(before)) => self.use_settings(*before),
            Some(Lost::Planner(before)) => {
                self.model.planner = before;
                self.model.planner.save()?;
                self.refresh_widgets()
            }
            Some(Lost::Notifications(ids)) => {
                self.dismissed.retain(|id| !ids.contains(id));
                self.read_notifications();
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// The user did not want it back.
    fn forget_removed(&mut self) {
        self.removed = None;
        if let Some(Lost::Notifications(ids)) = self.lost.take() {
            self.center.remove(ids);
        }
    }

    fn pause(&mut self, pause: Pause) -> Result<()> {
        self.model.settings.quiet_until = pause.until(clipboard::now());
        if pause != Pause::Off {
            self.banner = None;
        }
        self.model.settings.save()
    }

    /// A bar that hides itself reserves no space, so it has to start again.
    fn rebuild_bars(&mut self) -> Result<()> {
        self.tip = None;
        self.preview = None;
        // They belong to the bars.
        self.islands.clear();
        self.bars.clear();
        for &screen in &self.screens {
            let graphics = self.graphics.clone();
            self.bars
                .push(Bar::new(graphics, screen, &self.model.settings)?);
        }
        if self.model.settings.island != IslandPlace::Off {
            for bar in &self.bars {
                let island = Island::new(&self.graphics, bar, &self.model)?;
                self.islands.push(island);
            }
        }
        self.update_islands()?;
        // Without this the bar would blink.
        let windows = windows_list::open_windows()?;
        for bar in &mut self.bars {
            bar.update(&windows, &self.model, true)?;
            bar.jump(&self.model)?;
        }
        Ok(())
    }

    /// Programs on the bar follow with the next poll.
    fn use_profile(&mut self, index: usize) -> Result<()> {
        self.model.settings.use_profile(index);
        self.model.settings.profile_before = None;
        self.model.settings.save()?;
        self.rebuild_widgets()
    }

    /// The same button closes its panel, another one replaces it.
    fn toggle_panel(&mut self, index: usize, widget: Widget, button: Kind) -> Result<()> {
        let bar = &self.bars[index];
        // Panels opened from the keyboard may have no button.
        let place = Place::Bar(bar.place_of(button).unwrap_or(bar.middle()));
        let screen = bar.screen;
        let is_open = |panel: &Panel| panel.widget == widget && panel.place == place;
        let was_open = self.panel.as_ref().is_some_and(is_open);
        self.close_panels();
        if was_open {
            return Ok(());
        }
        self.open_panel(screen, widget, place)
    }

    fn open_panel(&mut self, screen: Screen, widget: Widget, place: Place) -> Result<()> {
        self.close_panels();
        // They wait in the list and must not cover the panel.
        self.banner = None;
        self.islands.iter_mut().for_each(Island::close);
        self.panel = Some(self.new_panel(screen, widget, place)?);
        Ok(())
    }

    /// Opens the list of a tile next to the panel, at the height of the tile.
    /// The same arrow closes it again.
    fn toggle_side(&mut self, widget: Widget) -> Result<()> {
        let was_open = self.side.as_ref().is_some_and(|side| side.widget == widget);
        self.close_side();
        let Some(panel) = self.panel.as_ref().filter(|_| !was_open) else {
            return Ok(());
        };
        let Some(tile) = panel.place_of(&Action::ShowPanel(widget)) else {
            return Ok(());
        };
        let (screen, previous) = (panel.screen, panel.previous);
        let place = Place::Beside(RECT {
            top: tile.top,
            bottom: tile.bottom,
            ..panel.rect()
        });
        let mut side = self.new_panel(screen, widget, place)?;
        // Pasting goes to the window that was active before both of them.
        side.previous = previous;
        self.side = Some(side);
        Ok(())
    }

    fn new_panel(&mut self, screen: Screen, widget: Widget, place: Place) -> Result<Panel> {
        match widget {
            Widget::Start | Widget::Search => {
                self.model.recent = apps::recent_files()?;
                let windows = windows_list::open_windows()?.into_iter();
                self.model.windows = windows.map(windows_list::describe).collect();
                self.apps.refresh();
            }
            Widget::Clock | Widget::Notifications => self.center.refresh(),
            Widget::Wifi => {
                network::scan();
                self.quick.refresh();
            }
            Widget::Quick | Widget::Bluetooth | Widget::Project | Widget::Refresh => {
                self.quick.refresh()
            }
            Widget::System => self.model.usage.clear(),
            Widget::Downloads => self.downloads.refresh(),
            _ => {}
        }
        let details = Details::first(widget, &self.model);
        let graphics = self.graphics.clone();
        Panel::open(graphics, screen, widget, place, details, &self.model)
    }

    fn screen_with_pointer(&self) -> Option<Screen> {
        let cursor = system::cursor()?;
        let holds = |screen: &&Screen| system::contains(&screen.rect, cursor);
        self.screens.iter().find(holds).copied()
    }

    fn bar_with_pointer(&self) -> Option<usize> {
        let screen = self.screen_with_pointer()?;
        self.bars.iter().position(|bar| bar.screen == screen)
    }

    /// Opens on the screen with the pointer.
    fn open_from_keyboard(&mut self, widget: Widget) -> Result<()> {
        // Notifications belong to the clock.
        let button = match widget {
            Widget::Notifications => Widget::Clock,
            _ => widget,
        };
        match self.bar_with_pointer() {
            Some(index) => self.toggle_panel(index, widget, Kind::Widget(button)),
            None => Ok(()),
        }
    }

    fn pinned(&self, number: u64) -> Option<&Program> {
        let mut pins = self.model.settings.bar_pins.iter();
        pins.find(|app| bar::pin_number(app) == number)
    }

    fn click_in_panel(&mut self, key: tray::Key, click: Click) -> Result<()> {
        let Some(panel) = self.current() else {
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
                let windows = bar.windows_of(Kind::App(window)).to_vec();
                let on_top = windows_list::is_on_top(window);
                rows.push(Row::Choice(Choice::OnTop(window, !on_top)));
                rows.push(Row::Choice(Choice::CloseWindows(windows)));
                rows
            }
            Some(Kind::Pinned(number)) => {
                let Some(app) = self.pinned(number).cloned() else {
                    return Ok(());
                };
                if app.is_group() {
                    let rows = [Choice::Rename(app.clone()), Choice::Ungroup(app)];
                    let rows = rows.map(Row::Choice).into();
                    let button = bar.place_of(Kind::Pinned(number)).map(Place::Bar);
                    let place = button.unwrap_or(Place::Bar(bar.middle()));
                    self.close_passing_panels();
                    return self.open_menu(screen, rows, place);
                }
                let id = app.id().unwrap_or_default().to_string();
                self.program_rows(app, &id)
            }
            kind => {
                let mut rows = part_rows(kind, &self.model);
                if !rows.is_empty() {
                    rows.push(Row::Line);
                }
                rows.extend(self.bar_rows());
                rows
            }
        };
        let button = kind.and_then(|kind| bar.place_of(kind));
        self.close_passing_panels();
        match button {
            Some(button) => self.open_menu(screen, rows, Place::Bar(button)),
            None => self.open_menu_at_pointer(screen, rows),
        }
    }

    /// What every menu of the bar ends with.
    fn bar_rows(&self) -> Vec<Row> {
        let settings = &self.model.settings;
        let mut rows = Vec::new();
        // Hidden parts must be easy to bring back.
        if settings.island == IslandPlace::Off {
            rows.push(Row::Choice(Choice::Island(IslandPlace::Bar)));
        }
        let parts = [
            Switch::ShowMeters,
            Switch::ShowMusic,
            Switch::ShowSearch,
            Switch::ShowWeather,
            Switch::ShowKeyboard,
            Switch::ShowPrivacy,
            Switch::ShowFox,
            Switch::ShowCorner,
        ];
        for switch in parts {
            // The island shows the music.
            let shown = switch == Switch::ShowMusic && settings.island != IslandPlace::Off;
            if !shown && !*switch.of(&mut settings.clone()) {
                rows.push(Row::Choice(Choice::Part { switch, on: false }));
            }
        }
        if !rows.is_empty() {
            rows.push(Row::Line);
        }
        if settings.profiles.len() > 1 {
            rows.push(Row::Heading(t("Profil").into()));
            for (index, profile) in settings.profiles.iter().enumerate() {
                rows.push(Row::Choice(Choice::Profile {
                    index,
                    name: profile.name.clone(),
                    used: index == settings.profile,
                }));
            }
            rows.push(Row::Line);
        }
        rows.extend(
            [
                Choice::Edit,
                Choice::Layouts,
                Choice::ShowDesktop,
                Choice::Page {
                    symbol: "\u{E9D9}",
                    name: t("Správce úloh"),
                    target: "taskmgr.exe",
                },
                Choice::Settings,
                Choice::Quit,
            ]
            .map(Row::Choice),
        );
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
        let place = Place::Above(button);
        let rows = ways.map(|way| Row::Choice(Choice::Leave(way)));
        self.open_menu(screen, rows.into(), place)
    }

    /// What can be done with speakers or headphones.
    fn show_output_menu(&mut self, id: String) -> Result<()> {
        let Some(panel) = self.current().as_ref() else {
            return Ok(());
        };
        let button = panel.place_of(&Action::ShowOutputMenu(id.clone()));
        let (Details::Sound { outputs, .. }, Some(button)) = (&panel.state.details, button) else {
            return Ok(());
        };
        let Some(output) = outputs.iter().find(|output| output.id == id) else {
            return Ok(());
        };
        let mut rows = vec![Row::Choice(Choice::NameOutput(output.clone()))];
        // The one that plays cannot disappear.
        if !output.used {
            rows.push(Row::Choice(Choice::HideOutput(output.clone())));
        }
        let screen = panel.screen;
        self.open_menu(screen, rows, Place::Above(button))
    }

    /// Goes back to the sound panel, which shows the new name.
    fn name_output(&mut self, id: &str, name: &str) -> Result<()> {
        let settings = &mut self.model.settings;
        settings.change_output(id, |own| own.name = name.into());
        settings.save()?;
        self.close_panels();
        match self.bar_with_pointer() {
            Some(index) => self.toggle_panel(index, Widget::Sound, Kind::Widget(Widget::Sound)),
            None => Ok(()),
        }
    }

    /// The next speakers or headphones that are not hidden.
    fn use_next_output(&mut self, index: usize) -> Result<()> {
        let mut outputs = sound::outputs()?;
        self.model.settings.dress(&mut outputs);
        outputs.retain(|output| !output.hidden);
        let Some(used) = outputs.iter().position(|output| output.used) else {
            return Ok(());
        };
        let next = &outputs[(used + 1) % outputs.len()];
        sound::use_output(&next.id)?;
        self.model.status.volume = sound::volume().ok();
        let button = self.bars[index].place_of(Kind::Widget(Widget::Sound));
        let Some(button) = button else {
            return Ok(());
        };
        let (symbol, text) = ("\u{E7F5}", next.name.clone());
        self.open_indicator(Details::Said { symbol, text }, index, button)
    }

    fn reload_panels(&mut self) -> Result<()> {
        for panel in self.panel.iter_mut().chain(&mut self.side) {
            panel.reload(&self.model)?;
        }
        Ok(())
    }

    /// Outputs that the program can play through.
    fn show_outputs(&mut self, app: String) -> Result<()> {
        let Some(panel) = self.current().as_ref() else {
            return Ok(());
        };
        let (Details::Sound { outputs, apps, .. }, Some(button)) = (
            &panel.state.details,
            panel.place_of(&Action::ShowOutputs(app.clone())),
        ) else {
            return Ok(());
        };
        let chosen = apps.iter().find(|one| one.name == app);
        let chosen = chosen.and_then(|one| one.output.clone());
        let row = |output: Option<Output>| {
            let used = output.as_ref().map(|output| &output.id) == chosen.as_ref();
            let app = app.clone();
            Row::Choice(Choice::Output { app, output, used })
        };
        let shown = |output: &&Output| !output.hidden || Some(&output.id) == chosen.as_ref();
        let outputs = outputs.iter().filter(shown).cloned().map(Some);
        let rows = std::iter::once(None).chain(outputs).map(row).collect();
        let screen = panel.screen;
        self.open_menu(screen, rows, Place::Above(button))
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
                    let text = fill(t("Nabídka se nenačetla: {}"), &[&error.message()]);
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
            rows.push(Row::Choice(self.pin_to_bar(app.clone())));
            rows.push(Row::Choice(Choice::Rename(app.clone())));
            rows.push(Row::Heading(t("Dát do skupiny").into()));
            let groups = self.model.settings.groups();
            rows.extend(groups.map(|group| {
                let (path, name) = (group.path.clone(), group.name.clone());
                Row::Choice(Choice::IntoGroup(app.clone(), path, name))
            }));
            rows.push(Row::Choice(Choice::NewGroup(app)));
            rows.push(Row::Line);
        }
        rows
    }

    /// What can turn the profile on: open programs and those already chosen.
    fn show_triggers(&mut self, index: usize) -> Result<()> {
        let panel = self.current().as_ref();
        let button = panel.and_then(|panel| {
            let place = panel.place_of(&Action::ShowTriggers(index))?;
            Some((panel.screen, place))
        });
        let Some((screen, button)) = button else {
            return Ok(());
        };
        let profile = &self.model.settings.profiles[index];
        let mut apps = profile.apps.clone();
        for (_, owner) in layouts::others()? {
            let app = self.program(&owner);
            let known = apps.iter().any(|known| known.path == app.path);
            if !known && !app.path.is_empty() {
                apps.push(app);
            }
        }
        let on = profile.full_screen;
        let mut rows = vec![
            Row::Heading(t("Přepnout sám, když běží").into()),
            Row::Choice(Choice::FullScreen { index, on }),
        ];
        rows.extend(apps.into_iter().map(|app| {
            let on = profile.apps.contains(&app);
            Row::Choice(Choice::Trigger { index, app, on })
        }));
        self.open_menu(screen, rows, Place::Above(button))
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
        let choices = [in_start, self.pin_to_bar(app.clone()), Choice::Rename(app)];
        self.open_menu_at_pointer(screen, choices.map(Row::Choice).into())
    }

    fn show_notification_menu(&mut self, id: u32) -> Result<()> {
        let list = &self.model.notifications.list;
        let (Some(one), Some(screen)) = (
            list.iter().find(|one| one.id == id),
            self.screen_with_pointer(),
        ) else {
            return Ok(());
        };
        let mut rows = pauses(&self.model);
        if self.model.settings.own_banners {
            let (path, silent) = (one.path.clone(), &self.model.settings.silent_apps);
            let on = silent.contains(&path);
            rows.insert(0, Row::Choice(Choice::Silence { path, on }));
            rows.insert(1, Row::Line);
        }
        let settings = Choice::Page {
            symbol: "\u{E713}",
            name: t("Nastavení oznámení"),
            target: "ms-settings:notifications",
        };
        rows.push(Row::Choice(settings));
        self.open_menu_at_pointer(screen, rows)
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
        self.open_menu(screen, rows, Place::point(cursor))
    }

    fn open_menu(&mut self, screen: Screen, rows: Vec<Row>, place: Place) -> Result<()> {
        let details = Details::Menu(rows);
        let graphics = self.graphics.clone();
        let widget = Widget::Menu;
        let menu = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        self.menu = Some(menu);
        Ok(())
    }

    fn choose(&mut self, choice: Choice, screen: Screen) -> Result<()> {
        let removes = choice.removes();
        let before = removes.map(|_| Box::new(self.model.settings.clone()));
        self.do_choice(choice, screen)?;
        match removes.zip(before) {
            Some((text, before)) => self.offer_back(text, Lost::Settings(before)),
            None => Ok(()),
        }
    }

    fn do_choice(&mut self, choice: Choice, screen: Screen) -> Result<()> {
        let settings = &mut self.model.settings;
        match choice {
            Choice::Open(entry) => {
                self.close_panels();
                entry.open()?;
            }
            Choice::Launch(app) => {
                self.close_panels();
                system::open(&app.path);
            }
            Choice::PinToBar(app) => settings.bar_pins.push(app),
            Choice::UnpinFromBar(app) => settings.bar_pins.retain(|pinned| *pinned != app),
            Choice::PinToStart(app) => settings.pinned.push(app),
            Choice::UnpinFromStart(app) => settings.pinned.retain(|pinned| *pinned != app),
            Choice::NewGroup(app) => {
                let group = settings.new_group(app);
                settings.save()?;
                self.rebuild_bars()?;
                return self.open_naming(screen, Details::Naming(group));
            }
            Choice::IntoGroup(app, group, _) => {
                settings.put_in_group(app, &group);
                settings.save()?;
                return self.rebuild_bars();
            }
            Choice::OutOfGroup(app) => {
                settings.take_from_group(&app);
                settings.save()?;
                return self.rebuild_bars();
            }
            Choice::Ungroup(group) => {
                settings.ungroup(&group.path);
            }
            Choice::Rename(app) => return self.open_naming(screen, Details::Naming(app)),
            Choice::NameOutput(output) => {
                return self.open_naming(screen, Details::NamingOutput(output));
            }
            Choice::HideOutput(output) => {
                settings.change_output(&output.id, |own| own.hidden = true);
                settings.save()?;
                return self.reload_panels();
            }
            Choice::Layouts => {
                let place = self.menu_place.take().unwrap_or(Place::Center);
                return self.open_panel(screen, Widget::Layouts, place);
            }
            Choice::Edit => {
                let place = self.menu_place.take();
                return self.start_editing(place);
            }
            Choice::UnpinTray(program) => settings.tray_pins.retain(|pin| *pin != program),
            Choice::Trigger { index, app, on } => {
                let apps = &mut settings.profiles[index].apps;
                if on {
                    apps.retain(|known| *known != app);
                } else {
                    apps.push(app);
                }
            }
            Choice::FullScreen { index, on } => settings.profiles[index].full_screen = !on,
            Choice::CloseWindows(windows) => windows.into_iter().for_each(windows_list::close),
            Choice::OnTop(window, on) => return self.keep_on_top(window, on),
            Choice::Output { app, output, .. } => {
                sound::set_app_output(&app, output.as_ref().map(|output| output.id.as_str()))?;
                for panel in self.panel.iter_mut().chain(&mut self.side) {
                    panel.reload(&self.model)?;
                }
                return Ok(());
            }
            Choice::Pause(pause) => return self.pause(pause),
            Choice::Silence { path, on } => {
                if on {
                    settings.silent_apps.retain(|one| *one != path);
                } else {
                    settings.silent_apps.push(path.clone());
                    self.keep_banners(|one| one.path != path)?;
                }
            }
            Choice::Leave(how) => {
                self.close_panels();
                return system::leave(how);
            }
            Choice::Profile { index, .. } => return self.use_profile(index),
            Choice::Part { switch, .. } => return self.try_to_perform(Action::Toggle(switch)),
            Choice::Topic(topic, _) => return self.try_to_perform(Action::ShowTopic(topic)),
            Choice::Island(place) | Choice::IslandBack(place) => {
                return self.try_to_perform(Action::SetIsland(place));
            }
            Choice::Meter(meter, _) => return self.try_to_perform(Action::ToggleMeter(meter)),
            Choice::RemoveTile(tile) => settings.tiles.retain(|pinned| *pinned != tile),
            Choice::Page { target, .. } => system::open(target),
            Choice::ShowDesktop => system::show_desktop(),
            Choice::ClearShelf => return self.try_to_perform(Action::ClearShelf),
            Choice::ChooseTrayIcons => {
                return self.open_from_menu(screen, Widget::Tray, Action::ChooseTray(true));
            }
            Choice::EmptyBin => {
                return self.open_from_menu(screen, Widget::Bin, Action::AskEmptyBin(true));
            }
            Choice::Words(on) => {
                settings.clock_in_words = !on;
                settings.save()?;
                return self.refresh_widgets();
            }
            Choice::City => return self.open_beside_widget(Widget::Weather),
            Choice::WriteNotes => return self.open_beside_widget(Widget::Notes),
            Choice::ChooseDay => return self.open_beside_widget(Widget::Countdown),
            Choice::ChoosePhotos => self.dialogs.ask(Question::PhotoFolder),
            Choice::NextPhoto => self.photos.next(),
            Choice::FirstSize(kind) => {
                let mut widgets = self.widgets.iter_mut();
                if let Some(widget) = widgets.find(|widget| widget.kind == kind) {
                    widget.use_first_size(&self.model)?;
                }
                return self.arrange_widgets();
            }
            Choice::Align(kind, side) => return self.align_widget(kind, side),
            Choice::WidgetLook(kind) => return self.open_beside_widget(Widget::Look(kind)),
            Choice::WidgetSettings => {
                self.open_panel(screen, Widget::Settings, Place::Center)?;
                if let Some(panel) = &mut self.panel {
                    panel.state.details = Details::Page(Page::Desktop);
                    panel.rebuild(&self.model)?;
                }
                return Ok(());
            }
            Choice::HideWidget(kind) => {
                return self.try_to_perform(Action::ToggleDesktop(kind));
            }
            Choice::Settings => return self.open_panel(screen, Widget::Settings, Place::Center),
            Choice::Quit => unsafe { PostQuitMessage(0) },
        }
        self.model.settings.save()
    }

    /// Asks for the name of something where its menu was.
    fn open_naming(&mut self, screen: Screen, details: Details) -> Result<()> {
        self.close_panels();
        let place = self.menu_place.take().unwrap_or(Place::Center);
        let name = match &details {
            Details::Naming(app) => app.name.clone(),
            Details::NamingOutput(output) => output.name.clone(),
            _ => unreachable!("nothing else has its own name"),
        };
        let graphics = self.graphics.clone();
        let widget = Widget::Naming;
        let mut panel = Panel::open(graphics, screen, widget, place, details, &self.model)?;
        panel.state.input = Field::selected(name);
        panel.rebuild(&self.model)?;
        self.panel = Some(panel);
        Ok(())
    }

    /// Opens the panel of a button on the bar and does something in it.
    fn open_from_menu(&mut self, screen: Screen, widget: Widget, action: Action) -> Result<()> {
        let index = self.bars.iter().position(|bar| bar.screen == screen);
        if let Some(index) = index {
            self.toggle_panel(index, widget, Kind::Widget(widget))?;
            self.try_to_perform(action)?;
        }
        Ok(())
    }

    /// Settings of a widget open next to it, or above the bar when they were
    /// opened from there.
    fn open_beside_widget(&mut self, widget: Widget) -> Result<()> {
        let opened = self.menu_widget.take();
        if let Some(desktop) = opened.and_then(|index| self.widgets.get(index)) {
            let (screen, place) = (desktop.screen, Place::Beside(desktop.place()));
            return self.open_panel(screen, widget, place);
        }
        match self.bar_with_pointer() {
            Some(index) => self.toggle_panel(index, widget, Kind::Widget(widget)),
            None => Ok(()),
        }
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
            apps: Vec::new(),
        }
    }

    /// One notch of the wheel is 120 and changes the volume by 2 %.
    fn change_volume(&mut self, wheel: i16) {
        if let Some(volume) = self.model.status.volume {
            // Fails only if the device was unplugged just now.
            let _ = sound::set_volume(volume.level + wheel as f32 / 120.0 * 0.02);
        }
    }
}

fn banners_in(panel: &Panel) -> &[Notification] {
    match &panel.state.details {
        Details::Banners(banners) => banners,
        _ => unreachable!("banners show notifications"),
    }
}

/// One window comes and goes, more of them take turns.
fn show_next(windows: &[HWND]) {
    if let [window] = windows {
        return windows_list::toggle(*window);
    }
    let active = windows.iter().copied().position(windows_list::is_active);
    let next = active.map_or(0, |index| index + 1);
    windows_list::activate(windows[next % windows.len()]);
}

fn takes_files(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::App(_) | Kind::Pinned(_) | Kind::Widget(Widget::Shelf | Widget::Bin)
    )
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
