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
    /// Next 24 hours: (label, °C, code, is_day).
    pub hours: Vec<(String, f32, u8, bool)>,
    /// Next 10 days: (label, min, max, code).
    pub days: Vec<(String, f32, f32, u8)>,
    pub sunrise: String,
    pub sunset: String,
}

#[derive(Debug, Clone)]
pub enum WeatherMsg {
    Loaded(String, Result<Forecast, String>),
    Select(usize),
    List(bool),
    Query(String),
    Search,
    Found(Result<Vec<City>, String>),
    Add(City),
    Remove(usize),
    Refresh,
}

pub struct WeatherState {
    pub cities: Vec<City>,
    /// Per city (keyed by name): the forecast or an error, and when.
    pub forecasts: Vec<(String, Result<Forecast, String>, Instant)>,
    pub selected: usize,
    pub list: bool,
    pub query: String,
    pub results: Option<Result<Vec<City>, String>>,
    pub searching: bool,
    pub loading: Vec<String>,
}

impl WeatherState {
    pub fn new() -> Self {
        Self {
            cities: load_cities(),
            forecasts: Vec::new(),
            selected: 0,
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
    let resp = ureq::get(url).timeout(Duration::from_secs(15)).call().map_err(|e| format!("{e}"))?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn fetch(city: &City) -> Result<Forecast, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m\
         &hourly=temperature_2m,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset\
         &timezone=auto&forecast_days=10",
        city.lat, city.lon
    );
    let v = get_json(&url)?;
    let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let cur = &v["current"];
    let now = cur["time"].as_str().unwrap_or("");
    let hour_prefix = now.get(..13).unwrap_or(now); // "2026-11-30T22"
    let h = &v["hourly"];
    let times: Vec<&str> = h["time"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let start = times.iter().position(|t| t.starts_with(hour_prefix)).unwrap_or(0);
    let hours = (start..(start + 24).min(times.len()))
        .map(|i| {
            let label = if i == start { "Now".to_string() } else { times[i].get(11..13).unwrap_or("").to_string() };
            (label, num(&h["temperature_2m"][i]), h["weather_code"][i].as_u64().unwrap_or(0) as u8, h["is_day"][i].as_u64() == Some(1))
        })
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, day)| {
                    let label = if i == 0 {
                        "Today".to_string()
                    } else {
                        chrono::NaiveDate::parse_from_str(day.as_str().unwrap_or(""), "%Y-%m-%d")
                            .map(|d| d.format("%a").to_string())
                            .unwrap_or_default()
                    };
                    (label, num(&d["temperature_2m_min"][i]), num(&d["temperature_2m_max"][i]), d["weather_code"][i].as_u64().unwrap_or(0) as u8)
                })
                .collect()
        })
        .unwrap_or_default();
    let clock = |v: &Value| v.as_str().and_then(|s| s.get(11..16)).unwrap_or("").to_string();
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

/// A small coloured weather symbol for a WMO code.
pub fn symbol(code: u8, day: bool) -> svg::Handle {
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
    /// Fetches forecasts older than ten minutes (called when the app shows).
    pub fn weather_refresh(&mut self, force: bool) -> Task<Message> {
        let stale = |w: &WeatherState, c: &City| {
            force || w.forecasts.iter().find(|(n, _, _)| *n == c.name).is_none_or(|(_, _, at)| at.elapsed() > Duration::from_secs(600))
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
            WeatherMsg::Loaded(name, r) => {
                w.loading.retain(|n| *n != name);
                w.forecasts.retain(|(n, _, _)| *n != name);
                w.forecasts.push((name, r, Instant::now()));
            }
            WeatherMsg::Select(i) => {
                w.selected = i.min(w.cities.len().saturating_sub(1));
                w.list = false;
            }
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

pub fn view(app: &App) -> Element<'_, Message> {
    if app.weather.list {
        return list(app);
    }
    let w = &app.weather;
    let Some(city) = w.cities.get(w.selected) else { return list(app) };
    let white = Color::WHITE;
    let dim = Color::from_rgba(1.0, 1.0, 1.0, 0.7);
    let (code, day) = match w.forecast(city) {
        Some(Ok(f)) => (f.code, f.day),
        _ => (3, true),
    };
    let (top, bottom) = sky(code, day);
    fn card(content: Element<'_, Message>) -> Element<'_, Message> {
        container(content).padding(14).width(Length::Fill).class(ios::solid(Color::from_rgba(0.0, 0.0, 0.0, 0.16), 16.0)).into()
    }

    let body: Element<'_, Message> = match w.forecast(city) {
        None => container(t("Loading…", 17.0, Weight::Normal, dim)).center_x(Length::Fill).padding(40).into(),
        Some(Err(e)) => container(
            column![
                t("Couldn't load the forecast", 17.0, Weight::Semibold, white),
                t(e.clone(), 13.0, Weight::Normal, dim),
                ios::flat(t("Try Again", 15.0, Weight::Semibold, white), Color::from_rgba(1.0, 1.0, 1.0, 0.2), Color::from_rgba(1.0, 1.0, 1.0, 0.3), 10.0, Message::Weather(WeatherMsg::Refresh)).padding([8, 14]),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .center_x(Length::Fill)
        .padding(30)
        .into(),
        Some(Ok(f)) => {
            let hi = f.days.first().map(|d| d.2).unwrap_or(f.temp);
            let lo = f.days.first().map(|d| d.1).unwrap_or(f.temp);
            let hours = f.hours.iter().fold(row![].spacing(18), |r, (label, temp, code, day)| {
                r.push(
                    column![
                        t(label.clone(), 14.0, Weight::Semibold, white),
                        svg(symbol(*code, *day)).width(28.0).height(28.0),
                        t(deg(*temp), 17.0, Weight::Medium, white),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
            });
            let (min_all, max_all) = f.days.iter().fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d.1), b.max(d.2)));
            let span = (max_all - min_all).max(1.0);
            let days = f.days.iter().fold(column![].spacing(10), |c, (label, lo, hi, code)| {
                let left = ((lo - min_all) / span * 100.0) as u16;
                let mid = (((hi - lo) / span) * 100.0).max(4.0) as u16;
                let right = 100u16.saturating_sub(left + mid);
                let bar = row![
                    widget::space::horizontal().width(Length::FillPortion(left.max(1))),
                    container(widget::space::horizontal())
                        .width(Length::FillPortion(mid))
                        .height(Length::Fixed(4.0))
                        .class(gradient_h(ios::hex(0x64d2ff), ios::hex(0xffd60a))),
                    widget::space::horizontal().width(Length::FillPortion(right.max(1))),
                ]
                .align_y(Alignment::Center);
                c.push(
                    row![
                        container(t(label.clone(), 17.0, Weight::Medium, white)).width(Length::Fixed(60.0)),
                        container(svg(symbol(*code, true)).width(26.0).height(26.0)).width(Length::Fixed(36.0)),
                        container(t(deg(*lo), 17.0, Weight::Medium, dim)).width(Length::Fixed(40.0)),
                        container(container(bar).class(ios::solid(Color::from_rgba(0.0, 0.0, 0.0, 0.2), 2.0))).width(Length::Fill).center_y(Length::Fixed(24.0)),
                        container(t(deg(*hi), 17.0, Weight::Medium, white)).width(Length::Fixed(40.0)).align_right(Length::Fixed(40.0)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
            });
            let stat = |label: &'static str, value: String| -> Element<'_, Message> {
                card(column![t(label, 12.0, Weight::Semibold, dim), t(value, 24.0, Weight::Medium, white)].spacing(4).into())
            };
            column![
                column![
                    t(city.name.clone(), 32.0, Weight::Normal, white),
                    t(deg(f.temp), 92.0, Weight::Thin, white),
                    t(describe(f.code), 20.0, Weight::Medium, dim),
                    t(format!("H:{}  L:{}", deg(hi), deg(lo)), 20.0, Weight::Medium, white),
                ]
                .align_x(Alignment::Center)
                .width(Length::Fill),
                card(
                    column![
                        t(format!("Feels like {}. Wind {} km/h.", deg(f.feels), f.wind.round()), 14.0, Weight::Normal, white),
                        widget::scrollable(hours).direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
                            cosmic::iced::widget::scrollable::Scrollbar::new().width(0).scroller_width(0),
                        )),
                    ]
                    .spacing(12)
                    .into()
                ),
                card(column![t("10-DAY FORECAST", 12.0, Weight::Semibold, dim), days].spacing(10).into()),
                row![
                    stat("HUMIDITY", format!("{}%", f.humidity.round())),
                    stat("SUNRISE", f.sunrise.clone()),
                    stat("SUNSET", f.sunset.clone()),
                ]
                .spacing(10),
                container(t("Weather data by Open-Meteo.com", 11.0, Weight::Normal, dim)).center_x(Length::Fill),
            ]
            .spacing(14)
            .into()
        }
    };
    let dots = w.cities.iter().enumerate().fold(row![].spacing(7), |r, (i, _)| {
        r.push(
            ios::flat(
                container(widget::space::horizontal())
                    .width(Length::Fixed(7.0))
                    .height(Length::Fixed(7.0))
                    .class(ios::solid(if i == w.selected { white } else { Color::from_rgba(1.0, 1.0, 1.0, 0.4) }, 3.5)),
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                4.0,
                Message::Weather(WeatherMsg::Select(i)),
            )
            .padding(3),
        )
    });
    let bar = row![
        widget::space::horizontal().width(Length::Fixed(40.0)),
        container(dots).center_x(Length::Fill),
        ios::flat(icons::icon(LIST, white, 24.0), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Weather(WeatherMsg::List(true))).padding(8),
    ]
    .align_y(Alignment::Center)
    .padding([4, 10, 14, 10]);
    container(column![
        widget::scrollable(container(body).padding([56, 16, 16, 16])).height(Length::Fill),
        container(bar).class(ios::solid(Color::from_rgba(0.0, 0.0, 0.0, 0.12), 0.0)),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(gradient(top, bottom, 0.0))
    .into()
}

fn gradient_h(a: Color, b: Color) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(cosmic::iced::Background::Gradient(
            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, a).add_stop(1.0, b).into(),
        )),
        border: Border { radius: 2.0.into(), ..Default::default() },
        ..Default::default()
    })
}

const LIST: &str = r#"<path d="M8 6.5h12M8 12h12M8 17.5h12"/><circle cx="4" cy="6.5" r="1.2" fill="COLOR"/><circle cx="4" cy="12" r="1.2" fill="COLOR"/><circle cx="4" cy="17.5" r="1.2" fill="COLOR"/>"#;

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
                let (lo, hi) = f.days.first().map(|d| (d.1, d.2)).unwrap_or((f.temp, f.temp));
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
