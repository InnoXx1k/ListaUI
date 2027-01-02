//! What each panel contains. A view is a list of items; the canvas draws it
//! and uses the same list to find what was clicked.

mod bin;
mod clipboard;
pub mod desktop;
pub mod extras;
mod groups;
mod home;
pub mod island;
pub mod menu;
pub mod notifications;
pub mod privacy;
pub mod quick;
pub mod search;
pub mod settings;
mod start;
mod system;
mod time;
pub mod tips;
mod weather;
mod windows;

use crate::apps::App;
use crate::bar::Widget;
use crate::battery;
use crate::calendar::{self, Date, Month};
use crate::clipboard::Content;
use crate::displays::Projection;
use crate::field::Field;
use crate::fox::Pose;
use crate::graphics::{Align, Area, Color, Font, area};
use crate::lang::{fill, t};
use crate::media::{Command, Track};
use crate::model::Model;
use crate::network::Networks;
use crate::notifications::Notification;
use crate::peek::File;
use crate::quick::Part;
use crate::settings::{
    Bars, DesktopWidget, Dock, Does, Edge, Glide, IslandPlace, Language, Live, Meter, PointerLook,
    Settings, Speed, Theme, Tile, Topic,
};
use crate::sound::{AppVolume, Output};
use crate::status::Status;
use crate::style::{Palette, Style, Typeface};
use crate::system::Leave;
use crate::tray;
use crate::wallpaper::{Motif, Wallpaper};
use crate::weather::{City, Sky};
use crate::windows_list::Window;
use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
use std::sync::Arc;

const WIDTH: f32 = 340.0;
const EDGE: f32 = 12.0;
const INNER: f32 = WIDTH - 2.0 * EDGE;
const GAP: f32 = 8.0;
const PERCENT: (f32, f32) = (0.0, 100.0);

#[derive(Clone, PartialEq)]
pub enum Action {
    Volume,
    /// Moves a slider that changes the settings.
    Slide(Slide),
    AppVolume(String),
    /// Plays through another device.
    UseOutput(String),
    ToggleMute,
    /// Opens the outputs that the program can play through.
    ShowOutputs(String),
    /// Offers what can be done with speakers or headphones with this id.
    ShowOutputMenu(String),
    /// Opens or closes the list of hidden ones.
    ShowHidden,
    /// Takes one from that list back.
    ReturnOutput(String),
    ForgetOutputName(String),
    /// Mutes the program or not.
    MuteApp(String, bool),
    /// Returns what has just been removed.
    TakeBack,
    /// The next pressed keys will do this.
    Record(Does),
    ForgetKeys(Does),
    Brightness,
    SetPart(Part, bool),
    SetRate(u32),
    Project(Projection),
    ToggleAwake,
    /// Everything stands still, as during a game.
    TogglePlaying,
    PickColor,
    ShowDesktop,
    /// Opens the list of a tile next to it.
    ShowPanel(Widget),
    /// Puts a part of the quick settings on the bar or takes it away.
    PinTile(Tile),
    /// Adds a tile to the quick settings or takes it away.
    ChooseTile(Tile),
    ChooseTiles(quick::Mode),
    /// A click opens the file, dragging takes it elsewhere.
    DragOut(String),
    TakeFromShelf(usize),
    ClearShelf,
    Connect(String),
    Open(String),
    /// For the player with this AppUserModelID.
    Media(String, Command),
    ChangeMonth(i32),
    Tray(tray::Key),
    /// Puts icons of the program on the bar or takes them away.
    PinTray(String),
    ChooseTray(bool),
    Close,
    Page(Page),
    SetTheme(Theme),
    SetStyle(Style),
    SetTypeface(Typeface),
    SetSpeed(Speed),
    SetPointerLook(PointerLook),
    SetGlide(Glide),
    SetBars(DesktopWidget, Bars),
    /// The widget looks like everything else again.
    ResetWidget(DesktopWidget),
    Toggle(Switch),
    ToggleAutostart,
    InstallUpdate,
    ToggleMeter(Meter),
    SetEdge(Edge),
    SetLanguage(Language),
    SetLive(Live),
    SaveTheme,
    LoadTheme,
    ShowGuide,
    ShowYear,
    /// Everything that the user has set up, in one file.
    SaveAll,
    LoadAll,
    /// Marks a file for the bin, or not.
    ChooseDownload(String),
    BinDownloads,
    GuideStep(usize),
    ChooseDate(Date),
    DeleteNote(usize),
    ChoosePhotos,
    /// Opens the panel of a desktop widget next to it.
    OpenWidget(DesktopWidget),
    CopyText(String),
    PinApp(App),
    ToggleDesktop(DesktopWidget),
    /// None goes back to the original picture.
    SetWallpaper(Option<Motif>),
    ShuffleWallpapers,
    ShowMeter(Meter),
    ShowTab(Tab),
    ShowDay(Date),
    ChangeMinutes(i32),
    StartTimer,
    StopTimer,
    /// Stops the timer for a while or lets it go on.
    PauseTimer,
    AddMinute,
    /// The small window gets its size back.
    LeaveCorner,
    ShowTopic(Topic),
    SetIsland(IslandPlace),
    /// Starts a timer for so many minutes.
    Timer(u32),
    /// Reminds of the text in so many minutes.
    Remind(String, u32),
    /// Turns the computer off in so many minutes.
    PlanLeaving(Leave, u32),
    CancelLeaving,
    /// Skips the rest of the waiting.
    LeaveNow,
    SetVolume(f32),
    /// Asks whether to really delete everything in the bin.
    AskEmptyBin(bool),
    EmptyBin,
    ToggleTodo(usize),
    DeleteTodo(usize),
    DeleteEvent(usize),
    DismissNotifications(Vec<u32>),
    /// Opens the program that sent it; the notification is then done.
    OpenNotification(u32),
    /// The banner goes away, the notification stays in the list.
    HideBanner(u32),
    /// Shows all notifications of the program or only the last one.
    ShowApp(String),
    /// For how long nothing should pop up.
    ShowPauses,
    ToggleQuiet,
    /// Notifications of the silenced program pop up again.
    AllowApp(String),
    /// Takes the last change of the settings back.
    Undo,
    ResetSettings,
    ReportBug,
    /// Uses the text that the user wrote.
    Submit,
    ChooseCity(City),
    ForgetCity,
    /// Opens a program or a file; the panel closes.
    Launch(String),
    /// Shows its window, or starts it.
    OpenApp(App),
    /// Own icon of the program.
    ChoosePicture(App),
    ForgetCustom(App),
    UseLayout(usize),
    DeleteLayout(usize),
    /// Which programs turn the profile on.
    ShowTriggers(usize),
    ShowWaysToLeave,
    ShowWindow(HWND),
    CloseWindow(HWND),
    UseProfile(usize),
    DeleteProfile(usize),
    Leave(Leave),
    OpenSettings,
    Choose(menu::Choice),
    Show(Filter),
    Select(usize),
    Paste(u64),
    Copy(u64),
    Pin(u64),
    Delete(u64),
}

/// Settings that are either on or off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Switch {
    Autohide,
    ShowMusic,
    ShowWeather,
    ShowSearch,
    ShowMeters,
    ShowKeyboard,
    ShowCorner,
    ShowPrivacy,
    ShowFox,
    FoxOutfits,
    Badges,
    TakeKeys,
    Update,
    WallpaperColors,
    Previews,
    OwnIndicator,
    OwnSwitcher,
    GameMode,
    GroupWindows,
    Tips,
    ShowRecent,
    OwnBanners,
    BannerSound,
    StyleWallpaper,
    FullSettings,
    CoverColors,
    TimeOfDay,
    WeatherWallpaper,
    Overlay,
    Peek,
    ScreenTime,
    SavePower,
    Pointer,
    PointerBadges,
    PointerShake,
    PointerBends,
    PointerExact,
    PointerDot,
    PointerDrops,
    PointerClicks,
    PointerCalm,
    PointerTimer,
    PointerCalls,
}

impl Switch {
    pub fn of(self, settings: &mut Settings) -> &mut bool {
        match self {
            Switch::Autohide => &mut settings.autohide,
            Switch::ShowMusic => &mut settings.show_music,
            Switch::ShowWeather => &mut settings.show_weather,
            Switch::ShowSearch => &mut settings.show_search,
            Switch::ShowMeters => &mut settings.show_meters,
            Switch::ShowKeyboard => &mut settings.show_keyboard,
            Switch::ShowCorner => &mut settings.show_corner,
            Switch::ShowPrivacy => &mut settings.show_privacy,
            Switch::ShowFox => &mut settings.show_fox,
            Switch::FoxOutfits => &mut settings.fox_outfits,
            Switch::Badges => &mut settings.badges,
            Switch::TakeKeys => &mut settings.take_keys,
            Switch::Update => &mut settings.update,
            Switch::WallpaperColors => &mut settings.wallpaper_colors,
            Switch::Previews => &mut settings.previews,
            Switch::OwnIndicator => &mut settings.own_indicator,
            Switch::OwnSwitcher => &mut settings.own_switcher,
            Switch::GameMode => &mut settings.game_mode,
            Switch::GroupWindows => &mut settings.group_windows,
            Switch::Tips => &mut settings.tips,
            Switch::ShowRecent => &mut settings.show_recent,
            Switch::OwnBanners => &mut settings.own_banners,
            Switch::BannerSound => &mut settings.banner_sound,
            Switch::StyleWallpaper => &mut settings.style_wallpaper,
            Switch::CoverColors => &mut settings.cover_colors,
            Switch::TimeOfDay => &mut settings.time_of_day,
            Switch::WeatherWallpaper => &mut settings.weather_wallpaper,
            Switch::Overlay => &mut settings.overlay,
            Switch::Peek => &mut settings.peek,
            Switch::ScreenTime => &mut settings.screen_time,
            Switch::SavePower => &mut settings.save_power,
            Switch::Pointer => &mut settings.pointer,
            Switch::PointerBadges => &mut settings.pointer_badges,
            Switch::PointerShake => &mut settings.pointer_shake,
            Switch::PointerBends => &mut settings.pointer_bends,
            Switch::PointerExact => &mut settings.pointer_exact,
            Switch::PointerDot => &mut settings.pointer_dot,
            Switch::PointerDrops => &mut settings.pointer_drops,
            Switch::PointerClicks => &mut settings.pointer_clicks,
            Switch::PointerCalm => &mut settings.pointer_calm,
            Switch::PointerCalls => &mut settings.pointer_calls,
            Switch::PointerTimer => &mut settings.pointer_timer,
            Switch::FullSettings => &mut settings.full_settings,
        }
    }
}

/// Settings that are chosen by a slider.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide {
    BarSize,
    PointerSize,
    PointerAmount,
    PointerHue,
    PointerSaturation,
    PointerLightness,
    Hue,
    Saturation,
    Lightness,
    Accent,
    Roundness,
    Opacity,
    WidgetOpacity(DesktopWidget),
    WidgetHue(DesktopWidget),
}

impl Slide {
    /// Percents at both ends, or None for a slider with all the colours.
    fn range(self) -> Option<(f32, f32)> {
        match self {
            Slide::BarSize => Some((75.0, 150.0)),
            Slide::PointerSize => Some((50.0, 300.0)),
            Slide::PointerAmount => Some((0.0, 200.0)),
            Slide::PointerLightness => Some((15.0, 90.0)),
            Slide::Hue | Slide::Accent | Slide::PointerHue | Slide::WidgetHue(_) => None,
            // What cannot be seen could not be changed back.
            Slide::Opacity => Some((30.0, 100.0)),
            _ => Some(PERCENT),
        }
    }

    /// Where the slider is, 0 to 1.
    pub fn get(self, settings: &Settings) -> f32 {
        let own = &settings.own_style;
        let look = |kind| settings.widget_look(kind);
        let value = match self {
            Slide::BarSize => settings.bar_size,
            Slide::PointerSize => settings.pointer_size,
            Slide::PointerAmount => settings.pointer_amount,
            Slide::PointerHue => settings.pointer_hue,
            Slide::PointerSaturation => settings.pointer_saturation,
            Slide::PointerLightness => settings.pointer_lightness,
            Slide::Hue => own.hue,
            Slide::Saturation => own.saturation,
            Slide::Lightness => own.lightness,
            Slide::Accent => own.accent,
            Slide::Roundness => own.roundness,
            Slide::Opacity => own.opacity,
            Slide::WidgetOpacity(kind) => look(kind).opacity,
            Slide::WidgetHue(kind) => look(kind).hue.unwrap_or(0.0),
        };
        let (from, to) = self.range().unwrap_or(PERCENT);
        (value * 100.0 - from) / (to - from)
    }

    /// Returns where the slider ends up, percents go in steps of five.
    pub fn set(self, settings: &mut Settings, value: f32) -> f32 {
        let new = match self.range() {
            Some((from, to)) => {
                let percent = from + (to - from) * value;
                (percent / 5.0).round() * 5.0 / 100.0
            }
            // The last colour is the same as the first one.
            None => value.min(0.999),
        };
        let own = &mut settings.own_style;
        match self {
            Slide::BarSize => settings.bar_size = new,
            Slide::PointerSize => settings.pointer_size = new,
            Slide::PointerAmount => settings.pointer_amount = new,
            Slide::PointerHue => settings.pointer_hue = new,
            Slide::PointerSaturation => settings.pointer_saturation = new,
            Slide::PointerLightness => settings.pointer_lightness = new,
            Slide::Hue => own.hue = new,
            Slide::Saturation => own.saturation = new,
            Slide::Lightness => own.lightness = new,
            Slide::Accent => own.accent = new,
            Slide::Roundness => own.roundness = new,
            Slide::Opacity => own.opacity = new,
            Slide::WidgetOpacity(kind) => {
                settings.change_widget(kind, |look| look.opacity = new);
            }
            Slide::WidgetHue(kind) => settings.change_widget(kind, |look| look.hue = Some(new)),
        }
        self.get(settings)
    }
}

/// Pages of the settings window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Look,
    Wallpapers,
    Bar,
    Notifications,
    Desktop,
    Pointer,
    Profiles,
    Shortcuts,
    System,
    About,
}

/// Lower part of the home panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Calendar,
    Todos,
    Notifications,
}

/// What the clipboard panel lists.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filter {
    All,
    Pictures,
    Texts,
    Files,
}

#[derive(Clone)]
pub enum Look {
    /// Background that groups other items.
    Card,
    /// Nothing until the pointer comes over it.
    Hover,
    /// Edge of the selected row.
    Outline,
    Text {
        text: String,
        font: Font,
        align: Align,
        opacity: f32,
    },
    /// Text on a highlighted background, for buttons and today's date.
    Button {
        text: String,
        font: Font,
        selected: bool,
    },
    Row {
        symbol: String,
        text: String,
        note: String,
        selected: bool,
    },
    /// Where the user writes.
    Input {
        text: String,
        hint: &'static str,
    },
    /// Thick bar with a symbol inside; `value` is 0 to 1.
    Slider {
        symbol: &'static str,
        value: f32,
        /// Percents at both ends, None for all the colours.
        range: Option<(f32, f32)>,
    },
    /// A small sample of a style.
    Style(Palette),
    /// Small screen with the bar, to show what a choice means.
    MiniScreen {
        dock: Dock,
        autohide: bool,
    },
    Progress(f32),
    /// Part of a line, both ends are 0 to 1.
    Range {
        from: f32,
        to: f32,
    },
    Ring {
        value: f32,
        text: String,
    },
    /// Icon of the program or file at this path, or its first letter.
    AppIcon {
        path: String,
        name: String,
    },
    /// Icon with this number in a file.
    FileIcon {
        file: String,
        index: i32,
    },
    /// Copied picture, whole or filling the area.
    Thumbnail {
        id: u64,
        bmp: Picture,
        whole: bool,
    },
    /// Live picture of an open window.
    Window(HWND),
    Swatch(Color),
    /// How loud the tones are, 0 to 1.
    Bars(Vec<f32>, Bars),
    /// Picture from the disk, fills the area.
    Photo(String),
    /// The same, but nothing of it is cut off.
    WholePhoto(String),
    Wallpaper(Wallpaper),
    Sky(Sky, bool),
    /// Picture of a song, as the player sent it.
    Cover(Option<Arc<Vec<u8>>>),
    Fox(Pose),
    Switch(bool),
    TrayIcon(tray::Key),
    /// Name of the background program under the pointer.
    TrayHint,
}

/// Entry of the clipboard known to be a picture.
#[derive(Clone)]
pub struct Picture(Arc<Content>);

impl Picture {
    pub fn bytes(&self) -> &[u8] {
        match &*self.0 {
            Content::Picture { bmp, .. } => bmp,
            _ => unreachable!("only pictures have a thumbnail"),
        }
    }
}

#[derive(Clone)]
pub struct Item {
    pub area: Area,
    pub look: Look,
    pub action: Option<Action>,
}

#[derive(Default)]
pub struct View {
    pub items: Vec<Item>,
    pub width: f32,
    pub height: f32,
    /// Keyboard shortcuts: key, whether with Ctrl, what it does.
    pub keys: Vec<(VIRTUAL_KEY, bool, Action)>,
    /// Rows of a list that scrolls, and how many of them fit.
    pub count: usize,
    pub visible: usize,
    pub takes_text: bool,
    /// The arrows choose a row, not any button.
    pub is_list: bool,
    /// Where the tiles of the quick settings are, for moving them.
    pub tiles: Vec<(Tile, Area)>,
}

/// What the user has done in an open panel so far.
pub struct State {
    pub details: Details,
    pub input: Field,
    /// Row of a list chosen by arrows, and the first row that is visible.
    pub selected: usize,
    pub scroll: usize,
}

impl State {
    pub fn new(details: Details) -> Self {
        Self {
            details,
            input: Field::default(),
            selected: 0,
            scroll: 0,
        }
    }
}

impl State {
    /// Does an action that only changes what the panel shows.
    pub fn change(&mut self, action: Action) {
        match (&mut self.details, action) {
            (Details::Home { month, .. }, Action::ChangeMonth(step)) => *month = month.plus(step),
            (Details::Home { day, .. }, Action::ShowDay(new)) => *day = new,
            (Details::Home { minutes, .. }, Action::ChangeMinutes(step)) => {
                *minutes = minutes.saturating_add_signed(step).clamp(5, 180);
            }
            (Details::Home { app, .. }, Action::ShowApp(new)) => {
                *app = (app.as_ref() != Some(&new)).then_some(new);
                self.scroll = 0;
            }
            (Details::Home { tab, .. }, Action::ShowTab(new)) => {
                *tab = new;
                self.input.clear();
                self.scroll = 0;
            }
            (Details::Meter(meter), Action::ShowMeter(new)) => *meter = new,
            (Details::Page(page), Action::Page(new)) => {
                *page = new;
                self.input.clear();
                self.scroll = 0;
            }
            (Details::Quick(mode), Action::ChooseTiles(new)) => *mode = new,
            (Details::Bin { sure }, Action::AskEmptyBin(new)) => *sure = new,
            (Details::Guide(step), Action::GuideStep(new)) => *step = new,
            (Details::Countdown { month, .. }, Action::ChangeMonth(step)) => {
                *month = month.plus(step);
            }
            (Details::Tray { choosing }, Action::ChooseTray(new)) => *choosing = new,
            (Details::Downloads(chosen), Action::ChooseDownload(path)) => {
                if chosen.contains(&path) {
                    chosen.retain(|known| *known != path);
                } else {
                    chosen.push(path);
                }
            }
            (Details::Clipboard(filter), Action::Show(new)) => {
                *filter = new;
                (self.selected, self.scroll) = (0, 0);
            }
            (Details::Sound { hidden, .. }, Action::ShowHidden) => *hidden = !*hidden,
            (_, Action::Select(row)) => self.selected = row,
            _ => {}
        }
    }
}

/// Data that only an open panel needs.
#[derive(Clone, PartialEq)]
pub enum Details {
    None,
    Sound {
        outputs: Vec<Output>,
        apps: Vec<AppVolume>,
        /// Whether the list of hidden outputs is open.
        hidden: bool,
    },
    Quick(quick::Mode),
    Networks(Networks),
    Countdown {
        month: Month,
    },
    Color([u8; 3]),
    /// Page of the guide.
    Guide(usize),
    /// The bar has just been updated.
    Updated,
    /// It has crashed and started again.
    Crashed,
    /// Notifications that have just come, the newest first.
    Banners(Vec<Notification>),
    /// What the button under the pointer does, and the size of the text.
    Tip {
        text: String,
        size: (f32, f32),
    },
    /// Or why they could not be read.
    Battery(Result<battery::Details, String>),
    /// The opened meter of the system panel.
    Meter(Meter),
    Home {
        tab: Tab,
        month: Month,
        day: Date,
        /// Length of the timer to start.
        minutes: u32,
        /// Program whose notifications are all shown.
        app: Option<String>,
        /// Notifications that came later are new.
        seen: u64,
    },
    Clipboard(Filter),
    Page(Page),
    Tray {
        /// Clicks choose icons for the bar.
        choosing: bool,
    },
    Notice(String),
    /// The computer is about to turn off.
    Leaving,
    Bin {
        /// The user is asked before everything is deleted.
        sure: bool,
    },
    /// Version that can be installed.
    UpdateReady(String),
    /// Program or group that gets a new name.
    Naming(App),
    /// Speakers or headphones that get a new name.
    NamingOutput(Output),
    /// What was removed and can be taken back.
    TakeBack(&'static str),
    /// Paths of the files that should go to the bin.
    Downloads(Vec<String>),
    /// The file selected in Explorer.
    Peek(File),
    Menu(Vec<menu::Row>),
    /// Volume or brightness from 0 to 1.
    Level {
        symbol: &'static str,
        value: f32,
    },
    /// What a shortcut has just done.
    Said {
        symbol: &'static str,
        text: String,
    },
    /// Windows of one button and the size of the screen.
    Preview {
        windows: Vec<Window>,
        space: (f32, f32),
    },
    Switcher {
        windows: Vec<Window>,
        /// Size of the screen.
        space: (f32, f32),
    },
}

impl Details {
    /// What a panel shows when it opens.
    pub fn first(widget: Widget, model: &Model) -> Self {
        match widget {
            Widget::Clock | Widget::Timer | Widget::Notifications => {
                let day = calendar::today();
                let news = widget == Widget::Clock && model.unread() > 0;
                Details::Home {
                    tab: if news || widget == Widget::Notifications {
                        Tab::Notifications
                    } else {
                        Tab::Calendar
                    },
                    app: None,
                    seen: model.settings.seen_until,
                    month: day.month,
                    day,
                    minutes: 25,
                }
            }
            Widget::System => {
                let first = model.settings.meters.first();
                Details::Meter(first.copied().unwrap_or(Meter::Processor))
            }
            Widget::Settings => Details::Page(Page::Look),
            Widget::Quick => Details::Quick(quick::Mode::Use),
            Widget::Bin => Details::Bin { sure: false },
            Widget::Wifi => Details::Networks(Networks::Found(Vec::new())),
            Widget::Guide => Details::Guide(0),
            Widget::Countdown => {
                let chosen = model.settings.countdown.as_ref();
                let date = chosen.map_or_else(calendar::today, |countdown| countdown.date);
                Details::Countdown { month: date.month }
            }
            Widget::Tray => Details::Tray { choosing: false },
            Widget::Downloads => Details::Downloads(Vec::new()),
            Widget::Clipboard => Details::Clipboard(Filter::All),
            _ => Details::None,
        }
    }
}

pub fn build(widget: Widget, model: &Model, state: &State) -> View {
    let status = &model.status;
    let mut view = View {
        width: WIDTH,
        height: EDGE,
        ..Default::default()
    };
    match (widget, &state.details) {
        (
            Widget::Sound,
            Details::Sound {
                outputs,
                apps,
                hidden,
            },
        ) => sound(&mut view, status, outputs, apps, *hidden),
        (Widget::Quick, Details::Quick(mode)) => quick::quick(&mut view, model, *mode),
        (Widget::Wifi, details) => quick::wifi(&mut view, model, details),
        (Widget::Bluetooth, _) => quick::bluetooth(&mut view, model),
        (Widget::Project, _) => quick::project(&mut view, model),
        (Widget::Refresh, _) => quick::refresh(&mut view, model),
        (Widget::Profiles, _) => quick::profiles(&mut view, model),
        (Widget::Group(number), _) => groups::group(&mut view, model, number),
        (Widget::Naming, Details::Naming(app)) => {
            groups::naming(&mut view, app, state, &model.settings);
        }
        (Widget::Naming, Details::NamingOutput(output)) => {
            groups::naming_output(&mut view, output, state, &model.settings);
        }
        (Widget::TakeBack, Details::TakeBack(text)) => return take_back(text),
        (Widget::Layouts, _) => groups::layouts(&mut view, model, state),
        (Widget::ScreenTime, _) => time::screen_time(&mut view, model),
        (Widget::Year, _) => time::year(&mut view, model),
        (Widget::Overlay, _) => return time::overlay(model),
        (Widget::Downloads, Details::Downloads(chosen)) => {
            time::downloads(&mut view, model, chosen, state.scroll);
        }
        (Widget::Peek, Details::Peek(file)) => return time::peek(file),
        (Widget::Edit, _) => groups::edit(&mut view, model),
        (Widget::Shelf, _) => quick::shelf(&mut view, model, state),
        (Widget::Picker, Details::Color(color)) => return quick::picker(*color),
        (Widget::Notes, _) => extras::notes(&mut view, model, state),
        (Widget::Look(kind), _) => extras::widget_look(&mut view, model, kind),
        (Widget::Countdown, Details::Countdown { month }) => {
            extras::countdown(&mut view, model, *month, &state.input);
        }
        (Widget::Guide, Details::Guide(step)) => return extras::guide(model, *step),
        (Widget::Notice, Details::Updated) => extras::updated(&mut view),
        (Widget::Notice, Details::Crashed) => extras::crashed(&mut view),
        (Widget::Banner, Details::Banners(list)) => notifications::banners(&mut view, list),
        (Widget::Tip, Details::Tip { text, size }) => return tips::tip(text, *size),
        (Widget::System, Details::Meter(meter)) => system::meters(&mut view, model, *meter),
        (Widget::Battery, Details::Battery(details)) => {
            system::battery(&mut view, status, details);
        }
        (Widget::Clock | Widget::Timer | Widget::Notifications, Details::Home { .. }) => {
            home::home(&mut view, model, state)
        }
        (Widget::Weather, _) => weather::weather(&mut view, model, &state.input),
        (Widget::Music, _) => music(&mut view, model),
        (Widget::Tray, Details::Tray { choosing }) => tray_icons(&mut view, model, *choosing),
        (Widget::Bin, Details::Bin { sure }) => bin::bin(&mut view, model, *sure),
        (Widget::Notice, Details::Leaving) => leaving(&mut view, model),
        (Widget::Notice, Details::Notice(text)) => notice(&mut view, text),
        (Widget::Notice, Details::UpdateReady(version)) => update_ready(&mut view, version),
        (Widget::Indicator, Details::Level { symbol, value }) => return level(symbol, *value),
        (Widget::Indicator, Details::Said { symbol, text }) => return said(symbol, text),
        (Widget::Privacy, _) => privacy::privacy(&mut view, model),
        (Widget::Preview, Details::Preview { windows, space }) => {
            return windows::preview(windows, *space);
        }
        (Widget::Switcher, Details::Switcher { windows, space }) => {
            return windows::switcher(windows, state, *space);
        }
        (Widget::Start, _) => return start::start(model, state),
        (Widget::Menu, Details::Menu(rows)) => return menu::menu(rows, state),
        (Widget::Search, _) => return start::search_only(model, state),
        (Widget::Clipboard, Details::Clipboard(filter)) => {
            return clipboard::clipboard(model, state, *filter);
        }
        (Widget::Settings, Details::Page(page)) => {
            return settings::settings(model, *page, state);
        }
        _ => unreachable!("{widget:?} got the details of another panel"),
    }
    view.height += EDGE;
    view
}

impl View {
    /// Moves down and returns the top of the new block.
    fn block(&mut self, height: f32) -> f32 {
        let gap = if self.items.is_empty() { 0.0 } else { GAP };
        let top = self.height + gap;
        self.height = top + height;
        top
    }

    fn card(&mut self, height: f32) -> f32 {
        let top = self.block(height);
        self.add(area(EDGE, top, INNER, height), Look::Card, None);
        top
    }

    fn add(&mut self, area: Area, look: Look, action: Option<Action>) {
        self.items.push(Item { area, look, action });
    }

    fn text(&mut self, area: Area, text: &str, (font, align): (Font, Align), opacity: f32) {
        let text = text.to_string();
        let look = Look::Text {
            text,
            font,
            align,
            opacity,
        };
        self.add(area, look, None);
    }

    fn slider(&mut self, area: Area, slide: Slide, settings: &Settings) {
        let look = Look::Slider {
            symbol: "",
            value: slide.get(settings),
            range: slide.range(),
        };
        self.add(area, look, Some(Action::Slide(slide)));
    }

    fn button(&mut self, area: Area, text: &str, font: Font, selected: bool, action: Action) {
        let look = Look::Button {
            text: text.to_string(),
            font,
            selected,
        };
        self.add(area, look, Some(action));
    }

    fn icon(&mut self, area: Area, path: &str, name: &str) {
        let (path, name) = (path.to_string(), name.to_string());
        self.add(area, Look::AppIcon { path, name }, None);
    }

    fn input(&mut self, area: Area, text: &str, hint: &'static str) {
        let text = text.to_string();
        self.add(area, Look::Input { text, hint }, None);
        self.takes_text = true;
    }

    /// Choices next to each other, one of them selected.
    fn tabs(&mut self, place: Area, tabs: &[(String, Action, bool)]) {
        self.add(place, Look::Card, None);
        let width = (place.right - place.left - 4.0) / tabs.len() as f32;
        for (index, (text, action, selected)) in tabs.iter().enumerate() {
            let left = place.left + 2.0 + index as f32 * width;
            let height = place.bottom - place.top - 4.0;
            let tab = area(left, place.top + 2.0, width, height);
            if *selected {
                self.button(tab, text, Font::Strong, true, action.clone());
            } else {
                let look = Look::Text {
                    text: text.clone(),
                    font: Font::Normal,
                    align: Align::Center,
                    opacity: 0.8,
                };
                self.add(tab, look, Some(action.clone()));
            }
        }
    }

    /// Title on the left, note on the right.
    fn title(&mut self, title: &str, note: &str) {
        let top = self.block(22.0);
        let place = area(EDGE + 4.0, top, INNER - 8.0, 22.0);
        self.text(place, title, (Font::Strong, Align::Left), 1.0);
        let place = area(EDGE + 90.0, top, INNER - 94.0, 22.0);
        self.text(place, note, (Font::Small, Align::Right), 0.6);
    }

    fn message(&mut self, text: &str) {
        let top = self.card(40.0);
        let place = area(EDGE + 8.0, top, INNER - 16.0, 40.0);
        self.text(place, text, (Font::Normal, Align::Center), 0.8);
    }

    /// Buttons of the same width next to each other.
    fn buttons(&mut self, buttons: &[(&str, Action)]) {
        let top = self.block(34.0);
        let count = buttons.len() as f32;
        let width = (INNER - GAP * (count - 1.0)) / count;
        for (index, (text, action)) in buttons.iter().enumerate() {
            let left = EDGE + index as f32 * (width + GAP);
            let place = area(left, top, width, 34.0);
            self.button(place, text, Font::Normal, false, action.clone());
        }
    }
}

fn sound(
    view: &mut View,
    status: &Status,
    outputs: &[Output],
    apps: &[AppVolume],
    shows_hidden: bool,
) {
    let used = outputs.iter().find(|output| output.used);
    view.title(t("Zvuk"), used.map_or("", |output| &output.name));
    match status.volume {
        Some(volume) => {
            let top = view.block(38.0);
            let look = Look::Slider {
                symbol: if volume.muted { "\u{E74F}" } else { "\u{E767}" },
                value: volume.level,
                range: Some(PERCENT),
            };
            view.add(area(EDGE, top, INNER, 38.0), look, Some(Action::Volume));
            let mute = if volume.muted {
                t("Zapnout zvuk")
            } else {
                t("Ztlumit")
            };
            view.buttons(&[(mute, Action::ToggleMute)]);
        }
        None => view.message(t("Není připojené žádné zvukové zařízení")),
    }
    if outputs.len() > 1 {
        let row = |view: &mut View, output: &Output, note: &str, action| {
            let top = view.block(38.0);
            let look = Look::Row {
                symbol: if output.hidden {
                    "\u{ED1A}"
                } else {
                    "\u{E7F5}"
                }
                .into(),
                text: output.name.clone(),
                note: note.into(),
                selected: output.used,
            };
            let width = if output.hidden { INNER } else { INNER - 42.0 };
            view.add(area(EDGE, top, width, 38.0), look, Some(action));
            top
        };
        for output in outputs.iter().filter(|output| !output.hidden).take(6) {
            let top = row(view, output, "", Action::UseOutput(output.id.clone()));
            let place = area(EDGE + INNER - 38.0, top, 38.0, 38.0);
            let more = Action::ShowOutputMenu(output.id.clone());
            view.button(place, "\u{E712}", Font::Symbol, false, more);
        }
        let hidden: Vec<&Output> = outputs.iter().filter(|output| output.hidden).collect();
        if !hidden.is_empty() {
            let text = fill(t("Skryté ({})"), &[&hidden.len()]);
            view.buttons(&[(&text, Action::ShowHidden)]);
            for output in hidden.into_iter().filter(|_| shows_hidden).take(6) {
                let back = Action::ReturnOutput(output.id.clone());
                row(view, output, t("Vrátit"), back);
            }
        }
    }
    for app in apps.iter().take(6) {
        let top = view.card(56.0);
        let place = area(EDGE + 12.0, top + 14.0, 28.0, 28.0);
        let mute = Action::MuteApp(app.name.clone(), !app.muted);
        if app.muted {
            view.button(place, "\u{E74F}", Font::Symbol, true, mute);
        } else {
            view.icon(place, &app.path, &app.name);
            let around = area(EDGE + 6.0, top + 8.0, 40.0, 40.0);
            view.add(around, Look::Hover, Some(mute));
        }
        let left = EDGE + 52.0;
        let width = INNER - 64.0;
        let name = if outputs.len() > 1 { 104.0 } else { width };
        let place = area(left, top + 6.0, name, 18.0);
        view.text(place, &app.name, (Font::Normal, Align::Left), 0.9);
        if outputs.len() > 1 {
            // Where it plays, a click offers the others.
            let button = area(left + 108.0, top + 4.0, width - 104.0, 22.0);
            let choose = Action::ShowOutputs(app.name.clone());
            view.button(button, "", Font::Small, false, choose);
            let used = app.output.as_ref();
            let used = used.and_then(|id| outputs.iter().find(|output| output.id == *id));
            let used = used.map_or(t("Podle Windows"), |output| &output.name);
            let place = area(button.left + 10.0, button.top, width - 140.0, 22.0);
            view.text(place, used, (Font::Small, Align::Left), 0.9);
            let place = area(button.right - 26.0, button.top, 20.0, 22.0);
            view.text(place, "\u{E70D}", (Font::SmallSymbol, Align::Center), 0.8);
        }
        let look = Look::Slider {
            symbol: "",
            value: app.level,
            range: Some(PERCENT),
        };
        let action = Action::AppVolume(app.name.clone());
        view.add(area(left, top + 28.0, width, 18.0), look, Some(action));
    }
    let open = |page: &str| Action::Open(format!("ms-settings:{page}"));
    view.buttons(&[
        (t("Směšovač hlasitosti"), open("apps-volume")),
        (t("Nastavení zvuku"), open("sound")),
    ]);
}

/// Shown for a moment after a change of volume or brightness.
fn level(symbol: &'static str, value: f32) -> View {
    let mut view = View {
        width: 250.0,
        height: 52.0,
        ..Default::default()
    };
    let style = (Font::Symbol, Align::Center);
    view.text(area(10.0, 0.0, 36.0, 52.0), symbol, style, 1.0);
    let place = area(54.0, 23.0, 140.0, 6.0);
    view.add(place, Look::Progress(value), None);
    let text = format!("{} %", (value * 100.0).round());
    let place = area(196.0, 0.0, 40.0, 52.0);
    view.text(place, &text, (Font::Strong, Align::Right), 1.0);
    view
}

/// Appears next to the pointer after something was removed.
fn take_back(text: &str) -> View {
    let mut view = View {
        width: 290.0,
        height: 48.0,
        ..Default::default()
    };
    let place = area(16.0, 0.0, 170.0, 48.0);
    view.text(place, text, (Font::Normal, Align::Left), 1.0);
    let place = area(192.0, 8.0, 90.0, 32.0);
    let back = Action::TakeBack;
    view.button(place, t("Vrátit"), Font::Strong, true, back);
    view
}

/// The same place for what a shortcut has done.
fn said(symbol: &str, text: &str) -> View {
    let mut view = View {
        width: 290.0,
        height: 52.0,
        ..Default::default()
    };
    let style = (Font::Symbol, Align::Center);
    view.text(area(10.0, 0.0, 36.0, 52.0), symbol, style, 1.0);
    let place = area(54.0, 0.0, 224.0, 52.0);
    view.text(place, text, (Font::Strong, Align::Left), 1.0);
    view
}

/// Height of one of more players under each other.
const PLAYER: f32 = 92.0;
const MOST_PLAYERS: usize = 4;

pub fn players_height(status: &Status) -> f32 {
    status.tracks.len().min(MOST_PLAYERS) as f32 * PLAYER
}

/// Every player on its own line with its own buttons.
pub fn players(view: &mut View, model: &Model, (left, top): (f32, f32), width: f32) {
    let mut tracks: Vec<&Track> = model.status.tracks.iter().take(MOST_PLAYERS).collect();
    // The lines must not change their places when one of them is paused.
    tracks.sort_by_key(|track| &track.player);
    for (index, track) in tracks.into_iter().enumerate() {
        let top = top + index as f32 * PLAYER;
        let cover = area(left, top + 10.0, 72.0, 72.0);
        view.add(cover, Look::Cover(track.cover.clone()), None);
        let (from, buttons) = (left + 84.0, left + width - 106.0);
        let line = |line: f32, height| area(from, top + line, left + width - from, height);
        view.text(
            line(10.0, 20.0),
            &track.title,
            (Font::Strong, Align::Left),
            1.0,
        );
        let names = [track.artist.as_str(), player_name(model, &track.player)];
        let names = names.into_iter().filter(|name| !name.is_empty());
        let names = names.collect::<Vec<_>>().join(" · ");
        view.text(line(30.0, 18.0), &names, (Font::Small, Align::Left), 0.7);
        // Live streams have no length.
        if track.length > 0 {
            let value = track.position as f32 / track.length as f32;
            let place = area(from, top + 65.0, buttons - from - 12.0, 4.0);
            view.add(place, Look::Progress(value), None);
        }
        let play = if track.playing {
            "\u{E769}"
        } else {
            "\u{E768}"
        };
        let commands = [
            ("\u{E892}", Command::Previous),
            (play, Command::PlayPause),
            ("\u{E893}", Command::Next),
        ];
        for (index, (symbol, command)) in commands.into_iter().enumerate() {
            let place = area(buttons + index as f32 * 36.0, top + 51.0, 32.0, 32.0);
            let main = command == Command::PlayPause;
            let action = Action::Media(track.player.clone(), command);
            view.button(place, symbol, Font::Symbol, main, action);
        }
    }
}

/// Empty for a program that Windows does not list.
fn player_name<'a>(model: &'a Model, player: &'a str) -> &'a str {
    let mut apps = model.installed.apps.iter();
    match apps.find(|app| app.id() == Some(player)) {
        Some(app) => &app.name,
        None => player.strip_suffix(".exe").unwrap_or_default(),
    }
}

fn music(view: &mut View, model: &Model) {
    let Some(track) = model.status.track() else {
        return view.message(t("Nic nehraje"));
    };
    if model.status.tracks.len() > 1 {
        let top = view.card(players_height(&model.status) + 4.0);
        return players(view, model, (EDGE + 10.0, top + 2.0), INNER - 20.0);
    }
    let top = view.card(124.0);
    let cover = area(EDGE + 12.0, top + 12.0, 100.0, 100.0);
    view.add(cover, Look::Cover(track.cover.clone()), None);
    let left = EDGE + 126.0;
    let width = INNER - 138.0;
    let place = area(left, top + 12.0, width, 20.0);
    view.text(place, &track.title, (Font::Strong, Align::Left), 1.0);
    let place = area(left, top + 32.0, width, 18.0);
    view.text(place, &track.artist, (Font::Small, Align::Left), 0.7);

    // Live streams have no length.
    if track.length > 0 {
        let value = track.position as f32 / track.length as f32;
        view.add(
            area(left, top + 58.0, width, 4.0),
            Look::Progress(value),
            None,
        );
    }
    let play = if track.playing {
        "\u{E769}"
    } else {
        "\u{E768}"
    };
    let buttons = [
        ("\u{E892}", Command::Previous),
        (play, Command::PlayPause),
        ("\u{E893}", Command::Next),
    ];
    for (index, (symbol, command)) in buttons.into_iter().enumerate() {
        let place = area(
            left + width / 2.0 - 59.0 + index as f32 * 42.0,
            top + 76.0,
            34.0,
            34.0,
        );
        let look = Look::Button {
            text: symbol.into(),
            font: Font::Symbol,
            selected: command == Command::PlayPause,
        };
        view.add(
            place,
            look,
            Some(Action::Media(track.player.clone(), command)),
        );
    }
    if track.length > 0 {
        let row = top + 64.0;
        let start = area(left, row, 50.0, 14.0);
        view.text(
            start,
            &duration(track.position),
            (Font::Small, Align::Left),
            0.6,
        );
        let end = area(left + width - 50.0, row, 50.0, 14.0);
        view.text(
            end,
            &duration(track.length),
            (Font::Small, Align::Right),
            0.6,
        );
    }
}

/// Minutes and seconds, with hours only when there are some.
pub fn duration(seconds: u32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn tray_icons(view: &mut View, model: &Model, choosing: bool) {
    const COLUMNS: usize = 6;
    const CELL: f32 = INNER / COLUMNS as f32;
    let icons = &model.tray;
    view.title(t("Na pozadí"), "");
    let rows = icons.len().div_ceil(COLUMNS);
    let top = view.card(rows as f32 * CELL);
    for (index, icon) in icons.iter().enumerate() {
        let left = EDGE + (index % COLUMNS) as f32 * CELL;
        let row = top + (index / COLUMNS) as f32 * CELL;
        let place = area(left + 4.0, row + 4.0, CELL - 8.0, CELL - 8.0);
        let action = if choosing {
            Action::PinTray(icon.program.clone())
        } else {
            Action::Tray(icon.key)
        };
        view.add(place, Look::TrayIcon(icon.key), Some(action));
        if choosing && model.settings.tray_pins.contains(&icon.program) {
            view.add(place, Look::Outline, None);
        }
    }
    let top = view.block(34.0);
    let place = area(EDGE + 4.0, top, INNER - 48.0, 34.0);
    if choosing {
        let text = t("Klikni, co má být na liště");
        view.text(place, text, (Font::Small, Align::Left), 0.8);
    } else {
        view.add(place, Look::TrayHint, None);
    }
    let place = area(EDGE + INNER - 34.0, top, 34.0, 34.0);
    let action = Action::ChooseTray(!choosing);
    view.button(place, "\u{E718}", Font::Symbol, choosing, action);
}

fn update_ready(view: &mut View, version: &str) {
    let text = fill(t("ListaUI {} je připravená"), &[&version]);
    view.title(&text, "");
    let top = view.block(36.0);
    let width = (INNER - GAP) / 2.0;
    let action = Action::InstallUpdate;
    let place = area(EDGE, top, width, 36.0);
    view.button(place, t("Nainstalovat"), Font::Normal, true, action);
    let place = area(EDGE + width + GAP, top, width, 36.0);
    view.button(place, t("Později"), Font::Normal, false, Action::Close);
}

fn notice(view: &mut View, text: &str) {
    let top = view.card(56.0);
    let place = area(EDGE + 10.0, top, 28.0, 56.0);
    view.text(place, "\u{E823}", (Font::Symbol, Align::Center), 1.0);
    let place = area(EDGE + 48.0, top, INNER - 96.0, 56.0);
    view.text(place, text, (Font::Strong, Align::Left), 1.0);
    let place = area(EDGE + INNER - 40.0, top + 13.0, 30.0, 30.0);
    view.button(place, "\u{E711}", Font::Symbol, false, Action::Close);
}

/// How long remains until the computer turns off.
fn leaving(view: &mut View, model: &Model) {
    let Some(planned) = &model.planned else {
        return view.message(t("Vypnutí je zrušené"));
    };
    let what = match planned.how {
        Leave::ShutDown => t("Počítač se vypne"),
        Leave::Restart => t("Počítač se restartuje"),
        Leave::SignOut => t("Odhlášení"),
        Leave::Sleep | Leave::Lock => t("Počítač se uspí"),
    };
    view.title(what, "");
    let top = view.card(50.0);
    let place = area(EDGE, top, INNER, 50.0);
    let left = duration(planned.timer.left as u32);
    view.text(place, &left, (Font::Title, Align::Center), 1.0);
    view.buttons(&[
        (t("Zrušit"), Action::CancelLeaving),
        (t("Hned"), Action::LeaveNow),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_durations_have_hours() {
        assert_eq!(duration(83), "1:23");
        assert_eq!(duration(3599), "59:59");
        assert_eq!(duration(3600), "1:00:00");
        assert_eq!(duration(452 * 60 + 10), "7:32:10");
    }
}
