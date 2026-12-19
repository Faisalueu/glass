//! Desktop widgets: now-playing card, clock card, calendar card.

use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Rounding, Shape, Stroke};

use crate::media::{Cmd, Media};
use crate::sys::LocalTime;

pub const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);

const DOW: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DOW_LONG: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MON3: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];

fn mi(t: &LocalTime) -> usize {
    (t.month.max(1) as usize - 1) % 12
}

/// ("3:07", "PM") or ("15:07", "")
pub fn hm(t: &LocalTime, h24: bool) -> (String, &'static str) {
    if h24 {
        (format!("{:02}:{:02}", t.hour, t.minute), "")
    } else {
        let h = if t.hour % 12 == 0 { 12 } else { t.hour % 12 };
        (format!("{}:{:02}", h, t.minute), if t.hour >= 12 { "PM" } else { "AM" })
    }
}

/// "Sat Dec 19   3:07 PM"
pub fn bar_clock(t: &LocalTime, h24: bool) -> String {
    let (s, ap) = hm(t, h24);
    format!("{} {} {}   {} {}", DOW[t.dow as usize % 7], MON3[mi(t)], t.day, s, ap)
        .trim_end()
        .to_string()
}

fn days_in_month(y: u16, m: u16) -> u16 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

fn card(ui: &egui::Ui, rect: Rect) {
    ui.painter().rect_filled(
        rect,
        Rounding::same(20.0),
        Color32::from_rgba_unmultiplied(24, 24, 28, 205),
    );
    ui.painter().rect_stroke(
        rect,
        Rounding::same(20.0),
        Stroke::new(1.0, Color32::from_white_alpha(26)),
    );
}

// ---------------------------------------------------------------------------
// Entry point for the whole widget column
// ---------------------------------------------------------------------------

pub const PLAYER_H: f32 = 150.0;
pub const CLOCK_H: f32 = 110.0;
pub const CAL_H: f32 = 260.0;
pub const GAP: f32 = 14.0;
pub const TOTAL_H: f32 = PLAYER_H + CLOCK_H + CAL_H + GAP * 2.0;

#[derive(Default)]
pub struct PlayerView {
    tex: Option<egui::TextureHandle>,
}

pub fn draw(ui: &mut egui::Ui, media: &Media, view: &mut PlayerView, t: &LocalTime, h24: bool) {
    let full = ui.max_rect();
    let w = full.width();
    let player = Rect::from_min_size(full.min, vec2(w, PLAYER_H));
    let clock = Rect::from_min_size(pos2(full.min.x, player.max.y + GAP), vec2(w, CLOCK_H));
    let cal = Rect::from_min_size(pos2(full.min.x, clock.max.y + GAP), vec2(w, CAL_H));

    player_card(ui, player.shrink(2.0), media, view);
    clock_card(ui, clock.shrink(2.0), t, h24);
    calendar_card(ui, cal.shrink(2.0), t);
}

// ---------------------------------------------------------------------------
// Clock
// ---------------------------------------------------------------------------

fn clock_card(ui: &mut egui::Ui, rect: Rect, t: &LocalTime, h24: bool) {
    card(ui, rect);
    let (s, ap) = hm(t, h24);
    let p = ui.painter();
    let big = p.text(
        pos2(rect.min.x + 22.0, rect.min.y + 46.0),
        Align2::LEFT_CENTER,
        &s,
        FontId::proportional(52.0),
        Color32::WHITE,
    );
    if !ap.is_empty() {
        p.text(
            pos2(big.max.x + 6.0, rect.min.y + 58.0),
            Align2::LEFT_CENTER,
            ap,
            FontId::proportional(16.0),
            Color32::from_gray(160),
        );
    }
    p.text(
        pos2(rect.min.x + 24.0, rect.max.y - 22.0),
        Align2::LEFT_CENTER,
        format!("{}, {} {}", DOW_LONG[t.dow as usize % 7], MONTHS[mi(t)], t.day),
        FontId::proportional(15.0),
        Color32::from_gray(170),
    );
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

fn calendar_card(ui: &mut egui::Ui, rect: Rect, t: &LocalTime) {
    card(ui, rect);
    let p = ui.painter();
    p.text(
        pos2(rect.min.x + 20.0, rect.min.y + 26.0),
        Align2::LEFT_CENTER,
        format!("{} {}", MONTHS[mi(t)], t.year),
        FontId::proportional(18.0),
        Color32::WHITE,
    );

    let col_w = (rect.width() - 32.0) / 7.0;
    let head_y = rect.min.y + 58.0;
    for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
        p.text(
            pos2(rect.min.x + 16.0 + col_w * (i as f32 + 0.5), head_y),
            Align2::CENTER_CENTER,
            d,
            FontId::proportional(12.0),
            Color32::from_gray(130),
        );
    }

    let first = (t.dow as i32 - (t.day as i32 - 1)).rem_euclid(7) as usize;
    let n = days_in_month(t.year, t.month) as usize;
    let grid_top = head_y + 18.0;
    let row_h = (rect.max.y - 12.0 - grid_top) / 6.0;
    for d in 1..=n {
        let cell = first + d - 1;
        let (r, c) = (cell / 7, cell % 7);
        let cx = rect.min.x + 16.0 + col_w * (c as f32 + 0.5);
        let cy = grid_top + row_h * (r as f32 + 0.5);
        let today = d == t.day as usize;
        if today {
            p.circle_filled(pos2(cx, cy), 13.0, ACCENT);
        }
        p.text(
            pos2(cx, cy),
            Align2::CENTER_CENTER,
            d,
            FontId::proportional(14.0),
            if today { Color32::WHITE } else { Color32::from_gray(210) },
        );
    }
}

// ---------------------------------------------------------------------------
// Now playing
// ---------------------------------------------------------------------------

fn tri(p: &egui::Painter, a: Pos2, b: Pos2, c: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(vec![a, b, c], col, Stroke::NONE));
}

fn bar(p: &egui::Painter, c: Pos2, dx: f32, w: f32, h: f32, col: Color32) {
    let r = Rect::from_center_size(pos2(c.x + dx, c.y), vec2(w, h));
    p.rect_filled(r, Rounding::same(1.5), col);
}

fn icon_button(
    ui: &mut egui::Ui,
    size: f32,
    paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click());
    let col = if resp.hovered() { Color32::WHITE } else { Color32::from_gray(215) };
    paint(ui.painter(), rect.center(), size, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn fmt_time(s: f32) -> String {
    let s = s.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn player_card(ui: &mut egui::Ui, rect: Rect, media: &Media, view: &mut PlayerView) {
    card(ui, rect);

    let (has, title, artist, playing, pos, dur, new_art) = {
        let mut s = media.shared.lock().unwrap();
        let mut pos = s.pos;
        if s.playing {
            if let Some(t) = s.stamp {
                pos += t.elapsed().as_secs_f32();
            }
        }
        if s.dur > 0.0 {
            pos = pos.min(s.dur);
        }
        (s.has_session, s.title.clone(), s.artist.clone(), s.playing, pos, s.dur, s.art.take())
    };

    if let Some(img) = new_art {
        view.tex = Some(ui.ctx().load_texture("art", img, egui::TextureOptions::LINEAR));
    }
    if !has {
        view.tex = None;
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Nothing playing",
            FontId::proportional(15.0),
            Color32::from_gray(150),
        );
        return;
    }
    if playing {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }

    let inner = rect.shrink(14.0);
    let art_size = inner.height();
    let art_rect = Rect::from_min_size(inner.min, vec2(art_size, art_size));

    if let Some(tex) = &view.tex {
        ui.put(
            art_rect,
            egui::Image::new(tex)
                .rounding(Rounding::same(14.0))
                .fit_to_exact_size(art_rect.size()),
        );
    } else {
        ui.painter()
            .rect_filled(art_rect, Rounding::same(14.0), Color32::from_gray(55));
    }

    let text_rect = Rect::from_min_max(pos2(art_rect.max.x + 14.0, inner.min.y), inner.max);

    ui.allocate_ui_at_rect(text_rect, |ui| {
        ui.set_width(text_rect.width());
        ui.spacing_mut().item_spacing.y = 2.0;

        ui.add(
            egui::Label::new(
                egui::RichText::new(&title).size(17.0).strong().color(Color32::WHITE),
            )
            .truncate(),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(&artist).size(14.0).color(Color32::from_gray(165)),
            )
            .truncate(),
        );

        ui.add_space(8.0);

        let w = text_rect.width();
        let (bar_rect, _) = ui.allocate_exact_size(vec2(w, 6.0), egui::Sense::hover());
        let track = Rect::from_center_size(bar_rect.center(), vec2(w, 4.0));
        ui.painter()
            .rect_filled(track, Rounding::same(2.0), Color32::from_white_alpha(40));
        if dur > 0.0 {
            let frac = (pos / dur).clamp(0.0, 1.0);
            let fill = Rect::from_min_size(track.min, vec2(track.width() * frac, 4.0));
            ui.painter()
                .rect_filled(fill, Rounding::same(2.0), Color32::from_gray(235));
        }

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(fmt_time(pos)).size(11.0).color(Color32::from_gray(140)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(fmt_time(dur)).size(11.0).color(Color32::from_gray(140)),
                );
            });
        });

        let btn = 30.0;
        let gap = 16.0;
        let total = btn * 3.0 + gap * 2.0;
        ui.horizontal(|ui| {
            ui.add_space(((w - total) / 2.0).max(0.0));
            ui.spacing_mut().item_spacing.x = gap;

            if icon_button(ui, btn, |p, c, s, col| {
                tri(
                    p,
                    pos2(c.x + 0.3 * s, c.y - 0.25 * s),
                    pos2(c.x + 0.3 * s, c.y + 0.25 * s),
                    pos2(c.x - 0.15 * s, c.y),
                    col,
                );
                bar(p, c, -0.2 * s, 0.08 * s, 0.5 * s, col);
            })
            .clicked()
            {
                let _ = media.tx.send(Cmd::Prev);
            }

            if icon_button(ui, btn, |p, c, s, col| {
                if playing {
                    bar(p, c, -0.12 * s, 0.14 * s, 0.56 * s, col);
                    bar(p, c, 0.12 * s, 0.14 * s, 0.56 * s, col);
                } else {
                    tri(
                        p,
                        pos2(c.x - 0.22 * s, c.y - 0.3 * s),
                        pos2(c.x - 0.22 * s, c.y + 0.3 * s),
                        pos2(c.x + 0.32 * s, c.y),
                        col,
                    );
                }
            })
            .clicked()
            {
                let _ = media.tx.send(Cmd::PlayPause);
            }

            if icon_button(ui, btn, |p, c, s, col| {
                tri(
                    p,
                    pos2(c.x - 0.3 * s, c.y - 0.25 * s),
                    pos2(c.x - 0.3 * s, c.y + 0.25 * s),
                    pos2(c.x + 0.15 * s, c.y),
                    col,
                );
                bar(p, c, 0.2 * s, 0.08 * s, 0.5 * s, col);
            })
            .clicked()
            {
                let _ = media.tx.send(Cmd::Next);
            }
        });
    });
}
