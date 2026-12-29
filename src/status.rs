//! Everything the bars show about the computer.

use crate::media::{Media, Track};
use crate::network::{self, Connection};
use crate::sound::{self, Volume};
use crate::stats::{self, Battery, Load, Loads};
use crate::system;
use windows::core::Result;

#[derive(Clone, PartialEq)]
pub struct Status {
    pub time: String,
    pub date: String,
    pub load: Load,
    pub battery: Option<Battery>,
    pub connection: Connection,
    /// None without any sound output.
    pub volume: Option<Volume>,
    /// One of every player, the most important first.
    pub tracks: Vec<Track>,
}

impl Status {
    pub fn track(&self) -> Option<&Track> {
        self.tracks.first()
    }

    pub fn read(loads: &mut Loads, media: &Media) -> Result<Self> {
        Ok(Self {
            time: system::time_text(),
            date: system::date_text(),
            load: loads.read()?,
            battery: stats::battery()?,
            connection: network::connection(),
            volume: sound::volume().ok(),
            tracks: media.tracks(),
        })
    }

    /// The parts that must follow a click or a key press without delay.
    pub fn refresh_quick(&mut self, media: &Media) {
        self.volume = sound::volume().ok();
        self.tracks = media.tracks();
    }
}
