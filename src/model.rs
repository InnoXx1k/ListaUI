//! All data that the bars and panels show.

use crate::settings::Settings;
use crate::status::Status;
use crate::tray;

#[derive(Clone, PartialEq)]
pub struct Model {
    pub settings: Settings,
    pub status: Status,
    pub tray: Vec<tray::Icon>,
}
