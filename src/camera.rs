//! Camera: a live viewfinder from the computer's camera (nokhwa:
//! AVFoundation on macOS, V4L2 on Linux) and a shutter that saves photos
//! to `~/Pictures/cos-mobile/`. Capture runs on its own thread while the
//! app is on screen. Built only with the `camera` cargo feature.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cosmic::iced::advanced::image as img;
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row};
use cosmic::{Element, theme};

use crate::apps::AppKind;
use crate::icons;
use crate::ios::t;
use crate::shell::{Anim, App, Message};

#[derive(Debug, Clone)]
pub enum CameraMsg {
    Shutter,
    Flip,
    /// Open the last photo in Photos.
    Review,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(not(feature = "camera"), allow(dead_code))]
pub enum Status {
    Off,
    Starting,
    Live,
    Failed(String),
}

/// What the capture thread shares with the UI.
#[derive(Default)]
struct Shared {
    /// Latest frame: (width, height, RGBA), already cropped to 3:4 and
    /// small enough for iced to upload synchronously.
    frame: Mutex<Option<(u32, u32, Vec<u8>)>>,
    status: Mutex<Option<Status>>,
    stop: AtomicBool,
}

pub struct CameraState {
    shared: Option<Arc<Shared>>,
    pub frame: Option<img::Handle>,
    raw: Option<(u32, u32, Vec<u8>)>,
    pub status: Status,
    pub device: u32,
    pub last_photo: Option<(img::Handle, PathBuf)>,
    /// White flash after the shutter.
    pub flash: Anim,
    pub message: Option<String>,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            shared: None,
            frame: None,
            raw: None,
            status: Status::Off,
            device: 0,
            last_photo: None,
            flash: Anim::at(0.0),
            message: None,
        }
    }
}

impl CameraState {
    pub fn running(&self) -> bool {
        self.shared.is_some()
    }

    fn start(&mut self) {
        if self.shared.is_some() {
            return;
        }
        let shared = Arc::new(Shared::default());
        self.shared = Some(shared.clone());
        self.status = Status::Starting;
        self.frame = None;
        let device = self.device;
        std::thread::spawn(move || capture(shared, device));
    }

    fn stop(&mut self) {
        if let Some(s) = self.shared.take() {
            s.stop.store(true, Ordering::Relaxed);
        }
        self.status = Status::Off;
        self.frame = None;
    }

    /// Pulls the newest frame from the capture thread.
    fn poll(&mut self) {
        let Some(shared) = &self.shared else { return };
        if let Some(s) = shared.status.lock().unwrap().take() {
            self.status = s;
        }
        if let Some((w, h, rgba)) = shared.frame.lock().unwrap().take() {
            self.frame = Some(img::Handle::from_rgba(w, h, rgba.clone()));
            self.raw = Some((w, h, rgba));
        }
        if matches!(self.status, Status::Failed(_)) {
            self.shared = None;
        }
    }
}

#[cfg(feature = "camera")]
fn capture(shared: Arc<Shared>, device: u32) {
    use nokhwa::pixel_format::RgbAFormat;
    use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};

    let set = |s: Status| *shared.status.lock().unwrap() = Some(s);

    // macOS: ask for camera permission first (the system shows a prompt
    // the first time) and wait for the answer.
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        nokhwa::nokhwa_initialize(move |granted| {
            let _ = tx.send(granted);
        });
        match rx.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(true) => {}
            _ => {
                set(Status::Failed(
                    "Camera access isn't allowed. Turn it on for this app (or your terminal) in System Settings › Privacy & Security › Camera.".into(),
                ));
                return;
            }
        }
    }

    let format = RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut cam = match nokhwa::Camera::new(CameraIndex::Index(device), format) {
        Ok(c) => c,
        Err(e) => {
            set(Status::Failed(format!("No camera found ({e}).")));
            return;
        }
    };
    if let Err(e) = cam.open_stream() {
        set(Status::Failed(format!("Couldn't start the camera: {e}")));
        return;
    }
    let mut live = false;
    while !shared.stop.load(Ordering::Relaxed) {
        let frame = match cam.frame().and_then(|b| b.decode_image::<RgbAFormat>()) {
            Ok(f) => f,
            Err(e) => {
                set(Status::Failed(format!("Camera error: {e}")));
                break;
            }
        };
        let (w, h) = (frame.width(), frame.height());
        *shared.frame.lock().unwrap() = Some(viewfinder(w, h, frame.as_raw()));
        if !live {
            live = true;
            set(Status::Live);
        }
    }
    let _ = cam.stop_stream();
}

#[cfg(not(feature = "camera"))]
fn capture(shared: Arc<Shared>, _device: u32) {
    *shared.status.lock().unwrap() = Some(Status::Failed(
        "This build doesn't include camera support. Rebuild with the `camera` feature.".into(),
    ));
}

/// Crops a frame to a centred 3:4 portrait, mirrors it like a selfie
/// camera, and halves it until it's under 2 MB (so iced uploads it in the
/// same frame instead of on a worker thread, which would flicker).
#[cfg_attr(not(feature = "camera"), allow(dead_code))]
fn viewfinder(w: u32, h: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (cw, ch) = if w * 4 > h * 3 { (h * 3 / 4, h) } else { (w, w * 4 / 3) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let mut step = 1;
    while (cw / step) * (ch / step) * 4 > 1_900_000 {
        step += 1;
    }
    let (ow, oh) = (cw / step, ch / step);
    let mut out = Vec::with_capacity((ow * oh * 4) as usize);
    for y in 0..oh {
        let sy = y0 + y * step;
        for x in 0..ow {
            let sx = x0 + cw - 1 - x * step;
            let i = ((sy * w + sx) * 4) as usize;
            out.extend_from_slice(&[rgba[i], rgba[i + 1], rgba[i + 2], 255]);
        }
    }
    (ow, oh, out)
}

/// Writes a PNG (uncompressed deflate; no extra dependency needed).
fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn adler(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    let mut raw = Vec::with_capacity((h * (w * 4 + 1)) as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w as usize * 4..(y + 1) * w as usize * 4]);
    }
    // zlib stream of stored (uncompressed) deflate blocks.
    let mut z = vec![0x78, 0x01];
    for (i, chunk) in raw.chunks(65_535).enumerate() {
        let last = (i + 1) * 65_535 >= raw.len();
        z.push(last as u8);
        let len = chunk.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(chunk);
    }
    z.extend_from_slice(&adler(&raw).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        png.extend_from_slice(&body);
        png.extend_from_slice(&crc(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, png)
}

impl App {
    fn camera_visible(&self) -> bool {
        self.current_app() == Some(AppKind::Camera)
            && (self.desktop() || matches!(self.mode(), crate::shell::Mode::App))
            && !self.locked
    }

    /// The Camera is on screen but capture hasn't started yet.
    pub fn camera_wants_start(&self) -> bool {
        self.camera_visible() && !self.camera.running() && self.camera.status == Status::Off
    }

    /// Whether the camera needs per-frame redraws.
    pub fn camera_animating(&self) -> bool {
        self.camera.running() || self.camera.flash.moving()
    }

    /// Called every frame and tick: starts/stops capture with visibility
    /// and pulls new frames.
    pub fn camera_frame(&mut self) {
        let visible = self.camera_visible();
        if visible && !self.camera.running() && !matches!(self.camera.status, Status::Failed(_)) {
            self.camera.start();
        } else if !visible && self.camera.running() {
            self.camera.stop();
        }
        if !visible && matches!(self.camera.status, Status::Failed(_)) {
            // Try again next time the app opens.
            self.camera.status = Status::Off;
        }
        self.camera.poll();
    }

    pub fn camera_update(&mut self, msg: CameraMsg) {
        let cam = &mut self.camera;
        match msg {
            CameraMsg::Shutter => {
                let Some((w, h, rgba)) = cam.raw.clone() else { return };
                cam.flash.set(1.0);
                cam.flash.to(0.0);
                let Some(home) = std::env::var_os("HOME") else { return };
                let dir = std::path::Path::new(&home).join("Pictures/cos-mobile");
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(chrono::Local::now().format("IMG_%Y%m%d_%H%M%S.png").to_string());
                match write_png(&path, w, h, &rgba) {
                    Ok(()) => {
                        cam.message = Some(format!("Saved to ~/Pictures/cos-mobile/{}", path.file_name().unwrap_or_default().to_string_lossy()));
                        cam.last_photo = Some((img::Handle::from_rgba(w, h, rgba), path));
                    }
                    Err(e) => cam.message = Some(format!("Couldn't save the photo: {e}")),
                }
            }
            CameraMsg::Flip => {
                cam.device = (cam.device + 1) % 4;
                cam.stop();
                cam.message = Some(format!("Camera {}", cam.device + 1));
            }
            CameraMsg::Review => {
                if let Some((handle, _)) = &cam.last_photo {
                    self.apps.photo = handle.clone();
                    self.launch(AppKind::Photos);
                }
            }
        }
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let cam = &app.camera;
    let white = Color::WHITE;
    let yellow = crate::ios::hex(0xffd60a);
    let finder: Element<'_, Message> = match (&cam.frame, &cam.status) {
        (Some(h), _) => widget::image(h.clone()).width(Length::Fill).height(Length::Fill).content_fit(cosmic::iced::ContentFit::Cover).into(),
        (None, Status::Failed(e)) => container(
            column![icons::icon(icons::CAMERA, Color::from_rgba(1.0, 1.0, 1.0, 0.6), 44.0), t(e.clone(), 14.0, Weight::Normal, white)]
                .spacing(12)
                .align_x(Alignment::Center)
                .max_width(280.0),
        )
        .center(Length::Fill)
        .into(),
        _ => container(t("Starting camera…", 14.0, Weight::Normal, Color::from_rgba(1.0, 1.0, 1.0, 0.7))).center(Length::Fill).into(),
    };
    // A white flash over the viewfinder after the shutter.
    let flash = cam.flash.v.clamp(0.0, 1.0);
    let finder = cosmic::iced::widget::stack![
        finder,
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fill).class(crate::ios::solid(Color::from_rgba(1.0, 1.0, 1.0, flash * 0.9), 0.0)),
    ];
    let thumb: Element<'_, Message> = match &cam.last_photo {
        Some((h, _)) => crate::ios::flat(
            container(widget::image(h.clone()).width(Length::Fixed(48.0)).height(Length::Fixed(48.0)).content_fit(cosmic::iced::ContentFit::Cover)).clip(true),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            8.0,
            Message::Camera(CameraMsg::Review),
        )
        .padding(0)
        .into(),
        None => container(widget::space::horizontal()).width(Length::Fixed(48.0)).height(Length::Fixed(48.0)).class(crate::ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.12), 8.0)).into(),
    };
    let shutter = crate::ios::flat(
        container(container(widget::space::horizontal()).width(Length::Fixed(60.0)).height(Length::Fixed(60.0)).class(crate::ios::solid(white, 30.0)))
            .center(Length::Fixed(76.0))
            .class(theme::Container::custom(|_| container::Style {
                border: Border { radius: 38.0.into(), width: 4.0, color: Color::WHITE },
                ..Default::default()
            })),
        Color::TRANSPARENT,
        Color::from_rgba(1.0, 1.0, 1.0, 0.2),
        38.0,
        Message::Camera(CameraMsg::Shutter),
    )
    .padding(0);
    let flip = crate::ios::flat(
        container(icons::icon(FLIP, white, 26.0)).center(Length::Fixed(48.0)),
        Color::from_rgba(1.0, 1.0, 1.0, 0.15),
        Color::from_rgba(1.0, 1.0, 1.0, 0.3),
        24.0,
        Message::Camera(CameraMsg::Flip),
    )
    .padding(0);
    let message = cam.message.clone().unwrap_or_default();
    column![
        widget::space::vertical().height(Length::Fixed(54.0)),
        container(t(message, 12.0, Weight::Medium, Color::from_rgba(1.0, 1.0, 1.0, 0.75))).center_x(Length::Fill).height(Length::Fixed(24.0)),
        container(finder).width(Length::Fill).height(Length::Fill).clip(true),
        container(t("PHOTO", 13.0, Weight::Semibold, yellow)).center_x(Length::Fill).padding([10, 0]),
        row![container(thumb).center_x(Length::Fill), container(shutter).center_x(Length::Fill), container(flip).center_x(Length::Fill)]
            .align_y(Alignment::Center)
            .padding([4, 10, 30, 10]),
    ]
    .into()
}

const FLIP: &str = r#"<path d="M4 9.5a2 2 0 0 1 2-2h2l1.5-2h5L16 7.5h2a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><path d="M9 13.5a3 3 0 0 1 5.2-2M15 12.5a3 3 0 0 1-5.2 2"/>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewfinder_crops_to_portrait_under_2mb() {
        let (w, h) = (1280u32, 720u32);
        let rgba: Vec<u8> = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let (ow, oh, out) = viewfinder(w, h, &rgba);
        assert_eq!((ow, oh), (540, 720));
        assert_eq!(out.len(), (ow * oh * 4) as usize);
        let (fw, fh) = (1920u32, 1080u32);
        let big = vec![0u8; (fw * fh * 4) as usize];
        let (bw, bh, b) = viewfinder(fw, fh, &big);
        assert!(b.len() < 1_900_000 && bw * 4 == bh * 3, "{bw}x{bh}");
    }

    #[test]
    fn png_is_valid() {
        let (w, h) = (300u32, 400u32);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, (i / 256 % 256) as u8, 128, 255]).collect();
        let path = std::env::temp_dir().join(format!("cos-camera-test-{}.png", std::process::id()));
        write_png(&path, w, h, &rgba).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&bytes[16..24], &[0, 0, 1, 44, 0, 0, 1, 144]); // 300 × 400
        if let Ok(keep) = std::env::var("COS_KEEP_PNG") {
            std::fs::copy(&path, keep).unwrap();
        }
        let _ = std::fs::remove_file(path);
    }
}
