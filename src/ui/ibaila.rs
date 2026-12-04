//! The iBaila screen: the queue as a fading "Continue Playing" list on the left, with the
//! album carousel in the middle (search stays the top bar's). Reached from the
//! sidebar; the player bar and the theme's background stay as they are.

use egui::{Align2, Color32, Pos2, Rect, RichText, Sense, Ui, pos2, vec2};

use super::{Action, App, Page, widgets};
use crate::model::{Card, ShelfKind, Target, Thumb, Track};
use crate::theme::{self, icon};

const LIST_W: f32 = 300.0;
const ROW_H: f32 = 58.0;
const SHOWN: usize = 9;

pub fn page(app: &mut App, ui: &mut Ui, _now: f64) {
    let area = ui.available_rect_before_wrap();
    let area = Rect::from_min_size(area.min, vec2(area.width(), area.height().max(420.0)));
    ui.allocate_rect(area, Sense::hover());
    // The list sits left of the middle, level with it.
    let list_h = 52.0 + SHOWN as f32 * (ROW_H + 4.0);
    let list_x = area.left() + (area.width() * 0.16).max(8.0);
    let list_y = area.top() + ((area.height() - list_h) / 2.0).max(8.0);
    queue_list(app, ui, Rect::from_min_size(pos2(list_x, list_y), vec2(LIST_W, list_h)));
    let mid = Rect::from_min_max(pos2(list_x + LIST_W + 40.0, area.top()), pos2(area.right() - 24.0, area.bottom()));
    // The albums and the lyrics are each switched on or off by a button; with both up, the
    // lyrics go above the carousel.
    let albums = albums_on(ui.ctx());
    if albums {
        carousel(app, ui, mid);
    }
    if lyrics_up(app, ui.ctx()) {
        lyric_overlay(app, ui, mid, albums);
    }
    panel(app, ui, mid);
}

fn albums_id() -> egui::Id {
    egui::Id::new("ibaila-albums-on")
}

fn albums_on(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(albums_id())).unwrap_or(true)
}

fn lyrics_id() -> egui::Id {
    egui::Id::new("ibaila-lyrics-on")
}

/// Whether the lyrics are showing over the video (and the carousel is hidden): switched on
/// here, a video playing, and lyrics with times for the song.
fn lyrics_up(app: &App, ctx: &egui::Context) -> bool {
    let on = ctx.data(|d| d.get_temp::<bool>(lyrics_id())).unwrap_or(true);
    if !on {
        return false;
    }
    let Some(video) = app.shown_video().map(|t| t.id.as_str()) else { return false };
    // A live set or another upload isn't the song the lyrics were timed to: none for those.
    if app.current().is_none_or(|t| t.video && !t.music_video) {
        return false;
    }
    let Some((id, set)) = app.lyrics.as_ref() else { return false };
    (id == video || app.current().is_some_and(|t| t.id == *id))
        && app.lyric_prefs.choose(id, set).and_then(|p| set.get(p)).is_some_and(|l| l.sync != crate::lyrics::Sync::None)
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
    // Without the black bars encoded into the picture, as far as they've been told apart.
    let uv = app.video_content.unwrap_or(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    let (cw, ch) = (w as f32 * uv.width(), h as f32 * uv.height());
    let k = (area.width() / cw.max(1.0)).max(area.height() / ch.max(1.0));
    let painter = ui.painter().with_clip_rect(area);
    let rect = Rect::from_center_size(area.center(), vec2(cw * k, ch * k));
    painter.image(tex.id(), rect, uv, Color32::WHITE);
    // Keeps the list and the cards readable over a bright picture.
    painter.rect_filled(area, 0.0, theme::shade(0.38));
    true
}

/// The line being sung, big, over the video: the words already sung bright, the rest dim.
fn lyric_overlay(app: &mut App, ui: &mut Ui, area: Rect, high: bool) {
    let Some(video) = app.shown_video().map(|t| t.id.clone()) else { return };
    let Some((id, set)) = app.lyrics.as_ref() else { return };
    // Only this song's, not the last one's while the new ones come.
    if *id != video && app.current().is_none_or(|t| t.id != *id) {
        return;
    }
    let Some(lyrics) = app.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) else { return };
    if lyrics.sync == crate::lyrics::Sync::None {
        return;
    }
    let pos = app.audio.status.position_smooth().as_millis() as i32;
    let Some(line) = lyrics.lines.iter().rposition(|l| l.start <= pos).map(|i| &lyrics.lines[i]) else { return };
    if line.instrumental || line.text.trim().is_empty() || pos > line.start + line.dur.max(2500) + 1500 {
        return;
    }
    let (bright, dim) = (Color32::WHITE, Color32::from_white_alpha(110));
    let font = theme::bold(40.0);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = (area.width() * 0.62).max(240.0);
    job.halign = egui::Align::Center;
    if line.parts.is_empty() {
        job.append(&line.text, 0.0, egui::TextFormat::simple(font.clone(), bright));
    } else {
        for part in line.parts.iter().filter(|p| !p.bg) {
            let c = if pos >= part.start { bright } else { dim };
            job.append(&part.text, 0.0, egui::TextFormat::simple(font.clone(), c));
        }
    }
    let painter = ui.painter();
    let galley = painter.layout_job(job);
    let y = if high { area.top() + area.height() * 0.14 } else { area.center().y - galley.size().y / 2.0 };
    let origin = pos2(area.center().x - galley.size().x / 2.0, y);
    // A soft shadow keeps it readable over a bright picture.
    painter.galley(origin + vec2(0.0, 2.0), galley.clone(), Color32::from_black_alpha(110));
    painter.galley(origin, galley, bright);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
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
    frost(ui, r, 26.0);
    painter.rect_filled(r, 26.0, theme::with_alpha(theme::menu_fill_solid(), if crate::shader::glass_ready() { 0.55 } else { 0.94 }));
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
        let k = w / 200.0;
        // Turned toward the middle: the side facing it nearer, so taller.
        let face = Face { center: pos2(center.x + off, center.y), w, h, theta: 0.75 * d.clamp(-1.0, 1.0) };
        let rect = face.bounds();
        let body = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
        face.rounded(&painter, body, 22.0 * k, None, theme::glass(0.14));
        let art = Rect::from_min_size(pos2(9.0 * k, 9.0 * k), vec2(w - 18.0 * k, w - 18.0 * k));
        match widgets::cover_texture(ui, &c.thumbs, (w * 2.0) as u32) {
            Some(t) => face.rounded(&painter, art, 15.0 * k, Some(t), Color32::WHITE),
            None => face.rounded(&painter, art, 15.0 * k, None, theme::glass(0.1)),
        }
        face.outline(&painter, body, 22.0 * k, theme::glass(0.22));
        let tw = w - 26.0 * k;
        face.text(&painter, w / 2.0, art.bottom() + 17.0 * k, tw, &c.title, 14.0 * k, true, true, theme::text());
        face.text(&painter, w / 2.0, art.bottom() + 37.0 * k, tw, &c.subtitle, 12.0 * k, false, true, theme::with_alpha(theme::text(), 0.6));
        // Dimmer with distance.
        face.rounded(&painter, body, 22.0 * k, None, theme::shade((0.16 * a).min(0.5)));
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

/// "Continue Playing": the song now playing as a bright card, the ones after it fading
/// out, the whole list leaning into the screen as in iBaila.
fn queue_list(app: &mut App, ui: &mut Ui, r: Rect) {
    let accent = app.accent_color();
    let painter = ui.painter().clone();
    let from = app.queue.index.unwrap_or(0);
    let shown = (from..app.queue.entries.len()).take(SHOWN).collect::<Vec<_>>();
    let h = 52.0 + SHOWN as f32 * (ROW_H + 4.0);
    let face = Face { center: pos2(r.left() + LIST_W / 2.0, r.top() + h / 2.0), w: LIST_W, h, theta: 0.42 };
    face.text(&painter, 0.0, 18.0, LIST_W, "Continue Playing", 18.0, true, false, theme::text());
    let mut jump = None;
    for (n, &i) in shown.iter().enumerate() {
        let t = &app.queue.entries[i].track;
        let y = 46.0 + n as f32 * (ROW_H + 4.0);
        let row = Rect::from_min_size(pos2(0.0, y), vec2(LIST_W, ROW_H));
        let current = n == 0 && app.queue.index.is_some();
        // Further down, fainter.
        let fade = if current { 1.0 } else { (1.0 - 0.11 * n as f32).clamp(0.2, 1.0) };
        let bounds = Rect::from_two_pos(face.project_px(0.0, y), face.project_px(LIST_W, y + ROW_H)).union(Rect::from_two_pos(face.project_px(0.0, y + ROW_H), face.project_px(LIST_W, y)));
        let resp = ui.interact(bounds, ui.scope_id().with(("ibaila-queue", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if current {
            face.rounded(&painter, row, 16.0, None, theme::with_alpha(accent, 0.3));
            face.outline(&painter, row, 16.0, theme::glass(0.4));
        } else if resp.hovered() {
            face.rounded(&painter, row, 16.0, None, theme::glass(0.1));
        }
        let art = Rect::from_min_size(row.min + vec2(8.0, 8.0), vec2(ROW_H - 16.0, ROW_H - 16.0));
        let tint = Color32::WHITE.gamma_multiply(fade);
        match widgets::cover_texture(ui, &t.thumbs, 120) {
            Some(tex) => face.rounded(&painter, art, 9.0, Some(tex), tint),
            None => face.rounded(&painter, art, 9.0, None, theme::glass(0.1 * fade)),
        }
        let x = art.right() + 12.0;
        let who = t.artists.first().map_or("", |a| a.name.as_str());
        face.text(&painter, x, row.center().y - 9.0, row.right() - x - 8.0, &t.title, 14.0, true, false, theme::with_alpha(theme::text(), fade));
        face.text(&painter, x, row.center().y + 11.0, row.right() - x - 8.0, who, 12.0, false, false, theme::with_alpha(theme::text(), 0.6 * fade));
        if resp.clicked() {
            jump = Some(if current { Action::TogglePlay } else { Action::QueueJump(i) });
        }
    }
    if shown.is_empty() {
        painter.text(r.min + vec2(0.0, 70.0), Align2::LEFT_CENTER, "Nothing queued", theme::regular(14.0), Color32::from_white_alpha(120));
    }
    if let Some(a) = jump {
        app.actions.push(a);
    }
}

/// A flat card seen as if turned about its vertical axis by `theta`, drawn in perspective.
/// Its own coordinates are px from its top-left: `x` across (0..`w`), `y` down (0..`h`).
struct Face {
    center: egui::Pos2,
    w: f32,
    h: f32,
    theta: f32,
}

impl Face {
    /// Distance of the eye: the smaller, the stronger the foreshortening.
    const EYE: f32 = 900.0;

    /// How much larger or smaller the card looks at `u` (0..1 across).
    fn scale(&self, u: f32) -> f32 {
        Self::EYE / (Self::EYE + (u - 0.5) * self.w * self.theta.sin())
    }

    /// Where the point `x`, `y` px of the card lands on screen.
    fn project_px(&self, x: f32, y: f32) -> egui::Pos2 {
        let u = x / self.w;
        let (sin, cos) = self.theta.sin_cos();
        let off = (u - 0.5) * self.w;
        let s = Self::EYE / (Self::EYE + off * sin);
        pos2(self.center.x + off * cos * s, self.center.y + (y - self.h / 2.0) * s)
    }

    fn bounds(&self) -> Rect {
        let pts = [self.project_px(0.0, 0.0), self.project_px(self.w, 0.0), self.project_px(0.0, self.h), self.project_px(self.w, self.h)];
        pts.iter().fold(Rect::from_min_max(pts[0], pts[0]), |r, p| r.union(Rect::from_min_max(*p, *p)))
    }

    /// The edge of a rounded rectangle, in the card's own px, corner by corner.
    fn ring(r: Rect, radius: f32) -> Vec<(f32, f32)> {
        const ARC: usize = 7;
        let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0);
        let corners = [(r.right() - radius, r.top() + radius, -90.0_f32), (r.right() - radius, r.bottom() - radius, 0.0), (r.left() + radius, r.bottom() - radius, 90.0), (r.left() + radius, r.top() + radius, 180.0)];
        let mut out = Vec::with_capacity(4 * (ARC + 1));
        for (cx, cy, from) in corners {
            for n in 0..=ARC {
                let a = (from + 90.0 * n as f32 / ARC as f32).to_radians();
                out.push((cx + radius * a.cos(), cy + radius * a.sin()));
            }
        }
        out
    }

    /// A rounded rectangle of the card, flat-coloured or showing a picture (the square `tex`
    /// names, laid over it).
    fn rounded(&self, painter: &egui::Painter, r: Rect, radius: f32, tex: Option<(egui::TextureId, Rect)>, tint: Color32) {
        let mut m = match tex {
            Some((id, _)) => egui::Mesh::with_texture(id),
            None => egui::Mesh::default(),
        };
        let uv_at = |x: f32, y: f32| match tex {
            Some((_, t)) => pos2(t.left() + t.width() * (x - r.left()) / r.width(), t.top() + t.height() * (y - r.top()) / r.height()),
            None => egui::epaint::WHITE_UV,
        };
        let (cx, cy) = (r.center().x, r.center().y);
        m.vertices.push(egui::epaint::Vertex { pos: self.project_px(cx, cy), uv: uv_at(cx, cy), color: tint });
        let ring = Self::ring(r, radius);
        for &(x, y) in &ring {
            m.vertices.push(egui::epaint::Vertex { pos: self.project_px(x, y), uv: uv_at(x, y), color: tint });
        }
        for n in 0..ring.len() as u32 {
            m.add_triangle(0, 1 + n, 1 + (n + 1) % ring.len() as u32);
        }
        painter.add(egui::Shape::mesh(m));
    }

    fn outline(&self, painter: &egui::Painter, r: Rect, radius: f32, color: Color32) {
        let pts = Self::ring(r, radius).into_iter().map(|(x, y)| self.project_px(x, y)).collect();
        painter.add(egui::Shape::closed_line(pts, egui::Stroke::new(1.0, color)));
    }

    /// `text` with its left end at `x`, `y` px of the card, following the card's slant.
    fn text(&self, painter: &egui::Painter, x: f32, y: f32, width: f32, text: &str, size: f32, bold: bool, center: bool, color: Color32) {
        let s = self.scale(x / self.w);
        let font = if bold { theme::semibold(size * s) } else { theme::regular(size * s) };
        // The room it has on screen: between where its two ends land, not as flat px.
        let (a, b) = if center { (x - width / 2.0, x + width / 2.0) } else { (x, x + width) };
        let room = (self.project_px(b, y).x - self.project_px(a, y).x).abs();
        let job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping { max_width: room.max(8.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') },
            ..egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color))
        };
        let galley = painter.layout_job(job);
        let (p0, p1) = (self.project_px(x, y), self.project_px(x + 100.0, y));
        let angle = (p1.y - p0.y).atan2(p1.x - p0.x);
        // Its middle on the line, turned about its start.
        let drop = galley.size().y / 2.0;
        let back = if center { galley.size().x / 2.0 } else { 0.0 };
        let pos = p0 + vec2(angle.sin() * drop - angle.cos() * back, -angle.cos() * drop - angle.sin() * back);
        painter.add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
    }
}

// ------------------------------------------------------------------ the bar

const BAR_W: f32 = 780.0;

fn frost(ui: &Ui, r: Rect, radius: f32) {
    crate::shader::frost(ui.painter(), r, crate::shader::Frost { look: [22.0, 1.25, 1.0], radius, opacity: 1.0, fade: 0.0 });
}

/// Whether the sidebar is out of the way here, coming in only on hover.
pub fn sidebar_hidden(app: &App) -> bool {
    app.page == Page::Ibaila && app.look().app.sidebar_autohide
}

/// Whether the pointer asks for the hidden sidebar: at the left edge, or over it once out.
pub fn side_wanted(ctx: &egui::Context) -> bool {
    let shown = ctx.data(|d| d.get_temp::<Rect>(egui::Id::new("ibaila-side-rect")));
    ctx.pointer_hover_pos().is_some_and(|p| p.x <= 12.0 || shown.is_some_and(|r| r.expand(10.0).contains(p)))
}

/// A round glass button of `radius` at `c`; `draw` paints what's on it.
fn round_button(ui: &mut Ui, c: Pos2, radius: f32, id: &str, active: bool, name: &str, draw: impl FnOnce(&Ui, Pos2, Color32)) -> egui::Response {
    let r = Rect::from_center_size(c, vec2(radius * 2.0, radius * 2.0));
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = widgets::named(resp, name);
    frost(ui, r, radius);
    let a = if active { 0.3 } else if resp.hovered() { 0.22 } else { 0.14 };
    ui.painter().circle_filled(c, radius, theme::glass(a));
    ui.painter().circle_stroke(c, radius, egui::Stroke::new(1.0, theme::glass(0.18)));
    draw(ui, c, theme::text());
    resp
}

fn set_video(app: &mut App, on: bool) {
    let on_song = app.current().is_some_and(|t| !t.has_video());
    app.actions.push(if on_song { Action::SongVideo(on) } else { Action::ToggleVideo });
}

/// The compact floating player: transport, the song with its progress line, lyrics, queue
/// and volume; Settings' gear, the round buttons and the search float around it.
pub fn minimal_bar(app: &mut App, ui: &mut Ui, slot: Rect, now: f64) {
    let ctx = ui.ctx().clone();
    let full = super::shell::floating_rect(app.look(), slot);
    let r = Rect::from_center_size(full.center(), vec2(full.width().min(BAR_W), full.height().min(54.0)));
    let clear = app.page == Page::Ibaila && app.shown_video().is_some();
    let radius = r.height() / 2.0;
    ui.interact(r, ui.scope_id().with("bar-back"), Sense::click());
    widgets::soft_shadow(ui, r.translate(vec2(0.0, 10.0)), radius, 40.0, 0.5);
    frost(ui, r, radius);
    ui.painter().rect_filled(r, radius, theme::with_alpha(Color32::from_rgb(20, 20, 26), if clear { 0.18 } else { 0.55 }));
    ui.painter().rect_stroke(r, radius, egui::Stroke::new(1.0, theme::glass(0.14)), egui::StrokeKind::Inside);
    let cy = r.center().y;
    let track = app.current().cloned();
    let playing = app.playing();
    let accent = app.accent_color();

    // Transport.
    let ctl = |ui: &mut Ui, x: f32, glyph: char, name: &str, active: bool, size: f32| -> bool {
        let rect = Rect::from_center_size(pos2(x, cy), vec2(36.0, 36.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let resp = widgets::icon_button(&mut child, glyph, size, name, active);
        if active {
            ui.painter().circle_filled(pos2(x, rect.bottom() - 1.0), 2.0, accent);
        }
        resp.clicked()
    };
    let x0 = r.left() + 30.0;
    if ctl(ui, x0, icon::SHUFFLE, crate::tr!("ui-shuffle"), app.queue.shuffled(), 15.0) {
        app.toggle_shuffle();
    }
    if ctl(ui, x0 + 38.0, icon::SKIP_BACK, crate::tr!("ui-previous"), false, 18.0) {
        app.prev();
    }
    let play = pos2(x0 + 80.0, cy);
    let presp = ui.interact(Rect::from_center_size(play, vec2(36.0, 36.0)), ui.scope_id().with("play"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let presp = widgets::named(presp, if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    if presp.hovered() {
        ui.painter().circle_filled(play, 18.0, theme::glass(0.12));
    }
    if playing || app.buffering {
        widgets::pause_bars(ui, play, 8.0, theme::text());
    } else {
        widgets::play_triangle(ui, play, 9.0, theme::text());
    }
    if presp.clicked() {
        app.toggle();
    }
    if ctl(ui, x0 + 122.0, icon::SKIP_FORWARD, crate::tr!("ui-next"), false, 18.0) {
        app.next();
    }
    let (rep_icon, rep_on) = match app.queue.repeat {
        super::queue::Repeat::Off => (icon::REPEAT, false),
        super::queue::Repeat::All => (icon::REPEAT, true),
        super::queue::Repeat::One => (icon::REPEAT_1, true),
    };
    if ctl(ui, x0 + 160.0, rep_icon, crate::tr!("ui-repeat"), rep_on, 15.0) {
        app.queue.repeat = app.queue.repeat.next();
    }

    // Right: lyrics, queue, volume.
    let vol = app.audio.volume();
    if ctl(ui, r.right() - 30.0, if vol <= 0.0 { icon::VOLUME_X } else { icon::VOLUME_2 }, crate::tr!("ui-volume"), false, 16.0) {
        super::mini::toggle_mute(app, ui);
    }
    if ctl(ui, r.right() - 68.0, icon::LIST_MUSIC, crate::tr!("ui-queue"), app.queue_shown(), 16.0) {
        app.toggle_queue();
    }
    if ctl(ui, r.right() - 106.0, icon::MIC_VOCAL, crate::tr!("settings-lyrics"), app.np_open && app.np_tab == super::NpTab::Lyrics, 16.0) {
        app.toggle_lyrics();
    }

    // The song, with its progress line under it.
    if let Some(t) = &track {
        let thumb = Rect::from_center_size(pos2(x0 + 214.0, cy - 2.0), vec2(34.0, 34.0));
        widgets::paint_cover(ui, thumb, &t.thumbs, 6.0, 0.0);
        let text_l = thumb.right() + 10.0;
        let text_r = r.right() - 126.0;
        let clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(text_l, r.top()), pos2(text_r, r.bottom())));
        clip.text(pos2(text_l, cy - 11.0), Align2::LEFT_CENTER, &t.title, theme::semibold(13.0), theme::text());
        clip.text(pos2(text_l, cy + 5.0), Align2::LEFT_CENTER, t.artist_line(), theme::regular(11.5), theme::with_alpha(theme::text(), 0.6));
        let line = Rect::from_min_max(pos2(thumb.left(), r.bottom() - 11.0), pos2(text_r, r.bottom() - 8.0));
        let status = app.audio.status.clone();
        let total = status.duration().map(|d| d.as_secs_f32()).or(t.duration.map(|d| d as f32)).unwrap_or(0.0);
        let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
        ui.painter().rect_filled(line, 2.0, theme::glass(0.2));
        if total > 0.0 {
            ui.painter().rect_filled(Rect::from_min_size(line.min, vec2(line.width() * (pos / total).clamp(0.0, 1.0), line.height())), 2.0, theme::text());
        }
        let hit = ui.interact(line.expand2(vec2(0.0, 7.0)), ui.scope_id().with("seek"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if total > 0.0
            && let Some(p) = hit.interact_pointer_pos()
        {
            let to = ((p.x - line.left()) / line.width()).clamp(0.0, 1.0) * total;
            if hit.dragged() {
                app.seek_drag = Some(to);
            }
            if hit.drag_stopped() || hit.clicked() {
                app.seek_drag = None;
                app.actions.push(Action::Seek(to));
            }
        }
    }
    if playing {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    floating_controls(app, ui, r, now);
}

/// Everything that floats over the screen: back, forward and refresh at the top left;
/// search, the video switch and the account over the player's right end.
fn floating_controls(app: &mut App, ui: &mut Ui, bar: Rect, _now: f64) {
    // Now playing (the full lyrics, the video) has its own buttons up there: nothing floats over it.
    if app.np_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let x = screen.left() + if sidebar_hidden(app) { 0.0 } else { super::shell::rail_w(app) } + 26.0;
    let y = screen.top() + 30.0;
    if round_button(ui, pos2(x, y), 17.0, "nav-back", false, crate::tr!("nav-back"), |ui, c, col| widgets::icon_at(ui, c, icon::CHEVRON_LEFT, 17.0, col)).clicked() {
        app.nav_back(&ctx);
    }
    if round_button(ui, pos2(x + 42.0, y), 17.0, "nav-forward", false, crate::tr!("nav-forward"), |ui, c, col| widgets::icon_at(ui, c, icon::CHEVRON_RIGHT, 17.0, col)).clicked() {
        app.nav_forward();
    }
    let rr = Rect::from_center_size(pos2(x + 84.0, y), vec2(34.0, 34.0));
    frost(ui, rr, 17.0);
    ui.painter().circle_filled(rr.center(), 17.0, theme::glass(0.14));
    ui.painter().circle_stroke(rr.center(), 17.0, egui::Stroke::new(1.0, theme::glass(0.18)));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rr));
    if super::shell::refresh_button(&mut child).clicked() {
        app.refresh();
    }

    // Over the player's right end.
    let by = bar.top() - 30.0;
    let acc = pos2(bar.right() - 20.0, by);
    let resp = ui.interact(Rect::from_center_size(acc, vec2(40.0, 40.0)), ui.scope_id().with("account"), Sense::click());
    super::shell::account_button(app, ui, Rect::from_center_size(acc, vec2(28.0, 28.0)), resp, 14.0);

    let search_id = egui::Id::new("ibaila-search-open");
    let open = ctx.data(|d| d.get_temp::<bool>(search_id)).unwrap_or(false);
    let t = theme::ease_out(theme::anim_bool(&ctx, "ibaila-search-t", open, 0.3));
    // While the field is out the other round buttons give it their room.
    let buttons = t < 0.02;
    if buttons && round_button(ui, pos2(bar.right() - 64.0, by), 20.0, "search", false, "Search", |ui, c, col| widgets::icon_at(ui, c, icon::SEARCH, 17.0, col)).clicked() {
        ctx.data_mut(|d| d.insert_temp(search_id, true));
        ctx.data_mut(|d| d.insert_temp(search_id.with("focus"), true));
    }

    video_switch(app, ui, pos2(bar.right() - 108.0, by), buttons);
    if app.page == Page::Ibaila && buttons {
        // The album carousel, on or off.
        let albums = albums_on(&ctx);
        let grid = |ui: &Ui, c: Pos2, col: Color32| {
            for (dx, dy) in [(-4.5, -4.5), (4.5, -4.5), (-4.5, 4.5), (4.5, 4.5)] {
                ui.painter().rect_stroke(Rect::from_center_size(c + vec2(dx, dy), vec2(7.0, 7.0)), 2.0, egui::Stroke::new(1.5, col), egui::StrokeKind::Inside);
            }
        };
        if round_button(ui, pos2(bar.right() - 152.0, by), 20.0, "albums", albums, "Albums", grid).clicked() {
            ctx.data_mut(|d| d.insert_temp(albums_id(), !albums));
        }
        // Lyrics over the video, on or off.
        if app.shown_video().is_some() {
            let on = ctx.data(|d| d.get_temp::<bool>(lyrics_id())).unwrap_or(true);
            if round_button(ui, pos2(bar.right() - 196.0, by), 20.0, "lyrics-over", on, "Lyrics", |ui, c, col| widgets::icon_at(ui, c, icon::MIC_VOCAL, 17.0, col)).clicked() {
                ctx.data_mut(|d| d.insert_temp(lyrics_id(), !on));
            }
        }
    }
    if t >= 0.02 {
        search_field(app, ui, bar, by, t, open);
    }
}

/// The search field: grows out of the search button to the left when it's clicked, and
/// folds back into it. Enter shows the results in the panel.
fn search_field(app: &mut App, ui: &mut Ui, bar: Rect, by: f32, t: f32, open: bool) {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new("ibaila-search-open");
    let right = bar.right() - 64.0 + 20.0;
    let full = (bar.width() * 0.72).clamp(260.0, 560.0);
    let r = Rect::from_min_max(pos2(right - (40.0 + (full - 40.0) * t), by - 20.0), pos2(right, by + 20.0));
    frost(ui, r, 20.0);
    ui.painter().rect_filled(r, 20.0, theme::glass(0.14 + 0.06 * t));
    ui.painter().rect_stroke(r, 20.0, egui::Stroke::new(1.0, theme::glass(0.2)), egui::StrokeKind::Inside);
    // The magnifier slides from the button's middle to the field's start.
    let icon_at = pos2(egui::lerp(r.right() - 20.0..=r.left() + 24.0, t), r.center().y);
    widgets::icon_at(ui, icon_at, icon::SEARCH, 17.0, theme::with_alpha(theme::text(), 0.55 + 0.35 * (1.0 - t)));
    let hit = ui.interact(Rect::from_center_size(icon_at, vec2(36.0, 36.0)), id.with("icon"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit.clicked() && open {
        ctx.data_mut(|d| d.insert_temp(id, false));
    }
    if t < 0.75 || !open {
        return;
    }
    // The text on the field's middle line, clear of the magnifier.
    let inner = Rect::from_min_max(pos2(r.left() + 46.0, r.top()), pos2(r.right() - 18.0, r.bottom()));
    let mut text = std::mem::take(&mut app.search_text);
    let resp = ui.put(
        inner,
        egui::TextEdit::singleline(&mut text)
            .hint_text(RichText::new("Search songs, albums, artists").color(theme::with_alpha(theme::text(), 0.45)))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .vertical_align(egui::Align::Center)
            .font(theme::regular(14.5))
            .desired_width(inner.width())
            .min_size(inner.size()),
    );
    app.search_text = text;
    if ctx.data_mut(|d| d.remove_temp::<bool>(id.with("focus"))).unwrap_or(false) {
        resp.request_focus();
    }
    let q = app.search_text.trim().to_owned();
    let entered = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    if resp.lost_focus() && entered && !q.is_empty() {
        open_search(app, &ctx, q);
    }
    // Esc, or clicking away from an empty field, folds it back up.
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || (resp.lost_focus() && !entered && app.search_text.trim().is_empty()) {
        ctx.data_mut(|d| d.insert_temp(id, false));
    }
}

/// The switch for the song's music video, and turning it on by itself on this screen.
fn video_switch(app: &mut App, ui: &mut Ui, c: Pos2, draw: bool) {
    let ctx = ui.ctx().clone();
    let (off_id, auto_id, was_id) = (egui::Id::new("ibaila-video-off"), egui::Id::new("ibaila-video-auto"), egui::Id::new("ibaila-video-was-auto"));
    let on = app.video_picked();
    let here = app.page == Page::Ibaila;
    let was_auto = ctx.data(|d| d.get_temp::<bool>(was_id)).unwrap_or(false);
    // Leaving the screen gives back what it turned on.
    if !here {
        if was_auto && on {
            set_video(app, false);
        }
        ctx.data_mut(|d| d.insert_temp(was_id, false));
        return;
    }
    let has = app.current().is_some_and(|t| t.has_video()) || app.song_video().is_some();
    if !has {
        return;
    }
    let off = ctx.data(|d| d.get_temp::<bool>(off_id)).unwrap_or(false);
    let song = app.current().map(|t| t.id.clone());
    let last = ctx.data(|d| d.get_temp::<Option<String>>(auto_id)).flatten();
    // Once for each song, unless it was switched off here.
    if !off && !on && song != last {
        ctx.data_mut(|d| {
            d.insert_temp(auto_id, song.clone());
            d.insert_temp(was_id, true);
        });
        set_video(app, true);
    }
    if !draw {
        return;
    }
    let resp = round_button(ui, c, 20.0, "video", on, "Video", |ui, c, col| {
        let r = Rect::from_center_size(c, vec2(18.0, 13.0));
        ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(1.6, col), egui::StrokeKind::Inside);
        widgets::play_triangle(ui, c + vec2(0.5, 0.0), 3.2, col);
    });
    if resp.clicked() {
        ctx.data_mut(|d| d.insert_temp(off_id, on));
        set_video(app, !on);
    }
}
