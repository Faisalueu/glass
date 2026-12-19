// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod media;
mod spotlight;
mod sys;
mod widgets;

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Rect, Rounding, Stroke, ViewportBuilder,
    ViewportCommand, ViewportId, WindowLevel,
};

use config::Config;
use media::Media;
use spotlight::Entry;

const BAR_H: f32 = 28.0;
const DOCK_H: f32 = 76.0;
const DOCK_MARGIN: f32 = 10.0;
const ICON: f32 = 48.0;
const GAP: f32 = 10.0;
const WIDGET_W: f32 = 380.0;
const SPOT_W: f32 = 640.0;

const BAR_TINT: u32 = 0x9020_1E1E; // 0xAABBGGRR
const DOCK_TINT: u32 = 0x8026_2222;
const SPOT_TINT: u32 = 0xB026_2222;

// ---------------------------------------------------------------------------

#[derive(Default, Clone)]
struct Snap {
    wins: Vec<sys::WinInfo>,
    fg: String,
}

struct DockItem {
    name: String,
    path: String,
    hwnd: Option<isize>,
}

#[derive(Clone)]
enum Row {
    App { name: String, path: String },
    Calc(String),
    Web(String),
}

struct App {
    cfg: Config,
    media: Media,
    view: widgets::PlayerView,
    index: Arc<Mutex<Vec<Entry>>>,
    snap: Arc<Mutex<Snap>>,
    hot_rx: Receiver<u32>,
    mon: Option<egui::Vec2>,
    glassed: Vec<&'static str>,
    icons: HashMap<String, Option<egui::TextureHandle>>,
    dock_key: (f32, f32),
    wid_key: (f32, f32),
    spot_open: bool,
    spot_frames: u32,
    spot_focus: bool,
    query: String,
    sel: usize,
}

fn base(title: &str) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_active(false)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        let ctx = cc.egui_ctx.clone();
        setup_fonts(&ctx);

        let media = Media::new(ctx.clone());

        // Global hotkeys -> channel
        let (tx, rx) = mpsc::channel::<u32>();
        {
            let c = ctx.clone();
            sys::spawn_hotkeys(Box::new(move |id| {
                let _ = tx.send(id);
                c.request_repaint();
            }));
        }

        // Spotlight index, built in the background
        let index: Arc<Mutex<Vec<Entry>>> = Arc::new(Mutex::new(Vec::new()));
        {
            let index = index.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let v = spotlight::build_index();
                *index.lock().unwrap() = v;
                c.request_repaint();
            });
        }

        // Poll open windows + foreground app (cheap, every 0.8 s)
        let snap = Arc::new(Mutex::new(Snap { wins: vec![], fg: "Desktop".into() }));
        {
            let snap = snap.clone();
            let c = ctx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(800));
                let wins = sys::list_windows();
                let fg = sys::foreground_app();
                let mut changed = false;
                {
                    let mut s = snap.lock().unwrap();
                    if s.wins != wins {
                        s.wins = wins;
                        changed = true;
                    }
                    if let Some(f) = fg {
                        if s.fg != f {
                            s.fg = f;
                            changed = true;
                        }
                    }
                }
                if changed {
                    c.request_repaint();
                }
            });
        }

        Self {
            cfg,
            media,
            view: widgets::PlayerView::default(),
            index,
            snap,
            hot_rx: rx,
            mon: None,
            glassed: vec![],
            icons: HashMap::new(),
            dock_key: (0.0, 0.0),
            wid_key: (0.0, 0.0),
            spot_open: false,
            spot_frames: 0,
            spot_focus: false,
            query: String::new(),
            sel: 0,
        }
    }

    fn ensure_glass(&mut self, title: &'static str, tint: u32, round: bool) {
        if !self.cfg.glass || self.glassed.contains(&title) {
            return;
        }
        if sys::glass(title, tint, round) {
            self.glassed.push(title);
        }
    }

    fn open_spot(&mut self) {
        self.spot_open = true;
        self.spot_frames = 0;
        self.spot_focus = true;
        self.query.clear();
        self.sel = 0;
    }

    fn close_spot(&mut self) {
        self.spot_open = false;
        self.glassed.retain(|t| *t != "macshell-spot");
    }

    fn icon_tex(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureId> {
        let key = path.to_lowercase();
        if !self.icons.contains_key(&key) {
            let tex = sys::icon_rgba(path).map(|(w, h, b)| {
                ctx.load_texture(
                    format!("icon-{key}"),
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &b),
                    egui::TextureOptions::LINEAR,
                )
            });
            self.icons.insert(key.clone(), tex);
        }
        self.icons.get(&key).and_then(|t| t.as_ref()).map(|t| t.id())
    }

    // -----------------------------------------------------------------------
    // Menu bar (root window)
    // -----------------------------------------------------------------------

    fn bar(&mut self, ctx: &egui::Context, t: &sys::LocalTime) {
        let fg = self.snap.lock().unwrap().fg.clone();
        let fill = Color32::from_rgba_unmultiplied(18, 18, 22, if self.cfg.glass { 60 } else { 235 });
        let mut open_search = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(fill))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let cy = r.center().y;
                let p = ui.painter().clone();

                p.text(
                    pos2(r.min.x + 16.0, cy),
                    Align2::LEFT_CENTER,
                    &fg,
                    FontId::proportional(14.0),
                    Color32::WHITE,
                );

                // Right side, from the edge inwards
                let mut x = r.max.x - 16.0;
                let clock = widgets::bar_clock(t, self.cfg.clock_24h);
                let rc = p.text(
                    pos2(x, cy),
                    Align2::RIGHT_CENTER,
                    clock,
                    FontId::proportional(13.5),
                    Color32::WHITE,
                );
                x = rc.min.x - 18.0;

                if let Some((pct, charging)) = sys::battery() {
                    let rt = p.text(
                        pos2(x, cy),
                        Align2::RIGHT_CENTER,
                        format!("{pct}%"),
                        FontId::proportional(12.5),
                        Color32::from_gray(225),
                    );
                    x = rt.min.x - 6.0;
                    let body = Rect::from_min_size(pos2(x - 24.0, cy - 5.5), vec2(22.0, 11.0));
                    p.rect_stroke(body, Rounding::same(3.0), Stroke::new(1.0, Color32::from_gray(190)));
                    let col = if charging {
                        Color32::from_rgb(48, 209, 88)
                    } else if pct <= 15 {
                        Color32::from_rgb(255, 69, 58)
                    } else {
                        Color32::from_gray(235)
                    };
                    let fillr = Rect::from_min_size(
                        body.min + vec2(2.0, 2.0),
                        vec2(18.0 * (pct as f32 / 100.0), 7.0),
                    );
                    p.rect_filled(fillr, Rounding::same(1.5), col);
                    p.rect_filled(
                        Rect::from_min_size(pos2(body.max.x + 1.0, cy - 2.0), vec2(2.0, 4.0)),
                        Rounding::same(1.0),
                        Color32::from_gray(190),
                    );
                    x = body.min.x - 18.0;
                }

                // Search (magnifier) -> opens Spotlight
                let c = pos2(x - 8.0, cy - 1.0);
                p.circle_stroke(c, 5.0, Stroke::new(1.6, Color32::WHITE));
                p.line_segment(
                    [c + vec2(3.6, 3.6), c + vec2(8.0, 8.0)],
                    Stroke::new(1.8, Color32::WHITE),
                );
                let hit = Rect::from_center_size(pos2(x - 4.0, cy), vec2(30.0, r.height()));
                let resp = ui
                    .interact(hit, egui::Id::new("bar-search"), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    open_search = true;
                }
            });

        if open_search {
            self.open_spot();
        }
    }

    // -----------------------------------------------------------------------
    // Dock
    // -----------------------------------------------------------------------

    fn dock_items(&self) -> (Vec<DockItem>, usize) {
        let snap = self.snap.lock().unwrap().clone();
        let mut v: Vec<DockItem> = Vec::new();
        for p in &self.cfg.pinned {
            let hw = snap
                .wins
                .iter()
                .find(|w| w.exe.eq_ignore_ascii_case(&p.path))
                .map(|w| w.hwnd);
            v.push(DockItem { name: p.name.clone(), path: p.path.clone(), hwnd: hw });
        }
        let npin = v.len();
        let mut seen: Vec<String> = Vec::new();
        for w in &snap.wins {
            if self.cfg.pinned.iter().any(|p| p.path.eq_ignore_ascii_case(&w.exe)) {
                continue;
            }
            let k = w.exe.to_lowercase();
            if seen.contains(&k) {
                continue;
            }
            seen.push(k);
            v.push(DockItem { name: sys::stem(&w.exe), path: w.exe.clone(), hwnd: Some(w.hwnd) });
        }
        (v, npin)
    }

    fn dock(&mut self, ctx: &egui::Context, mon: egui::Vec2) {
        let (items, npin) = self.dock_items();
        let sep = if items.len() > npin && npin > 0 { 18.0 } else { 0.0 };
        let n = items.len() as f32;
        let w = (24.0 + n * ICON + (n - 1.0).max(0.0) * GAP + sep).max(80.0);
        let x = (mon.x - w) / 2.0;
        let y = mon.y - DOCK_H - DOCK_MARGIN;
        let id = ViewportId::from_hash_of("dock");

        let key = (w, mon.y);
        if self.dock_key != key {
            self.dock_key = key;
            ctx.send_viewport_cmd_to(id, ViewportCommand::InnerSize(vec2(w, DOCK_H)));
            ctx.send_viewport_cmd_to(id, ViewportCommand::OuterPosition(pos2(x, y)));
        }

        let builder = base("macshell-dock")
            .with_inner_size([w, DOCK_H])
            .with_position([x, y])
            .with_window_level(WindowLevel::AlwaysOnTop);
        let rad = if self.cfg.glass { 8.0 } else { 20.0 };
        let fill = Color32::from_rgba_unmultiplied(24, 24, 28, if self.cfg.glass { 70 } else { 225 });

        ctx.show_viewport_immediate(id, builder, |ctx, _| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(30)))
                        .rounding(Rounding::same(rad)),
                )
                .show(ctx, |ui| {
                    if sep > 0.0 {
                        let sx = 12.0 + npin as f32 * (ICON + GAP) - GAP / 2.0 + sep / 2.0;
                        ui.painter().line_segment(
                            [pos2(sx, 16.0), pos2(sx, 56.0)],
                            Stroke::new(1.0, Color32::from_white_alpha(50)),
                        );
                    }
                    for (i, it) in items.iter().enumerate() {
                        let ix = 12.0 + i as f32 * (ICON + GAP) + if i >= npin { sep } else { 0.0 };
                        let rect = Rect::from_min_size(pos2(ix, 10.0), vec2(ICON, ICON));
                        let resp = ui
                            .interact(rect, egui::Id::new(("dock", i)), egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);

                        let r = if resp.hovered() {
                            Rect::from_min_size(rect.min - vec2(3.0, 6.0), vec2(ICON + 6.0, ICON + 6.0))
                        } else {
                            rect
                        };
                        match self.icon_tex(ui.ctx(), &it.path) {
                            Some(tid) => {
                                ui.painter().image(
                                    tid,
                                    r,
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                ui.painter().rect_filled(r, Rounding::same(11.0), Color32::from_gray(70));
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    it.name.chars().next().unwrap_or('?'),
                                    FontId::proportional(24.0),
                                    Color32::WHITE,
                                );
                            }
                        }
                        if it.hwnd.is_some() {
                            ui.painter().circle_filled(
                                pos2(rect.center().x, rect.max.y + 9.0),
                                2.2,
                                Color32::from_gray(225),
                            );
                        }
                        if resp.clicked() {
                            match it.hwnd {
                                Some(h) => sys::activate(h),
                                None => sys::launch(&it.path),
                            }
                        }
                    }
                });
        });
    }

    // -----------------------------------------------------------------------
    // Widgets (player, clock, calendar)
    // -----------------------------------------------------------------------

    fn widgets_vp(&mut self, ctx: &egui::Context, mon: egui::Vec2, t: &sys::LocalTime) {
        let x = mon.x - WIDGET_W - 20.0;
        let y = BAR_H + 16.0;
        let id = ViewportId::from_hash_of("widgets");
        if self.wid_key != (mon.x, mon.y) {
            self.wid_key = (mon.x, mon.y);
            ctx.send_viewport_cmd_to(id, ViewportCommand::OuterPosition(pos2(x, y)));
        }
        let builder = base("macshell-widgets")
            .with_inner_size([WIDGET_W, widgets::TOTAL_H])
            .with_position([x, y])
            .with_window_level(WindowLevel::AlwaysOnBottom);
        let h24 = self.cfg.clock_24h;

        ctx.show_viewport_immediate(id, builder, |ctx, _| {
            egui::CentralPanel::default()
                .frame(egui::Frame::none())
                .show(ctx, |ui| {
                    widgets::draw(ui, &self.media, &mut self.view, t, h24);
                });
        });
    }

    // -----------------------------------------------------------------------
    // Spotlight
    // -----------------------------------------------------------------------

    fn run_row(&mut self, ctx: &egui::Context, row: &Row) {
        match row {
            Row::App { path, .. } => sys::launch(path),
            Row::Calc(r) => ctx.copy_text(r.clone()),
            Row::Web(q) => sys::launch(&format!(
                "https://www.google.com/search?q={}",
                spotlight::urlenc(q)
            )),
        }
    }

    fn spotlight(&mut self, ctx: &egui::Context, mon: egui::Vec2) {
        let q = self.query.trim().to_string();
        let mut rows: Vec<Row> = Vec::new();
        if let Some(r) = spotlight::calc_str(&q) {
            rows.push(Row::Calc(r));
        }
        {
            let idx = self.index.lock().unwrap();
            for i in spotlight::search(&idx, &q) {
                rows.push(Row::App { name: idx[i].name.clone(), path: idx[i].path.clone() });
            }
        }
        if !q.is_empty() {
            rows.push(Row::Web(q.clone()));
        }
        if self.sel >= rows.len() {
            self.sel = rows.len().saturating_sub(1);
        }

        let height = 64.0 + if rows.is_empty() { 0.0 } else { rows.len() as f32 * 46.0 + 12.0 };
        let id = ViewportId::from_hash_of("spot");
        let builder = base("macshell-spot")
            .with_active(true)
            .with_inner_size([SPOT_W, height])
            .with_position([(mon.x - SPOT_W) / 2.0, mon.y * 0.2])
            .with_window_level(WindowLevel::AlwaysOnTop);
        ctx.send_viewport_cmd_to(id, ViewportCommand::InnerSize(vec2(SPOT_W, height)));

        let rad = if self.cfg.glass { 8.0 } else { 20.0 };
        let fill = Color32::from_rgba_unmultiplied(24, 24, 28, if self.cfg.glass { 70 } else { 245 });
        let mut run: Option<usize> = None;
        let mut close = false;

        ctx.show_viewport_immediate(id, builder, |ctx, _| {
            self.spot_frames += 1;
            if self.spot_frames == 1 {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            let n = rows.len();
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) && n > 0 {
                self.sel = (self.sel + 1) % n;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) && n > 0 {
                self.sel = (self.sel + n - 1) % n;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) && n > 0 {
                run = Some(self.sel);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) {
                close = true;
            }
            if self.spot_frames > 8 && ctx.input(|i| i.viewport().focused) == Some(false) {
                close = true;
            }

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(30)))
                        .rounding(Rounding::same(rad)),
                )
                .show(ctx, |ui| {
                    let full = ui.max_rect();
                    let edit_rect = Rect::from_min_size(
                        full.min + vec2(20.0, 12.0),
                        vec2(full.width() - 40.0, 40.0),
                    );
                    let resp = ui.put(
                        edit_rect,
                        egui::TextEdit::singleline(&mut self.query)
                            .frame(false)
                            .font(FontId::proportional(24.0))
                            .text_color(Color32::WHITE)
                            .hint_text("Spotlight Search")
                            .desired_width(f32::INFINITY),
                    );
                    if self.spot_focus {
                        resp.request_focus();
                        self.spot_focus = false;
                    }

                    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                    for (k, row) in rows.iter().enumerate() {
                        let rr = Rect::from_min_size(
                            pos2(full.min.x + 8.0, full.min.y + 70.0 + k as f32 * 46.0),
                            vec2(full.width() - 16.0, 42.0),
                        );
                        let r = ui.interact(rr, egui::Id::new(("spot-row", k)), egui::Sense::click());
                        if r.hovered() && moved {
                            self.sel = k;
                        }
                        if k == self.sel {
                            ui.painter().rect_filled(
                                rr,
                                Rounding::same(10.0),
                                Color32::from_rgba_unmultiplied(10, 132, 255, 210),
                            );
                        }
                        let icon_rect = Rect::from_min_size(rr.min + vec2(10.0, 7.0), vec2(28.0, 28.0));
                        let text_pos = pos2(rr.min.x + 52.0, rr.center().y);
                        match row {
                            Row::App { name, path } => {
                                if let Some(tid) = self.icon_tex(ui.ctx(), path) {
                                    ui.painter().image(
                                        tid,
                                        icon_rect,
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }
                                ui.painter().text(
                                    text_pos,
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(17.0),
                                    Color32::WHITE,
                                );
                            }
                            Row::Calc(res) => {
                                ui.painter().text(
                                    icon_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "=",
                                    FontId::proportional(22.0),
                                    Color32::WHITE,
                                );
                                ui.painter().text(
                                    text_pos,
                                    Align2::LEFT_CENTER,
                                    res,
                                    FontId::proportional(19.0),
                                    Color32::WHITE,
                                );
                                ui.painter().text(
                                    pos2(rr.max.x - 14.0, rr.center().y),
                                    Align2::RIGHT_CENTER,
                                    "Enter to copy",
                                    FontId::proportional(12.0),
                                    Color32::from_gray(190),
                                );
                            }
                            Row::Web(s) => {
                                ui.painter().text(
                                    icon_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "?",
                                    FontId::proportional(20.0),
                                    Color32::WHITE,
                                );
                                ui.painter().text(
                                    text_pos,
                                    Align2::LEFT_CENTER,
                                    format!("Search the web for “{s}”"),
                                    FontId::proportional(16.0),
                                    Color32::from_gray(225),
                                );
                            }
                        }
                        if r.clicked() {
                            run = Some(k);
                        }
                    }
                });
        });

        if let Some(i) = run {
            if let Some(row) = rows.get(i).cloned() {
                self.run_row(ctx, &row);
            }
            close = true;
        }
        if close {
            self.close_spot();
        }
    }
}

// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let ppp = ctx.pixels_per_point();
        let mon = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(vec2(1536.0, 864.0));
        let t = sys::local_time();

        // Screen size known / changed: stretch the bar and reserve space.
        if self.mon != Some(mon) {
            self.mon = Some(mon);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(mon.x, BAR_H)));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(0.0, 0.0)));
            sys::reserve(
                (BAR_H * ppp).ceil() as i32,
                ((DOCK_H + DOCK_MARGIN * 2.0) * ppp).ceil() as i32,
                (mon.x * ppp).round() as i32,
                (mon.y * ppp).round() as i32,
                self.cfg.hide_taskbar,
            );
        }

        // Hotkeys: 1 = Spotlight, 2 = quit
        while let Ok(id) = self.hot_rx.try_recv() {
            match id {
                1 => {
                    if self.spot_open {
                        self.close_spot();
                    } else {
                        self.open_spot();
                    }
                }
                2 => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => {}
            }
        }

        self.bar(ctx, &t);
        self.dock(ctx, mon);
        if self.cfg.widgets {
            self.widgets_vp(ctx, mon, &t);
        }
        if self.spot_open {
            self.spotlight(ctx, mon);
        }

        self.ensure_glass("macshell-bar", BAR_TINT, false);
        self.ensure_glass("macshell-dock", DOCK_TINT, true);
        if self.spot_open {
            self.ensure_glass("macshell-spot", SPOT_TINT, true);
        }

        // Clock + battery only need a refresh once a second.
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        sys::restore();
    }
}

// ---------------------------------------------------------------------------

fn setup_fonts(ctx: &egui::Context) {
    // Segoe UI covers far more glyphs than egui's built-in fonts.
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe".into(), egui::FontData::from_owned(bytes));
        if let Some(f) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            f.insert(0, "segoe".into());
        }
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();

    // macshell --reset        : give the taskbar / work area back (use after a crash)
    if args.iter().any(|a| a == "--reset") {
        sys::restore();
        return Ok(());
    }
    // macshell --autostart on|off
    if let Some(p) = args.iter().position(|a| a == "--autostart") {
        let on = args.get(p + 1).map(|s| s != "off").unwrap_or(true);
        sys::set_autostart(on);
        return Ok(());
    }
    if sys::already_running() {
        return Ok(());
    }

    // Never leave the user without a taskbar, even on a crash.
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        sys::restore();
        prev(info);
    }));

    let cfg = config::load();

    let options = eframe::NativeOptions {
        viewport: base("macshell-bar")
            .with_inner_size([1536.0, BAR_H])
            .with_position([0.0, 0.0])
            .with_window_level(WindowLevel::AlwaysOnTop),
        ..Default::default()
    };

    eframe::run_native(
        "macshell-bar",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, cfg)))),
    )
}
