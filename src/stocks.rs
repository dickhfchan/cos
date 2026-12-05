//! Stocks: a watchlist of live quotes from Yahoo Finance's public chart
//! endpoint (no account or API key; quotes may be delayed). Rows show a
//! sparkline and a green/red change pill; a stock's page has a chart for
//! 1D–5Y and the day's figures. The watchlist is saved in
//! `~/.config/cos-mobile/stocks.tsv`. Requests run on a background thread.

use std::time::{Duration, Instant};

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container, row, svg};
use cosmic::Element;
use serde_json::Value;

use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

pub const RANGES: [(&str, &str, &str); 6] =
    [("1D", "1d", "5m"), ("1W", "5d", "30m"), ("1M", "1mo", "1d"), ("6M", "6mo", "1d"), ("1Y", "1y", "1wk"), ("5Y", "5y", "1mo")];

const DEFAULT: [&str; 8] = ["^GSPC", "^IXIC", "^DJI", "^HSI", "AAPL", "MSFT", "NVDA", "0700.HK"];

#[derive(Debug, Clone)]
pub struct Quote {
    pub name: String,
    pub price: f64,
    /// Close before the period started (yesterday's close for 1D).
    pub prev: f64,
    pub currency: String,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub volume: Option<f64>,
    pub high52: Option<f64>,
    pub low52: Option<f64>,
    pub open: Option<f64>,
    pub at: i64,
    /// Closing prices over the period, oldest first.
    pub points: Vec<f64>,
}

impl Quote {
    pub fn change(&self) -> f64 {
        self.price - self.prev
    }
    pub fn pct(&self) -> f64 {
        if self.prev != 0.0 { self.change() / self.prev * 100.0 } else { 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct Found {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
}

#[derive(Debug, Clone)]
pub enum StocksMsg {
    /// Symbol, range index, result.
    Loaded(String, usize, Result<Quote, String>),
    Open(Option<String>),
    Range(usize),
    /// Show change as % / price.
    TogglePercent,
    Query(String),
    Search,
    Found(Result<Vec<Found>, String>),
    Add(String),
    Remove(String),
}

pub struct StocksState {
    pub symbols: Vec<String>,
    /// (symbol, range) → quote or error, when fetched, and its chart.
    pub quotes: Vec<(String, usize, Result<Quote, String>, Instant, Option<svg::Handle>)>,
    /// 1D sparklines for the watchlist rows.
    pub sparks: Vec<(String, svg::Handle)>,
    pub loading: Vec<(String, usize)>,
    pub open: Option<String>,
    pub range: usize,
    pub percent: bool,
    pub query: String,
    pub results: Option<Result<Vec<Found>, String>>,
    pub searching: bool,
}

fn path() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/stocks.tsv"))
}

impl StocksState {
    pub fn new() -> Self {
        let symbols = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
            .unwrap_or_else(|| DEFAULT.iter().map(|s| s.to_string()).collect());
        Self {
            symbols,
            quotes: Vec::new(),
            sparks: Vec::new(),
            loading: Vec::new(),
            open: None,
            range: 0,
            percent: true,
            query: String::new(),
            results: None,
            searching: false,
        }
    }

    fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, self.symbols.iter().map(|s| format!("{s}\n")).collect::<String>());
    }

    pub fn quote(&self, symbol: &str, range: usize) -> Option<&(String, usize, Result<Quote, String>, Instant, Option<svg::Handle>)> {
        self.quotes.iter().find(|(s, r, ..)| s == symbol && *r == range)
    }
}

// --- network -----------------------------------------------------------------

fn background<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.ok() }
}

fn get_json(url: &str) -> Result<Value, String> {
    // Yahoo turns away requests without a browser-like user agent.
    let resp = ureq::get(url)
        .set("User-Agent", "Mozilla/5.0")
        .timeout(Duration::from_secs(15))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "Symbol not found".to_string(),
            e => format!("{e}"),
        })?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Set once Yahoo turns us away (it refuses mainland China, for one), so
/// later requests go straight to Tencent.
static YAHOO_BLOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Yahoo first; Tencent's quote service if Yahoo refuses or can't be reached.
fn fetch(symbol: &str, range: usize) -> Result<Quote, String> {
    use std::sync::atomic::Ordering;
    if !YAHOO_BLOCKED.load(Ordering::Relaxed) {
        match fetch_yahoo(symbol, range) {
            Ok(q) => return Ok(q),
            Err(e) if e == "Symbol not found" => return Err(e),
            Err(_) => YAHOO_BLOCKED.store(true, Ordering::Relaxed),
        }
    }
    tencent::fetch(symbol, range)
}

fn search(q: &str) -> Result<Vec<Found>, String> {
    use std::sync::atomic::Ordering;
    if !YAHOO_BLOCKED.load(Ordering::Relaxed) {
        match search_yahoo(q) {
            Ok(r) => return Ok(r),
            Err(_) => YAHOO_BLOCKED.store(true, Ordering::Relaxed),
        }
    }
    tencent::search(q)
}

fn fetch_yahoo(symbol: &str, range: usize) -> Result<Quote, String> {
    let (_, r, interval) = RANGES[range];
    let v = get_json(&format!("https://query1.finance.yahoo.com/v8/finance/chart/{}?range={r}&interval={interval}", encode(symbol)))?;
    let res = &v["chart"]["result"][0];
    if res.is_null() {
        return Err(v["chart"]["error"]["description"].as_str().unwrap_or("No data").to_string());
    }
    let m = &res["meta"];
    let num = |k: &str| m[k].as_f64();
    let points: Vec<f64> = res["indicators"]["quote"][0]["close"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let price = num("regularMarketPrice").or(points.last().copied()).ok_or("No price")?;
    let prev = if range == 0 { num("chartPreviousClose").or(num("previousClose")) } else { points.first().copied() }.unwrap_or(price);
    Ok(Quote {
        name: m["shortName"].as_str().or(m["longName"].as_str()).unwrap_or(symbol).to_string(),
        price,
        prev,
        currency: m["currency"].as_str().unwrap_or("").to_string(),
        high: num("regularMarketDayHigh"),
        low: num("regularMarketDayLow"),
        volume: num("regularMarketVolume"),
        high52: num("fiftyTwoWeekHigh"),
        low52: num("fiftyTwoWeekLow"),
        open: res["indicators"]["quote"][0]["open"].as_array().and_then(|a| a.iter().find_map(Value::as_f64)),
        at: m["regularMarketTime"].as_i64().unwrap_or(0),
        points,
    })
}

fn search_yahoo(q: &str) -> Result<Vec<Found>, String> {
    let v = get_json(&format!("https://query1.finance.yahoo.com/v1/finance/search?q={}&quotesCount=10&newsCount=0", encode(q)))?;
    Ok(v["quotes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|q| {
                    Some(Found {
                        symbol: q["symbol"].as_str()?.to_string(),
                        name: q["shortname"].as_str().or(q["longname"].as_str()).unwrap_or("").to_string(),
                        exchange: q["exchDisp"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Tencent's quote service (qt.gtimg.cn), which works in mainland China.
/// Symbols stay in Yahoo's form (AAPL, 0700.HK, 600519.SS, ^GSPC) and are
/// converted here.
mod tencent {
    use super::{Found, Quote, encode};
    use serde_json::Value;
    use std::time::Duration;

    fn get(url: &str) -> Result<String, String> {
        let resp = ureq::get(url).set("User-Agent", "Mozilla/5.0").timeout(Duration::from_secs(15)).call().map_err(|e| format!("{e}"))?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes).map_err(|e| e.to_string())?;
        // Replies are GBK; every field used here is ASCII.
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Yahoo symbol → Tencent code.
    pub fn code(symbol: &str) -> Option<String> {
        let s = symbol.trim().to_uppercase();
        let index = match s.as_str() {
            "^GSPC" => Some("usINX"),
            "^IXIC" => Some("usIXIC"),
            "^DJI" => Some("usDJI"),
            "^HSI" => Some("hkHSI"),
            "000001.SS" => Some("sh000001"),
            _ => None,
        };
        if let Some(i) = index {
            return Some(i.into());
        }
        if s.starts_with('^') {
            return None;
        }
        if let Some(n) = s.strip_suffix(".HK") {
            return n.parse::<u32>().ok().map(|n| format!("hk{n:05}"));
        }
        if let Some(n) = s.strip_suffix(".SS") {
            return Some(format!("sh{n}"));
        }
        if let Some(n) = s.strip_suffix(".SZ") {
            return Some(format!("sz{n}"));
        }
        if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') && !s.contains('.') {
            return Some(format!("us{}", s.replace('-', ".")));
        }
        None
    }

    fn currency(code: &str) -> &'static str {
        match &code[..2] {
            "us" => "USD",
            "hk" => "HKD",
            _ => "CNY",
        }
    }

    /// Fields of `v_<code>="a~b~c~…";`.
    pub fn fields(text: &str) -> Vec<String> {
        let body = text.split_once('"').map(|(_, b)| b).unwrap_or("");
        let body = body.rsplit_once('"').map(|(b, _)| b).unwrap_or(body);
        body.split('~').map(str::to_string).collect()
    }

    /// The time field: "2026-12-03 16:00:01", "2026/12/04 11:59:59" or
    /// "20261204120540", in the market's time zone.
    fn timestamp(s: &str, code: &str) -> i64 {
        let digits: String = s.chars().filter(char::is_ascii_digit).collect();
        let Ok(t) = chrono::NaiveDateTime::parse_from_str(digits.get(..14).unwrap_or(""), "%Y%m%d%H%M%S") else { return 0 };
        // New York (UTC−5; −4 in summer, ignored here) or China/Hong Kong (UTC+8).
        let offset = if code.starts_with("us") { -5 } else { 8 };
        t.and_utc().timestamp() - offset * 3600
    }

    pub fn fetch(symbol: &str, range: usize) -> Result<Quote, String> {
        let code = code(symbol).ok_or_else(|| format!("{symbol} isn't available here"))?;
        let f = fields(&get(&format!("https://qt.gtimg.cn/q={code}"))?);
        if f.len() < 50 {
            return Err("Symbol not found".into());
        }
        let num = |i: usize| f.get(i).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v != 0.0);
        let price = num(3).ok_or("No price")?;
        let us_hk = code.starts_with("us") || code.starts_with("hk");
        let name = if us_hk { f[46].trim().to_string() } else { String::new() };
        let points = history(&code, &f[2], range).unwrap_or_default();
        let prev = if range == 0 { num(4) } else { points.first().copied() }.unwrap_or(price);
        Ok(Quote {
            name: if name.is_empty() { symbol.to_string() } else { name },
            price,
            prev,
            currency: currency(&code).into(),
            high: num(33),
            low: num(34),
            volume: num(6),
            high52: if us_hk { num(48) } else { num(47) },
            low52: if us_hk { num(49) } else { num(48) },
            open: num(5),
            at: timestamp(&f[30], &code),
            points,
        })
    }

    /// Closing prices for a range, oldest first. `exch` is the quote's
    /// own code field ("AAPL.OQ", ".INX"), which US price history needs.
    fn history(code: &str, exch: &str, range: usize) -> Result<Vec<f64>, String> {
        if range == 0 {
            // Today, minute by minute: "HHMM price volume".
            let v: Value = serde_json::from_str(&get(&format!("https://web.ifzq.gtimg.cn/appstock/app/minute/query?code={code}"))?).map_err(|e| e.to_string())?;
            let rows = v["data"][code]["data"]["data"].as_array().cloned().unwrap_or_default();
            let pts: Vec<f64> = rows.iter().filter_map(|r| r.as_str()?.split(' ').nth(1)?.parse().ok()).collect();
            if pts.len() >= 2 {
                return Ok(pts);
            }
            // Outside trading hours there may be a single point: show the week.
            return history(code, exch, 1);
        }
        let (period, count) = [("day", 1), ("day", 6), ("day", 23), ("day", 127), ("week", 53), ("month", 61)][range];
        let k = if code.starts_with("us") { format!("us{exch}") } else { code.to_string() };
        let v: Value = serde_json::from_str(&get(&format!("https://web.ifzq.gtimg.cn/appstock/app/fqkline/get?param={k},{period},,,{count},qfq"))?)
            .map_err(|e| e.to_string())?;
        let data = v["data"].as_object().and_then(|o| o.values().next()).ok_or("No history")?;
        let rows = data[format!("qfq{period}")].as_array().or(data[period].as_array()).cloned().unwrap_or_default();
        // Rows: [date, open, close, high, low, volume].
        Ok(rows.iter().filter_map(|r| r[2].as_str()?.parse().ok()).collect())
    }

    /// `v_hint="us~aapl.oq~Apple~apple~GP^hk~00700~腾讯控股~…"`.
    pub fn search(q: &str) -> Result<Vec<Found>, String> {
        let text = get(&format!("https://smartbox.gtimg.cn/s3/?v=2&q={}&t=all&c=1", encode(q)))?;
        let body = text.split_once('"').map(|(_, b)| b).unwrap_or("").trim_end_matches(['"', ';', '\n']);
        Ok(body.split('^').filter_map(parse_hint).take(10).collect())
    }

    pub fn parse_hint(entry: &str) -> Option<Found> {
        let f: Vec<&str> = entry.split('~').collect();
        let (market, code, name) = (*f.first()?, *f.get(1)?, unescape(f.get(2)?));
        let (symbol, exchange) = match market {
            "us" => (code.split('.').next()?.to_uppercase(), "US"),
            "hk" => (format!("{:04}.HK", code.parse::<u32>().ok()?), "Hong Kong"),
            "sh" => (format!("{code}.SS"), "Shanghai"),
            "sz" => (format!("{code}.SZ"), "Shenzhen"),
            _ => return None,
        };
        Some(Found { symbol, name, exchange: exchange.into() })
    }

    /// Decodes `\uXXXX` escapes.
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find("\\u") {
            out.push_str(&rest[..i]);
            match rest.get(i + 2..i + 6).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                Some(c) => {
                    out.push(c);
                    rest = &rest[i + 6..];
                }
                None => {
                    out.push_str("\\u");
                    rest = &rest[i + 2..];
                }
            }
        }
        out.push_str(rest);
        out
    }
}

// --- charts ------------------------------------------------------------------

const GREEN: u32 = 0x30d158;
const RED: u32 = 0xff453a;

/// A line chart as SVG: `w`×`h`, with an optional area fill and a dotted
/// line at `base` (the previous close).
fn chart_svg(points: &[f64], base: Option<f64>, w: f32, h: f32, up: bool, area: bool) -> String {
    let color = if up { "#30d158" } else { "#ff453a" };
    if points.len() < 2 {
        return format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}"/>"#);
    }
    let mut lo = points.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut hi = points.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if let Some(b) = base {
        lo = lo.min(b);
        hi = hi.max(b);
    }
    if hi - lo < 1e-9 {
        hi += 1.0;
        lo -= 1.0;
    }
    let pad = 3.0;
    let x = |i: usize| i as f32 / (points.len() - 1) as f32 * w;
    let y = |v: f64| pad + (1.0 - ((v - lo) / (hi - lo)) as f32) * (h - 2.0 * pad);
    let line: String = points.iter().enumerate().map(|(i, v)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, x(i), y(*v))).collect();
    let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">"#);
    if area {
        s.push_str(&format!(
            r#"<defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{color}" stop-opacity=".35"/><stop offset="1" stop-color="{color}" stop-opacity="0"/></linearGradient></defs><path d="{line}L{w} {h}L0 {h}z" fill="url(#a)"/>"#
        ));
    }
    if let Some(b) = base {
        s.push_str(&format!(r##"<path d="M0 {0:.1}H{w}" stroke="#8e8e93" stroke-width="1" stroke-dasharray="2 3"/>"##, y(b)));
    }
    s.push_str(&format!(r#"<path d="{line}" fill="none" stroke="{color}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round"/></svg>"#, if area { 2.0 } else { 1.6 }));
    s
}

fn chart_handle(q: &Quote, range: usize) -> svg::Handle {
    let up = q.change() >= 0.0;
    let svg = if range == usize::MAX {
        chart_svg(&q.points, Some(q.prev), 64.0, 30.0, up, false)
    } else {
        chart_svg(&q.points, (range == 0).then_some(q.prev), 360.0, 200.0, up, true)
    };
    svg::Handle::from_memory(svg.into_bytes())
}

// --- update ------------------------------------------------------------------

/// Quotes older than this are fetched again while the app is open.
const STALE: Duration = Duration::from_secs(5 * 60);
/// At most this many requests at once; the rest wait for the next tick.
const AT_ONCE: usize = 3;

impl App {
    fn stocks_fetch(&mut self, symbol: String, range: usize, force: bool) -> Task<Message> {
        let s = &self.stocks;
        let fresh = s.quote(&symbol, range).is_some_and(|(_, _, _, at, _)| at.elapsed() < STALE);
        if (fresh && !force) || s.loading.contains(&(symbol.clone(), range)) || (!force && s.loading.len() >= AT_ONCE) {
            return Task::none();
        }
        self.stocks.loading.push((symbol.clone(), range));
        cosmic::task::future(async move {
            let sym = symbol.clone();
            let r = background(move || fetch(&sym, range)).await.unwrap_or_else(|| Err("cancelled".into()));
            Message::Stocks(StocksMsg::Loaded(symbol, range, r))
        })
    }

    /// Fetches stale quotes, a few at a time (called every second once
    /// Stocks has settled on screen). The open stock's chart goes first.
    pub fn stocks_refresh(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        if let Some(open) = self.stocks.open.clone() {
            let range = self.stocks.range;
            tasks.push(self.stocks_fetch(open, range, false));
        }
        for s in self.stocks.symbols.clone() {
            tasks.push(self.stocks_fetch(s, 0, false));
        }
        Task::batch(tasks)
    }

    pub fn stocks_update(&mut self, msg: StocksMsg) -> Task<Message> {
        let s = &mut self.stocks;
        match msg {
            StocksMsg::Loaded(symbol, range, r) => {
                s.loading.retain(|(sym, rg)| !(*sym == symbol && *rg == range));
                // Keep the last good quote if a refresh fails.
                if r.is_err() && s.quote(&symbol, range).is_some_and(|q| q.2.is_ok()) {
                    return Task::none();
                }
                // A full chart for the stock's page; 1D also gives the row's
                // sparkline.
                let handle = r.as_ref().ok().map(|q| chart_handle(q, range));
                let spark = (range == 0).then(|| r.as_ref().ok().map(|q| chart_handle(q, usize::MAX))).flatten();
                s.quotes.retain(|(sym, rg, ..)| !(*sym == symbol && *rg == range));
                s.quotes.push((symbol.clone(), range, r, Instant::now(), handle));
                if let Some(sp) = spark {
                    s.sparks.retain(|(sym, _)| *sym != symbol);
                    s.sparks.push((symbol, sp));
                }
            }
            StocksMsg::Open(sym) => {
                s.open = sym.clone();
                s.range = 0;
                s.results = None;
                s.query.clear();
                if let Some(sym) = sym {
                    return self.stocks_fetch(sym, 0, false);
                }
            }
            StocksMsg::Range(i) => {
                s.range = i;
                if let Some(sym) = s.open.clone() {
                    return self.stocks_fetch(sym, i, false);
                }
            }
            StocksMsg::TogglePercent => s.percent = !s.percent,
            StocksMsg::Query(q) => {
                s.query = q;
                if s.query.trim().is_empty() {
                    s.results = None;
                }
            }
            StocksMsg::Search => {
                let q = s.query.trim().to_string();
                if q.is_empty() {
                    return Task::none();
                }
                s.searching = true;
                return cosmic::task::future(async move {
                    let r = background(move || search(&q)).await.unwrap_or_else(|| Err("cancelled".into()));
                    Message::Stocks(StocksMsg::Found(r))
                });
            }
            StocksMsg::Found(r) => {
                s.searching = false;
                s.results = Some(r);
            }
            StocksMsg::Add(sym) => {
                if !s.symbols.contains(&sym) {
                    s.symbols.push(sym.clone());
                    s.save();
                }
                s.results = None;
                s.query.clear();
                return self.stocks_fetch(sym, 0, false);
            }
            StocksMsg::Remove(sym) => {
                s.symbols.retain(|x| *x != sym);
                s.quotes.retain(|(x, ..)| *x != sym);
                s.open = None;
                s.save();
            }
        }
        Task::none()
    }

    pub fn stocks_back(&mut self) -> bool {
        if self.stocks.open.is_some() {
            self.stocks.open = None;
            true
        } else if self.stocks.results.is_some() || !self.stocks.query.is_empty() {
            self.stocks.results = None;
            self.stocks.query.clear();
            true
        } else {
            false
        }
    }
}

// --- view --------------------------------------------------------------------

fn money(v: f64) -> String {
    let decimals = if v.abs() >= 10_000.0 { 0 } else { 2 };
    let s = format!("{:.*}", decimals, v.abs());
    // Thousands separators.
    let (int, frac) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{out}{frac}", if v < 0.0 { "-" } else { "" })
}

fn big(v: f64) -> String {
    let a = v.abs();
    if a >= 1e12 {
        format!("{:.2}T", v / 1e12)
    } else if a >= 1e9 {
        format!("{:.2}B", v / 1e9)
    } else if a >= 1e6 {
        format!("{:.2}M", v / 1e6)
    } else if a >= 1e3 {
        format!("{:.1}K", v / 1e3)
    } else {
        format!("{v:.0}")
    }
}

fn signed(v: f64, pct: bool) -> String {
    let sign = if v >= 0.0 { "+" } else { "-" };
    if pct { format!("{sign}{:.2}%", v.abs()) } else { format!("{sign}{}", money(v.abs())) }
}

/// Index symbols (^GSPC) read better by name, as iOS does.
fn display_symbol(sym: &str, q: Option<&Quote>) -> String {
    if sym.starts_with('^') { q.map(|q| q.name.clone()).unwrap_or_else(|| sym.trim_start_matches('^').to_string()) } else { sym.to_string() }
}

/// Shortens to `n` characters with an ellipsis, so rows stay one line.
fn clip(s: String, n: usize) -> String {
    if s.chars().count() <= n { s } else { s.chars().take(n - 1).collect::<String>().trim_end().to_string() + "…" }
}

const WHITE: Color = Color::WHITE;

fn grey() -> Color {
    ios::hex(0x8e8e93)
}

fn hairline<'a>() -> Element<'a, Message> {
    container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(ios::hex(0x38383a), 0.0)).into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let s = &app.stocks;
    if let Some(sym) = &s.open {
        return detail(app, sym);
    }
    let header = column![
        t("Stocks", 34.0, Weight::Bold, WHITE),
        t(app.now.format("%-d %B").to_string(), 22.0, Weight::Bold, grey()),
    ]
    .spacing(0);
    let field = widget::search_input("Search to add a symbol", &s.query)
        .on_input(|q| Message::Stocks(StocksMsg::Query(q)))
        .on_submit(|_| Message::Stocks(StocksMsg::Search));
    let field = if s.query.is_empty() { field } else { field.on_clear(Message::Stocks(StocksMsg::Query(String::new()))) };

    let mut list = column![];
    if s.searching || s.results.is_some() {
        match &s.results {
            None => list = list.push(container(t("Searching…", 15.0, Weight::Normal, grey())).padding([16, 0])),
            Some(Err(e)) => list = list.push(container(t(format!("Couldn't search: {e}"), 15.0, Weight::Normal, grey())).padding([16, 0])),
            Some(Ok(v)) if v.is_empty() => list = list.push(container(t("No Results", 15.0, Weight::Normal, grey())).padding([16, 0])),
            Some(Ok(v)) => {
                for f in v {
                    let added = s.symbols.contains(&f.symbol);
                    let action: Element<'_, Message> = if added {
                        icons::icon(icons::CHECK, ios::hex(GREEN), 22.0)
                    } else {
                        ios::flat(
                            container(icons::icon(icons::PLUS, WHITE, 16.0)).center(Length::Fixed(28.0)),
                            ios::hex(0x0a84ff),
                            ios::hex(0x0060d0),
                            14.0,
                            Message::Stocks(StocksMsg::Add(f.symbol.clone())),
                        )
                        .into()
                    };
                    list = list.push(
                        row![
                            column![t(f.symbol.clone(), 17.0, Weight::Bold, WHITE), t(format!("{} · {}", f.name, f.exchange), 13.0, Weight::Normal, grey())]
                                .spacing(2)
                                .width(Length::Fill),
                            action,
                        ]
                        .align_y(Alignment::Center)
                        .padding([10, 0]),
                    );
                    list = list.push(hairline());
                }
            }
        }
    } else {
        for sym in &s.symbols {
            list = list.push(stock_row(app, sym));
            list = list.push(hairline());
        }
    }
    let footer = container(t("Quotes from Yahoo Finance; may be delayed.", 12.0, Weight::Normal, grey())).padding([14, 0]);
    column![
        container(header).padding([52, 16, 8, 16]),
        container(field).padding([0, 16, 6, 16]),
        widget::scrollable(container(column![list, footer]).padding([0, 16])).height(Length::Fill),
    ]
    .into()
}

fn pill<'a>(q: &Quote, percent: bool, width: f32) -> Element<'a, Message> {
    let up = q.change() >= 0.0;
    let label = if percent { signed(q.pct(), true) } else { signed(q.change(), false) };
    ios::flat(
        container(t(label, 15.0, Weight::Semibold, WHITE)).align_right(Length::Fixed(width)).center_y(Length::Fixed(30.0)).padding([0, 8]),
        ios::hex(if up { GREEN } else { RED }),
        ios::hex(if up { 0x22a845 } else { 0xd0342c }),
        7.0,
        Message::Stocks(StocksMsg::TogglePercent),
    )
    .into()
}

fn stock_row<'a>(app: &'a App, sym: &'a str) -> Element<'a, Message> {
    let s = &app.stocks;
    let q = s.quote(sym, 0).and_then(|(_, _, r, _, _)| r.as_ref().ok());
    let err = s.quote(sym, 0).and_then(|(_, _, r, _, _)| r.as_ref().err());
    let name = q.map(|q| if sym.starts_with('^') { sym.trim_start_matches('^').to_string() } else { q.name.clone() }).or(err.cloned()).unwrap_or_else(|| "Loading…".into());
    let left = column![t(clip(display_symbol(sym, q), 18), 17.0, Weight::Bold, WHITE), t(clip(name, 24), 13.0, Weight::Normal, grey())].spacing(2).width(Length::Fill);
    let spark: Element<'a, Message> = match s.sparks.iter().find(|(x, _)| x == sym) {
        Some((_, h)) => svg(h.clone()).width(Length::Fixed(64.0)).height(Length::Fixed(30.0)).into(),
        None => widget::space::horizontal().width(Length::Fixed(64.0)).into(),
    };
    let right: Element<'a, Message> = match q {
        Some(q) => column![container(t(money(q.price), 17.0, Weight::Semibold, WHITE)).align_right(Length::Fixed(96.0)), pill(q, s.percent, 96.0)]
            .spacing(4)
            .align_x(Alignment::End)
            .into(),
        None => widget::space::horizontal().width(Length::Fixed(96.0)).into(),
    };
    ios::flat(
        row![left, spark, right].spacing(12).align_y(Alignment::Center).padding([10, 0]),
        Color::TRANSPARENT,
        ios::hex(0x1c1c1e),
        8.0,
        Message::Stocks(StocksMsg::Open(Some(sym.to_string()))),
    )
    .width(Length::Fill)
    .into()
}

fn detail<'a>(app: &'a App, sym: &'a str) -> Element<'a, Message> {
    let s = &app.stocks;
    let day = s.quote(sym, 0).and_then(|(_, _, r, _, _)| r.as_ref().ok());
    let entry = s.quote(sym, s.range);
    let ranged = entry.and_then(|(_, _, r, _, _)| r.as_ref().ok());
    let blue = ios::hex(0x0a84ff);
    let back = ios::flat(
        row![icons::icon(icons::BACK, blue, 22.0), t("Stocks", 17.0, Weight::Normal, blue)].spacing(2).align_y(Alignment::Center),
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        8.0,
        Message::Stocks(StocksMsg::Open(None)),
    )
    .padding([6, 8]);
    let mut col = column![row![back].padding([48, 8, 0, 8])];
    let shown = ranged.or(day);
    col = col.push(
        container(column![
            t(display_symbol(sym, day), 28.0, Weight::Bold, WHITE),
            t(shown.map(|q| q.name.clone()).unwrap_or_default(), 15.0, Weight::Normal, grey()),
        ])
        .padding([0, 16]),
    );
    if let Some(q) = shown {
        let up = q.change() >= 0.0;
        let c = ios::hex(if up { GREEN } else { RED });
        let period = ["today", "past week", "past month", "past 6 months", "past year", "past 5 years"][if ranged.is_some() { s.range } else { 0 }];
        col = col.push(
            container(
                row![
                    t(money(q.price), 30.0, Weight::Semibold, WHITE),
                    t(q.currency.clone(), 15.0, Weight::Normal, grey()),
                    t(format!("{} ({})", signed(q.change(), false), signed(q.pct(), true)), 15.0, Weight::Semibold, c),
                    t(period, 15.0, Weight::Normal, grey()),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            )
            .padding([12, 16, 0, 16]),
        );
    }
    // Range buttons.
    let mut ranges = row![].spacing(4);
    for (i, (label, ..)) in RANGES.iter().enumerate() {
        let on = i == s.range;
        ranges = ranges.push(
            ios::flat(
                container(t(*label, 13.0, Weight::Semibold, if on { WHITE } else { grey() })).center_x(Length::Fill).center_y(Length::Fixed(28.0)),
                if on { ios::hex(0x3a3a3c) } else { Color::TRANSPARENT },
                ios::hex(0x2c2c2e),
                7.0,
                Message::Stocks(StocksMsg::Range(i)),
            )
            .width(Length::Fill),
        );
    }
    col = col.push(container(ranges).padding([16, 16, 8, 16]));
    let chart: Element<'a, Message> = match entry {
        Some((_, _, Ok(_), _, Some(h))) => svg(h.clone()).width(Length::Fill).height(Length::Fixed(220.0)).into(),
        Some((_, _, Err(e), _, _)) => container(t(format!("Couldn't load: {e}"), 15.0, Weight::Normal, grey())).center(Length::Fill).height(Length::Fixed(220.0)).into(),
        _ => container(t("Loading…", 15.0, Weight::Normal, grey())).center(Length::Fill).height(Length::Fixed(220.0)).into(),
    };
    col = col.push(container(chart).padding([0, 16]));
    if let Some(q) = day {
        let stat = |k: &'static str, v: Option<String>| -> Element<'a, Message> {
            row![t(k, 14.0, Weight::Normal, grey()), widget::space::horizontal(), t(v.unwrap_or_else(|| "–".into()), 14.0, Weight::Semibold, WHITE)].width(Length::Fill).into()
        };
        let left = column![
            stat("Open", q.open.map(money)),
            hairline(),
            stat("High", q.high.map(money)),
            hairline(),
            stat("Low", q.low.map(money)),
        ]
        .spacing(8)
        .width(Length::Fill);
        let right = column![
            stat("Prev Close", Some(money(q.prev))),
            hairline(),
            stat("52W High", q.high52.map(money)),
            hairline(),
            stat("52W Low", q.low52.map(money)),
        ]
        .spacing(8)
        .width(Length::Fill);
        col = col.push(container(row![left, right].spacing(20)).padding([16, 16, 0, 16]));
        if let Some(v) = q.volume.filter(|v| *v > 0.0) {
            col = col.push(container(stat("Volume", Some(big(v)))).padding([8, 16, 0, 16]));
        }
        if q.at > 0 {
            let at = chrono::DateTime::from_timestamp(q.at, 0).map(|d| d.with_timezone(&chrono::Local).format("%-d %b, %H:%M").to_string()).unwrap_or_default();
            col = col.push(container(t(format!("As of {at} · Yahoo Finance"), 12.0, Weight::Normal, grey())).padding([12, 16, 0, 16]));
        }
    }
    col = col.push(
        container(ios::flat(
            container(t("Remove from Watchlist", 17.0, Weight::Normal, ios::hex(RED))).center_x(Length::Fill).center_y(Length::Fixed(44.0)),
            ios::hex(0x1c1c1e),
            ios::hex(0x2c2c2e),
            12.0,
            Message::Stocks(StocksMsg::Remove(sym.to_string())),
        )
        .width(Length::Fill))
        .padding([24, 16, 30, 16]),
    );
    widget::scrollable(col).height(Length::Fill).into()
}

#[cfg(test)]
mod tencent_tests {
    use super::tencent::*;

    /// Live: quotes and charts (Yahoo, or Tencent if refused).
    /// Run with `cargo test -- --ignored live_stocks`.
    #[test]
    #[ignore]
    fn live_stocks() {
        for (sym, range) in [("AAPL", 0), ("^GSPC", 2), ("0700.HK", 3), ("600519.SS", 4)] {
            let q = super::fetch(sym, range).unwrap_or_else(|e| panic!("{sym}: {e}"));
            eprintln!("{sym}: {} {} {:.2} ({:+.2}%), {} points", q.name, q.currency, q.price, q.pct(), q.points.len());
            assert!(q.price > 0.0 && q.points.len() >= 2, "{sym}");
        }
        let found = super::search("tencent").unwrap();
        eprintln!("search: {:?}", found.iter().map(|f| &f.symbol).collect::<Vec<_>>());
        assert!(!found.is_empty());
    }

    #[test]
    fn yahoo_symbols_to_tencent_codes() {
        assert_eq!(code("AAPL").as_deref(), Some("usAAPL"));
        assert_eq!(code("brk-b").as_deref(), Some("usBRK.B"));
        assert_eq!(code("0700.HK").as_deref(), Some("hk00700"));
        assert_eq!(code("600519.SS").as_deref(), Some("sh600519"));
        assert_eq!(code("000858.SZ").as_deref(), Some("sz000858"));
        assert_eq!(code("^GSPC").as_deref(), Some("usINX"));
        assert_eq!(code("^HSI").as_deref(), Some("hkHSI"));
        assert_eq!(code("^FTSE"), None);
        assert_eq!(code("BMW.DE"), None);
    }

    #[test]
    fn parses_quote_fields_and_search_hints() {
        let f = fields("v_usAAPL=\"200~x~AAPL.OQ~346.85~350.95~349.49\";\n");
        assert_eq!(f[2], "AAPL.OQ");
        assert_eq!(f[3], "346.85");
        let h = parse_hint(r"hk~00700~腾讯控股~txkg~GP").unwrap();
        assert_eq!((h.symbol.as_str(), h.name.as_str(), h.exchange.as_str()), ("0700.HK", "腾讯控股", "Hong Kong"));
        assert_eq!(parse_hint("us~aapl.oq~Apple~apple~GP").unwrap().symbol, "AAPL");
        assert!(parse_hint("jj~000001~x").is_none());
    }
}
