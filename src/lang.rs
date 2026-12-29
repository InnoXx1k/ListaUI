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
