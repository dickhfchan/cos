//! Music: plays audio files from `~/Music` (mp3, m4a/aac, flac, ogg, wav)
//! with rodio, plus a few short pieces synthesized in code so there's
//! always something to play. The Control Center's now-playing module and
//! volume slider drive the same player.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row};
use cosmic::{Element, theme};

use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

#[derive(Debug, Clone)]
pub enum MusicMsg {
    Play(usize),
    Toggle,
    Next,
    Prev,
    /// Seek to a fraction of the track.
    Seek(f32),
    NowPlaying(bool),
    Rescan,
}

#[derive(Debug, Clone)]
pub enum Source {
    File(PathBuf),
    /// A piece synthesized in code: (root note in Hz, tempo in BPM).
    Synth(f32, f32),
}

#[derive(Debug, Clone)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub source: Source,
    pub duration: Option<Duration>,
    /// Artwork gradient (top, bottom).
    pub colors: (u32, u32),
}

/// The built-in synthesized pieces.
fn synth_tracks() -> Vec<Track> {
    [
        ("Morning Light", 220.0, 84.0, (0xffb36b, 0xff5e62)),
        ("Glass Harbour", 196.0, 72.0, (0x6bd5ff, 0x3a6df0)),
        ("Night Shift", 174.6, 96.0, (0x9b6bff, 0x2b1b6b)),
    ]
    .into_iter()
    .map(|(title, root, bpm, colors)| Track {
        title: title.into(),
        artist: "Synthesized in cos".into(),
        source: Source::Synth(root, bpm),
        duration: Some(Duration::from_secs(SYNTH_SECS as u64)),
        colors,
    })
    .collect()
}

const SYNTH_SECS: f32 = 48.0;
const SYNTH_RATE: u32 = 22_050;

/// A gentle arpeggiated chord progression: sine voices with soft attack
/// and decay, and a low pad.
fn synthesize(root: f32, bpm: f32) -> Vec<f32> {
    let n = (SYNTH_SECS * SYNTH_RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    let beat = 60.0 / bpm;
    // I – vi – IV – V in semitones from the root.
    let chords: [[i32; 3]; 4] = [[0, 4, 7], [-3, 0, 4], [-7, -3, 0], [-5, -1, 2]];
    let semis = |s: i32| root * 2f32.powf(s as f32 / 12.0);
    let notes_per_chord = 8;
    let mut t0 = 0.0f32;
    let mut i = 0usize;
    while t0 < SYNTH_SECS {
        let chord = chords[(i / notes_per_chord) % 4];
        let step = i % notes_per_chord;
        let pattern = [0, 1, 2, 1, 0, 2, 1, 2];
        let octave = if step >= 4 { 12 } else { 0 };
        let f = semis(chord[pattern[step]] + 12 + octave);
        let start = (t0 * SYNTH_RATE as f32) as usize;
        let len = ((beat * 1.6) * SYNTH_RATE as f32) as usize;
        for k in 0..len {
            let idx = start + k;
            if idx >= n {
                break;
            }
            let tt = k as f32 / SYNTH_RATE as f32;
            let env = (tt / 0.01).min(1.0) * (-tt * 3.0).exp();
            let s = (std::f32::consts::TAU * f * tt).sin() + 0.25 * (std::f32::consts::TAU * f * 2.0 * tt).sin();
            out[idx] += 0.16 * env * s;
        }
        // A soft pad under each chord.
        if step == 0 {
            let len = ((beat * notes_per_chord as f32 / 2.0) * SYNTH_RATE as f32) as usize;
            for &c in &chord {
                let f = semis(c);
                for k in 0..len {
                    let idx = start + k;
                    if idx >= n {
                        break;
                    }
                    let tt = k as f32 / SYNTH_RATE as f32;
                    let total = len as f32 / SYNTH_RATE as f32;
                    let env = (tt / 0.4).min(1.0) * ((total - tt) / 0.6).clamp(0.0, 1.0);
                    out[idx] += 0.05 * env * (std::f32::consts::TAU * f * tt).sin();
                }
            }
        }
        t0 += beat / 2.0;
        i += 1;
    }
    // Fade the ends.
    let fade = SYNTH_RATE as usize * 2;
    for k in 0..fade.min(n) {
        let g = k as f32 / fade as f32;
        out[k] *= g;
        out[n - 1 - k] *= g;
    }
    out
}

fn scan(dir: &Path, depth: usize, out: &mut Vec<Track>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            if depth > 0 {
                scan(&path, depth - 1, out);
            }
            continue;
        }
        let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "mp3" | "m4a" | "aac" | "flac" | "ogg" | "oga" | "wav") {
            continue;
        }
        let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
        let artist = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .filter(|s| *s != "Music")
            .unwrap_or("Unknown Artist")
            .to_string();
        // Stable artwork colours from the name.
        let h = title.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let palette = [(0xff9a8b, 0xff6a88), (0x8ec5fc, 0xe0c3fc), (0x84fab0, 0x8fd3f4), (0xfccb90, 0xd57eeb), (0xa1c4fd, 0xc2e9fb)];
        out.push(Track { title, artist, source: Source::File(path), duration: None, colors: palette[h as usize % palette.len()] });
    }
}

pub fn library() -> Vec<Track> {
    let mut tracks = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        scan(&Path::new(&home).join("Music"), 4, &mut tracks);
    }
    tracks.extend(synth_tracks());
    tracks
}

/// The audio output and the playing track. `rodio`'s output stream must
/// stay alive while playing; it's created on first use.
#[derive(Default)]
pub struct MusicState {
    pub tracks: Vec<Track>,
    pub current: Option<usize>,
    pub now_playing: bool,
    pub error: Option<String>,
    output: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
    sink: Option<rodio::Sink>,
}

impl MusicState {
    pub fn new() -> Self {
        Self { tracks: library(), ..Default::default() }
    }

    pub fn playing(&self) -> bool {
        self.sink.as_ref().is_some_and(|s| !s.is_paused() && !s.empty())
    }

    pub fn position(&self) -> Duration {
        self.sink.as_ref().map(|s| s.get_pos()).unwrap_or_default()
    }

    pub fn track(&self) -> Option<&Track> {
        self.current.and_then(|i| self.tracks.get(i))
    }

    pub fn set_volume(&self, v: f32) {
        if let Some(s) = &self.sink {
            s.set_volume(v);
        }
    }

    fn play(&mut self, i: usize, volume: f32) {
        use rodio::Source as _;
        let Some(track) = self.tracks.get(i).cloned() else { return };
        self.error = None;
        if self.output.is_none() {
            match rodio::OutputStream::try_default() {
                Ok(o) => self.output = Some(o),
                Err(e) => {
                    self.error = Some(format!("No audio output: {e}"));
                    return;
                }
            }
        }
        let Some((_, handle)) = &self.output else { return };
        let sink = match rodio::Sink::try_new(handle) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(format!("Can't play audio: {e}"));
                return;
            }
        };
        sink.set_volume(volume);
        match &track.source {
            Source::File(path) => {
                let decoded = std::fs::File::open(path)
                    .map_err(|e| e.to_string())
                    .and_then(|f| rodio::Decoder::new(std::io::BufReader::new(f)).map_err(|e| e.to_string()));
                match decoded {
                    Ok(d) => {
                        if let Some(len) = d.total_duration() {
                            self.tracks[i].duration = Some(len);
                        }
                        sink.append(d);
                    }
                    Err(e) => {
                        self.error = Some(format!("Can't play {}: {e}", track.title));
                        return;
                    }
                }
            }
            Source::Synth(root, bpm) => {
                sink.append(rodio::buffer::SamplesBuffer::new(1, SYNTH_RATE, synthesize(*root, *bpm)));
            }
        }
        if let Some(old) = self.sink.replace(sink) {
            old.stop();
        }
        self.current = Some(i);
    }
}

impl App {
    pub fn music_update(&mut self, msg: MusicMsg) {
        let volume = self.volume;
        let music = &mut self.music;
        let n = music.tracks.len();
        match msg {
            MusicMsg::Play(i) => {
                music.play(i, volume);
                music.now_playing = true;
            }
            MusicMsg::Toggle => match &music.sink {
                Some(s) if !s.empty() => {
                    if s.is_paused() { s.play() } else { s.pause() }
                }
                _ if n > 0 => music.play(music.current.unwrap_or(0), volume),
                _ => {}
            },
            MusicMsg::Next if n > 0 => music.play(music.current.map_or(0, |c| (c + 1) % n), volume),
            MusicMsg::Prev if n > 0 => {
                // Like most players: restart the track unless it just began.
                if music.position() > Duration::from_secs(3) {
                    if let Some(s) = &music.sink {
                        let _ = s.try_seek(Duration::ZERO);
                    }
                } else {
                    music.play(music.current.map_or(0, |c| (c + n - 1) % n), volume);
                }
            }
            MusicMsg::Seek(f) => {
                if let (Some(s), Some(len)) = (&music.sink, music.track().and_then(|t| t.duration)) {
                    let _ = s.try_seek(len.mul_f32(f.clamp(0.0, 1.0)));
                }
            }
            MusicMsg::NowPlaying(on) => music.now_playing = on && music.current.is_some(),
            MusicMsg::Rescan => {
                let current = music.track().map(|t| t.title.clone());
                music.tracks = library();
                music.current = current.and_then(|t| music.tracks.iter().position(|x| x.title == t));
            }
            _ => {}
        }
    }

    /// Called every second: plays the next track when one ends.
    pub fn music_tick(&mut self) {
        let ended = self.music.current.is_some() && self.music.sink.as_ref().is_some_and(|s| s.empty());
        if ended {
            self.music_update(MusicMsg::Next);
        }
    }
}

// ---------------------------------------------------------------------------
// View

fn fmt(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// Square artwork: the track's gradient with a note glyph.
pub fn artwork<'a, M: 'a>(track: &Track, size: f32) -> Element<'a, M> {
    let (top, bottom) = (ios::hex(track.colors.0), ios::hex(track.colors.1));
    container(icons::icon(NOTE, Color::from_rgba(1.0, 1.0, 1.0, 0.85), size * 0.42))
        .center(Length::Fixed(size))
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(cosmic::iced::Background::Gradient(
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(2.4)).add_stop(0.0, top).add_stop(1.0, bottom).into(),
            )),
            border: Border { radius: (size * 0.08).into(), ..Default::default() },
            ..Default::default()
        }))
        .into()
}

pub const NOTE: &str = r#"<path d="M9 18.5V6l10-2.5v12"/><circle cx="6.5" cy="18.5" r="2.5" fill="COLOR"/><circle cx="16.5" cy="15.5" r="2.5" fill="COLOR"/>"#;
pub const PAUSE: &str = r#"<rect x="6" y="5" width="4" height="14" rx="1" fill="COLOR"/><rect x="14" y="5" width="4" height="14" rx="1" fill="COLOR"/>"#;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let music = &app.music;
    if music.now_playing {
        if let Some(track) = music.track() {
            return now_playing(app, track);
        }
    }
    let pink = ios::hex(0xfa2d48);
    let rows = music.tracks.iter().enumerate().fold(column![], |col, (i, tr)| {
        let on = music.current == Some(i);
        let r = ios::flat(
            row![
                artwork(tr, 48.0),
                column![
                    t(tr.title.clone(), 16.0, Weight::Medium, if on { pink } else { p.label }),
                    t(tr.artist.clone(), 13.0, Weight::Normal, p.secondary),
                ]
                .spacing(2)
                .width(Length::Fill),
                t(tr.duration.map(fmt).unwrap_or_default(), 13.0, Weight::Normal, p.secondary),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([6, 16]),
            Color::TRANSPARENT,
            p.cell_pressed,
            0.0,
            Message::Music(MusicMsg::Play(i)),
        )
        .padding(0)
        .width(Length::Fill);
        col.push(r)
    });
    let files = music.tracks.iter().filter(|t| matches!(t.source, Source::File(_))).count();
    let note = if files == 0 {
        "Add mp3, m4a, FLAC, Ogg or WAV files to ~/Music to see them here."
    } else {
        "Songs from ~/Music, plus a few synthesized pieces."
    };
    let mut page = column![
        row![
            container(t("Library", 34.0, Weight::Bold, p.label)).width(Length::Fill),
            ios::flat(t("Rescan", 17.0, Weight::Normal, pink), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Music(MusicMsg::Rescan)).padding([6, 8]),
        ]
        .align_y(Alignment::Center)
        .padding([52, 8, 4, 16]),
        container(t(note, 13.0, Weight::Normal, p.secondary)).padding([0, 16, 8, 16]),
    ];
    if let Some(e) = &music.error {
        page = page.push(container(t(e.clone(), 13.0, Weight::Normal, p.red)).padding([0, 16, 8, 16]));
    }
    page = page.push(widget::scrollable(rows).height(Length::Fill));
    if let Some(track) = music.track() {
        page = page.push(mini_player(app, track));
    }
    page.into()
}

fn mini_player<'a>(app: &'a App, track: &'a Track) -> Element<'a, Message> {
    let p = ios::palette(app);
    let bg = if p.dark { ios::hex(0x2c2c2e) } else { ios::hex(0xf2f2f5) };
    let ctl = |glyph: &'static str, msg: MusicMsg| -> Element<'a, Message> {
        ios::flat(container(icons::icon(glyph, p.label, 24.0)).center(Length::Fixed(40.0)), Color::TRANSPARENT, p.cell_pressed, 20.0, Message::Music(msg))
            .padding(0)
            .into()
    };
    let body = ios::flat(
        row![artwork(track, 44.0), t(track.title.clone(), 15.0, Weight::Medium, p.label)].spacing(10).align_y(Alignment::Center).width(Length::Fill),
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        8.0,
        Message::Music(MusicMsg::NowPlaying(true)),
    )
    .padding(0)
    .width(Length::Fill);
    container(
        container(
            row![body, ctl(if app.music.playing() { PAUSE } else { icons::PLAY }, MusicMsg::Toggle), ctl(icons::FORWARD, MusicMsg::Next)]
                .spacing(4)
                .align_y(Alignment::Center),
        )
        .padding([8, 10])
        .class(ios::solid(bg, 14.0)),
    )
    .padding([6, 10, 10, 10])
    .into()
}

fn now_playing<'a>(app: &'a App, track: &'a Track) -> Element<'a, Message> {
    let music = &app.music;
    let white = Color::WHITE;
    let dim = Color::from_rgba(1.0, 1.0, 1.0, 0.6);
    let pos = music.position();
    let len = track.duration.unwrap_or_default();
    let frac = if len.is_zero() { 0.0 } else { (pos.as_secs_f32() / len.as_secs_f32()).clamp(0.0, 1.0) };
    let ctl = |glyph: &'static str, size: f32, msg: MusicMsg| -> Element<'a, Message> {
        ios::flat(container(icons::icon(glyph, white, size)).center(Length::Fixed(size + 30.0)), Color::TRANSPARENT, Color::from_rgba(1.0, 1.0, 1.0, 0.12), (size + 30.0) / 2.0, Message::Music(msg))
            .padding(0)
            .into()
    };
    let bar = widget::slider(0.0..=1.0, frac, |f| Message::Music(MusicMsg::Seek(f))).step(0.001_f32);
    let (top, bottom) = (ios::hex(track.colors.0), ios::hex(track.colors.1));
    let darken = |c: Color| Color { r: c.r * 0.45, g: c.g * 0.45, b: c.b * 0.45, a: 1.0 };
    let (top, bottom) = (darken(top), darken(bottom));
    let grabber = ios::flat(
        container(container(widget::space::horizontal()).width(Length::Fixed(40.0)).height(Length::Fixed(5.0)).class(ios::solid(dim, 2.5)))
            .center_x(Length::Fill)
            .padding([10, 0]),
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
        Message::Music(MusicMsg::NowPlaying(false)),
    )
    .padding(0)
    .width(Length::Fill);
    container(
        column![
            widget::space::vertical().height(Length::Fixed(44.0)),
            grabber,
            container(artwork(track, 300.0)).center_x(Length::Fill).padding([24, 0]),
            column![t(track.title.clone(), 22.0, Weight::Bold, white), t(track.artist.clone(), 18.0, Weight::Normal, dim)].spacing(2),
            column![bar, row![t(fmt(pos), 12.0, Weight::Medium, dim), widget::space::horizontal(), t(format!("-{}", fmt(len.saturating_sub(pos))), 12.0, Weight::Medium, dim)]]
                .spacing(2),
            container(
                row![
                    ctl(icons::BACKWARD, 30.0, MusicMsg::Prev),
                    ctl(if music.playing() { PAUSE } else { icons::PLAY }, 44.0, MusicMsg::Toggle),
                    ctl(icons::FORWARD, 30.0, MusicMsg::Next),
                ]
                .spacing(30)
                .align_y(Alignment::Center),
            )
            .center_x(Length::Fill)
            .padding([12, 0]),
        ]
        .spacing(10)
        .padding([0, 28]),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .class(theme::Container::custom(move |_| container::Style {
        background: Some(cosmic::iced::Background::Gradient(
            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI)).add_stop(0.0, top).add_stop(1.0, bottom).into(),
        )),
        ..Default::default()
    }))
    .into()
}
