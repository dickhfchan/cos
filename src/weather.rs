//! Weather: live forecasts from Open-Meteo (free, no API key). Cities are
//! chosen by searching Open-Meteo's geocoder; the app never uses your
//! location. Requests run on a background thread.

use std::time::{Duration, Instant};

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row, svg, text_input};
use cosmic::{Element, theme};
use serde_json::Value;

use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

#[derive(Debug, Clone, PartialEq)]
pub struct City {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone)]
pub struct Forecast {
    pub temp: f32,
    pub feels: f32,
    pub code: u8,
    pub day: bool,
    pub wind: f32,
    pub humidity: f32,
    /// The next 24 hours, from the current one.
    pub hours: Vec<Hour>,
    /// Up to 10 days, from today.
    pub days: Vec<Day>,
    /// US AQI now, if the air-quality service answered.
    pub aqi: Option<u16>,
    pub sunrise: String,
    pub sunset: String,
}

#[derive(Debug, Clone)]
pub struct Hour {
    /// "Now", or the hour ("14").
    pub label: String,
    /// Hour of the day, 0–23 (local to the city).
    pub hour: u32,
    pub temp: f32,
    pub code: u8,
    pub day: bool,
    /// Chance of rain, %.
    pub rain: Option<u8>,
    /// km/h.
    pub wind: f32,
}

#[derive(Debug, Clone)]
pub struct Day {
    /// "Today", "Sat", …
    pub label: String,
    /// "Saturday 6 December".
    pub date: String,
    pub lo: f32,
    pub hi: f32,
    pub code: u8,
    /// Highest chance of rain that day, %.
    pub rain: Option<u8>,
    /// The day's hours (today's from now on): hourly from Open-Meteo,
    /// 3-hourly from wttr.in.
    pub hours: Vec<Hour>,
    /// "06:41"; empty if unknown.
    pub sunrise: String,
    pub sunset: String,
}

#[derive(Debug, Clone)]
pub enum WeatherMsg {
    /// What the hourly row shows: temperature, chance of rain or wind.
    Metric(Metric),
    Loaded(String, Result<Forecast, String>),
    Select(usize),
    /// Open one day's hour-by-hour forecast, or close it (None).
    Day(Option<usize>),
    List(bool),
    Query(String),
    Search,
    Found(Result<Vec<City>, String>),
    Add(City),
    Remove(usize),
    Refresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    #[default]
    Temperature,
    Rain,
    Wind,
}

pub struct WeatherState {
    pub metric: Metric,
    pub cities: Vec<City>,
    /// Per city (keyed by name): the forecast or an error, and when.
    pub forecasts: Vec<(String, Result<Forecast, String>, Instant)>,
    pub selected: usize,
    /// The day whose hours are shown, from the 10-day list.
    pub day: Option<usize>,
    pub list: bool,
    pub query: String,
    pub results: Option<Result<Vec<City>, String>>,
    pub searching: bool,
    pub loading: Vec<String>,
}

impl WeatherState {
    pub fn new() -> Self {
        Self {
            metric: Metric::Temperature,
            cities: load_cities(),
            forecasts: Vec::new(),
            selected: 0,
            day: None,
            list: false,
            query: String::new(),
            results: None,
            searching: false,
            loading: Vec::new(),
        }
    }

    fn forecast(&self, city: &City) -> Option<&Result<Forecast, String>> {
        self.forecasts.iter().find(|(n, _, _)| *n == city.name).map(|(_, f, _)| f)
    }
}

// --- storage -----------------------------------------------------------------

fn path() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/weather.tsv"))
}

fn load_cities() -> Vec<City> {
    if let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) {
        return text
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                Some(City { name: f.first()?.to_string(), region: f.get(1)?.to_string(), lat: f.get(2)?.parse().ok()?, lon: f.get(3)?.parse().ok()? })
            })
            .collect();
    }
    vec![
        City { name: "Shanghai".into(), region: "China".into(), lat: 31.2222, lon: 121.4581 },
        City { name: "London".into(), region: "United Kingdom".into(), lat: 51.5085, lon: -0.1257 },
        City { name: "New York".into(), region: "United States".into(), lat: 40.7143, lon: -74.006 },
        City { name: "Tokyo".into(), region: "Japan".into(), lat: 35.6895, lon: 139.6917 },
    ]
}

fn save_cities(cities: &[City]) {
    let Some(p) = path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = cities
        .iter()
        .map(|c| format!("{}\t{}\t{}\t{}\n", c.name.replace('\t', " "), c.region.replace('\t', " "), c.lat, c.lon))
        .collect();
    let _ = std::fs::write(p, text);
}

// --- network -----------------------------------------------------------------

/// Runs a blocking job on its own thread and awaits its result.
fn background<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.ok() }
}

fn get_json(url: &str) -> Result<Value, String> {
    get_json_within(url, Duration::from_secs(15))
}

fn get_json_within(url: &str, timeout: Duration) -> Result<Value, String> {
    let resp = ureq::get(url).timeout(timeout).call().map_err(|e| format!("{e}"))?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Open-Meteo first; wttr.in if it doesn't answer. Some networks (e.g.
/// mobile data in mainland China) can't reach Open-Meteo's forecast server.
fn fetch(city: &City) -> Result<Forecast, String> {
    let mut f = match fetch_open_meteo(city) {
        Ok(f) => f,
        Err(e) => fetch_wttr(city).map_err(|e2| format!("{e} (and wttr.in: {e2})"))?,
    };
    f.aqi = fetch_aqi(city);
    Ok(f)
}

/// The US AQI now, from Open-Meteo's air-quality service.
fn fetch_aqi(city: &City) -> Option<u16> {
    let url = format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={}&longitude={}&current=us_aqi", city.lat, city.lon);
    let v = get_json_within(&url, Duration::from_secs(6)).ok()?;
    v["current"]["us_aqi"].as_f64().map(|a| a.round().max(0.0) as u16)
}

fn fetch_open_meteo(city: &City) -> Result<Forecast, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m\
         &hourly=temperature_2m,weather_code,is_day,precipitation_probability,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max\
         &timezone=auto&forecast_days=10",
        city.lat, city.lon
    );
    let v = get_json_within(&url, Duration::from_secs(8))?;
    let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let cur = &v["current"];
    let now = cur["time"].as_str().unwrap_or("");
    let hour_prefix = now.get(..13).unwrap_or(now); // "2026-11-30T22"
    let h = &v["hourly"];
    let times: Vec<&str> = h["time"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let start = times.iter().position(|t| t.starts_with(hour_prefix)).unwrap_or(0);
    let pct = |v: &Value| v.as_f64().map(|p| p.round().clamp(0.0, 100.0) as u8);
    let hours = (start..(start + 24).min(times.len()))
        .map(|i| {
            let hh = times[i].get(11..13).unwrap_or("");
            Hour {
                label: if i == start { "Now".to_string() } else { hh.to_string() },
                hour: hh.parse().unwrap_or(0),
                temp: num(&h["temperature_2m"][i]),
                code: h["weather_code"][i].as_u64().unwrap_or(0) as u8,
                day: h["is_day"][i].as_u64() == Some(1),
                rain: pct(&h["precipitation_probability"][i]),
                wind: num(&h["wind_speed_10m"][i]),
            }
        })
        .collect();
    let hour_at = |i: usize, label: String| {
        let hh = times[i].get(11..13).unwrap_or("");
        Hour {
            label,
            hour: hh.parse().unwrap_or(0),
            temp: num(&h["temperature_2m"][i]),
            code: h["weather_code"][i].as_u64().unwrap_or(0) as u8,
            day: h["is_day"][i].as_u64() == Some(1),
            rain: pct(&h["precipitation_probability"][i]),
            wind: num(&h["wind_speed_10m"][i]),
        }
    };
    let d = &v["daily"];
    let clock = |v: &Value| v.as_str().and_then(|s| s.get(11..16)).unwrap_or("").to_string();
    let days = d["time"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, day)| {
                    let ymd = day.as_str().unwrap_or("");
                    let date = chrono::NaiveDate::parse_from_str(ymd, "%Y-%m-%d").ok();
                    let label = if i == 0 { "Today".to_string() } else { date.map(|d| d.format("%a").to_string()).unwrap_or_default() };
                    // This day's hours; today's from the current one.
                    let hours = (0..times.len())
                        .filter(|&j| times[j].starts_with(ymd) && (i > 0 || j >= start))
                        .map(|j| hour_at(j, if j == start { "Now".to_string() } else { times[j].get(11..13).unwrap_or("").to_string() }))
                        .collect();
                    Day {
                        label,
                        date: date.map(|d| d.format("%A %-d %B").to_string()).unwrap_or_default(),
                        lo: num(&d["temperature_2m_min"][i]),
                        hi: num(&d["temperature_2m_max"][i]),
                        code: d["weather_code"][i].as_u64().unwrap_or(0) as u8,
                        rain: pct(&d["precipitation_probability_max"][i]),
                        hours,
                        sunrise: clock(&d["sunrise"][i]),
                        sunset: clock(&d["sunset"][i]),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Forecast {
        temp: num(&cur["temperature_2m"]),
        feels: num(&cur["apparent_temperature"]),
        code: cur["weather_code"].as_u64().unwrap_or(0) as u8,
        day: cur["is_day"].as_u64() == Some(1),
        wind: num(&cur["wind_speed_10m"]),
        humidity: num(&cur["relative_humidity_2m"]),
        hours,
        days,
        sunrise: clock(&d["sunrise"][0]),
        sunset: clock(&d["sunset"][0]),
        aqi: None,
    })
}

/// wttr.in's weather codes → WMO codes (what `describe` and `symbol` use).
fn wmo_from_wwo(code: u32) -> u8 {
    match code {
        113 => 0,
        116 => 2,
        119 | 122 => 3,
        143 | 248 | 260 => 45,
        176 | 263 | 266 | 293 | 296 => 61,
        299 | 302 => 63,
        305 | 308 => 65,
        353 | 356 | 359 => 81,
        179 | 182 | 185 | 281 | 284 | 311 | 314 | 317 | 350 | 362 | 365 | 374 | 377 => 66,
        227 | 230 => 75,
        320 | 323 | 326 => 71,
        329 | 332 => 73,
        335 | 338 => 75,
        368 | 371 => 85,
        200 | 386 | 389 | 392 | 395 => 95,
        _ => 3,
    }
}

/// "06:37 AM" → minutes since midnight.
fn ampm_minutes(s: &str) -> Option<u32> {
    let (time, half) = s.trim().split_once(' ')?;
    let (h, m) = time.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    let h = h % 12 + if half.eq_ignore_ascii_case("PM") { 12 } else { 0 };
    Some(h * 60 + m)
}

/// The fallback: wttr.in's JSON. It has 3 days in 3-hour steps, in the
/// city's local time. Its "now" is in UTC, so the city's offset is
/// estimated from its longitude.
fn fetch_wttr(city: &City) -> Result<Forecast, String> {
    let v = get_json(&format!("https://wttr.in/{:.3},{:.3}?format=j1", city.lat, city.lon))?;
    parse_wttr(&v, city.lon, chrono::Utc::now().naive_utc())
}

fn parse_wttr(v: &Value, lon: f64, utc_now: chrono::NaiveDateTime) -> Result<Forecast, String> {
    use chrono::Timelike;
    let num = |v: &Value| v.as_str().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0);
    let code = |v: &Value| wmo_from_wwo(v.as_str().and_then(|s| s.parse().ok()).unwrap_or(0));
    let cur = &v["current_condition"][0];
    let days_v = v["weather"].as_array().filter(|a| !a.is_empty()).ok_or("wttr.in sent no forecast")?;
    let local_now = utc_now + chrono::Duration::hours((lon / 15.0).round() as i64);
    let today = local_now.date();
    let sun = |d: &Value| (ampm_minutes(d["astronomy"][0]["sunrise"].as_str().unwrap_or("")), ampm_minutes(d["astronomy"][0]["sunset"].as_str().unwrap_or("")));
    let is_day = |d: &Value, minute: u32| match sun(d) {
        (Some(rise), Some(set)) => minute >= rise && minute < set,
        _ => (6 * 60..18 * 60).contains(&minute),
    };
    // Every 3-hour slot from the one containing now, for 24 hours.
    let mut hours = Vec::new();
    for d in days_v {
        let Ok(date) = chrono::NaiveDate::parse_from_str(d["date"].as_str().unwrap_or(""), "%Y-%m-%d") else { continue };
        for h in d["hourly"].as_array().into_iter().flatten() {
            let hhmm: u32 = h["time"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
            let at = date.and_hms_opt(hhmm / 100, 0, 0).unwrap_or_default();
            if at + chrono::Duration::hours(3) <= local_now || hours.len() >= 9 {
                continue;
            }
            let label = if hours.is_empty() { "Now".to_string() } else { format!("{:02}", hhmm / 100) };
            hours.push(Hour {
                label,
                hour: hhmm / 100,
                temp: num(&h["tempC"]),
                code: code(&h["weatherCode"]),
                day: is_day(d, hhmm / 100 * 60),
                rain: Some(num(&h["chanceofrain"]).clamp(0.0, 100.0) as u8),
                wind: num(&h["windspeedKmph"]),
            });
        }
    }
    let days = days_v
        .iter()
        .filter_map(|d| {
            let date = chrono::NaiveDate::parse_from_str(d["date"].as_str()?, "%Y-%m-%d").ok()?;
            if date < today {
                return None;
            }
            let label = if date == today { "Today".to_string() } else { date.format("%a").to_string() };
            // The day's weather: the midday slot's code.
            let noon = d["hourly"].as_array().and_then(|a| a.get(4)).map(|h| code(&h["weatherCode"])).unwrap_or(3);
            let rain = d["hourly"].as_array().map(|a| a.iter().map(|h| num(&h["chanceofrain"]) as u8).max().unwrap_or(0));
            // Its 3-hour slots; today's from the one containing now.
            let mut hours: Vec<Hour> = Vec::new();
            for h in d["hourly"].as_array().into_iter().flatten() {
                let hhmm: u32 = h["time"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
                let at = date.and_hms_opt(hhmm / 100, 0, 0).unwrap_or_default();
                if at + chrono::Duration::hours(3) <= local_now {
                    continue;
                }
                let now = date == today && hours.is_empty();
                hours.push(Hour {
                    label: if now { "Now".to_string() } else { format!("{:02}", hhmm / 100) },
                    hour: hhmm / 100,
                    temp: num(&h["tempC"]),
                    code: code(&h["weatherCode"]),
                    day: is_day(d, hhmm / 100 * 60),
                    rain: Some(num(&h["chanceofrain"]).clamp(0.0, 100.0) as u8),
                    wind: num(&h["windspeedKmph"]),
                });
            }
            let hm = |m: Option<u32>| m.map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_default();
            let (rise, set) = sun(d);
            Some(Day {
                label,
                date: date.format("%A %-d %B").to_string(),
                lo: num(&d["mintempC"]),
                hi: num(&d["maxtempC"]),
                code: noon,
                rain,
                hours,
                sunrise: hm(rise),
                sunset: hm(set),
            })
        })
        .collect();
    let first = &days_v[0];
    let hm = |m: Option<u32>| m.map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_default();
    let (rise, set) = sun(first);
    Ok(Forecast {
        temp: num(&cur["temp_C"]),
        feels: num(&cur["FeelsLikeC"]),
        code: code(&cur["weatherCode"]),
        day: is_day(first, local_now.hour() * 60 + local_now.minute()),
        wind: num(&cur["windspeedKmph"]),
        humidity: num(&cur["humidity"]),
        hours,
        days,
        sunrise: hm(rise),
        sunset: hm(set),
        aqi: None,
    })
}

fn geocode(q: &str) -> Result<Vec<City>, String> {
    let mut url = String::from("https://geocoding-api.open-meteo.com/v1/search");
    url.push_str("?count=8&language=en&format=json&name=");
    url.push_str(&encode(q));
    let v = get_json(&url)?;
    Ok(v["results"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| {
                    let region = [r["admin1"].as_str(), r["country"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(", ");
                    City {
                        name: r["name"].as_str().unwrap_or("").to_string(),
                        region,
                        lat: r["latitude"].as_f64().unwrap_or(0.0),
                        lon: r["longitude"].as_f64().unwrap_or(0.0),
                    }
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Percent-encodes a query parameter.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// WMO weather code → description.
pub fn describe(code: u8) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mainly Clear",
        2 => "Partly Cloudy",
        3 => "Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow Showers",
        95..=99 => "Thunderstorms",
        _ => "—",
    }
}

/// A small coloured weather symbol for a WMO code (built once per code).
pub fn symbol(code: u8, day: bool) -> svg::Handle {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<(u8, bool), svg::Handle>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    CACHE.with(|c| c.borrow_mut().entry((code, day)).or_insert_with(|| symbol_uncached(code, day)).clone())
}

fn symbol_uncached(code: u8, day: bool) -> svg::Handle {
    let sun = r##"<circle cx="12" cy="12" r="4.6" fill="#ffd60a"/><path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M5.5 18.5l1.7-1.7M16.8 7.2l1.7-1.7" stroke="#ffd60a" stroke-width="1.8" stroke-linecap="round"/>"##;
    let moon = r##"<path d="M17.5 14.5A7 7 0 0 1 9.5 6.5a7 7 0 1 0 8 8z" fill="#f2f2f7"/>"##;
    let cloud = |fill: &str, y: f32| format!(r##"<path transform="translate(0 {y})" d="M7 18a4 4 0 0 1-.4-8 5.5 5.5 0 0 1 10.6 1.3A3.4 3.4 0 0 1 17 18z" fill="{fill}"/>"##);
    let drops = r##"<path d="M8.5 19.5l-1 2.2M12.5 19.5l-1 2.2M16.5 19.5l-1 2.2" stroke="#64d2ff" stroke-width="1.8" stroke-linecap="round"/>"##;
    let flakes = r##"<g fill="#fff"><circle cx="8" cy="20.5" r="1.1"/><circle cx="12" cy="21.5" r="1.1"/><circle cx="16" cy="20.5" r="1.1"/></g>"##;
    let bolt = r##"<path d="M12.5 15l-2.5 4h2.5l-1 3.5 3.5-5h-2.5l1-2.5z" fill="#ffd60a"/>"##;
    let body = match code {
        0 | 1 => (if day { sun } else { moon }).to_string(),
        2 => format!(r##"<g transform="translate(3 -3) scale(.75)">{}</g>{}"##, if day { sun } else { moon }, cloud("#fff", 1.0)),
        3 => cloud("#e5e5ea", 0.0),
        45 | 48 => format!(r##"{}<path d="M5 20h14M7 22.5h10" stroke="#d1d1d6" stroke-width="1.6" stroke-linecap="round"/>"##, cloud("#d1d1d6", -2.0)),
        51..=67 | 80..=82 => format!("{}{}", cloud("#f2f2f7", -2.5), drops),
        71..=77 | 85 | 86 => format!("{}{}", cloud("#f2f2f7", -2.5), flakes),
        95..=99 => format!("{}{}", cloud("#d1d1d6", -3.5), bolt),
        _ => cloud("#e5e5ea", 0.0),
    };
    svg::Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#).into_bytes())
}

/// Sky gradient (top, bottom) for the conditions.
fn sky(code: u8, day: bool) -> (Color, Color) {
    let (a, b) = match (code, day) {
        (_, false) => (0x0b1a3a, 0x2c3e70),
        (0 | 1, true) => (0x2f7fe0, 0x7cc0f5),
        (2, true) => (0x4a86c8, 0x9cc3e6),
        (95..=99, _) => (0x2d2d44, 0x55557a),
        (51..=67 | 80..=82, _) => (0x4b5563, 0x7b8794),
        (71..=77 | 85 | 86, _) => (0x7f93a8, 0xc5d2df),
        _ => (0x5f7186, 0x9aa8b5),
    };
    (ios::hex(a), ios::hex(b))
}

fn gradient(top: Color, bottom: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(cosmic::iced::Background::Gradient(
            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI)).add_stop(0.0, top).add_stop(1.0, bottom).into(),
        )),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    })
}

// --- update ------------------------------------------------------------------

impl App {
    /// Fetches forecasts older than 30 minutes (once the app has settled on
    /// screen), or all of them when `force` (the Refresh button).
    pub fn weather_refresh(&mut self, force: bool) -> Task<Message> {
        let stale = |w: &WeatherState, c: &City| {
            force || w.forecasts.iter().find(|(n, _, _)| *n == c.name).is_none_or(|(_, _, at)| at.elapsed() > Duration::from_secs(30 * 60))
        };
        let mut tasks = Vec::new();
        for c in self.weather.cities.clone() {
            if !stale(&self.weather, &c) || self.weather.loading.contains(&c.name) {
                continue;
            }
            self.weather.loading.push(c.name.clone());
            let name = c.name.clone();
            tasks.push(cosmic::task::future(async move {
                let r = background(move || fetch(&c)).await.unwrap_or_else(|| Err("cancelled".into()));
                Message::Weather(WeatherMsg::Loaded(name, r))
            }));
        }
        Task::batch(tasks)
    }

    pub fn weather_update(&mut self, msg: WeatherMsg) -> Task<Message> {
        let w = &mut self.weather;
        match msg {
            WeatherMsg::Metric(m) => w.metric = m,
            WeatherMsg::Loaded(name, r) => {
                w.loading.retain(|n| *n != name);
                w.forecasts.retain(|(n, _, _)| *n != name);
                w.forecasts.push((name, r, Instant::now()));
            }
            WeatherMsg::Select(i) => {
                w.selected = i.min(w.cities.len().saturating_sub(1));
                w.list = false;
                w.day = None;
            }
            WeatherMsg::Day(d) => w.day = d,
            WeatherMsg::List(on) => {
                w.list = on;
                w.results = None;
                w.query.clear();
            }
            WeatherMsg::Query(q) => w.query = q,
            WeatherMsg::Search => {
                let q = w.query.trim().to_string();
                if q.is_empty() {
                    return Task::none();
                }
                w.searching = true;
                return cosmic::task::future(async move {
                    let r = background(move || geocode(&q)).await.unwrap_or_else(|| Err("cancelled".into()));
                    Message::Weather(WeatherMsg::Found(r))
                });
            }
            WeatherMsg::Found(r) => {
                w.searching = false;
                w.results = Some(r);
            }
            WeatherMsg::Add(city) => {
                if !w.cities.iter().any(|c| c.name == city.name && c.region == city.region) {
                    w.cities.push(city);
                    save_cities(&w.cities);
                }
                w.selected = w.cities.len() - 1;
                w.list = false;
                w.results = None;
                w.query.clear();
                return self.weather_refresh(false);
            }
            WeatherMsg::Remove(i) => {
                if i < w.cities.len() && w.cities.len() > 1 {
                    w.cities.remove(i);
                    save_cities(&w.cities);
                    w.selected = w.selected.min(w.cities.len() - 1);
                }
            }
            WeatherMsg::Refresh => return self.weather_refresh(true),
        }
        Task::none()
    }
}

// --- view ----------------------------------------------------------------------

fn deg(v: f32) -> String {
    format!("{}°", v.round() as i32)
}

/// Soft art over the sky gradient: drifting clouds, a sun glow or stars.
/// Clouds are radial gradients that fade at the edges (no blur filter:
/// blurring a screen-sized image is slow on a phone's CPU), and each sky
/// is built once and reused.
fn sky_art(code: u8, day: bool) -> svg::Handle {
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<((bool, bool, bool), svg::Handle)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let cloudy = !matches!(code, 0 | 1);
    let light = code == 2;
    let key = (cloudy, light, day);
    if let Some(h) = CACHE.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, h)| h.clone())) {
        return h;
    }
    let (c1, c2) = if day { ("#ffffff", "#e9edf4") } else { ("#8d97ad", "#6f7a91") };
    let mut art = String::new();
    if !day {
        for (x, y, r) in [(40, 60, 1.4), (120, 110, 1.0), (210, 40, 1.6), (300, 90, 1.1), (360, 30, 1.3), (80, 200, 0.9), (330, 210, 1.2), (250, 160, 0.8)] {
            art.push_str(&format!(r##"<circle cx="{x}" cy="{y}" r="{r}" fill="#fff" opacity="0.8"/>"##));
        }
    } else if !cloudy || light {
        art.push_str(r##"<circle cx="290" cy="40" r="150" fill="url(#sun)"/>"##);
    }
    if cloudy {
        // Puffs: soft discs, strongest behind the header.
        let o = if light { 0.45 } else { 0.62 };
        let puffs: [(f32, f32, f32, f32); 12] = [
            (20.0, 110.0, 120.0, 1.0),
            (120.0, 80.0, 110.0, 1.0),
            (-40.0, 170.0, 110.0, 0.9),
            (300.0, 40.0, 130.0, 1.0),
            (390.0, 90.0, 110.0, 0.9),
            (220.0, 120.0, 90.0, 0.8),
            (140.0, 230.0, 150.0, 0.7),
            (280.0, 250.0, 120.0, 0.6),
            (30.0, 300.0, 110.0, 0.45),
            (380.0, 320.0, 120.0, 0.4),
            (200.0, 380.0, 140.0, 0.3),
            (60.0, 440.0, 120.0, 0.22),
        ];
        for (x, y, r, k) in puffs {
            art.push_str(&format!(r##"<circle cx="{x}" cy="{y}" r="{r}" fill="url(#p)" opacity="{:.2}"/>"##, o * k));
        }
    }
    let svg_text = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 560"><defs><radialGradient id="sun"><stop offset="0" stop-color="#fffbe6" stop-opacity="0.9"/><stop offset="1" stop-color="#fffbe6" stop-opacity="0"/></radialGradient><radialGradient id="p"><stop offset="0" stop-color="{c1}"/><stop offset="0.55" stop-color="{c2}" stop-opacity="0.8"/><stop offset="1" stop-color="{c2}" stop-opacity="0"/></radialGradient></defs>{art}</svg>"##
    );
    let h = svg::Handle::from_memory(svg_text.into_bytes());
    CACHE.with(|c| c.borrow_mut().push((key, h.clone())));
    h
}

/// US AQI category.
fn aqi_label(a: u16) -> &'static str {
    match a {
        0..=50 => "Good",
        51..=100 => "Moderate",
        101..=150 => "Unhealthy for Sensitive Groups",
        151..=200 => "Unhealthy",
        201..=300 => "Very Unhealthy",
        _ => "Hazardous",
    }
}

/// Colour for a temperature on the range bars.
fn temp_color(c: f32) -> Color {
    let stops = [(-5.0, 0x5ac8fa), (8.0, 0x7fd6c9), (14.0, 0xc4d65a), (20.0, 0xf5c242), (26.0, 0xf5a03a), (32.0, 0xf2633d)];
    let (mut lo, mut hi) = (stops[0], stops[stops.len() - 1]);
    for w in stops.windows(2) {
        if c >= w[0].0 && c <= w[1].0 {
            (lo, hi) = (w[0], w[1]);
        }
    }
    if c <= stops[0].0 {
        return ios::hex(stops[0].1);
    }
    if c >= hi.0 && hi == stops[stops.len() - 1] {
        return ios::hex(hi.1);
    }
    let f = ((c - lo.0) / (hi.0 - lo.0)).clamp(0.0, 1.0);
    let (a, b) = (ios::hex(lo.1), ios::hex(hi.1));
    Color::from_rgb(a.r + (b.r - a.r) * f, a.g + (b.g - a.g) * f, a.b + (b.b - a.b) * f)
}

const CLOUD: &str = r#"<path d="M7 18.5a4.2 4.2 0 0 1-.5-8.4 5.6 5.6 0 0 1 10.8 1.4 3.5 3.5 0 0 1-.3 7z" fill="COLOR" stroke="none"/>"#;
const DROP: &str = r#"<path d="M12 3.5c3 4 5.5 7.3 5.5 10.5a5.5 5.5 0 0 1-11 0C6.5 10.8 9 7.5 12 3.5z" fill="COLOR" stroke="none"/>"#;
const WIND: &str = r#"<path d="M3.5 9h10a2.5 2.5 0 1 0-2.4-3.2M3.5 13h14a2.7 2.7 0 1 1-2.6 3.4M3.5 17h7"/>"#;

fn sun_event(rise: bool) -> svg::Handle {
    thread_local! {
        static CACHE: [std::cell::OnceCell<svg::Handle>; 2] = const { [std::cell::OnceCell::new(), std::cell::OnceCell::new()] };
    }
    CACHE.with(|c| c[rise as usize].get_or_init(|| sun_event_uncached(rise)).clone())
}

fn sun_event_uncached(rise: bool) -> svg::Handle {
    let arrow = if rise { "M12 3v6M9.3 5.6L12 3l2.7 2.6" } else { "M12 3v6M9.3 6.4L12 9l2.7-2.6" };
    svg::Handle::from_memory(
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6.5 17a5.5 5.5 0 0 1 11 0z" fill="#ffd60a"/><path d="M3 20h18M4 15.5h1.8M18.2 15.5H20M6.6 11.8l1.2 1.2M17.4 11.8l-1.2 1.2" stroke="#ffd60a" stroke-width="1.6" stroke-linecap="round"/><path d="{arrow}" stroke="#fff" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
        )
        .into_bytes(),
    )
}

/// "16:51" → (16, "16:51").
fn clock_hour(hhmm: &str) -> Option<u32> {
    hhmm.split(':').next()?.parse().ok()
}

pub fn view(app: &App) -> Element<'_, Message> {
    use cosmic::iced::widget::stack;
    if app.weather.list {
        return list(app);
    }
    let w = &app.weather;
    let Some(city) = w.cities.get(w.selected) else { return list(app) };
    if let (Some(i), Some(Ok(f))) = (w.day, w.forecast(city)) {
        if let Some(d) = f.days.get(i) {
            return day_view(d);
        }
    }
    let white = Color::WHITE;
    let dim = Color::from_rgba(1.0, 1.0, 1.0, 0.72);
    let cyan = ios::hex(0x8fe3ff);
    let (code, day) = match w.forecast(city) {
        Some(Ok(f)) => (f.code, f.day),
        _ => (3, true),
    };
    let (top, bottom) = sky(code, day);
    fn card(content: Element<'_, Message>) -> Element<'_, Message> {
        container(content).padding([16, 18]).width(Length::Fill).class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.14), 24.0)).into()
    }
    let line = || -> Element<'_, Message> {
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.6)).class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.25), 0.0)).into()
    };

    let header = |temp: String, desc: String, hilo: String| -> Element<'_, Message> {
        column![
            t(city.region.to_uppercase(), 15.0, Weight::Semibold, Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
            t(city.name.clone(), 38.0, Weight::Normal, white),
            t(temp, 104.0, Weight::Thin, white),
            t(desc, 24.0, Weight::Medium, dim),
            t(hilo, 18.0, Weight::Medium, white),
        ]
        .spacing(2)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    };

    let body: Element<'_, Message> = match w.forecast(city) {
        None => column![header("—".into(), "Loading…".into(), String::new())].into(),
        Some(Err(e)) => column![
            header("—".into(), String::new(), String::new()),
            card(
                column![
                    t("Couldn't load the forecast", 18.0, Weight::Semibold, white),
                    t(e.clone(), 13.0, Weight::Normal, dim),
                    ios::flat(t("Try Again", 16.0, Weight::Semibold, white), Color::from_rgba(1.0, 1.0, 1.0, 0.2), Color::from_rgba(1.0, 1.0, 1.0, 0.3), 12.0, Message::Weather(WeatherMsg::Refresh)).padding([8, 16]),
                ]
                .spacing(8)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .into()
            ),
        ]
        .spacing(24)
        .into(),
        Some(Ok(f)) => {
            let hi = f.days.first().map(|d| d.hi).unwrap_or(f.temp);
            let lo = f.days.first().map(|d| d.lo).unwrap_or(f.temp);
            let mut col = column![header(deg(f.temp), describe(f.code).to_string(), format!("H:{}  L:{}", deg(hi), deg(lo)))].spacing(14);

            // Air quality.
            if let Some(a) = f.aqi {
                let pos = (a.min(300) as f32 / 300.0 * 1000.0) as u16;
                let scale = cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, ios::hex(0x63d46b))
                    .add_stop(0.2, ios::hex(0xf5d33b))
                    .add_stop(0.4, ios::hex(0xf28c38))
                    .add_stop(0.6, ios::hex(0xe8434a))
                    .add_stop(0.8, ios::hex(0x9b4dd6))
                    .add_stop(1.0, ios::hex(0x7d1f35));
                let bar = container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(6.0)).class(theme::Container::custom(move |_| container::Style {
                    background: Some(cosmic::iced::Background::Gradient(scale.into())),
                    border: Border { radius: 3.0.into(), ..Default::default() },
                    ..Default::default()
                }));
                let dot = row![
                    widget::space::horizontal().width(Length::FillPortion(pos.max(1))),
                    container(widget::space::horizontal()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).class(ios::solid(white, 5.0)),
                    widget::space::horizontal().width(Length::FillPortion((1000 - pos).max(1))),
                ];
                col = col.push(card(
                    column![
                        t(format!("{a} - {}", aqi_label(a)), 26.0, Weight::Bold, white),
                        stack![container(bar).center_y(Length::Fixed(10.0)), dot],
                        t(format!("Current AQI (US) is {a}."), 17.0, Weight::Normal, white),
                    ]
                    .spacing(12)
                    .into(),
                ));
            }

            // Conditions: the next hours, as temperature, rain or wind.
            let seg = |glyph: &'static str, m: Metric| -> Element<'_, Message> {
                let on = w.metric == m;
                ios::flat(
                    icons::icon(glyph, white, 22.0),
                    if on { Color::from_rgba(1.0, 1.0, 1.0, 0.25) } else { Color::TRANSPARENT },
                    Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                    18.0,
                    Message::Weather(WeatherMsg::Metric(m)),
                )
                .padding([7, 14])
                .into()
            };
            let subtitle = match w.metric {
                Metric::Temperature => "Temperature (°C)",
                Metric::Rain => "Chance of Rain (%)",
                Metric::Wind => "Wind (km/h)",
            };
            let mut hours = row![].spacing(4);
            let rise = clock_hour(&f.sunrise);
            let set = clock_hour(&f.sunset);
            let slot = |label: String, icon: svg::Handle, value: String, value_color: Color| -> Element<'_, Message> {
                column![t(label, 18.0, Weight::Semibold, white), svg(icon).width(34.0).height(34.0), t(value, 20.0, Weight::Semibold, value_color)]
                    .spacing(12)
                    .align_x(Alignment::Center)
                    .width(Length::Fixed(66.0))
                    .into()
            };
            for (i, h) in f.hours.iter().enumerate() {
                let value = match w.metric {
                    Metric::Temperature => deg(h.temp),
                    Metric::Rain => h.rain.map(|r| format!("{r}%")).unwrap_or_else(|| "—".into()),
                    Metric::Wind => format!("{}", h.wind.round() as i32),
                };
                let color = if w.metric == Metric::Rain { cyan } else { white };
                hours = hours.push(slot(h.label.clone(), symbol(h.code, h.day), value, color));
                // Sunrise / sunset after the hour they fall in (3-hour steps from wttr.in count too).
                let next = f.hours.get(i + 1).map(|n| n.hour).unwrap_or((h.hour + 1) % 24);
                let within = |e: u32| if next > h.hour { e >= h.hour && e < next } else { e >= h.hour || e < next };
                if let Some(e) = rise.filter(|e| within(*e)) {
                    let _ = e;
                    hours = hours.push(slot(f.sunrise.clone(), sun_event(true), "Sunrise".into(), white));
                }
                if let Some(e) = set.filter(|e| within(*e)) {
                    let _ = e;
                    hours = hours.push(slot(f.sunset.clone(), sun_event(false), "Sunset".into(), white));
                }
            }
            col = col.push(card(
                column![
                    row![
                        column![t("Conditions", 24.0, Weight::Bold, white), t(subtitle, 17.0, Weight::Normal, cyan)].spacing(2).width(Length::Fill),
                        container(row![seg(CLOUD, Metric::Temperature), seg(DROP, Metric::Rain), seg(WIND, Metric::Wind)].spacing(2))
                            .padding(4)
                            .class(ios::solid(Color::from_rgba(0.0, 0.0, 0.0, 0.15), 24.0)),
                    ]
                    .align_y(Alignment::Center),
                    widget::scrollable(hours).direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
                        cosmic::iced::widget::scrollable::Scrollbar::new().width(0).scroller_width(0),
                    )),
                ]
                .spacing(18)
                .into(),
            ));

            // The days, with temperature-range bars; today's has a dot at the current temperature.
            let (min_all, max_all) = f.days.iter().fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d.lo), b.max(d.hi)));
            let span = (max_all - min_all).max(1.0);
            let n = f.days.len();
            let mut days = column![t(format!("{}-DAY FORECAST", n), 13.0, Weight::Semibold, dim)].spacing(10);
            for (i, d) in f.days.iter().enumerate() {
                let left = (((d.lo - min_all) / span) * 1000.0) as u16;
                let mid = ((((d.hi - d.lo) / span) * 1000.0) as u16).max(40);
                let right = 1000u16.saturating_sub(left + mid);
                let range = row![
                    widget::space::horizontal().width(Length::FillPortion(left.max(1))),
                    container(widget::space::horizontal()).width(Length::FillPortion(mid)).height(Length::Fixed(6.0)).class(gradient_h(temp_color(d.lo), temp_color(d.hi))),
                    widget::space::horizontal().width(Length::FillPortion(right.max(1))),
                ]
                .align_y(Alignment::Center);
                let track = container(range).class(ios::solid(Color::from_rgba(0.0, 0.0, 0.0, 0.18), 3.0));
                let bar: Element<'_, Message> = if i == 0 {
                    let p = ((((f.temp - min_all) / span).clamp(0.0, 1.0)) * 1000.0) as u16;
                    stack![
                        container(track).center_y(Length::Fixed(12.0)),
                        row![
                            widget::space::horizontal().width(Length::FillPortion(p.max(1))),
                            container(widget::space::horizontal())
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0))
                                .class(theme::Container::custom(move |_| container::Style {
                                    background: Some(white.into()),
                                    border: Border { radius: 6.0.into(), width: 2.0, color: Color::from_rgba(0.0, 0.0, 0.0, 0.25) },
                                    ..Default::default()
                                })),
                            widget::space::horizontal().width(Length::FillPortion((1000 - p).max(1))),
                        ]
                    ]
                    .into()
                } else {
                    container(track).center_y(Length::Fixed(12.0)).into()
                };
                let mut icon = column![svg(symbol(d.code, true)).width(30.0).height(30.0)].align_x(Alignment::Center);
                if let Some(r) = d.rain.filter(|r| *r >= 20) {
                    icon = icon.push(t(format!("{r}%"), 15.0, Weight::Semibold, cyan));
                }
                days = days.push(line());
                // Tapping a day shows its hours.
                days = days.push(
                    ios::flat(
                        row![
                            container(t(d.label.clone(), 22.0, Weight::Medium, white)).width(Length::Fixed(82.0)),
                            container(icon).width(Length::Fixed(58.0)).center_x(Length::Fixed(58.0)),
                            container(t(deg(d.lo), 22.0, Weight::Medium, dim)).width(Length::Fixed(54.0)),
                            container(bar).width(Length::Fill),
                            container(t(deg(d.hi), 22.0, Weight::Medium, white)).align_right(Length::Fixed(58.0)),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .padding([4, 0]),
                        Color::TRANSPARENT,
                        Color::from_rgba(1.0, 1.0, 1.0, 0.1),
                        10.0,
                        Message::Weather(WeatherMsg::Day(Some(i))),
                    )
                    .width(Length::Fill),
                );
            }
            col = col.push(card(days.into()));

            let stat = |label: &'static str, value: String| -> Element<'_, Message> {
                container(column![t(label, 13.0, Weight::Semibold, dim), t(value, 26.0, Weight::Normal, white)].spacing(6))
                    .padding([14, 16])
                    .width(Length::Fill)
                    .class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.14), 24.0))
                    .into()
            };
            col = col.push(row![stat("FEELS LIKE", deg(f.feels)), stat("HUMIDITY", format!("{}%", f.humidity.round()))].spacing(12));
            col = col.push(row![stat("WIND", format!("{} km/h", f.wind.round())), stat("SUNSET", f.sunset.clone())].spacing(12));
            col = col.push(container(t("Weather: Open-Meteo.com, wttr.in", 12.0, Weight::Normal, dim)).center_x(Length::Fill));
            col.into()
        }
    };

    // Floating controls: the city dots in a glass pill, and the city list.
    let glass = |r: f32| ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.24), r);
    let dots = w.cities.iter().enumerate().fold(row![icons::icon(LOCATION, white, 18.0)].spacing(9).align_y(Alignment::Center), |r, (i, _)| {
        r.push(
            ios::flat(
                container(widget::space::horizontal())
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .class(ios::solid(if i == w.selected { white } else { Color::from_rgba(1.0, 1.0, 1.0, 0.45) }, 4.0)),
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                4.0,
                Message::Weather(WeatherMsg::Select(i)),
            )
            .padding(3),
        )
    });
    // The button stretches its content to fill it, so the icon sits in a
    // centring container to keep its own size.
    let controls = row![
        widget::space::horizontal().width(Length::Fixed(58.0)),
        container(container(dots).padding([14, 20]).class(glass(28.0))).center_x(Length::Fill),
        ios::flat(container(icons::icon(LIST, white, 46.0)).center(Length::Fill), Color::from_rgba(1.0, 1.0, 1.0, 0.24), Color::from_rgba(1.0, 1.0, 1.0, 0.34), 29.0, Message::Weather(WeatherMsg::List(true)))
            .width(Length::Fixed(58.0))
            .height(Length::Fixed(58.0)),
    ]
    .align_y(Alignment::Center)
    .padding([0, 20, 26, 20]);

    stack![
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fill).class(gradient(top, bottom, 0.0)),
        svg(sky_art(code, day)).width(Length::Fill).height(Length::Fixed(560.0)).content_fit(cosmic::iced::ContentFit::Cover),
        widget::scrollable(container(body).padding([64, 16, 120, 16])).height(Length::Fill),
        container(controls).height(Length::Fill).align_bottom(Length::Fill).width(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// One day, hour by hour: opened by tapping it in the 10-day forecast.
fn day_view(d: &Day) -> Element<'_, Message> {
    let white = Color::WHITE;
    let dim = Color::from_rgba(1.0, 1.0, 1.0, 0.72);
    let cyan = ios::hex(0x8fe3ff);
    let (top, bottom) = sky(d.code, true);
    let card = |content: Element<'static, Message>| -> Element<'static, Message> {
        container(content).padding([16, 18]).width(Length::Fill).class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.14), 24.0)).into()
    };
    let line = || -> Element<'static, Message> {
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.6)).class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.25), 0.0)).into()
    };

    // "Monday" over "7 December"; "Today" over "Sunday 6 December".
    let (title, subtitle) = match d.date.split_once(' ') {
        Some((weekday, rest)) if d.label != "Today" => (weekday.to_string(), rest.to_string()),
        _ => (d.label.clone(), d.date.clone()),
    };
    let mut summary = column![
        t(describe(d.code), 24.0, Weight::Semibold, white),
        t(format!("H:{}  L:{}", deg(d.hi), deg(d.lo)), 18.0, Weight::Medium, white),
    ]
    .spacing(4);
    if let Some(r) = d.rain {
        summary = summary.push(t(format!("Chance of rain: {r}%"), 16.0, Weight::Medium, cyan));
    }
    let mut col = column![
        row![ios::link("‹ Back", white, Message::Weather(WeatherMsg::Day(None)))].padding([0, 0, 4, 0]),
        t(title, 38.0, Weight::Bold, white),
        t(subtitle, 17.0, Weight::Medium, dim),
        card(row![svg(symbol(d.code, true)).width(64.0).height(64.0), summary].spacing(16).align_y(Alignment::Center).into()),
    ]
    .spacing(10);

    if !d.sunrise.is_empty() || !d.sunset.is_empty() {
        let sun = |rise: bool, at: &str| -> Element<'static, Message> {
            row![
                svg(sun_event(rise)).width(30.0).height(30.0),
                column![t(if rise { "SUNRISE" } else { "SUNSET" }, 13.0, Weight::Semibold, dim), t(at.to_string(), 22.0, Weight::Normal, white)].spacing(2),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()
        };
        col = col.push(card(row![sun(true, &d.sunrise), sun(false, &d.sunset)].spacing(12).into()));
    }

    // Hour by hour: time, sky, temperature, chance of rain, wind.
    let step = if d.hours.windows(2).any(|w| (w[1].hour + 24 - w[0].hour) % 24 == 3) { "3-HOURLY FORECAST" } else { "HOURLY FORECAST" };
    let mut hours = column![t(step, 13.0, Weight::Semibold, dim)].spacing(8);
    if d.hours.is_empty() {
        hours = hours.push(t("No hourly forecast for this day yet.", 16.0, Weight::Normal, dim));
    }
    for h in &d.hours {
        let label = if h.label == "Now" { "Now".to_string() } else { format!("{:02}:00", h.hour) };
        let rain = h.rain.filter(|r| *r > 0).map(|r| format!("{r}%")).unwrap_or_default();
        hours = hours.push(line());
        hours = hours.push(
            row![
                container(t(label, 19.0, Weight::Medium, white)).width(Length::Fixed(68.0)),
                svg(symbol(h.code, h.day)).width(30.0).height(30.0),
                container(t(deg(h.temp), 21.0, Weight::Semibold, white)).width(Length::Fixed(64.0)).padding([0, 0, 0, 12]),
                container(t(rain, 17.0, Weight::Semibold, cyan)).width(Length::Fill),
                container(t(format!("{} km/h", h.wind.round() as i32), 17.0, Weight::Normal, dim)).align_right(Length::Fixed(84.0)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }
    col = col.push(card(hours.into()));

    cosmic::iced::widget::stack![
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fill).class(gradient(top, bottom, 0.0)),
        widget::scrollable(container(col).padding([56, 16, 40, 16])).height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

const LOCATION: &str = r#"<path d="M20 4L4 11l7 2 2 7z" fill="COLOR" stroke="none"/>"#;

fn gradient_h(a: Color, b: Color) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(cosmic::iced::Background::Gradient(
            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, a).add_stop(1.0, b).into(),
        )),
        border: Border { radius: 2.0.into(), ..Default::default() },
        ..Default::default()
    })
}

// The dots are filled, not stroked: the icon's 1.8 outline would add 0.9
// around each one and make them much heavier than the lines.
const LIST: &str = r#"<path d="M8 6.5h12M8 12h12M8 17.5h12"/><circle cx="4" cy="6.5" r="1.15" fill="COLOR" stroke="none"/><circle cx="4" cy="12" r="1.15" fill="COLOR" stroke="none"/><circle cx="4" cy="17.5" r="1.15" fill="COLOR" stroke="none"/>"#;

fn list(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let w = &app.weather;
    let white = Color::WHITE;
    let search = row![
        container(
            text_input("Search for a city", &w.query)
                .on_input(|s| Message::Weather(WeatherMsg::Query(s)))
                .on_submit(|_| Message::Weather(WeatherMsg::Search)),
        )
        .width(Length::Fill),
        ios::flat(t(if w.searching { "…" } else { "Search" }, 17.0, Weight::Normal, p.blue), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Weather(WeatherMsg::Search)).padding([6, 6]),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let mut col = column![
        row![
            container(t("Weather", 34.0, Weight::Bold, p.label)).width(Length::Fill),
            ios::flat(t("Done", 17.0, Weight::Semibold, p.blue), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Weather(WeatherMsg::List(false))).padding([6, 6]),
        ]
        .align_y(Alignment::Center),
        search,
    ]
    .spacing(10)
    .padding([52, 16, 16, 16]);
    match &w.results {
        Some(Ok(found)) if found.is_empty() => col = col.push(t("No cities found.", 15.0, Weight::Normal, p.secondary)),
        Some(Ok(found)) => {
            for c in found {
                col = col.push(
                    ios::flat(
                        column![t(c.name.clone(), 17.0, Weight::Medium, p.label), t(c.region.clone(), 13.0, Weight::Normal, p.secondary)].spacing(1).padding([8, 4]).width(Length::Fill),
                        Color::TRANSPARENT,
                        p.cell_pressed,
                        8.0,
                        Message::Weather(WeatherMsg::Add(c.clone())),
                    )
                    .padding(0)
                    .width(Length::Fill),
                );
            }
        }
        Some(Err(e)) => col = col.push(t(format!("Search failed: {e}"), 13.0, Weight::Normal, p.red)),
        None => {}
    }
    for (i, c) in w.cities.iter().enumerate() {
        let (code, day, temp, hilo, desc) = match w.forecast(c) {
            Some(Ok(f)) => {
                let (lo, hi) = f.days.first().map(|d| (d.lo, d.hi)).unwrap_or((f.temp, f.temp));
                (f.code, f.day, deg(f.temp), format!("H:{}  L:{}", deg(hi), deg(lo)), describe(f.code).to_string())
            }
            Some(Err(_)) => (3, true, "—".into(), String::new(), "Couldn't load".into()),
            None => (3, true, "…".into(), String::new(), String::new()),
        };
        let (top, bottom) = sky(code, day);
        let remove: Element<'_, Message> = if w.cities.len() > 1 {
            ios::flat(icons::icon(icons::CLOSE, Color::from_rgba(1.0, 1.0, 1.0, 0.8), 14.0), Color::from_rgba(0.0, 0.0, 0.0, 0.2), Color::from_rgba(0.0, 0.0, 0.0, 0.35), 12.0, Message::Weather(WeatherMsg::Remove(i)))
                .padding(5)
                .into()
        } else {
            widget::space::horizontal().width(Length::Fixed(0.0)).into()
        };
        let card = row![
            column![
                t(c.name.clone(), 22.0, Weight::Bold, white),
                t(c.region.clone(), 13.0, Weight::Medium, Color::from_rgba(1.0, 1.0, 1.0, 0.8)),
                widget::space::vertical().height(Length::Fixed(14.0)),
                t(desc, 14.0, Weight::Medium, Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
            ]
            .width(Length::Fill),
            column![remove, t(temp, 44.0, Weight::Light, white), t(hilo, 13.0, Weight::Medium, white)].align_x(Alignment::End),
        ]
        .padding(16);
        col = col.push(
            ios::flat(container(card).width(Length::Fill).class(gradient(top, bottom, 18.0)), Color::TRANSPARENT, Color::TRANSPARENT, 18.0, Message::Weather(WeatherMsg::Select(i)))
                .padding(0)
                .width(Length::Fill),
        );
    }
    widget::scrollable(col).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live: a forecast for Shanghai (Open-Meteo, or wttr.in if blocked).
    /// Run with `cargo test -- --ignored live_weather`.
    #[test]
    #[ignore]
    fn live_weather() {
        let c = City { name: "Shanghai".into(), region: String::new(), lat: 31.22, lon: 121.46 };
        let f = fetch(&c).unwrap();
        eprintln!("{}°C, {}, {} hours, {} days, AQI {:?}", f.temp, describe(f.code), f.hours.len(), f.days.len(), f.aqi);
        assert!(!f.hours.is_empty() && !f.days.is_empty());
    }

    #[test]
    fn reads_wttr_json() {
        let slot = |t: &str, c: &str, code: &str| serde_json::json!({"time": t, "tempC": c, "weatherCode": code});
        let day = |date: &str, min: &str, max: &str| {
            serde_json::json!({
                "date": date, "mintempC": min, "maxtempC": max,
                "astronomy": [{"sunrise": "06:37 AM", "sunset": "04:51 PM"}],
                "hourly": [slot("0", "14", "113"), slot("300", "13", "116"), slot("600", "14", "119"), slot("900", "16", "296"),
                           slot("1200", "20", "113"), slot("1500", "20", "338"), slot("1800", "18", "389"), slot("2100", "18", "143")]
            })
        };
        let v = serde_json::json!({
            "current_condition": [{"temp_C": "19", "FeelsLikeC": "17", "weatherCode": "113", "windspeedKmph": "18", "humidity": "66"}],
            "weather": [day("2026-12-04", "13", "21"), day("2026-12-05", "12", "19"), day("2026-12-06", "10", "15")]
        });
        // 04:30 UTC is 12:30 in Shanghai (lon 121.5 → UTC+8).
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(4, 30, 0).unwrap();
        let f = parse_wttr(&v, 121.5, now).unwrap();
        assert_eq!((f.temp, f.feels, f.code, f.day), (19.0, 17.0, 0, true));
        assert_eq!((f.sunrise.as_str(), f.sunset.as_str()), ("06:37", "16:51"));
        let labels: Vec<&str> = f.hours.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, vec!["Now", "15", "18", "21", "00", "03", "06", "09", "12"]);
        assert_eq!(f.hours[1].code, 75); // heavy snow
        assert!(!f.hours[2].day); // 18:00 is after sunset
        assert_eq!(f.hours[1].hour, 15);
        let days: Vec<&str> = f.days.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(days, vec!["Today", "Sat", "Sun"]);
        // Each day keeps its own hours: today's from now, later days' all.
        let hours = |d: &Day| d.hours.iter().map(|h| h.label.clone()).collect::<Vec<_>>();
        assert_eq!(hours(&f.days[0]), vec!["Now", "15", "18", "21"]);
        assert_eq!(hours(&f.days[1]), vec!["00", "03", "06", "09", "12", "15", "18", "21"]);
        assert_eq!(f.days[1].date, "Saturday 5 December");
        assert_eq!(f.days[0].sunset, "16:51");
    }
}
