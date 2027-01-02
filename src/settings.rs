//! What the user chose, kept in `%APPDATA%\ListaUI\settings.json`.

use crate::apps::App;
use crate::calendar::Date;
use crate::clipboard::now;
use crate::custom::Custom;
use crate::keys::Keys;
use crate::lang::{fill, t};
use crate::layouts::Layout;
use crate::sound::Output;
use crate::style::{Own, Style};
use crate::tint::Hue;
use crate::wallpaper::Motif;
use crate::weather::City;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_M, VK_T};
use windows::core::{Error, Result};

const FILE: &str = "settings.json";

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// What the user changed about speakers or headphones.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnOutput {
    pub id: String,
    /// Empty for the name from Windows.
    pub name: String,
    pub hidden: bool,
}

/// What the first island of the bar can show.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Meter {
    Processor,
    Memory,
    Graphics,
    Disk,
    /// Called Download before version 0.0.5.
    #[serde(alias = "Download")]
    Network,
}

impl Meter {
    pub const ALL: [Meter; 5] = [
        Meter::Processor,
        Meter::Memory,
        Meter::Graphics,
        Meter::Disk,
        Meter::Network,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Meter::Processor => t("Procesor"),
            Meter::Memory => t("Paměť"),
            Meter::Graphics => t("Grafika"),
            Meter::Disk => "Disk",
            Meter::Network => t("Síť"),
        }
    }

    /// Fits under the number on the bar.
    pub fn short_name(self) -> &'static str {
        match self {
            Meter::Processor => "CPU",
            Meter::Memory => "RAM",
            Meter::Graphics => "GPU",
            Meter::Disk => "Disk",
            Meter::Network => "Síť",
        }
    }
}

/// The edge of the screen where the bar lies.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    pub fn is_upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Where the bar lies and how large it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dock {
    pub edge: Edge,
    /// 1 is the size of the Windows taskbar.
    pub size: f32,
}

/// Snow or fireflies over the wallpaper.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Live {
    Off,
    Snow,
    Fireflies,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Language {
    System,
    Czech,
    English,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum DesktopWidget {
    Calendar,
    Weather,
    Music,
    Clock,
    Notes,
    Photos,
    Countdown,
    Visualizer,
    Devices,
}

impl DesktopWidget {
    pub const ALL: [DesktopWidget; 9] = [
        DesktopWidget::Clock,
        DesktopWidget::Calendar,
        DesktopWidget::Weather,
        DesktopWidget::Music,
        DesktopWidget::Notes,
        DesktopWidget::Countdown,
        DesktopWidget::Photos,
        DesktopWidget::Visualizer,
        DesktopWidget::Devices,
    ];
}

/// The day that the user is waiting for.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Countdown {
    pub name: String,
    pub date: Date,
}

/// Parts of the quick settings; each can also have a button on the bar.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Tile {
    Wifi,
    Bluetooth,
    Airplane,
    Hotspot,
    Sound,
    Clipboard,
    Battery,
    Saver,
    NightLight,
    Focus,
    Project,
    Accessibility,
    // The rest waits until the user adds it.
    Microphone,
    Awake,
    Dark,
    Screenshot,
    Picker,
    Hdr,
    Refresh,
    Game,
    Profile,
    Shuffle,
    Timer,
    Lock,
    Desktop,
    Notifications,
    Bin,
    Layouts,
    ScreenTime,
}

impl Tile {
    pub const ALL: [Tile; 29] = [
        Tile::Wifi,
        Tile::Bluetooth,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::Sound,
        Tile::Clipboard,
        Tile::Battery,
        Tile::Saver,
        Tile::NightLight,
        Tile::Focus,
        Tile::Project,
        Tile::Accessibility,
        Tile::Microphone,
        Tile::Awake,
        Tile::Dark,
        Tile::Screenshot,
        Tile::Picker,
        Tile::Hdr,
        Tile::Refresh,
        Tile::Game,
        Tile::Profile,
        Tile::Shuffle,
        Tile::Timer,
        Tile::Lock,
        Tile::Desktop,
        Tile::Notifications,
        Tile::Bin,
        Tile::Layouts,
        Tile::ScreenTime,
    ];

    /// Adds the tile after the others, or takes it away.
    pub fn toggle(self, tiles: &mut Vec<Tile>) {
        if tiles.contains(&self) {
            tiles.retain(|tile| *tile != self);
        } else {
            tiles.push(self);
        }
    }

    /// Moves the tile to the place of the other one.
    pub fn move_to(self, other: Tile, tiles: &mut Vec<Tile>) {
        let place = |wanted| tiles.iter().position(|tile| *tile == wanted);
        if let (Some(from), Some(to)) = (place(self), place(other)) {
            tiles.remove(from);
            tiles.insert(to, self);
        }
    }
}

/// Where a widget holds on to its screen, horizontally and vertically:
/// -1 is left or top, 0 the middle, 1 right or bottom.
pub type Side = (i8, i8);

/// A widget that the user put on the desktop.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Placed {
    pub kind: DesktopWidget,
    /// Pixels of the whole desktop; None until the user moves it.
    pub position: Option<(i32, i32)>,
    /// None until the user changes it.
    pub size: Option<(f32, f32)>,
    /// None when the user chose the position by hand.
    #[serde(default)]
    pub side: Option<Side>,
    #[serde(default)]
    pub look: WidgetLook,
}

/// How one desktop widget differs from the chosen style.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct WidgetLook {
    /// Of the background, 0 to 1.
    pub opacity: f32,
    /// Its own colour instead of the one of the style.
    pub hue: Option<Hue>,
    pub bars: Bars,
}

impl Default for WidgetLook {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            hue: None,
            bars: Bars::Wide,
        }
    }
}

/// Shape of what the visualizer draws.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Bars {
    Wide,
    Thin,
    Dots,
    /// They grow up and down from the middle.
    Mirror,
    Wave,
}

impl Bars {
    pub const ALL: [Bars; 5] = [Bars::Wide, Bars::Thin, Bars::Dots, Bars::Mirror, Bars::Wave];
}

/// How fast everything moves.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Speed {
    None,
    Slow,
    Normal,
    Fast,
}

/// What our pointer is made of.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum PointerLook {
    Glass,
    Metal,
    Ink,
    Clay,
    /// Clay in the colour of the chosen style.
    Style,
    /// Clay in any colour.
    Own,
    /// Black and white with a thick edge, seen on everything.
    Contrast,
}

impl PointerLook {
    pub const ALL: [PointerLook; 7] = [
        PointerLook::Glass,
        PointerLook::Metal,
        PointerLook::Ink,
        PointerLook::Clay,
        PointerLook::Style,
        PointerLook::Own,
        PointerLook::Contrast,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PointerLook::Style => t("Motiv"),
            PointerLook::Own => t("Vlastní barva"),
            PointerLook::Contrast => t("Kontrast"),
            PointerLook::Glass => t("Sklo"),
            PointerLook::Metal => t("Kov"),
            PointerLook::Ink => t("Inkoust"),
            PointerLook::Clay => t("Plastelína"),
        }
    }
}

/// How our pointer moves.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Glide {
    /// Nothing moves on its own, for those who turned animations off.
    None,
    Crisp,
    Smooth,
    Liquid,
}

/// Where the dynamic island is.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum IslandPlace {
    Bar,
    /// On the desktop, at the top until the user moves it.
    Top,
    /// The bar shows only the music.
    Off,
}

/// Where on the bar the island is. The numbers tell where in the free space it
/// is, from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum BarSpot {
    /// In front of the statistics.
    First,
    /// Between the statistics and the programs.
    Left(f32),
    /// Between the programs and the last buttons.
    Right(f32),
    /// Among the last buttons, `bar_order` tells where.
    Among,
}

impl BarSpot {
    pub const USUAL: BarSpot = BarSpot::Left(0.0);
}

/// The same for the desktop: the middle of the upper edge.
pub const ISLAND_AT: (f32, f32) = (0.5, 0.0);

/// What the island can show.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Topic {
    Event,
    Music,
    Timer,
    Download,
    Notification,
    Volume,
    Charger,
}

impl Topic {
    pub const ALL: [Topic; 7] = [
        Topic::Event,
        Topic::Music,
        Topic::Timer,
        Topic::Download,
        Topic::Notification,
        Topic::Volume,
        Topic::Charger,
    ];
}

/// What our own shortcuts do.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Does {
    Microphone,
    /// Keeps the active window above the others.
    OnTop,
    Search,
    Quick,
    Notifications,
    Picker,
    Dark,
    Quiet,
    Settings,
    /// Load and temperature over a game.
    Overlay,
    /// Our pointer or that of Windows.
    Pointer,
    PointerLarger,
    PointerSmaller,
    /// Starts or stops the timer.
    Timer,
    Open(App),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Shortcut {
    pub keys: Keys,
    pub does: Does,
}

/// A named set of icons and widgets.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// None until it is used for the first time; it then starts with what the
    /// previous one had.
    content: Option<Content>,
    /// The profile is used while one of these programs runs.
    #[serde(default)]
    pub apps: Vec<App>,
    /// Or while something covers the whole screen, such as a game.
    #[serde(default)]
    pub full_screen: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Content {
    meters: Vec<Meter>,
    bar_pins: Vec<App>,
    tray_pins: Vec<String>,
    desktop: Vec<Placed>,
}

impl Profile {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            content: None,
            apps: Vec::new(),
            full_screen: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// The bar slides away and comes back when the pointer touches the edge.
    pub autohide: bool,
    pub edge: Edge,
    /// 1 is the size of the Windows taskbar.
    pub bar_size: f32,
    pub meters: Vec<Meter>,
    pub island: IslandPlace,
    pub island_spot: BarSpot,
    /// Where in the free space of the desktop, from 0 to 1.
    pub island_at: (f32, f32),
    pub island_hides: Vec<Topic>,
    /// Only without the island, which shows it as well.
    pub show_music: bool,
    pub show_weather: bool,
    pub show_search: bool,
    pub show_meters: bool,
    /// Language of the keyboard, when there are more of them.
    pub show_keyboard: bool,
    /// The end of the bar shows the desktop, as in Windows.
    pub show_corner: bool,
    /// Who uses the microphone or the camera.
    pub show_privacy: bool,
    /// The fox lives on the bar.
    pub show_fox: bool,
    /// It dresses up by the time of the year.
    pub fox_outfits: bool,
    pub shortcuts: Vec<Shortcut>,
    /// Parts of the quick settings with a button on the bar.
    pub tiles: Vec<Tile>,
    /// What the quick settings show.
    pub quick_tiles: Vec<Tile>,
    /// Buttons on the right of the bar in the order that the user gave them.
    pub bar_order: Vec<String>,
    /// Progress and small pictures that programs put on their buttons.
    pub badges: bool,
    /// Windows of one program share one button.
    pub group_windows: bool,
    /// Names of buttons under the pointer.
    pub tips: bool,
    /// Start shows the files opened last.
    pub show_recent: bool,
    /// Notifications pop up in our design instead of that of Windows.
    pub own_banners: bool,
    pub banner_sound: bool,
    /// Nothing pops up until this time in seconds since 1970.
    pub quiet_until: Option<u64>,
    /// Programs whose notifications do not pop up.
    pub silent_apps: Vec<String>,
    /// Notifications that came later are new.
    pub seen_until: u64,
    /// How do not disturb was set in Windows before the bar turned it on.
    pub windows_quiet: Option<bool>,
    /// The Windows key opens our Start and Win+V our clipboard.
    pub take_keys: bool,
    /// Where to show the weather for.
    pub city: Option<City>,
    /// Programs pinned in Start.
    pub pinned: Vec<App>,
    /// Programs pinned to the bar.
    pub bar_pins: Vec<App>,
    /// Whether the pins of the Windows taskbar were already taken over.
    pub took_pins: bool,
    pub style: Style,
    pub own_style: Own,
    /// A style also brings its wallpaper.
    pub style_wallpaper: bool,
    pub speed: Speed,
    /// Our own pointer of the mouse instead of that of Windows.
    pub pointer: bool,
    pub pointer_material: PointerLook,
    /// Hue, saturation and lightness of the own colour, from 0 to 1.
    pub pointer_hue: f32,
    pub pointer_saturation: f32,
    pub pointer_lightness: f32,
    /// Glass bends what is behind it.
    pub pointer_bends: bool,
    pub pointer_feel: Glide,
    /// How much it glides, 1 is usual.
    pub pointer_amount: f32,
    /// It is always exactly where the mouse is.
    pub pointer_exact: bool,
    /// A dot shows where the mouse is.
    pub pointer_dot: bool,
    /// Drops fall off it while it moves.
    pub pointer_drops: bool,
    /// A ring after a click.
    pub pointer_clicks: bool,
    /// It breathes at rest and goes away during a video.
    pub pointer_calm: bool,
    /// Also shows being muted only in one program.
    pub pointer_calls: bool,
    /// The timer as a drop next to it.
    pub pointer_timer: bool,
    /// 1 is the size of the pointer of Windows.
    pub pointer_size: f32,
    /// Caps Lock, copying and so on are seen next to it.
    pub pointer_badges: bool,
    /// Shaking the mouse makes it large.
    pub pointer_shake: bool,
    /// Colours follow the wallpaper instead of Windows.
    pub wallpaper_colors: bool,
    /// Colours follow the cover of the song while it plays.
    pub cover_colors: bool,
    /// Pictures of windows above the bar.
    pub previews: bool,
    /// Our own look of volume and brightness changes.
    pub own_indicator: bool,
    /// Our own Alt+Tab.
    pub own_switcher: bool,
    /// Widgets and animations stop while something covers the whole screen.
    pub game_mode: bool,
    /// Load and temperature in the corner of a game.
    pub overlay: bool,
    /// Space shows the file selected in Explorer.
    pub peek: bool,
    /// How long the user works with which program.
    pub screen_time: bool,
    /// Without the charger nothing moves and everything is read less often.
    pub save_power: bool,
    pub profiles: Vec<Profile>,
    /// Number of the profile in use.
    pub profile: usize,
    /// The one to return to when the program that changed it ends.
    pub profile_before: Option<usize>,
    pub layouts: Vec<Layout>,
    /// Names and pictures that the user gave to programs.
    pub custom: Vec<Custom>,
    pub outputs: Vec<OwnOutput>,
    /// The settings window shows everything, not only what matters most.
    pub full_settings: bool,
    /// New versions install themselves.
    pub update: bool,
    pub desktop: Vec<Placed>,
    /// Programs whose background icons are on the bar.
    pub tray_pins: Vec<String>,
    /// Our wallpaper that is in use.
    pub motif: Option<Motif>,
    /// Random number that the wallpapers are made from.
    pub variant: u32,
    /// The light in our wallpaper follows the time.
    pub time_of_day: bool,
    /// It rains or snows on our wallpaper when it does outside.
    pub weather_wallpaper: bool,
    pub live: Live,
    /// Picture to go back to.
    pub original_wallpaper: Option<String>,
    /// How the Windows taskbar was set before the bar changed it.
    pub taskbar_autohide: Option<bool>,
    pub countdown: Option<Countdown>,
    /// Folder with the pictures for the widget.
    pub photos: Option<String>,
    /// The clock widget writes the time in words.
    pub clock_in_words: bool,
    pub language: Language,
    pub guide_seen: bool,
    /// How many times new parts were added to older settings.
    pub news: u32,
    /// Version that ran the last time.
    pub version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            autohide: true,
            edge: Edge::Bottom,
            bar_size: 1.0,
            meters: vec![Meter::Processor, Meter::Memory],
            island: IslandPlace::Bar,
            island_spot: BarSpot::USUAL,
            island_at: ISLAND_AT,
            island_hides: Vec::new(),
            show_music: true,
            show_weather: true,
            show_search: true,
            show_meters: true,
            show_keyboard: true,
            show_corner: true,
            show_privacy: true,
            show_fox: true,
            fox_outfits: true,
            shortcuts: vec![
                Shortcut {
                    keys: Keys::control_alt(VK_M),
                    does: Does::Microphone,
                },
                Shortcut {
                    keys: Keys::control_alt(VK_T),
                    does: Does::OnTop,
                },
            ],
            tiles: vec![Tile::Bin, Tile::Clipboard, Tile::Sound, Tile::Battery],
            news: 0,
            quick_tiles: Tile::ALL[..12].to_vec(),
            bar_order: Vec::new(),
            badges: true,
            group_windows: true,
            tips: true,
            show_recent: true,
            own_banners: true,
            banner_sound: true,
            quiet_until: None,
            silent_apps: Vec::new(),
            seen_until: 0,
            windows_quiet: None,
            take_keys: true,
            city: None,
            pinned: Vec::new(),
            bar_pins: Vec::new(),
            took_pins: false,
            style: Style::Lista,
            own_style: Own::default(),
            style_wallpaper: false,
            speed: Speed::Normal,
            pointer: true,
            pointer_material: PointerLook::Glass,
            pointer_hue: 0.3,
            pointer_saturation: 0.45,
            pointer_lightness: 0.72,
            pointer_bends: true,
            pointer_feel: Glide::Smooth,
            pointer_amount: 1.0,
            pointer_exact: false,
            pointer_dot: false,
            pointer_drops: false,
            pointer_clicks: true,
            pointer_calm: true,
            pointer_calls: true,
            pointer_timer: true,
            pointer_size: 1.0,
            pointer_badges: true,
            pointer_shake: true,
            wallpaper_colors: true,
            cover_colors: false,
            previews: true,
            own_indicator: true,
            own_switcher: true,
            game_mode: true,
            overlay: false,
            peek: true,
            screen_time: true,
            save_power: true,
            profiles: [t("Práce"), t("Hraní")].map(Profile::new).into(),
            profile: 0,
            profile_before: None,
            layouts: Vec::new(),
            custom: Vec::new(),
            outputs: Vec::new(),
            full_settings: false,
            update: true,
            desktop: Vec::new(),
            tray_pins: Vec::new(),
            motif: None,
            variant: 1_888_712,
            time_of_day: false,
            weather_wallpaper: false,
            live: Live::Off,
            original_wallpaper: None,
            taskbar_autohide: None,
            countdown: None,
            photos: None,
            clock_in_words: false,
            language: Language::System,
            guide_seen: false,
            version: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        load(FILE)
    }

    /// Shows what came with a new version to those who have used an older one.
    pub fn add_news(&mut self) {
        if self.news < 1 && !self.tiles.contains(&Tile::Bin) {
            self.tiles.insert(0, Tile::Bin);
        }
        if self.news < 2 {
            self.style_wallpaper = false;
        }
        self.news = 2;
    }

    /// Gives the outputs their own names and hides the unwanted ones.
    pub fn dress(&self, outputs: &mut [Output]) {
        for output in outputs {
            if let Some(own) = self.outputs.iter().find(|own| own.id == output.id) {
                if !own.name.is_empty() {
                    output.name.clone_from(&own.name);
                }
                // The one that plays must be seen.
                output.hidden = own.hidden && !output.used;
            }
        }
    }

    pub fn change_output(&mut self, id: &str, change: impl FnOnce(&mut OwnOutput)) {
        let known = self.outputs.iter().position(|own| own.id == id);
        let index = known.unwrap_or_else(|| {
            self.outputs.push(OwnOutput {
                id: id.into(),
                ..Default::default()
            });
            self.outputs.len() - 1
        });
        change(&mut self.outputs[index]);
    }

    pub fn dock(&self) -> Dock {
        Dock {
            edge: self.edge,
            size: self.bar_size,
        }
    }

    pub fn widget_look(&self, kind: DesktopWidget) -> WidgetLook {
        let mut widgets = self.desktop.iter();
        let placed = widgets.find(|placed| placed.kind == kind);
        placed.map_or_else(WidgetLook::default, |placed| placed.look)
    }

    pub fn change_widget(&mut self, kind: DesktopWidget, change: impl Fn(&mut WidgetLook)) {
        let widgets = self.desktop.iter_mut();
        let placed = widgets.filter(|placed| placed.kind == kind);
        placed.for_each(|placed| change(&mut placed.look));
    }

    pub fn keys_of(&self, does: &Does) -> Option<Keys> {
        let mut shortcuts = self.shortcuts.iter();
        let shortcut = shortcuts.find(|shortcut| shortcut.does == *does);
        shortcut.map(|shortcut| shortcut.keys)
    }

    /// The same keys cannot do two things, the new one wins.
    pub fn set_keys(&mut self, does: Does, keys: Option<Keys>) {
        let shortcuts = &mut self.shortcuts;
        shortcuts.retain(|known| known.does != does && Some(known.keys) != keys);
        shortcuts.extend(keys.map(|keys| Shortcut { keys, does }));
    }

    /// The island tells about this.
    pub fn island_shows(&self, topic: Topic) -> bool {
        self.island != IslandPlace::Off && !self.island_hides.contains(&topic)
    }

    /// Pins of the bar without groups, but with what is in them.
    pub fn bar_programs(&self) -> impl Iterator<Item = &App> {
        let pins = self.bar_pins.iter();
        pins.flat_map(|pin| {
            if pin.is_group() {
                &pin.apps
            } else {
                std::slice::from_ref(pin)
            }
        })
    }

    pub fn groups(&self) -> impl Iterator<Item = &App> {
        self.bar_pins.iter().filter(|pin| pin.is_group())
    }

    /// Starts a new group in the place of the program.
    pub fn new_group(&mut self, app: App) -> App {
        let mut numbers = 0..;
        let free = |number: &usize| {
            let group = App::new_group(*number, app.clone());
            self.groups().all(|known| known.path != group.path)
        };
        let number = numbers.find(free).expect("there are enough numbers");
        let place = self.bar_pins.iter().position(|pin| pin.path == app.path);
        let group = App::new_group(number, app);
        match place {
            Some(place) => self.bar_pins[place] = group.clone(),
            None => self.bar_pins.push(group.clone()),
        }
        group
    }

    /// Moves the program to the group with this path.
    pub fn put_in_group(&mut self, app: App, group: &str) {
        self.bar_pins.retain(|pin| pin.path != app.path);
        let mut pins = self.bar_pins.iter_mut();
        if let Some(group) = pins.find(|pin| pin.path == group)
            && !group.apps.iter().any(|known| known.path == app.path)
        {
            group.apps.push(app);
        }
    }

    /// The program returns to the bar, an empty group goes away.
    pub fn take_from_group(&mut self, app: &App) {
        let holds = |pin: &App| pin.apps.iter().any(|known| known.path == app.path);
        if let Some(place) = self.bar_pins.iter().position(holds) {
            let group = &mut self.bar_pins[place];
            group.apps.retain(|known| known.path != app.path);
            if group.apps.is_empty() {
                self.bar_pins[place] = app.clone();
            } else {
                self.bar_pins.insert(place + 1, app.clone());
            }
        }
    }

    /// All of its programs return to the bar.
    pub fn ungroup(&mut self, group: &str) {
        let pins = std::mem::take(&mut self.bar_pins).into_iter();
        let pins = pins.flat_map(|pin| {
            if pin.path == group {
                pin.apps
            } else {
                vec![pin]
            }
        });
        self.bar_pins = pins.collect();
    }

    /// Changes the name of a program or a group everywhere.
    pub fn rename(&mut self, app: &App, name: &str) {
        if !app.is_group() {
            let custom = self.custom_of(app);
            custom.name = (name != custom.app.name).then(|| name.into());
        }
        self.use_name(&app.path, name);
    }

    pub fn use_picture(&mut self, app: &App, picture: String) {
        self.custom_of(app).picture = Some(picture);
    }

    /// The program looks again as Windows shows it.
    pub fn forget_custom(&mut self, app: &App) {
        let place = self.custom.iter().position(|one| one.app.path == app.path);
        if let Some(place) = place {
            let original = self.custom.remove(place).app;
            self.use_name(&original.path, &original.name);
        }
    }

    fn custom_of(&mut self, app: &App) -> &mut Custom {
        let known = self.custom.iter().position(|one| one.app.path == app.path);
        let place = known.unwrap_or_else(|| {
            self.custom.push(Custom {
                app: app.clone(),
                name: None,
                picture: None,
            });
            self.custom.len() - 1
        });
        &mut self.custom[place]
    }

    fn use_name(&mut self, path: &str, name: &str) {
        let pins = self.bar_pins.iter_mut().chain(&mut self.pinned);
        for pin in pins {
            let inside = pin.apps.iter_mut().filter(|app| app.path == path);
            inside.for_each(|app| app.name = name.into());
            if pin.path == path {
                pin.name = name.into();
            }
        }
    }

    pub fn is_quiet(&self) -> bool {
        self.quiet_until.is_some_and(|until| now() < until)
    }

    /// What the user chose here, with what this computer remembers taken from
    /// `other`. For going back to older or default settings.
    pub fn with_memory_of(self, other: &Settings) -> Self {
        let other = other.clone();
        Self {
            took_pins: other.took_pins,
            original_wallpaper: other.original_wallpaper,
            taskbar_autohide: other.taskbar_autohide,
            windows_quiet: other.windows_quiet,
            seen_until: other.seen_until,
            quiet_until: other.quiet_until,
            guide_seen: other.guide_seen,
            news: other.news,
            version: other.version,
            full_settings: other.full_settings,
            ..self
        }
    }

    /// The first settings, but nothing that took work to set up is lost.
    pub fn reset(&self) -> Self {
        let old = self.clone();
        Self {
            language: old.language,
            city: old.city,
            pinned: old.pinned,
            bar_pins: old.bar_pins,
            tray_pins: old.tray_pins,
            shortcuts: old.shortcuts,
            profiles: old.profiles,
            profile: old.profile,
            profile_before: old.profile_before,
            layouts: old.layouts,
            custom: old.custom,
            outputs: old.outputs,
            desktop: old.desktop,
            countdown: old.countdown,
            photos: old.photos,
            motif: old.motif,
            variant: old.variant,
            own_style: old.own_style,
            ..Self::default()
        }
        .with_memory_of(self)
    }

    /// Puts the current icons and widgets away and takes those of another profile.
    pub fn use_profile(&mut self, index: usize) {
        self.profiles[self.profile].content = Some(Content {
            meters: self.meters.clone(),
            bar_pins: self.bar_pins.clone(),
            tray_pins: self.tray_pins.clone(),
            desktop: self.desktop.clone(),
        });
        self.profile = index;
        if let Some(content) = self.profiles[index].content.clone() {
            self.meters = content.meters;
            self.bar_pins = content.bar_pins;
            self.tray_pins = content.tray_pins;
            self.desktop = content.desktop;
        }
    }

    /// The profile in use cannot be deleted.
    pub fn delete_profile(&mut self, index: usize) {
        self.profiles.remove(index);
        self.profile_before = None;
        if index < self.profile {
            self.profile -= 1;
        }
    }

    pub fn save(&self) -> Result<()> {
        save(FILE, self)
    }
}

/// Reads a file from the folder of the bar; a missing one gives the defaults.
pub fn load<T: Default + DeserializeOwned>(name: &str) -> Result<T> {
    let path = file(name)?;
    if !path.exists() {
        return Ok(T::default());
    }
    serde_json::from_slice(&std::fs::read(path)?)
        .map_err(|error| Error::new(E_FAIL, fill(t("Poškozený {}: {}"), &[&name, &error])))
}

pub fn save<T: Serialize>(name: &str, data: &T) -> Result<()> {
    let text = serde_json::to_vec_pretty(data).expect("only plain data is saved");
    Ok(std::fs::write(file(name)?, text)?)
}

/// Path of a file in the folder of the bar.
pub fn file(name: &str) -> Result<PathBuf> {
    let folder = std::env::var_os("APPDATA")
        .ok_or_else(|| Error::new(E_FAIL, t("Chybí proměnná APPDATA")))?;
    let folder = PathBuf::from(folder).join("ListaUI");
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_name_of_a_meter_still_works() {
        let settings: Settings = serde_json::from_str(r#"{"meters":["Download"]}"#).unwrap();
        assert_eq!(settings.meters, [Meter::Network]);
    }

    #[test]
    fn old_wallpapers_are_replaced() {
        let settings: Settings = serde_json::from_str(r#"{"motif":"Cabin"}"#).unwrap();
        assert_eq!(settings.motif, Some(Motif::Peaks));
    }

    #[test]
    fn profiles_keep_their_icons() {
        let mut settings = Settings::default();
        settings.use_profile(1);
        // A new profile starts with what the previous one had.
        assert_eq!(settings.meters, Settings::default().meters);
        settings.meters.clear();
        settings.use_profile(0);
        assert_eq!(settings.meters, Settings::default().meters);
        settings.use_profile(1);
        assert!(settings.meters.is_empty());
        settings.delete_profile(0);
        assert_eq!((settings.profile, settings.profiles.len()), (0, 1));
    }

    #[test]
    fn programs_go_to_groups_and_back() {
        let app = |name: &str| App {
            name: name.into(),
            path: format!("{name}.exe"),
            exe: format!("{name}.exe"),
            apps: Vec::new(),
        };
        let mut settings = Settings {
            bar_pins: vec![app("a"), app("b"), app("c")],
            ..Default::default()
        };
        let group = settings.new_group(app("b"));
        settings.put_in_group(app("c"), &group.path);
        assert_eq!(settings.bar_pins.len(), 2);
        settings.rename(&app("c"), "d");
        let names: Vec<_> = settings.bar_programs().map(|app| &app.name).collect();
        assert_eq!(names, ["a", "b", "d"]);
        settings.forget_custom(&app("c"));
        settings.take_from_group(&app("b"));
        settings.ungroup(&group.path);
        let names: Vec<_> = settings.bar_pins.iter().map(|app| &app.name).collect();
        assert_eq!(names, ["a", "c", "b"]);
    }

    #[test]
    fn tiles_change_places() {
        let mut tiles = vec![Tile::Wifi, Tile::Sound, Tile::Focus, Tile::Lock];
        Tile::Wifi.move_to(Tile::Focus, &mut tiles);
        assert_eq!(tiles, [Tile::Sound, Tile::Focus, Tile::Wifi, Tile::Lock]);
        Tile::Lock.move_to(Tile::Sound, &mut tiles);
        assert_eq!(tiles, [Tile::Lock, Tile::Sound, Tile::Focus, Tile::Wifi]);
    }

    #[test]
    fn reset_keeps_pins_and_memory() {
        let used = Settings {
            edge: Edge::Left,
            tray_pins: vec!["a".into()],
            taskbar_autohide: Some(true),
            ..Default::default()
        };
        let reset = used.reset();
        assert_eq!(reset.edge, Edge::Bottom);
        assert_eq!(reset.tray_pins, ["a"]);
        assert_eq!(reset.taskbar_autohide, Some(true));
    }

    #[test]
    fn missing_values_use_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"Light"}"#).unwrap();
        assert_eq!(settings.theme, Theme::Light);
        assert!(settings.autohide);
    }
}
