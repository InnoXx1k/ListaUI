//! Exchange rates of the Czech National Bank. They are downloaded only when
//! the user writes an amount of money into the search.

use crate::http;
use crate::lang::t;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

const ADDRESS: &str = "https://www.cnb.cz/cs/financni-trhy/devizovy-trh/kurzy-devizoveho-trhu/kurzy-devizoveho-trhu/denni_kurz.txt";
/// The bank publishes them once a day.
const VALID: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Rates {
    /// Code and the price of one in crowns.
    list: Arc<Vec<(String, f64)>>,
    pub date: String,
    /// Why they could not be downloaded.
    pub error: Option<String>,
}

impl Rates {
    pub fn of(&self, code: &str) -> Option<f64> {
        if code == "CZK" {
            return (!self.list.is_empty()).then_some(1.0);
        }
        let mut list = self.list.iter();
        list.find(|(known, _)| known == code).map(|(_, rate)| *rate)
    }

    /// Two lines of header, then `země|měna|množství|kód|kurz`.
    pub fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let date = lines.next()?.split(' ').next()?.to_string();
        let mut list = Vec::new();
        for line in lines.skip(1).filter(|line| !line.is_empty()) {
            let parts: Vec<&str> = line.split('|').collect();
            let [_, _, amount, code, price] = parts[..] else {
                return None;
            };
            let amount: f64 = amount.parse().ok()?;
            let price: f64 = price.replace(',', ".").parse().ok()?;
            list.push((code.to_string(), price / amount));
        }
        Some(Self {
            list: Arc::new(list),
            date,
            error: None,
        })
    }
}

#[derive(Default)]
pub struct Exchange {
    rates: Arc<Mutex<Rates>>,
    asked: Option<Instant>,
}

impl Exchange {
    pub fn get(&self) -> Rates {
        self.rates.lock().unwrap().clone()
    }

    /// Downloads the rates in the background unless they are fresh.
    pub fn refresh(&mut self) {
        let failed = self.get().error.is_some();
        let valid = if failed {
            Duration::from_secs(30)
        } else {
            VALID
        };
        if self.asked.is_some_and(|asked| asked.elapsed() < valid) {
            return;
        }
        self.asked = Some(Instant::now());
        let rates = self.rates.clone();
        std::thread::spawn(move || {
            let result = download();
            let mut rates = rates.lock().unwrap();
            match result {
                Ok(new) => *rates = new,
                Err(error) => rates.error = Some(error.message()),
            }
        });
    }
}

fn download() -> Result<Rates> {
    let text = String::from_utf8_lossy(&http::get(ADDRESS)?).into_owned();
    Rates::read(&text).ok_or_else(|| Error::new(E_FAIL, t("ČNB změnila formát kurzů")))
}
