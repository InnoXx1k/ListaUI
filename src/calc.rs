//! Calculator, units and currencies in the search.

use crate::apps::plain;
use crate::rates::Rates;

/// What the text means, or None when it is only a search.
pub fn answer(text: &str, rates: &Rates) -> Option<String> {
    let text = plain(text.trim());
    if let Some(conversion) = Conversion::read(&text) {
        return conversion.answer(rates);
    }
    // A lone number or a word is not worth an answer.
    let counts = text.contains(['+', '-', '*', '/', '^', '%', '×', '÷', '(']);
    let starts = text.starts_with(|first: char| first.is_ascii_digit() || "-(.,√".contains(first));
    if !counts || !starts {
        return None;
    }
    let value = Parser::new(&text).whole()?;
    value.is_finite().then(|| number(value))
}

/// The text cannot be answered without exchange rates.
pub fn needs_rates(text: &str) -> bool {
    let conversion = Conversion::read(&plain(text.trim()));
    conversion.is_some_and(|conversion| conversion.from.0 == Kind::Money)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Length,
    Weight,
    Volume,
    Area,
    Speed,
    Data,
    Time,
    Heat,
    Money,
}

/// Names without accents, the sign for the answer, and the size in the first
/// unit of the kind.
const UNITS: &[(Kind, &[&str], &str, f64)] = &[
    (Kind::Length, &["m", "metr", "metru", "metry"], "m", 1.0),
    (Kind::Length, &["mm", "milimetru"], "mm", 0.001),
    (Kind::Length, &["cm", "centimetru"], "cm", 0.01),
    (Kind::Length, &["dm"], "dm", 0.1),
    (
        Kind::Length,
        &["km", "kilometru", "kilometry"],
        "km",
        1000.0,
    ),
    (
        Kind::Length,
        &["in", "inch", "palec", "palce", "palcu", "\""],
        "in",
        0.0254,
    ),
    (
        Kind::Length,
        &["ft", "feet", "foot", "stop", "stopy"],
        "ft",
        0.3048,
    ),
    (Kind::Length, &["yd", "yard", "yardu"], "yd", 0.9144),
    (
        Kind::Length,
        &["mi", "mile", "miles", "mil"],
        "mi",
        1609.344,
    ),
    (
        Kind::Weight,
        &["kg", "kilo", "kila", "kilogramu"],
        "kg",
        1.0,
    ),
    (Kind::Weight, &["g", "gram", "gramu"], "g", 0.001),
    (Kind::Weight, &["dkg", "deka"], "dkg", 0.01),
    (Kind::Weight, &["mg"], "mg", 0.000_001),
    (Kind::Weight, &["t", "tun", "tuna", "tuny"], "t", 1000.0),
    (
        Kind::Weight,
        &["lb", "lbs", "libra", "liber", "libry"],
        "lb",
        0.453_592_37,
    ),
    (
        Kind::Weight,
        &["oz", "unce", "unci"],
        "oz",
        0.028_349_523_125,
    ),
    (Kind::Volume, &["l", "litr", "litru", "litry"], "l", 1.0),
    (Kind::Volume, &["ml"], "ml", 0.001),
    (Kind::Volume, &["cl"], "cl", 0.01),
    (Kind::Volume, &["dl", "deci"], "dl", 0.1),
    (Kind::Volume, &["m3"], "m³", 1000.0),
    (
        Kind::Volume,
        &["gal", "galon", "galonu"],
        "gal",
        3.785_411_784,
    ),
    (
        Kind::Volume,
        &["pt", "pint", "pinta", "pinty"],
        "pt",
        0.473_176_473,
    ),
    (
        Kind::Volume,
        &["cup", "cups", "hrnek", "hrnku"],
        "cup",
        0.236_588_236_5,
    ),
    (Kind::Area, &["m2"], "m²", 1.0),
    (Kind::Area, &["cm2"], "cm²", 0.0001),
    (Kind::Area, &["km2"], "km²", 1_000_000.0),
    (Kind::Area, &["ha", "hektar", "hektaru"], "ha", 10_000.0),
    (Kind::Area, &["ar", "aru"], "ar", 100.0),
    (Kind::Area, &["ft2", "sqft"], "ft²", 0.092_903_04),
    (
        Kind::Area,
        &["ac", "acre", "acres", "akr", "akru"],
        "ac",
        4_046.856_422_4,
    ),
    (Kind::Speed, &["km/h", "kmh", "kph"], "km/h", 1.0),
    (Kind::Speed, &["m/s"], "m/s", 3.6),
    (Kind::Speed, &["mph", "mi/h"], "mph", 1.609_344),
    (Kind::Speed, &["kn", "uzel", "uzlu"], "kn", 1.852),
    (Kind::Data, &["b", "byte", "bajtu"], "B", 1.0),
    (Kind::Data, &["kb"], "kB", 1e3),
    (Kind::Data, &["mb"], "MB", 1e6),
    (Kind::Data, &["gb"], "GB", 1e9),
    (Kind::Data, &["tb"], "TB", 1e12),
    (Kind::Data, &["kib"], "KiB", 1024.0),
    (Kind::Data, &["mib"], "MiB", 1_048_576.0),
    (Kind::Data, &["gib"], "GiB", 1_073_741_824.0),
    (Kind::Data, &["tib"], "TiB", 1_099_511_627_776.0),
    (Kind::Time, &["s", "sekund", "sekundy"], "s", 1.0),
    (Kind::Time, &["min", "minut", "minuty"], "min", 60.0),
    (Kind::Time, &["h", "hod", "hodin", "hodiny"], "h", 3600.0),
    (Kind::Time, &["d", "dni", "dny", "den"], "d", 86_400.0),
    (Kind::Time, &["tydnu", "tydny", "tyden"], "týd.", 604_800.0),
    (Kind::Heat, &["c", "°c"], "°C", 0.0),
    (Kind::Heat, &["f", "°f"], "°F", 0.0),
    (Kind::Heat, &["k"], "K", 0.0),
];

/// Where a unit without a target goes.
const USUAL: &[(&str, &str)] = &[
    ("km", "mi"),
    ("mi", "km"),
    ("in", "cm"),
    ("cm", "in"),
    ("ft", "m"),
    ("m", "ft"),
    ("yd", "m"),
    ("kg", "lb"),
    ("lb", "kg"),
    ("oz", "g"),
    ("g", "oz"),
    ("gal", "l"),
    ("pt", "ml"),
    ("cup", "ml"),
    ("mph", "km/h"),
    ("kn", "km/h"),
    ("km/h", "mph"),
    ("m/s", "km/h"),
    ("ac", "ha"),
    ("ft²", "m²"),
    ("°F", "°C"),
    ("°C", "°F"),
    ("K", "°C"),
];

/// Sign and size of a unit; money has its code instead.
type Unit = (Kind, String, f64);

fn unit(name: &str) -> Option<Unit> {
    let mut units = UNITS.iter();
    if let Some((kind, _, sign, size)) = units.find(|(_, names, ..)| names.contains(&name)) {
        return Some((*kind, sign.to_string(), *size));
    }
    let code = match name {
        "kc" | "korun" | "koruna" | "koruny" => "CZK",
        "€" | "euro" | "eura" | "eur" => "EUR",
        "$" | "dolar" | "dolaru" | "dolary" | "usd" => "USD",
        "£" | "libra sterlingu" | "gbp" => "GBP",
        "zl" | "zlotych" | "pln" => "PLN",
        _ => {
            const CODES: &str = "CZK AUD BRL BGN CNY DKK PHP HKD INR IDR ISK ILS JPY ZAR CAD KRW \
                HUF MYR MXN XDR NOK NZD RON SGD SEK CHF THB TRY";
            let mut codes = CODES.split_whitespace();
            codes.find(|code| code.eq_ignore_ascii_case(name))?
        }
    };
    Some((Kind::Money, code.into(), 0.0))
}

#[derive(Debug)]
struct Conversion {
    amount: f64,
    from: Unit,
    /// None when the user did not write it.
    to: Option<Unit>,
}

impl Conversion {
    /// "5 km", "100 eur na czk", "20c to f"
    fn read(text: &str) -> Option<Self> {
        // "€100" is the same as "100€".
        let mut text = text.to_string();
        if let Some(sign) = text.chars().next().filter(|sign| "€$£".contains(*sign)) {
            let rest = &text[sign.len_utf8()..];
            let end = rest.find(|letter: char| letter.is_alphabetic());
            let (amount, target) = rest.split_at(end.unwrap_or(rest.len()));
            text = format!("{amount} {sign} {target}");
        }
        let mut parser = Parser::new(&text);
        let minus = parser.takes(&["-", "–"]);
        let amount = parser.number()?;
        let rest = parser.rest.trim();
        let words = [" na ", " v ", " to ", " in ", " = ", "="];
        let (from, to) = match words.iter().find_map(|word| rest.split_once(word)) {
            Some((from, to)) => (from, Some(unit(to.trim())?)),
            None => (rest, None),
        };
        let from = unit(from.trim())?;
        if to.as_ref().is_some_and(|to| to.0 != from.0) {
            return None;
        }
        Some(Self {
            amount: if minus { -amount } else { amount },
            from,
            to,
        })
    }

    fn answer(&self, rates: &Rates) -> Option<String> {
        let (kind, sign, size) = &self.from;
        if *kind == Kind::Money {
            let to = match &self.to {
                Some((_, code, _)) => code,
                None if sign == "CZK" => "EUR",
                None => "CZK",
            };
            let value = self.amount * rates.of(sign)? / rates.of(to)?;
            let places = if value.abs() < 1.0 { 4 } else { 2 };
            return Some(format!("{} {to}", rounded(value, places)));
        }
        let to = match &self.to {
            Some(to) => to.clone(),
            None => {
                let (_, to) = USUAL.iter().find(|(from, _)| from == sign)?;
                let (kind, _, sign, size) = UNITS.iter().find(|(_, _, sign, _)| sign == to)?;
                (*kind, sign.to_string(), *size)
            }
        };
        let value = if *kind == Kind::Heat {
            let celsius = match sign.as_str() {
                "°F" => (self.amount - 32.0) / 1.8,
                "K" => self.amount - 273.15,
                _ => self.amount,
            };
            match to.1.as_str() {
                "°F" => celsius * 1.8 + 32.0,
                "K" => celsius + 273.15,
                _ => celsius,
            }
        } else {
            self.amount * size / to.2
        };
        Some(format!("{} {}", number(value), to.1))
    }
}

/// Reads numbers and operators from the left.
struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    fn whole(mut self) -> Option<f64> {
        let value = self.sum()?;
        self.rest.trim().is_empty().then_some(value)
    }

    fn takes(&mut self, signs: &[&str]) -> bool {
        let rest = self.rest.trim_start();
        let found = signs.iter().find_map(|sign| rest.strip_prefix(sign));
        if let Some(found) = found {
            self.rest = found;
        }
        found.is_some()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?.0;
        loop {
            let sign = if self.takes(&["+"]) {
                1.0
            } else if self.takes(&["-", "–"]) {
                -1.0
            } else {
                return Some(value);
            };
            let (next, percent) = self.product()?;
            // 200 + 10 % is 220.
            let next = if percent { value * next } else { next };
            value += sign * next;
        }
    }

    /// The value, and whether it is only a percentage.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut value, mut percent) = self.power()?;
        loop {
            // "15 % z 200" and "15% of 200"
            let times = ["*", "×", "·"];
            if self.takes(&times) || percent && self.takes(&["ze ", "z ", "of "]) {
                value *= self.power()?.0;
            } else if self.takes(&["/", "÷", ":"]) {
                value /= self.power()?.0;
            } else {
                return Some((value, percent));
            }
            percent = false;
        }
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        if self.takes(&["-", "–"]) {
            let (value, percent) = self.power()?;
            return Some((-value, percent));
        }
        let mut value = self.atom()?;
        if self.takes(&["^"]) {
            value = value.powf(self.power()?.0);
        }
        let percent = self.takes(&["%"]);
        Some((if percent { value / 100.0 } else { value }, percent))
    }

    fn atom(&mut self) -> Option<f64> {
        if self.takes(&["√", "sqrt"]) {
            return Some(self.atom()?.sqrt());
        }
        if self.takes(&["("]) {
            let value = self.sum()?;
            return self.takes(&[")"]).then_some(value);
        }
        self.number()
    }

    /// "1 234,5" and "1234.5"
    fn number(&mut self) -> Option<f64> {
        let rest = self.rest.trim_start();
        let mut digits = String::new();
        let mut end = 0;
        for (index, letter) in rest.char_indices() {
            match letter {
                '0'..='9' => digits.push(letter),
                ',' | '.' => digits.push('.'),
                // Spaces only between groups of three digits.
                ' ' | '\u{a0}' if has_group(&rest[index + letter.len_utf8()..]) => {}
                _ => break,
            }
            end = index + letter.len_utf8();
        }
        self.rest = &rest[end..];
        digits.parse().ok()
    }
}

fn has_group(text: &str) -> bool {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    digits == 3
}

/// Ten significant digits are enough to hide rounding errors.
fn number(value: f64) -> String {
    let whole = value.abs().max(1.0).log10() as i32 + 1;
    rounded(value, (10 - whole).clamp(0, 6) as usize)
}

/// With spaces between thousands and without zeros at the end.
fn rounded(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let (sign, whole) = match whole.strip_prefix('-') {
        Some(whole) => ("-", whole),
        None => ("", whole),
    };
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push('\u{a0}');
        }
        grouped.push(digit);
    }
    let part = part.trim_end_matches('0');
    if part.is_empty() {
        let is_zero = grouped == "0";
        return format!("{}{grouped}", if is_zero { "" } else { sign });
    }
    let comma = if crate::lang::is_english() { '.' } else { ',' };
    format!("{sign}{grouped}{comma}{part}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> Rates {
        Rates::read("29.12.2026 #250\nzemě|měna|množství|kód|kurz\nEMU|euro|1|EUR|24,250\nMaďarsko|forint|100|HUF|6,250\n").unwrap()
    }

    fn check(text: &str, wanted: Option<&str>) {
        let wanted = wanted.map(|text| text.replace(' ', "\u{a0}"));
        let found = answer(text, &rates()).map(|text| text.replace(' ', "\u{a0}"));
        assert_eq!(found, wanted, "{text}");
    }

    #[test]
    fn counts() {
        check("2+3*4", Some("14"));
        check("(2 + 3) × 4", Some("20"));
        check("0,1+0,2", Some("0,3"));
        check("1 000 * 1 000", Some("1 000 000"));
        check("2^10", Some("1 024"));
        check("200 + 10 %", Some("220"));
        check("15 % z 200", Some("30"));
        check("-5+3", Some("-2"));
        check("10/3", Some("3,333333"));
        check("1/0", None);
    }

    #[test]
    fn leaves_other_texts_alone() {
        for text in ["7-zip", "firefox", "2048", "c++", "1+", "", "24/7 fitness"] {
            check(text, None);
        }
    }

    #[test]
    fn converts() {
        check("5 km na mi", Some("3,106856 mi"));
        check("10 mil", Some("16,09344 km"));
        check("20 °C", Some("68 °F"));
        check("100f v c", Some("37,777778 °C"));
        check("1 kg to g", Some("1 000 g"));
        check("5 km na kg", None);
        check("100 eur", Some("2 425 CZK"));
        check("€100", Some("2 425 CZK"));
        check("485 kč na eur", Some("20 EUR"));
        check("1000 huf", Some("62,5 CZK"));
        assert!(needs_rates("5 usd"));
        assert!(!needs_rates("5 km"));
    }
}
