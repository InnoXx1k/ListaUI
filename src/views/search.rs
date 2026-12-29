//! What the search finds besides programs: commands, reminders, tiles, pages of
//! Windows settings and copied texts.

use super::{Action, quick};
use crate::apps::plain;
use crate::bar::Widget;
use crate::calendar::{self, Date};
use crate::clipboard::Content;
use crate::graphics::FOX;
use crate::lang::{fill, t};
use crate::model::Model;
use crate::quick::Part;
use crate::settings::Tile;
use crate::system::Leave;

pub struct Found {
    pub symbol: String,
    pub text: String,
    pub note: String,
    pub action: Action,
}

impl Found {
    fn new(symbol: &str, text: &str, note: &str, action: Action) -> Self {
        Self {
            symbol: symbol.into(),
            text: text.into(),
            note: note.into(),
            action,
        }
    }
}

const DAY: u32 = 24 * 60;

/// What the text orders. These go before everything else.
pub fn orders(text: &str, model: &Model) -> Vec<Found> {
    let words: Vec<String> = text.split_whitespace().map(plain).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let now = calendar::minute_of_day() as u32;
    let found = leave(&words, now, model)
        .or_else(|| volume(&words, model))
        .or_else(|| look(&words, model))
        .or_else(|| remind(text, &words, now));
    let mut found: Vec<Found> = found.into_iter().collect();
    found.extend(switch(&words, model));
    found
}

/// "vypni", "vypni pc za hodinu", "restartuj ve 22:30".
fn leave(words: &[&str], now: u32, model: &Model) -> Option<Found> {
    if let ["zrus", ..] | ["zrusit", ..] | ["cancel", ..] = words
        && model.planned.is_some()
    {
        let name = t("Zrušit naplánované vypnutí");
        return Some(Found::new("\u{E711}", name, "", Action::CancelLeaving));
    }
    let (how, symbol, name, rest) = match words {
        ["shut", "down", rest @ ..] | ["shutdown" | "vypni" | "vypnout", rest @ ..] => {
            (Leave::ShutDown, "\u{E7E8}", t("Vypnout počítač"), rest)
        }
        ["restart" | "restartuj" | "restartovat", rest @ ..] => {
            (Leave::Restart, "\u{E777}", t("Restartovat počítač"), rest)
        }
        ["uspi" | "uspat" | "sleep", rest @ ..] => {
            (Leave::Sleep, "\u{E708}", t("Uspat počítač"), rest)
        }
        ["zamkni" | "zamknout" | "lock", rest @ ..] => {
            (Leave::Lock, "\u{E72E}", t("Zamknout počítač"), rest)
        }
        ["sign", "out", rest @ ..] | ["odhlas" | "odhlasit", rest @ ..] => {
            (Leave::SignOut, "\u{F3B1}", t("Odhlásit"), rest)
        }
        _ => return None,
    };
    let rest = match rest {
        ["pocitac" | "pc" | "computer", rest @ ..] => rest,
        rest => rest,
    };
    if rest.is_empty() {
        return Some(Found::new(symbol, name, "", Action::PlanLeaving(how, 0)));
    }
    let (minutes, used) = when(rest, true, now)?;
    if used < rest.len() {
        return None;
    }
    let note = fill(t("v {}"), &[&clock(now + minutes)]);
    let action = Action::PlanLeaving(how, minutes);
    Some(Found::new(symbol, name, &note, action))
}

/// "ztlum", "hlasitost 40".
fn volume(words: &[&str], model: &Model) -> Option<Found> {
    let volume = model.status.volume?;
    match words {
        ["ztlum" | "ztlumit" | "ticho" | "mute"] if !volume.muted => {
            let action = Action::ToggleMute;
            Some(Found::new("\u{E74F}", t("Ztlumit"), "", action))
        }
        ["zapni", "zvuk"] | ["odtlum" | "unmute"] if volume.muted => {
            let action = Action::ToggleMute;
            Some(Found::new("\u{E767}", t("Zapnout zvuk"), "", action))
        }
        ["hlasitost" | "zvuk" | "volume", rest @ ..] => {
            let number = rest.iter().find_map(|word| {
                let number = word.trim_end_matches('%').parse::<u32>();
                number.ok().filter(|percent| *percent <= 100)
            })?;
            let text = fill(t("Hlasitost {} %"), &[&number]);
            let action = Action::SetVolume(number as f32 / 100.0);
            Some(Found::new("\u{E767}", &text, "", action))
        }
        _ => None,
    }
}

fn look(words: &[&str], model: &Model) -> Option<Found> {
    let dark = |on| Action::SetPart(Part::Dark, on);
    match words {
        ["tmavy", "rezim" | "vzhled"] | ["dark", "mode"] => {
            Some(Found::new("\u{E793}", t("Tmavý režim"), "", dark(true)))
        }
        ["svetly", "rezim" | "vzhled"] | ["light", "mode"] => {
            Some(Found::new("\u{E706}", t("Světlý režim"), "", dark(false)))
        }
        ["vysyp" | "vysypat", "kos"] | ["empty", "bin"] | ["kos"] | ["recycle", "bin"] => {
            let show = Action::ShowPanel(Widget::Bin);
            let note = super::bin::note(model);
            Some(Found::new("\u{E74D}", t("Koš"), &note, show))
        }
        ["uklid" | "uklidit" | "stazene", ..] | ["clean", ..] => {
            let show = Action::ShowPanel(Widget::Downloads);
            Some(Found::new("\u{E896}", t("Úklid Stažených"), "", show))
        }
        ["listaui"] | ["nastaveni", "listy" | "listaui"] => {
            let name = t("Nastavení ListaUI");
            Some(Found::new(FOX, name, "", Action::OpenSettings))
        }
        _ => None,
    }
}

/// "zapni bluetooth", "vypni nocni svetlo".
fn switch(words: &[&str], model: &Model) -> Vec<Found> {
    let (on, name) = match words {
        ["zapni" | "zapnout", rest @ ..] | ["turn", "on", rest @ ..] => (true, rest),
        ["vypni" | "vypnout", rest @ ..] | ["turn", "off", rest @ ..] => (false, rest),
        _ => return Vec::new(),
    };
    let name = name.join(" ");
    if name.len() < 2 {
        return Vec::new();
    }
    let fits = |found: &Found, is_on: bool| plain(&found.text).contains(&name) && is_on != on;
    let tiles = tiles_of(model).filter(|(found, is_on)| fits(found, *is_on));
    tiles.map(|(found, _)| found).collect()
}

/// Tiles of the quick settings that turn something on, and whether it is on.
fn tiles_of(model: &Model) -> impl Iterator<Item = (Found, bool)> {
    let tiles = Tile::ALL.into_iter();
    let tiles = tiles.filter(|tile| quick::is_available(*tile, model));
    tiles.map(|tile| {
        let look = quick::look(tile, model);
        let switches = matches!(
            look.action,
            Action::SetPart(..) | Action::ToggleAwake | Action::ToggleQuiet | Action::TogglePlaying
        );
        let note = match (switches, look.on) {
            (true, true) => t("Zapnuto"),
            (true, false) => t("Vypnuto"),
            _ => "",
        };
        let found = Found::new(&look.symbol, &look.name, note, look.action);
        (found, look.on)
    })
}

pub fn tiles(text: &str, model: &Model) -> Vec<Found> {
    let text = plain(text);
    let found = tiles_of(model).map(|(found, _)| found);
    let found = found.filter(|found| plain(&found.text).contains(&text));
    found.take(3).collect()
}

/// "za 20 minut pizza", "zitra v 8 doktor", "schuzka v 13:30".
fn remind(text: &str, words: &[&str], now: u32) -> Option<Found> {
    let start = match words {
        ["pripomen" | "pripomenout", "mi", ..] => 2,
        ["pripomen" | "pripomenout", ..] => 1,
        ["remind", "me", "to", ..] => 3,
        ["remind", "me", ..] => 2,
        _ => 0,
    };
    let found = (start..words.len()).find_map(|from| {
        let (minutes, used) = when(&words[from..], start > 0, now)?;
        Some((minutes, from..from + used))
    });
    let (minutes, time) = found?;
    let rest = text.split_whitespace().enumerate();
    let rest = rest.filter(|(index, _)| *index >= start && !time.contains(index));
    let rest: Vec<&str> = rest.map(|(_, word)| word).collect();
    let rest = rest.join(" ");
    if rest.is_empty() {
        let is_span = matches!(words[time.start], "za" | "in");
        return is_span.then(|| {
            let text = fill(t("Časovač na {} min"), &[&minutes]);
            Found::new("\u{E916}", &text, "", Action::Timer(minutes))
        });
    }
    let days = (now + minutes) / DAY;
    let note = match days {
        0 => clock(now + minutes),
        1 => fill(t("zítra v {}"), &[&clock(now + minutes)]),
        _ => fill(t("pozítří v {}"), &[&clock(now + minutes)]),
    };
    let name = fill(t("Připomenout: {}"), &[&rest]);
    let action = Action::Remind(rest, minutes);
    Some(Found::new("\u{EA8F}", &name, &note, action))
}

fn clock(minute: u32) -> String {
    format!("{}:{:02}", minute % DAY / 60, minute % 60)
}

/// Minutes from now and how many words tell it. An hour without minutes is
/// understood only when it is `clear` that the words are about time.
fn when(words: &[&str], clear: bool, now: u32) -> Option<(u32, usize)> {
    if let ["za" | "in", rest @ ..] = words {
        let (minutes, used) = span(rest)?;
        return Some((minutes, used + 1));
    }
    let day = match words.first()? {
        &"dnes" | &"today" => Some(0),
        &"zitra" | &"tomorrow" => Some(1),
        &"pozitri" => Some(2),
        _ => None,
    };
    let skipped = usize::from(day.is_some());
    let ["v" | "ve" | "at", time, ..] = words.get(skipped..)? else {
        return None;
    };
    let whole = clear || day.is_some();
    let time = match time.split_once([':', '.']) {
        Some((hours, minutes)) if minutes.len() == 2 => {
            let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
            (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)?
        }
        None if whole => time.parse::<u32>().ok().filter(|hour| *hour < 24)? * 60,
        _ => return None,
    };
    let day = match day {
        Some(day) => day,
        // What has already passed today comes tomorrow.
        None => u32::from(time <= now),
    };
    let minutes = (day * DAY + time).checked_sub(now)?;
    Some((minutes, skipped + 2))
}

/// "20 minut", "hodinu a pul", "pul hodiny", "2h".
fn span(words: &[&str]) -> Option<(u32, usize)> {
    let unit = |word: &str| match word {
        "m" | "min" | "minut" | "minuta" | "minutu" | "minuty" | "minute" | "minutes" => Some(1.0),
        "h" | "hod" | "hodin" | "hodina" | "hodinu" | "hodiny" | "hour" | "hours" => Some(60.0),
        _ => None,
    };
    let (minutes, used) = match words {
        ["pul", "hodiny", ..] | ["half", "an", "hour", ..] => {
            (30.0, if words[0] == "pul" { 2 } else { 3 })
        }
        ["ctvrt", "hodiny", ..] => (15.0, 2),
        ["a" | "an", word, ..] => (unit(word)?, 2),
        ["hodinu", "a", "pul", ..] => (90.0, 3),
        [word, rest @ ..] => {
            let digits = word.trim_end_matches(char::is_alphabetic);
            let number: Option<f32> = digits.replace(',', ".").parse().ok();
            match (number, &word[digits.len()..]) {
                (Some(number), "") => (number * unit(rest.first()?)?, 2),
                (Some(number), name) => (number * unit(name)?, 1),
                (None, _) => (unit(word)?, 1),
            }
        }
        [] => return None,
    };
    let minutes = minutes.round() as u32;
    (1..=2 * DAY).contains(&minutes).then_some((minutes, used))
}

/// The day and the minute of that day, so many minutes from now.
pub fn moment(minutes: u32) -> (Date, u16) {
    let total = calendar::minute_of_day() as u32 + minutes;
    let mut date = calendar::today();
    for _ in 0..total / DAY {
        date = date.next();
    }
    (date, (total % DAY) as u16)
}

/// Copied texts that contain the text.
pub fn copied(text: &str, model: &Model) -> Vec<Found> {
    let text = plain(text);
    if text.len() < 3 {
        return Vec::new();
    }
    let entries = model.clipboard.iter().filter_map(|entry| {
        let Content::Text(copied) = &*entry.content else {
            return None;
        };
        let line = copied.lines().find(|line| plain(line).contains(&text))?;
        let action = Action::Paste(entry.id);
        Some(Found::new("\u{E77F}", line.trim(), t("Vložit"), action))
    });
    entries.take(2).collect()
}

/// Pages of Windows settings: name, other words for it, address.
const PAGES: [(&str, &str, &str); 46] = [
    (
        "Obrazovka",
        "display monitor rozliseni resolution meritko scale",
        "display",
    ),
    ("Noční světlo", "night light modre blue", "nightlight"),
    ("Grafika", "graphics gpu", "display-advancedgraphics"),
    ("Zvuk", "sound reproduktory speakers sluchatka", "sound"),
    ("Mikrofon", "microphone vstup input", "sound"),
    ("Oznámení", "notifications", "notifications"),
    ("Nerušit", "focus soustredeni do not disturb", "quiethours"),
    ("Napájení a spánek", "power sleep baterie", "powersleep"),
    ("Spořič baterie", "battery saver", "batterysaver"),
    ("Úložiště", "storage misto disk space", "storagesense"),
    ("Více oken", "multitasking snap prichyceni", "multitasking"),
    ("Aktivace", "activation licence", "activation"),
    (
        "Odstraňování potíží",
        "troubleshoot problemy",
        "troubleshoot",
    ),
    ("Obnovení", "recovery reset", "recovery"),
    ("O systému", "about verze version info", "about"),
    ("Vzdálená plocha", "remote desktop rdp", "remotedesktop"),
    ("Bluetooth a zařízení", "devices", "bluetooth"),
    ("Tiskárny a skenery", "printers scanners tisk", "printers"),
    ("Myš", "mouse kurzor pointer rychlost", "mousetouchpad"),
    ("Touchpad", "gesta gestures", "devices-touchpad"),
    ("Pero", "pen", "pen"),
    ("Automatické přehrávání", "autoplay", "autoplay"),
    ("USB", "", "usb"),
    (
        "Síť a internet",
        "network status pripojeni",
        "network-status",
    ),
    ("Wi-Fi", "wifi bezdratove", "network-wifi"),
    ("Ethernet", "kabel cable", "network-ethernet"),
    ("VPN", "", "network-vpn"),
    ("Proxy", "", "network-proxy"),
    ("Mobilní hotspot", "tethering", "network-mobilehotspot"),
    ("Režim Letadlo", "airplane", "network-airplanemode"),
    (
        "Pozadí",
        "background tapeta wallpaper",
        "personalization-background",
    ),
    ("Barvy", "colors tmavy dark svetly light", "colors"),
    ("Motivy", "themes", "themes"),
    ("Zamykací obrazovka", "lock screen", "lockscreen"),
    ("Písma", "fonts font", "fonts"),
    (
        "Nainstalované aplikace",
        "apps odinstalovat uninstall programy",
        "appsfeatures",
    ),
    (
        "Výchozí aplikace",
        "default prohlizec browser",
        "defaultapps",
    ),
    (
        "Aplikace po spuštění",
        "startup spusteni autostart",
        "startupapps",
    ),
    ("Účet", "account profil", "yourinfo"),
    (
        "Možnosti přihlášení",
        "sign in heslo password pin otisk hello",
        "signinoptions",
    ),
    ("Datum a čas", "date time pasmo zone", "dateandtime"),
    (
        "Jazyk a oblast",
        "language region klavesnice keyboard",
        "regionlanguage",
    ),
    ("Herní režim", "game mode hry gaming", "gaming-gamemode"),
    (
        "Přístupnost",
        "accessibility lupa magnifier",
        "easeofaccess",
    ),
    (
        "Soukromí a zabezpečení",
        "privacy security kamera camera",
        "privacy",
    ),
    ("Windows Update", "aktualizace updates", "windowsupdate"),
];

pub fn pages(text: &str) -> Vec<Found> {
    let text = plain(text);
    if text.len() < 2 {
        return Vec::new();
    }
    let starts = |words: &str| {
        let words = plain(words);
        words.starts_with(&text) || words.contains(&format!(" {text}"))
    };
    let pages = PAGES.iter();
    let pages = pages.filter(|(name, words, _)| starts(name) || starts(t(name)) || starts(words));
    let pages = pages.map(|(name, _, page)| {
        let open = Action::Launch(format!("ms-settings:{page}"));
        Found::new("\u{E713}", t(name), "Windows", open)
    });
    pages.take(4).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str, clear: bool, now: u32) -> Option<(u32, usize)> {
        let words: Vec<&str> = text.split(' ').collect();
        when(&words, clear, now)
    }

    #[test]
    fn understands_when() {
        let noon = 12 * 60;
        assert_eq!(parse("za 20 minut pizza", false, noon), Some((20, 3)));
        assert_eq!(parse("za hodinu", false, noon), Some((60, 2)));
        assert_eq!(parse("za hodinu a pul", false, noon), Some((90, 4)));
        assert_eq!(parse("za pul hodiny caj", false, noon), Some((30, 3)));
        assert_eq!(parse("za 2h", false, noon), Some((120, 2)));
        assert_eq!(parse("in an hour", false, noon), Some((60, 3)));
        assert_eq!(parse("ve 22:30", false, noon), Some((630, 2)));
        assert_eq!(parse("v 8", true, noon), Some((20 * 60, 2)));
        assert_eq!(parse("zitra v 8 doktor", false, noon), Some((20 * 60, 3)));
        // Not a time without more words around.
        assert_eq!(parse("v 8", false, noon), None);
        assert_eq!(parse("za rohem", false, noon), None);
        assert_eq!(parse("za 0 minut", false, noon), None);
        assert_eq!(parse("dnes v 8", false, noon), None);
    }

    #[test]
    fn reminder_keeps_the_text() {
        let words = ["pripomen", "mi", "za", "20", "minut", "vyndat", "pizzu"];
        let found = remind("Připomeň mi za 20 minut vyndat Pizzu", &words, 600).unwrap();
        assert!(found.action == Action::Remind("vyndat Pizzu".into(), 20));
        assert_eq!(found.note, "10:20");
    }

    #[test]
    fn pages_are_found_by_other_words() {
        let names = |text| -> Vec<String> { pages(text).into_iter().map(|one| one.text).collect() };
        assert_eq!(names("odinst"), ["Nainstalované aplikace"]);
        assert_eq!(names("mys"), ["Myš"]);
    }

    #[test]
    fn pages_have_english_names() {
        for (name, ..) in PAGES {
            assert!(crate::lang::has_english(name), "{name}");
        }
    }
}
