//! What is playing, from the players that report it to Windows.
//! Players can answer slowly, so all the talking happens on its own thread.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Media::Control::*;
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::core::Result;

#[derive(Clone, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds. Length is 0 for live streams.
    pub position: u32,
    pub length: u32,
    /// The picture file as the player sent it.
    pub cover: Option<Arc<Vec<u8>>>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    Previous,
    PlayPause,
    Next,
}

pub struct Media {
    track: Arc<Mutex<Option<Track>>>,
    commands: Sender<Command>,
}

impl Media {
    pub fn start() -> Self {
        let track = Arc::new(Mutex::new(None));
        let (commands, received) = channel();
        let shared = track.clone();
        std::thread::spawn(move || watch(&shared, &received));
        Self { track, commands }
    }

    pub fn track(&self) -> Option<Track> {
        self.track.lock().unwrap().clone()
    }

    pub fn send(&self, command: Command) {
        // The thread is gone only on Windows editions without media features.
        let _ = self.commands.send(command);
    }
}

fn watch(track: &Mutex<Option<Track>>, commands: &Receiver<Command>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    loop {
        let previous = track.lock().unwrap().clone();
        // An error means that nothing plays or that the player has just quit.
        let current = manager
            .GetCurrentSession()
            .and_then(|session| read_track(&session, previous));
        *track.lock().unwrap() = current.ok();

        match commands.recv_timeout(Duration::from_millis(700)) {
            Ok(command) => {
                if let Ok(session) = manager.GetCurrentSession() {
                    let _ = run(&session, command);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn run(session: &GlobalSystemMediaTransportControlsSession, command: Command) -> Result<bool> {
    match command {
        Command::Previous => session.TrySkipPreviousAsync()?.join(),
        Command::PlayPause => session.TryTogglePlayPauseAsync()?.join(),
        Command::Next => session.TrySkipNextAsync()?.join(),
    }
}

fn read_track(
    session: &GlobalSystemMediaTransportControlsSession,
    previous: Option<Track>,
) -> Result<Track> {
    let properties = session.TryGetMediaPropertiesAsync()?.join()?;
    let title = properties.Title()?.to_string_lossy();
    let artist = properties.Artist()?.to_string_lossy();
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;

    // The picture is read once per track; it can arrive later than the title.
    let cover = previous
        .filter(|track| track.title == title && track.artist == artist)
        .and_then(|track| track.cover)
        .or_else(|| read_cover(&properties).ok().map(Arc::new));
    let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let (position, length) = read_time(session, playing)?;
    Ok(Track {
        title,
        artist,
        playing,
        position,
        length,
        cover,
    })
}

/// Players report the position only now and then, so the time since is added.
fn read_time(
    session: &GlobalSystemMediaTransportControlsSession,
    playing: bool,
) -> Result<(u32, u32)> {
    const SECOND: i64 = 10_000_000;
    let timeline = session.GetTimelineProperties()?;
    let length = timeline.EndTime()?.duration;
    let mut position = timeline.Position()?.duration;
    if playing {
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = (now.dwHighDateTime as i64) << 32 | now.dwLowDateTime as i64;
        position += now - timeline.LastUpdatedTime()?.universal_time;
    }
    let position = position.clamp(0, length.max(0));
    Ok(((position / SECOND) as u32, (length.max(0) / SECOND) as u32))
}

fn read_cover(
    properties: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Result<Vec<u8>> {
    let stream = properties.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}
