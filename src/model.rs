//! All data that the bars and panels show.

use crate::apps::{App, Installed};
use crate::bar::Slot;
use crate::clipboard::Entry;
use crate::lyrics::Line;
use crate::notifications::Notifications;
use crate::planner::{Planned, Planner, Timer};
use crate::privacy::Use;
use crate::processes::Usage;
use crate::rates::Rates;
use crate::screen_time::ScreenTime;
use crate::settings::{Does, Settings};
use crate::shelf::Shelf;
use crate::status::Status;
use crate::taskband::Mark;
use crate::update::Update;
use crate::wallpaper::{Daylight, Motif, Wallpaper};
use crate::weather::{Sky, Weather};
use crate::windows_list::Window;
use crate::{bin, downloads, quick, tray};
use std::sync::Arc;

#[derive(Clone, PartialEq)]
pub struct Model {
    pub settings: Settings,
    pub status: Status,
    pub quick: quick::State,
    /// Percent, None without a built-in display.
    pub brightness: Option<u8>,
    pub tray: Vec<tray::Icon>,
    pub clipboard: Vec<Entry>,
    pub weather: Weather,
    pub planner: Planner,
    pub timer: Option<Timer>,
    /// Turning the computer off that was ordered ahead.
    pub planned: Option<Planned>,
    /// Programs that listen or watch.
    pub sensors: Vec<Use>,
    /// The shortcut that waits for its keys.
    pub recording: Option<Does>,
    /// How much is in the recycle bin.
    pub bin: bin::Content,
    /// Open windows for the search, read when it opens.
    pub windows: Vec<Window>,
    pub notifications: Notifications,
    pub installed: Installed,
    /// What programs show on their buttons.
    pub marks: Vec<Mark>,
    /// Order of the programs on all bars since the user changed it.
    pub slots: Vec<Slot>,
    pub shelf: Shelf,
    /// Short name of the language of the keyboard, None with only one.
    pub keyboard: Option<String>,
    /// The computer does not fall asleep.
    pub awake: bool,
    /// The user turned the game mode on by hand.
    pub playing: bool,
    pub rates: Rates,
    /// Picture for the widget.
    pub photo: Option<String>,
    /// Loudness of low to high tones, 0 to 1.
    pub spectrum: Vec<f32>,
    pub recent: Vec<App>,
    /// The bar starts together with Windows.
    pub autostart: bool,
    pub update: Update,
    /// Programs behind the meter that is open in the system panel.
    pub usage: Vec<Usage>,
    /// The last change of the settings can be taken back.
    pub can_undo: bool,
    /// The user arranges the bar and the desktop, parts have a cross.
    pub editing: bool,
    /// Of the graphics card, read only for the overlay.
    pub temperature: Option<u32>,
    pub time: ScreenTime,
    /// Words of the playing song.
    pub lyrics: Option<Arc<Vec<Line>>>,
    pub downloads: downloads::Found,
}

impl Model {
    /// Our wallpaper with this motif as it should look now.
    pub fn wallpaper(&self, motif: Motif) -> Wallpaper {
        let settings = &self.settings;
        let report = self.weather.report.as_ref();
        let sky = report.map(|report| report.sky);
        let sky = sky.filter(|_| settings.weather_wallpaper && motif.has_sky());
        Wallpaper {
            motif,
            variant: settings.variant,
            light: (settings.time_of_day && motif.has_sky()).then(Daylight::now),
            // A clear sky is what the picture shows anyway.
            weather: sky.filter(|sky| !matches!(sky, Sky::Clear | Sky::Partly)),
        }
    }

    /// Number of notifications that the user has not seen.
    pub fn unread(&self) -> usize {
        let seen = self.settings.seen_until;
        let list = self.notifications.list.iter();
        list.filter(|one| one.time > seen).count()
    }
}
