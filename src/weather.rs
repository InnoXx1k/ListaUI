//! Weather forecast from Open-Meteo.com, downloaded on its own thread.

use crate::calendar::Date;
use crate::http;
use crate::lang::{fill, t};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

const REFRESH: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    /// Region, to tell apart places of the same name.
    #[serde(default)]
    pub admin1: String,
}

/// What the sky looks like.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

impl Sky {
    /// From the WMO codes that the forecast uses.
    fn from_code(code: u8) -> Self {
        match code {
            0 => Sky::Clear,
            1 | 2 => Sky::Partly,
            3 => Sky::Cloudy,
            45 | 48 => Sky::Fog,
            71..=77 | 85 | 86 => Sky::Snow,
            95..=99 => Sky::Storm,
            _ => Sky::Rain,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Sky::Clear => t("Jasno"),
            Sky::Partly => t("Polojasno"),
            Sky::Cloudy => t("Zataženo"),
            Sky::Fog => t("Mlha"),
            Sky::Rain => t("Déšť"),
            Sky::Snow => t("Sníh"),
            Sky::Storm => t("Bouřka"),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Hour {
    pub time: String,
    pub sky: Sky,
    pub is_day: bool,
    pub temperature: i32,
    pub rain: u8,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Day {
    pub date: Date,
    pub sky: Sky,
    pub low: i32,
    pub high: i32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    pub temperature: i32,
    pub feels_like: i32,
    pub wind: i32,
    pub humidity: i32,
    pub sky: Sky,
    pub is_day: bool,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Weather {
    pub report: Option<Report>,
    /// Why the last download failed.
    pub error: Option<String>,
    /// Places found by the last search; None before any search.
    pub found: Option<Vec<City>>,
}

enum Request {
    Show(City),
    Search(String),
}

pub struct Forecast {
    weather: Arc<Mutex<Weather>>,
    requests: Sender<Request>,
}

impl Forecast {
    pub fn start(city: Option<City>) -> Self {
        let weather = Arc::new(Mutex::new(Weather::default()));
        let (requests, received) = channel();
        let shared = weather.clone();
        std::thread::spawn(move || run(&shared, &received, city));
        Self { weather, requests }
    }

    pub fn weather(&self) -> Weather {
        self.weather.lock().unwrap().clone()
    }

    pub fn show(&self, city: City) {
        *self.weather.lock().unwrap() = Weather::default();
        self.send(Request::Show(city));
    }

    pub fn search(&self, name: String) {
        self.send(Request::Search(name));
    }

    fn send(&self, request: Request) {
        self.requests.send(request).expect("weather thread is gone");
    }
}

fn run(weather: &Mutex<Weather>, requests: &Receiver<Request>, mut city: Option<City>) {
    loop {
        let mut wait = REFRESH;
        if let Some(city) = &city {
            let result = download(city);
            let mut weather = weather.lock().unwrap();
            weather.error = result.as_ref().err().map(|error| error.message());
            match result {
                Ok(report) => weather.report = Some(report),
                Err(_) => wait = RETRY,
            }
        }
        match requests.recv_timeout(wait) {
            Ok(Request::Show(new)) => city = Some(new),
            Ok(Request::Search(name)) => {
                let result = search(&name);
                let mut weather = weather.lock().unwrap();
                weather.error = result.as_ref().err().map(|error| error.message());
                weather.found = result.ok();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn download(city: &City) -> Result<Report> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,\
         wind_speed_10m&hourly=temperature_2m,precipitation_probability,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5",
        city.latitude, city.longitude
    );
    parse(&http::get(&url)?)
}

fn search(name: &str) -> Result<Vec<City>> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        results: Vec<City>,
    }
    let name = http::encode(name);
    let answer = http::get(&format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={name}&count=6&language=cs"
    ))?;
    Ok(read_json::<Answer>(&answer)?.results)
}

fn read_json<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Result<T> {
    serde_json::from_slice(json)
        .map_err(|error| Error::new(E_FAIL, fill(t("Nečekaná odpověď serveru: {}"), &[&error])))
}

fn parse(json: &[u8]) -> Result<Report> {
    #[derive(Deserialize)]
    struct Answer {
        current: Current,
        hourly: Hourly,
        daily: Daily,
    }
    #[derive(Deserialize)]
    struct Current {
        time: String,
        temperature_2m: f32,
        relative_humidity_2m: f32,
        apparent_temperature: f32,
        is_day: u8,
        weather_code: u8,
        wind_speed_10m: f32,
    }
    #[derive(Deserialize)]
    struct Hourly {
        time: Vec<String>,
        temperature_2m: Vec<f32>,
        precipitation_probability: Vec<Option<u8>>,
        weather_code: Vec<u8>,
        is_day: Vec<u8>,
    }
    #[derive(Deserialize)]
    struct Daily {
        time: Vec<String>,
        weather_code: Vec<u8>,
        temperature_2m_max: Vec<f32>,
        temperature_2m_min: Vec<f32>,
    }

    let Answer {
        current,
        hourly,
        daily,
    } = read_json(json)?;
    let round = |value: f32| value.round() as i32;
    // Times look like "2026-12-28T21:00", so they compare in order as text.
    let next = hourly.time.partition_point(|time| *time <= current.time);
    let hours = (next..hourly.time.len()).step_by(2).take(7);
    let hours = hours.map(|index| Hour {
        time: short_time(&hourly.time[index]),
        sky: Sky::from_code(hourly.weather_code[index]),
        is_day: hourly.is_day[index] == 1,
        temperature: round(hourly.temperature_2m[index]),
        rain: hourly.precipitation_probability[index].unwrap_or(0),
    });
    let days = daily.time.iter().enumerate().map(|(index, date)| Day {
        date: Date::parse(date),
        sky: Sky::from_code(daily.weather_code[index]),
        low: round(daily.temperature_2m_min[index]),
        high: round(daily.temperature_2m_max[index]),
    });
    Ok(Report {
        temperature: round(current.temperature_2m),
        feels_like: round(current.apparent_temperature),
        wind: round(current.wind_speed_10m),
        humidity: round(current.relative_humidity_2m),
        sky: Sky::from_code(current.weather_code),
        is_day: current.is_day == 1,
        hours: hours.collect(),
        days: days.collect(),
    })
}

/// "2026-12-28T08:00" as "8:00".
fn short_time(time: &str) -> String {
    let time = &time[11..];
    time.strip_prefix('0').unwrap_or(time).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_forecast() {
        let report = parse(include_bytes!("../tests/forecast.json")).unwrap();
        assert_eq!(report.temperature, 4);
        assert_eq!(report.sky, Sky::Partly);
        assert_eq!(report.hours[0].time, "22:00");
        assert_eq!(report.hours[1].time, "0:00");
        assert_eq!(report.days[0].date.text(), "pondělí 28. prosince");
    }
}
