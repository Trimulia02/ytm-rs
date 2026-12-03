//! The iBaila screen: the queue as a fading "Continue Playing" list on the left, with the
//! album carousel, search and detail panels to come in the middle. Reached from the
//! sidebar; the player bar and the theme's background stay as they are.

use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};

use super::{Action, App, Page, widgets};
use crate::model::{Card, ShelfKind, Target};
use crate::theme;

const LIST_W: f32 = 300.0;
const ROW_H: f32 = 58.0;
const SHOWN: usize = 9;

pub fn page(app: &mut App, ui: &mut Ui, _now: f64) {
    let area = ui.available_rect_before_wrap();
    let area = Rect::from_min_size(area.min, vec2(area.width(), area.height().max(420.0)));
    ui.allocate_rect(area, Sense::hover());
    queue_list(app, ui, Rect::from_min_size(area.min + vec2(8.0, 0.0), vec2(LIST_W, area.height())));
    let mid = Rect::from_min_max(pos2(area.left() + LIST_W + 40.0, area.top()), pos2(area.right() - 24.0, area.bottom()));
    carousel(app, ui, mid);
    search_box(app, ui, mid);
}

/// The albums and playlists on Home: what the carousel turns through.
fn albums(app: &App) -> Vec<Card> {
    let Some(home) = app.home.as_ref() else { return Vec::new() };
    home.shelves
        .iter()
        .filter_map(|s| match &s.kind {
            ShelfKind::Cards(c) => Some(c),
            ShelfKind::Songs { .. } => None,
        })
        .flatten()
        .filter(|c| !c.round && matches!(c.target, Target::Album(_) | Target::Playlist(_)))
        .take(24)
        .cloned()
        .collect()
}

/// Cover flow: the chosen album large in the middle, the ones either side smaller and dimmer.
fn carousel(app: &mut App, ui: &mut Ui, mid: Rect) {
    let cards = albums(app);
    if cards.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    let id = ui.scope_id().with("ibaila-sel");
    let mut sel = ctx.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(cards.len() - 1);
    // Arrow keys and the wheel step it, while no text box has the keyboard.
    if !ctx.egui_wants_keyboard_input() {
        let (l, r) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        sel = if l { sel.saturating_sub(1) } else if r { (sel + 1).min(cards.len() - 1) } else { sel };
    }
    if ui.rect_contains_pointer(mid) {
        let wheel = ctx.input(|i| i.smooth_scroll_delta);
        let acc_id = id.with("acc");
        let acc = ctx.data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0) + wheel.x + wheel.y;
        let step = (acc / 60.0).trunc();
        if step != 0.0 {
            sel = (sel as f32 - step).clamp(0.0, (cards.len() - 1) as f32) as usize;
        }
        ctx.data_mut(|d| d.insert_temp(acc_id, acc - step * 60.0));
    }
    let pos = ctx.animate_value_with_time(id.with("pos"), sel as f32, 0.28);
    let center = pos2(mid.center().x, mid.top() + (mid.height() * 0.42).max(190.0));
    let painter = ui.painter().clone();
    let mut order: Vec<(usize, f32)> = cards.iter().enumerate().map(|(i, _)| (i, i as f32 - pos)).filter(|(_, d)| d.abs() < 2.7).collect();
    // Farthest first, so nearer cards cover them and take the click.
    order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let mut clicked = None;
    for (i, d) in order {
        let a = d.abs();
        let w = 200.0 * (1.0 - 0.2 * a).max(0.5);
        let off = if a <= 1.0 { 190.0 * a } else { 190.0 + 105.0 * (a - 1.0) } * d.signum();
        let rect = Rect::from_center_size(pos2(center.x + off, center.y), vec2(w, w + 56.0 * (w / 200.0)));
        let c = &cards[i];
        painter.rect_filled(rect, 18.0, theme::glass(0.12));
        painter.rect_stroke(rect, 18.0, egui::Stroke::new(1.0, theme::glass(0.18)), egui::StrokeKind::Inside);
        let art = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(w - 16.0, w - 16.0));
        widgets::paint_cover(ui, art, &c.thumbs, 12.0, 0.0);
        let k = w / 200.0;
        let clip = painter.with_clip_rect(rect.shrink2(vec2(8.0, 0.0)));
        clip.text(pos2(rect.center().x, art.bottom() + 16.0 * k), Align2::CENTER_CENTER, &c.title, theme::semibold(14.0 * k), theme::text());
        clip.text(pos2(rect.center().x, art.bottom() + 36.0 * k), Align2::CENTER_CENTER, &c.subtitle, theme::regular(12.0 * k), theme::with_alpha(theme::text(), 0.6));
        // Dimmer with distance.
        painter.rect_filled(rect, 18.0, theme::shade((0.16 * a).min(0.5)));
        let resp = ui.interact(rect, id.with(("card", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    if let Some(i) = clicked {
        if i == sel {
            app.actions.push(Action::Open(cards[i].target.clone()));
        } else {
            sel = i;
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, sel));
    // Page dots.
    let dots = cards.len().min(8);
    let on = sel * dots / cards.len();
    let y = center.y + 160.0 + 56.0;
    for n in 0..dots {
        let x = center.x + (n as f32 - (dots as f32 - 1.0) / 2.0) * 14.0;
        painter.circle_filled(pos2(x, y), if n == on { 3.5 } else { 2.5 }, theme::with_alpha(theme::text(), if n == on { 0.9 } else { 0.35 }));
    }
}

/// A search pill under the carousel: Enter opens the results.
fn search_box(app: &mut App, ui: &mut Ui, mid: Rect) {
    let id = ui.scope_id().with("ibaila-search");
    let mut q = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let rect = Rect::from_center_size(pos2(mid.center().x, mid.top() + (mid.height() * 0.42).max(190.0) + 250.0), vec2(460.0, 40.0));
    ui.painter().rect_filled(rect, 20.0, theme::glass(0.12));
    ui.painter().rect_stroke(rect, 20.0, egui::Stroke::new(1.0, theme::glass(0.18)), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(18.0, 6.0));
    let resp = ui.put(inner, egui::TextEdit::singleline(&mut q).hint_text("Search songs, albums, artists").frame(egui::Frame::NONE).font(theme::regular(14.0)).desired_width(inner.width()));
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.trim().is_empty() {
        app.actions.push(Action::Go(Page::Search(q.trim().to_owned())));
    }
    ui.data_mut(|d| d.insert_temp(id, q));
}

/// "Continue Playing": the song now playing as a bright card, the ones after it fading out.
fn queue_list(app: &mut App, ui: &mut Ui, r: Rect) {
    let accent = app.accent_color();
    let painter = ui.painter().clone();
    painter.text(r.min + vec2(0.0, 18.0), Align2::LEFT_CENTER, "Continue Playing", theme::semibold(18.0), theme::text());
    let from = app.queue.index.unwrap_or(0);
    let mut y = r.top() + 46.0;
    let mut jump = None;
    for (n, i) in (from..app.queue.entries.len()).take(SHOWN).enumerate() {
        let t = &app.queue.entries[i].track;
        let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW_H));
        let current = n == 0 && app.queue.index.is_some();
        // Further down, fainter.
        let fade = if current { 1.0 } else { (1.0 - 0.11 * n as f32).clamp(0.2, 1.0) };
        let resp = ui.interact(row, ui.scope_id().with(("ibaila-queue", i)), Sense::click());
        if current {
            painter.rect_filled(row, 14.0, theme::with_alpha(accent, 0.28));
            painter.rect_stroke(row, 14.0, egui::Stroke::new(1.0, theme::glass(0.35)), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            painter.rect_filled(row, 14.0, theme::glass(0.08));
        }
        let art = Rect::from_min_size(row.min + vec2(8.0, 8.0), vec2(ROW_H - 16.0, ROW_H - 16.0));
        widgets::paint_cover(ui, art, &t.thumbs, 8.0, 0.0);
        let ink = |a: f32| theme::with_alpha(theme::text(), a * fade);
        let x = art.right() + 10.0;
        let who = t.artists.first().map_or("", |a| a.name.as_str());
        painter.with_clip_rect(row.shrink2(vec2(6.0, 0.0))).text(pos2(x, row.center().y - 8.0), Align2::LEFT_CENTER, &t.title, theme::semibold(14.0), ink(1.0));
        painter.with_clip_rect(row.shrink2(vec2(6.0, 0.0))).text(pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, who, theme::regular(12.0), ink(0.6));
        if resp.clicked() {
            jump = Some(if current { Action::TogglePlay } else { Action::QueueJump(i) });
        }
        y += ROW_H + 4.0;
    }
    if from >= app.queue.entries.len() {
        painter.text(r.min + vec2(0.0, 70.0), Align2::LEFT_CENTER, "Nothing queued", theme::regular(14.0), Color32::from_white_alpha(120));
    }
    if let Some(a) = jump {
        app.actions.push(a);
    }
}
