//! Texts are written in Czech in the code; this is their English version.

use crate::settings::Language;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// One line in Czech, the next one in English.
static TEXTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let mut lines = include_str!("english.txt").lines();
    let mut texts = HashMap::new();
    while let (Some(czech), Some(english)) = (lines.next(), lines.next()) {
        texts.insert(czech, english);
    }
    texts
});

pub fn choose(language: Language) {
    let english = match language {
        Language::Czech => false,
        Language::English => true,
        Language::System => !matches!(primary_language(), CZECH | SLOVAK),
    };
    ENGLISH.store(english, Relaxed);
}

const CZECH: u16 = 0x05;
const SLOVAK: u16 = 0x1B;

fn primary_language() -> u16 {
    unsafe { GetUserDefaultUILanguage() & 0x3FF }
}

pub fn is_english() -> bool {
    ENGLISH.load(Relaxed)
}

/// The text in the language of the user.
pub fn t(czech: &'static str) -> &'static str {
    if is_english() {
        TEXTS.get(czech).copied().unwrap_or(czech)
    } else {
        czech
    }
}

#[cfg(test)]
pub fn has_english(czech: &str) -> bool {
    TEXTS.contains_key(czech)
}

/// Puts the values in place of `{}`.
pub fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut parts = text.split("{}");
    let mut filled = parts.next().unwrap_or_default().to_string();
    for (value, part) in values.iter().zip(parts) {
        filled += &value.to_string();
        filled += part;
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::TEXTS;
    use std::path::Path;

    fn texts_in(folder: &Path, texts: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                texts_in(&path, texts);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                let places = code.match_indices("t\x28").map(|(at, _)| (at, at + 2));
                texts.extend(places.filter_map(|(at, after)| {
                    // Other functions may end with the same letter.
                    let before = code[..at].chars().next_back()?;
                    let text = code[after..].trim_start().strip_prefix('"')?;
                    let alone = !before.is_alphanumeric() && !"_.".contains(before);
                    alone.then(|| text[..text.find('"').unwrap()].to_string())
                }));
            }
        }
    }

    #[test]
    fn every_text_has_an_english_version() {
        let mut texts = Vec::new();
        texts_in(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut texts,
        );
        assert!(texts.len() > 100);
        texts.retain(|text| !TEXTS.contains_key(text.as_str()));
        assert!(texts.is_empty(), "missing: {texts:?}");
    }

    #[test]
    fn both_versions_take_the_same_values() {
        for (czech, english) in &*TEXTS {
            let count = |text: &str| text.matches("{}").count();
            assert_eq!(count(czech), count(english), "{czech}");
        }
    }
}
