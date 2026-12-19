//! Reads "now playing" from Windows (System Media Transport Controls).
//! Works with Spotify and any other player that reports to Windows.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::core::Interface;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Props,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IInputStream, IRandomAccessStream};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

#[derive(Default)]
pub struct Shared {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos: f32,
    pub dur: f32,
    pub stamp: Option<Instant>,
    pub art: Option<egui::ColorImage>, // set by worker, taken by UI
}

pub enum Cmd {
    PlayPause,
    Next,
    Prev,
}

pub struct Media {
    pub shared: Arc<Mutex<Shared>>,
    pub tx: Sender<Cmd>,
}

impl Media {
    pub fn new(ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        {
            let shared = shared.clone();
            std::thread::spawn(move || worker(shared, rx, ctx));
        }
        Self { shared, tx }
    }
}

fn pick_session(mgr: &Manager) -> Option<Session> {
    // Prefer Spotify, otherwise whatever Windows says is current.
    if let Ok(list) = mgr.GetSessions() {
        for s in list {
            if let Ok(id) = s.SourceAppUserModelId() {
                if id.to_string().to_lowercase().contains("spotify") {
                    return Some(s);
                }
            }
        }
    }
    mgr.GetCurrentSession().ok()
}

fn load_art(props: &Props) -> Option<egui::ColorImage> {
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let rs: IRandomAccessStream = stream.cast().ok()?;
    let size = rs.Size().ok()? as u32;
    if size == 0 {
        return None;
    }
    let input: IInputStream = stream.cast().ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;

    let img = image::load_from_memory(&buf).ok()?.thumbnail(256, 256).to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    ))
}

fn worker(shared: Arc<Mutex<Shared>>, rx: Receiver<Cmd>, ctx: egui::Context) {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let mut mgr: Option<Manager> = None;
    let mut last_key = String::new();
    let mut art_ok = false;

    loop {
        // React to button presses immediately, otherwise refresh every second.
        match rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(cmd) => {
                if let Some(s) = mgr.as_ref().and_then(pick_session) {
                    let _ = match cmd {
                        Cmd::PlayPause => s.TryTogglePlayPauseAsync().and_then(|o| o.get()),
                        Cmd::Next => s.TrySkipNextAsync().and_then(|o| o.get()),
                        Cmd::Prev => s.TrySkipPreviousAsync().and_then(|o| o.get()),
                    };
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }

        if mgr.is_none() {
            mgr = Manager::RequestAsync().ok().and_then(|op| op.get().ok());
        }

        let Some(session) = mgr.as_ref().and_then(pick_session) else {
            let mut s = shared.lock().unwrap();
            if s.has_session {
                *s = Shared::default();
                ctx.request_repaint();
            }
            last_key.clear();
            art_ok = false;
            continue;
        };

        let Some(props) = session
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|o| o.get().ok())
        else {
            continue;
        };

        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();

        let key = format!("{title}\u{1}{artist}");
        if key != last_key {
            last_key = key;
            art_ok = false;
        }

        // Spotify sometimes sets the cover a moment after the title: retry until we get it.
        let mut new_art = None;
        if !art_ok {
            if let Some(img) = load_art(&props) {
                new_art = Some(img);
                art_ok = true;
            }
        }

        let (pos, dur) = session
            .GetTimelineProperties()
            .ok()
            .map(|t| {
                let p = t.Position().map(|d| d.Duration).unwrap_or(0) as f32 / 1e7;
                let e = t.EndTime().map(|d| d.Duration).unwrap_or(0) as f32 / 1e7;
                (p, e)
            })
            .unwrap_or((0.0, 0.0));

        let playing = session
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .map(|s| s == Status::Playing)
            .unwrap_or(false);

        {
            let mut s = shared.lock().unwrap();
            s.has_session = true;
            s.title = title;
            s.artist = artist;
            s.playing = playing;
            s.pos = pos;
            s.dur = dur;
            s.stamp = Some(Instant::now());
            if new_art.is_some() {
                s.art = new_art;
            }
        }
        ctx.request_repaint();
    }
}
