//! All data that the bars and panels show.

use crate::apps::{App, Installed};
use crate::clipboard::Entry;
use crate::notifications::Notifications;
use crate::planner::{Planner, Timer};
use crate::processes::Usage;
use crate::settings::Settings;
use crate::status::Status;
use crate::update::Update;
use crate::weather::Weather;
use crate::{quick, tray};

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
    pub notifications: Notifications,
    pub installed: Installed,
    pub recent: Vec<App>,
    /// The bar starts together with Windows.
    pub autostart: bool,
    pub update: Update,
    /// Programs behind the meter that is open in the system panel.
    pub usage: Vec<Usage>,
}
