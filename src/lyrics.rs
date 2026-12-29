//! Words of the playing song from files with the ending lrc in the folder
//! Music. They are named "Artist - Title.lrc" or only "Title.lrc".

use crate::apps::{plain, text};
use crate::media::Track;
use std::path::Path;
use std::sync::{Arc, Mutex};
use windows::Win32::UI::Shell::{FOLDERID_Music, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

/// Line and the second when it starts.
pub type Line = (f32, String);
type Lines = Option<Arc<Vec<Line>>>;

#[derive(Default)]
pub struct Lyrics {
    /// Title and artist of the song that the words belong to.
    song: (String, String),
    found: Arc<Mutex<Lines>>,
}

impl Lyrics {
    /// The words come a moment after the song has changed.
    pub fn follow(&mut self, track: Option<&Track>) -> Lines {
        let song = track.map(|track| (track.title.clone(), track.artist.clone()));
        let song = song.unwrap_or_default();
        if song != self.song {
            self.song = song.clone();
            // An older search would write into the older place.
            self.found = Arc::default();
            let found = self.found.clone();
            if !song.0.is_empty() {
                std::thread::spawn(move || *found.lock().unwrap() = find(&song));
            }
        }
        self.found.lock().unwrap().clone()
    }
}

fn find((title, artist): &(String, String)) -> Lines {
    let folder = unsafe { SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_DEFAULT, None) };
    let folder = folder.and_then(text).ok()?;
    let names = [
        plain(&format!("{artist} - {title}")),
        plain(&format!("{title} - {artist}")),
        plain(title),
    ];
    let mut best: Option<(usize, String)> = None;
    search(Path::new(&folder), 4, &names, &mut best);
    let words = std::fs::read(best?.1).ok()?;
    let lines = parse(&String::from_utf8_lossy(&words));
    (!lines.is_empty()).then(|| Arc::new(lines))
}

/// Looks for the first of the names that some file has.
fn search(folder: &Path, depth: u32, names: &[String], best: &mut Option<(usize, String)>) {
    // Folders that cannot be read are left out.
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                search(&path, depth - 1, names, best);
            }
        } else if path
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("lrc"))
        {
            let name = plain(&path.file_stem().unwrap_or_default().to_string_lossy());
            let rank = names.iter().position(|known| *known == name);
            if let Some(rank) = rank
                && best.as_ref().is_none_or(|(known, _)| rank < *known)
            {
                *best = Some((rank, path.to_string_lossy().into_owned()));
            }
        }
    }
}

/// "[01:02.50] Words", also with more times in front of them.
fn parse(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_start_matches('\u{FEFF}').trim();
        let mut times = Vec::new();
        while let Some((time, after)) = rest.strip_prefix('[').and_then(|rest| rest.split_once(']'))
        {
            // Others tell the name of the song and similar.
            times.extend(seconds(time));
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|time| (time, rest.to_string())));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

fn seconds(time: &str) -> Option<f32> {
    let (minutes, seconds) = time.split_once(':')?;
    Some(minutes.parse::<u32>().ok()? as f32 * 60.0 + seconds.parse::<f32>().ok()?)
}

/// Number of the line that is sung now, None before the first one.
pub fn current(lines: &[Line], position: u32) -> Option<usize> {
    // Positions are whole seconds, so the line is on time rather sooner.
    let started = lines.partition_point(|(start, _)| *start < position as f32 + 1.0);
    started.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_words_with_times() {
        let lines = parse("[ti:Song]\n[00:10.50]One\n[00:20.00][00:05]Two\nno time");
        let words: Vec<&str> = lines.iter().map(|(_, words)| words.as_str()).collect();
        assert_eq!(words, ["Two", "One", "Two"]);
        assert_eq!(current(&lines, 0), None);
        assert_eq!(current(&lines, 12), Some(1));
    }
}
