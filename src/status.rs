//! Everything the bars show about the computer.

use crate::media::{Media, Track};
use crate::network::{self, Connection};
use crate::sound::{self, Volume};
use crate::stats::{self, Battery, Processor};
use crate::system;
use windows::core::Result;

#[derive(Clone, PartialEq)]
pub struct Status {
    pub time: String,
    pub date: String,
    pub processor: u8,
    pub memory: u8,
    pub battery: Option<Battery>,
    pub connection: Connection,
    /// None without any sound output.
    pub volume: Option<Volume>,
    pub track: Option<Track>,
}

impl Status {
    pub fn read(processor: &mut Processor, media: &Media) -> Result<Self> {
        Ok(Self {
            time: system::time_text(),
            date: system::date_text(),
            processor: processor.read_percent()?,
            memory: stats::memory_percent()?,
            battery: stats::battery()?,
            connection: network::connection(),
            volume: sound::volume().ok(),
            track: media.track(),
        })
    }

    /// The parts that must follow a click or a key press without delay.
    pub fn refresh_quick(&mut self, media: &Media) {
        self.volume = sound::volume().ok();
        self.track = media.track();
    }
}
