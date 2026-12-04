//! The iBaila screen: the queue as a fading "Continue Playing" list on the left, with the
//! album carousel in the middle (search stays the top bar's). Reached from the
//! sidebar; the player bar and the theme's background stay as they are.

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};

use super::{Action, App, Page, widgets};
use crate::model::{Card, ShelfKind, Target, Thumb, Track};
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
    video_button(app, ui, mid);
    panel(app, ui, mid);
}

/// The song's music video, when it's playing as one, filling the whole window behind
/// everything: the sidebar, top bar and player bar are clear over it. Whether it was drawn.
pub fn video_background(app: &mut App, ui: &mut Ui, area: Rect) -> bool {
    if app.page != Page::Ibaila {
        return false;
    }
    let Some(video) = app.shown_video().cloned() else { return false };
    let Some(tex) = super::nowplaying::video_frame(app, ui.ctx(), &video) else { return false };
    let [w, h] = tex.size();
    let k = (area.width() / w.max(1) as f32).max(area.height() / h.max(1) as f32);
    let painter = ui.painter().with_clip_rect(area);
    let rect = Rect::from_center_size(area.center(), vec2(w as f32 * k, h as f32 * k));
    painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    // Keeps the list and the cards readable over a bright picture.
    painter.rect_filled(area, 0.0, theme::shade(0.38));
    true
}

/// A switch for the song's music video, where it has one.
fn video_button(app: &mut App, ui: &mut Ui, mid: Rect) {
    let has = app.current().is_some_and(|t| t.has_video()) || app.song_video().is_some();
    if !has {
        return;
    }
    let on = app.video_picked();
    let b = Rect::from_center_size(pos2(mid.right() - 56.0, mid.bottom() - 36.0), vec2(96.0, 34.0));
    let p = ui.painter();
    p.rect_filled(b, 17.0, if on { theme::with_alpha(app.accent_color(), 0.55) } else { theme::glass(0.14) });
    p.rect_stroke(b, 17.0, egui::Stroke::new(1.0, theme::glass(0.2)), egui::StrokeKind::Inside);
    p.text(b.center(), Align2::CENTER_CENTER, if on { "Video on" } else { "Video" }, theme::semibold(13.0), theme::text());
    if ui.interact(b, ui.scope_id().with("ibaila-video"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        let on_song = app.current().is_some_and(|t| !t.has_video());
        app.actions.push(if on_song { Action::SongVideo(!on) } else { Action::ToggleVideo });
    }
}

/// What the glass panel over the carousel shows.
#[derive(Clone, PartialEq)]
enum Panel {
    Search(String),
    Album(String),
    Artist(String),
}

fn panel_id() -> egui::Id {
    egui::Id::new("ibaila-panel")
}

/// The top search box, used on this screen, shows its results in the panel.
pub fn open_search(app: &mut App, ctx: &egui::Context, q: String) {
    if app.search.as_ref().is_none_or(|s| s.query != q) {
        app.backend.request(crate::backend::Req::Search(q.clone()));
    }
    ctx.data_mut(|d| d.insert_temp(panel_id(), Panel::Search(q)));
}

fn open_album(app: &mut App, ctx: &egui::Context, id: String, album: bool) {
    if let Some(start) = app.lists.load(&id, album, false) {
        app.start_load(start);
    }
    ctx.data_mut(|d| d.insert_temp(panel_id(), Panel::Album(id)));
}

fn open_artist(app: &mut App, ctx: &egui::Context, id: String) {
    if app.artist.as_ref().is_none_or(|a| a.id != id) {
        app.backend.request(crate::backend::Req::Artist(id.clone()));
    }
    ctx.data_mut(|d| d.insert_temp(panel_id(), Panel::Artist(id)));
}

fn close_panel(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Panel>(panel_id()));
}

enum Pick {
    Song(Track),
    Album(String, bool),
    Artist(String),
}

struct Tile {
    thumbs: Vec<Thumb>,
    title: String,
    sub: String,
    round: bool,
    pick: Pick,
}

fn card_tile(c: &Card) -> Option<Tile> {
    let pick = match &c.target {
        Target::Album(id) => Pick::Album(id.clone(), true),
        Target::Playlist(id) => Pick::Album(id.clone(), false),
        Target::Artist(id) => Pick::Artist(id.clone()),
        Target::Song(t) => Pick::Song(t.clone()),
    };
    Some(Tile { thumbs: c.thumbs.clone(), title: c.title.clone(), sub: c.subtitle.clone(), round: c.round, pick })
}

fn track_tile(t: &Track) -> Tile {
    Tile { thumbs: t.thumbs.clone(), title: t.title.clone(), sub: format!("Song \u{2022} {}", t.artist_line()), round: false, pick: Pick::Song(t.clone()) }
}

/// The glass panel: search results, or an opened album, over the middle of the screen.
fn panel(app: &mut App, ui: &mut Ui, mid: Rect) {
    let ctx = ui.ctx().clone();
    let Some(shown) = ctx.data(|d| d.get_temp::<Panel>(panel_id())) else { return };
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_panel(&ctx);
        return;
    }
    let r = Rect::from_center_size(mid.center() - vec2(0.0, 8.0), vec2(mid.width().min(820.0), (mid.height() - 32.0).clamp(260.0, 470.0)));
    let painter = ui.painter().clone();
    painter.rect_filled(r, 26.0, theme::with_alpha(theme::menu_fill_solid(), 0.94));
    painter.rect_stroke(r, 26.0, egui::Stroke::new(1.0, theme::glass(0.16)), egui::StrokeKind::Inside);
    // Swallows clicks on the panel's empty parts, so they don't reach the carousel under it.
    ui.interact(r, panel_id().with("body"), Sense::click_and_drag());
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(22.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut pick = None;
    match &shown {
        Panel::Search(q) => search_panel(app, &mut inner, q, &mut pick),
        Panel::Album(id) => album_panel(app, &mut inner, id),
        Panel::Artist(id) => artist_panel(app, &mut inner, id),
    }
    let x = Rect::from_center_size(pos2(r.right() - 26.0, r.top() + 26.0), vec2(28.0, 28.0));
    painter.circle_filled(x.center(), 14.0, theme::glass(0.14));
    painter.text(x.center(), Align2::CENTER_CENTER, "\u{2715}", theme::semibold(13.0), theme::text());
    if ui.interact(x, panel_id().with("x"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        close_panel(&ctx);
    }
    match pick {
        Some(Pick::Song(t)) => app.actions.push(Action::Open(Target::Song(t))),
        Some(Pick::Album(id, album)) => open_album(app, &ctx, id, album),
        Some(Pick::Artist(id)) => open_artist(app, &ctx, id),
        None => {}
    }
}

fn tile_row(ui: &mut Ui, tiles: &[Tile], pick: &mut Option<Pick>) {
    const W: f32 = 112.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (n, t) in tiles.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(W, W + 44.0), Sense::click());
            let art = Rect::from_min_size(rect.min, vec2(W, W));
            widgets::paint_cover(ui, art, &t.thumbs, if t.round { W / 2.0 } else { 12.0 }, 0.0);
            if resp.hovered() {
                ui.painter().rect_filled(art, if t.round { W / 2.0 } else { 12.0 }, theme::shade(0.25));
            }
            let clip = ui.painter().with_clip_rect(rect);
            clip.text(pos2(rect.left(), art.bottom() + 14.0), Align2::LEFT_CENTER, &t.title, theme::semibold(12.5), theme::text());
            clip.text(pos2(rect.left(), art.bottom() + 32.0), Align2::LEFT_CENTER, &t.sub, theme::regular(11.0), theme::with_alpha(theme::text(), 0.6));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *pick = Some(match &tiles[n].pick {
                    Pick::Song(s) => Pick::Song(s.clone()),
                    Pick::Album(i, a) => Pick::Album(i.clone(), *a),
                    Pick::Artist(i) => Pick::Artist(i.clone()),
                });
            }
        }
    });
}

fn search_panel(app: &App, ui: &mut Ui, q: &str, pick: &mut Option<Pick>) {
    let Some(r) = app.search.as_ref().filter(|r| r.query == q) else {
        ui.label(RichText::new("Searching\u{2026}").font(theme::regular(14.0)).color(theme::with_alpha(theme::text(), 0.6)));
        return;
    };
    let mut top: Vec<Tile> = Vec::new();
    top.extend(r.artists.first().and_then(card_tile));
    top.extend(r.tracks.iter().take(3).map(track_tile));
    top.extend(r.albums.iter().take(3).filter_map(card_tile));
    top.truncate(6);
    let artists: Vec<Tile> = r.artists.iter().take(6).filter_map(card_tile).collect();
    if top.is_empty() && artists.is_empty() {
        ui.label(RichText::new("No results").font(theme::regular(14.0)).color(theme::with_alpha(theme::text(), 0.6)));
        return;
    }
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.label(RichText::new("Top Results").font(theme::semibold(16.0)).color(theme::text()));
        ui.add_space(8.0);
        tile_row(ui, &top, pick);
        if !artists.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("Artists").font(theme::semibold(16.0)).color(theme::text()));
            ui.add_space(8.0);
            tile_row(ui, &artists, pick);
        }
    });
}

fn length(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn album_panel(app: &mut App, ui: &mut Ui, id: &str) {
    let Some(o) = app.lists.get(id) else {
        ui.label(RichText::new("Loading\u{2026}").font(theme::regular(14.0)).color(theme::with_alpha(theme::text(), 0.6)));
        return;
    };
    let (thumbs, title, sub, about, tracks) = (o.c.thumbs.clone(), o.c.title.clone(), o.c.subtitle.clone(), o.c.description.clone(), o.c.tracks.clone());
    detail_panel(app, ui, &thumbs, &title, &sub, about, tracks, "Songs");
}

fn artist_panel(app: &mut App, ui: &mut Ui, id: &str) {
    let Some(a) = app.artist.as_ref().filter(|a| a.id == id) else {
        ui.label(RichText::new("Loading\u{2026}").font(theme::regular(14.0)).color(theme::with_alpha(theme::text(), 0.6)));
        return;
    };
    let (thumbs, name, about, tracks) = (a.banner.clone(), a.name.clone(), a.description.clone(), a.top.clone());
    detail_panel(app, ui, &thumbs, &name, "Artist", about, tracks, "Top Songs");
}

/// An album's or an artist's page in the panel: picture, name, Play and Shuffle, and songs.
#[allow(clippy::too_many_arguments)]
fn detail_panel(app: &mut App, ui: &mut Ui, thumbs: &[Thumb], title: &str, sub: &str, about: Option<String>, tracks: Vec<Track>, heading: &str) {
    let area = ui.max_rect();
    let left = Rect::from_min_size(area.min, vec2(230.0, area.height()));
    let list = Rect::from_min_max(pos2(left.right() + 28.0, area.top() + 26.0), area.max);
    widgets::paint_cover(ui, Rect::from_min_size(left.min, vec2(200.0, 200.0)), &thumbs, 16.0, 0.0);
    let p = ui.painter().clone();
    p.with_clip_rect(left).text(pos2(left.left(), left.top() + 222.0), Align2::LEFT_CENTER, &title, theme::semibold(20.0), theme::text());
    p.with_clip_rect(left).text(pos2(left.left(), left.top() + 246.0), Align2::LEFT_CENTER, &sub, theme::regular(12.5), theme::with_alpha(theme::text(), 0.6));
    if let Some(a) = about {
        let mut text = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(left.left(), left.top() + 262.0), vec2(left.width(), 44.0))));
        text.set_clip_rect(text.max_rect());
        text.label(RichText::new(a).font(theme::regular(11.5)).color(theme::with_alpha(theme::text(), 0.6)));
    }
    let by = left.top() + (area.height() - 40.0).min(330.0);
    let mut act = None;
    for (n, label) in ["Play", "Shuffle"].into_iter().enumerate() {
        let b = Rect::from_min_size(pos2(left.left() + n as f32 * 100.0, by), vec2(92.0, 34.0));
        let fill = if n == 0 { Color32::WHITE } else { theme::glass(0.16) };
        p.rect_filled(b, 17.0, fill);
        p.text(b.center(), Align2::CENTER_CENTER, label, theme::semibold(13.0), if n == 0 { Color32::BLACK } else { theme::text() });
        if ui.interact(b, ui.scope_id().with(("ibaila-album-btn", n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            act = Some(if n == 0 { Action::Play(tracks.clone(), 0) } else { Action::Shuffle(tracks.clone()) });
        }
    }
    p.text(pos2(list.left(), area.top() + 8.0), Align2::LEFT_CENTER, heading, theme::semibold(16.0), theme::text());
    let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().auto_shrink(false).show(&mut list_ui, |ui| {
        for (i, t) in tracks.iter().enumerate() {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 46.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, 10.0, theme::glass(0.08));
            }
            widgets::paint_cover(ui, Rect::from_min_size(row.min + vec2(6.0, 5.0), vec2(36.0, 36.0)), &t.thumbs, 6.0, 0.0);
            let clip = ui.painter().with_clip_rect(row.shrink2(vec2(0.0, 0.0)));
            clip.text(pos2(row.left() + 54.0, row.center().y - 8.0), Align2::LEFT_CENTER, &t.title, theme::semibold(13.5), theme::text());
            clip.text(pos2(row.left() + 54.0, row.center().y + 10.0), Align2::LEFT_CENTER, t.artist_line(), theme::regular(11.5), theme::with_alpha(theme::text(), 0.6));
            if let Some(d) = t.duration {
                ui.painter().text(pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, length(d), theme::regular(12.0), theme::with_alpha(theme::text(), 0.6));
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                act = Some(Action::Play(tracks.clone(), i));
            }
        }
    });
    if let Some(a) = act {
        app.actions.push(a);
    }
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
    let center = pos2(mid.center().x, mid.top() + (mid.height() * 0.45).max(190.0));
    let painter = ui.painter().clone();
    let mut order: Vec<(usize, f32)> = cards.iter().enumerate().map(|(i, _)| (i, i as f32 - pos)).filter(|(_, d)| d.abs() < 2.7).collect();
    // Farthest first, so nearer cards cover them and take the click.
    order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let mut clicked = None;
    for (i, d) in order {
        let a = d.abs();
        let w = 200.0 * (1.0 - 0.2 * a).max(0.5);
        let off = if a <= 1.0 { 190.0 * a } else { 190.0 + 105.0 * (a - 1.0) } * d.signum();
        let h = w + 56.0 * (w / 200.0);
        let c = &cards[i];
        // Turned toward the middle: the side facing it nearer, so taller.
        let theta = 0.75 * d.clamp(-1.0, 1.0);
        let face = Face { center: pos2(center.x + off, center.y), w, h, theta };
        let rect = face.bounds();
        face.fill(&painter, 0.0, 1.0, 0.0, h, None, theme::glass(0.12));
        let (art_u, art_v) = (8.0 / w, (8.0, 8.0 + w - 16.0));
        match widgets::cover_texture(ui, &c.thumbs, (w * 2.0) as u32) {
            Some((tex, uv)) => face.fill(&painter, art_u, 1.0 - art_u, art_v.0, art_v.1, Some((tex, uv)), Color32::WHITE),
            None => face.fill(&painter, art_u, 1.0 - art_u, art_v.0, art_v.1, None, theme::glass(0.1)),
        }
        face.outline(&painter, theme::glass(0.2));
        let k = w / 200.0;
        let clip = painter.with_clip_rect(rect.shrink2(vec2(8.0, 0.0)));
        let mid_x = face.project(0.5, art_v.1 + 16.0 * k).x;
        clip.text(pos2(mid_x, face.project(0.5, art_v.1 + 16.0 * k).y), Align2::CENTER_CENTER, &c.title, theme::semibold(14.0 * k), theme::text());
        clip.text(pos2(mid_x, face.project(0.5, art_v.1 + 36.0 * k).y), Align2::CENTER_CENTER, &c.subtitle, theme::regular(12.0 * k), theme::with_alpha(theme::text(), 0.6));
        // Dimmer with distance.
        face.fill(&painter, 0.0, 1.0, 0.0, h, None, theme::shade((0.16 * a).min(0.5)));
        let resp = ui.interact(rect, id.with(("card", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    if let Some(i) = clicked {
        if i == sel {
            match &cards[i].target {
                Target::Album(id) => open_album(app, &ctx, id.clone(), true),
                Target::Playlist(id) => open_album(app, &ctx, id.clone(), false),
                other => app.actions.push(Action::Open(other.clone())),
            }
        } else {
            sel = i;
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, sel));
    // Page dots.
    let dots = cards.len().min(8);
    let on = sel * dots / cards.len();
    let y = center.y + 200.0;
    for n in 0..dots {
        let x = center.x + (n as f32 - (dots as f32 - 1.0) / 2.0) * 14.0;
        painter.circle_filled(pos2(x, y), if n == on { 3.5 } else { 2.5 }, theme::with_alpha(theme::text(), if n == on { 0.9 } else { 0.35 }));
    }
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

/// A card seen as if turned about its vertical axis by `theta`, drawn in perspective.
struct Face {
    center: egui::Pos2,
    w: f32,
    h: f32,
    theta: f32,
}

impl Face {
    /// Distance of the eye: the smaller, the stronger the foreshortening.
    const EYE: f32 = 900.0;
    const STRIPS: usize = 16;

    /// Where `u` (0..1 across) and `v` (px down from the top) land on screen.
    fn project(&self, u: f32, v: f32) -> egui::Pos2 {
        let x = (u - 0.5) * self.w;
        let (sin, cos) = self.theta.sin_cos();
        let s = Self::EYE / (Self::EYE + x * sin);
        pos2(self.center.x + x * cos * s, self.center.y + (v - self.h / 2.0) * s)
    }

    fn bounds(&self) -> Rect {
        let mut r = Rect::from_two_pos(self.project(0.0, 0.0), self.project(1.0, self.h));
        for &(u, v) in &[(0.0, self.h), (1.0, 0.0)] {
            r = r.union(Rect::from_two_pos(self.project(u, v), self.project(u, v)));
        }
        r
    }

    /// A band of the card from `u0` to `u1` and `v0` to `v1` px, a flat colour or a picture
    /// (`uv`: the part of the texture the whole band shows).
    fn fill(&self, painter: &egui::Painter, u0: f32, u1: f32, v0: f32, v1: f32, tex: Option<(egui::TextureId, Rect)>, tint: Color32) {
        let mut m = match tex {
            Some((id, _)) => egui::Mesh::with_texture(id),
            None => egui::Mesh::default(),
        };
        let white = egui::epaint::WHITE_UV;
        for n in 0..=Self::STRIPS {
            let t = n as f32 / Self::STRIPS as f32;
            let u = u0 + (u1 - u0) * t;
            let (top, bottom) = (self.project(u, v0), self.project(u, v1));
            let (uv_t, uv_b) = match tex {
                Some((_, r)) => (pos2(r.left() + r.width() * t, r.top()), pos2(r.left() + r.width() * t, r.bottom())),
                None => (white, white),
            };
            m.vertices.push(egui::epaint::Vertex { pos: top, uv: uv_t, color: tint });
            m.vertices.push(egui::epaint::Vertex { pos: bottom, uv: uv_b, color: tint });
            if n > 0 {
                let k = n as u32 * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k + 1, k);
            }
        }
        painter.add(egui::Shape::mesh(m));
    }

    fn outline(&self, painter: &egui::Painter, color: Color32) {
        let mut ring: Vec<egui::Pos2> = (0..=Self::STRIPS).map(|n| self.project(n as f32 / Self::STRIPS as f32, 0.0)).collect();
        ring.extend((0..=Self::STRIPS).rev().map(|n| self.project(n as f32 / Self::STRIPS as f32, self.h)));
        painter.add(egui::Shape::closed_line(ring, egui::Stroke::new(1.0, color)));
    }
}
