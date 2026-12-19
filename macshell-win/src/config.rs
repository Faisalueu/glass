use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone)]
pub struct Pin {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Apps pinned to the dock, in order.
    pub pinned: Vec<Pin>,
    /// Auto-hide the Windows taskbar so the dock replaces it.
    pub hide_taskbar: bool,
    /// Show the desktop widgets (player, clock, calendar).
    pub widgets: bool,
    /// Acrylic blur on the bar, dock and Spotlight. Turn off on weak GPUs.
    pub glass: bool,
    pub clock_24h: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pinned: default_pins(),
            hide_taskbar: true,
            widgets: true,
            glass: true,
            clock_24h: false,
        }
    }
}

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}

fn default_pins() -> Vec<Pin> {
    let la = env("LOCALAPPDATA");
    let ad = env("APPDATA");
    let candidates: Vec<(&str, String)> = vec![
        ("Files", "C:\\Windows\\explorer.exe".into()),
        ("Edge", "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe".into()),
        ("Chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".into()),
        ("Firefox", "C:\\Program Files\\Mozilla Firefox\\firefox.exe".into()),
        ("Spotify", format!("{ad}\\Spotify\\Spotify.exe")),
        ("Notepad", "C:\\Windows\\System32\\notepad.exe".into()),
        ("Terminal", format!("{la}\\Microsoft\\WindowsApps\\wt.exe")),
    ];
    candidates
        .into_iter()
        .filter(|(_, p)| Path::new(p).exists())
        .map(|(n, p)| Pin { name: n.into(), path: p })
        .collect()
}

pub fn load() -> Config {
    let p = crate::sys::data_dir().join("config.json");
    match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => {
            let c = Config::default();
            let _ = std::fs::write(&p, serde_json::to_string_pretty(&c).unwrap_or_default());
            c
        }
    }
}
