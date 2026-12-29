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
    /// AppUserModelID of the program that plays it.
    pub player: String,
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
    tracks: Arc<Mutex<Vec<Track>>>,
    commands: Sender<(String, Command)>,
}

impl Media {
    pub fn start() -> Self {
        let tracks = Arc::new(Mutex::new(Vec::new()));
        let (commands, received) = channel();
        let shared = tracks.clone();
        std::thread::spawn(move || watch(&shared, &received));
        Self { tracks, commands }
    }

    /// One of every player, the most important first.
    pub fn tracks(&self) -> Vec<Track> {
        self.tracks.lock().unwrap().clone()
    }

    pub fn send(&self, player: String, command: Command) {
        // The thread is gone only on Windows editions without media features.
        let _ = self.commands.send((player, command));
    }
}

type Manager = GlobalSystemMediaTransportControlsSessionManager;
type Session = GlobalSystemMediaTransportControlsSession;

fn watch(tracks: &Mutex<Vec<Track>>, commands: &Receiver<(String, Command)>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let manager = Manager::RequestAsync()?.join()?;
    loop {
        let known = tracks.lock().unwrap().clone();
        // An error means that a player has just quit.
        *tracks.lock().unwrap() = read_tracks(&manager, &known).unwrap_or_default();

        match commands.recv_timeout(Duration::from_millis(700)) {
            Ok((player, command)) => {
                let mut sessions = manager.GetSessions()?.into_iter();
                let session = sessions.find(|one| player_of(one).is_ok_and(|id| id == player));
                if let Some(session) = session {
                    let _ = run(&session, command);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn player_of(session: &Session) -> Result<String> {
    Ok(session.SourceAppUserModelId()?.to_string_lossy())
}

/// What really plays goes first, then what Windows thinks the user wants.
fn read_tracks(manager: &Manager, known: &[Track]) -> Result<Vec<Track>> {
    let current = manager.GetCurrentSession().and_then(|one| player_of(&one));
    let current = current.unwrap_or_default();
    let sessions = manager.GetSessions()?.into_iter();
    // A player that does not answer is left out.
    let tracks = sessions.filter_map(|session| read_track(&session, known).ok());
    // Some pages take a place among the players without playing anything.
    let mut tracks: Vec<Track> = tracks.filter(|track| !track.title.is_empty()).collect();
    tracks.sort_by_key(|track| (!track.playing, track.player != current));
    Ok(tracks)
}

fn run(session: &Session, command: Command) -> Result<bool> {
    match command {
        Command::Previous => session.TrySkipPreviousAsync()?.join(),
        Command::PlayPause => session.TryTogglePlayPauseAsync()?.join(),
        Command::Next => session.TrySkipNextAsync()?.join(),
    }
}

fn read_track(session: &Session, known: &[Track]) -> Result<Track> {
    let player = player_of(session)?;
    let properties = session.TryGetMediaPropertiesAsync()?.join()?;
    let title = properties.Title()?.to_string_lossy();
    let artist = properties.Artist()?.to_string_lossy();
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;

    // The picture is read once per track; it can arrive later than the title.
    let same =
        |track: &&Track| (&track.player, &track.title, &track.artist) == (&player, &title, &artist);
    let cover = known
        .iter()
        .find(same)
        .and_then(|track| track.cover.clone())
        .or_else(|| read_cover(&properties).ok().map(Arc::new));
    let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let (position, length) = read_time(session, playing)?;
    Ok(Track {
        player,
        title,
        artist,
        playing,
        position,
        length,
        cover,
    })
}

/// Players report the position only now and then, so the time since is added.
fn read_time(session: &Session, playing: bool) -> Result<(u32, u32)> {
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
