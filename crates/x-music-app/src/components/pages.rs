use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, Context, Div, ElementId, MouseButton, MouseDownEvent, Render, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use x_music_core::{AudioFormat, CoverId, Playlist, PlaylistId, PlaylistKind, Route, Track, TrackId};
use x_music_i18n::{
    Locale, MessageKey, format_number, format_playlist_count, format_track_count,
    format_total_duration, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::{LibraryBrowse, XMusicApp},
    components::{
        A11yState, AccessibleControl, PLAYER_DOCK_HEIGHT, TITLEBAR_HEIGHT, discover, playlist_page,
        row_play_requested, search_page, settings, text_tooltip,
    },
    covers, icons,
    theme::Theme,
};

#[derive(Clone, Debug)]
struct PlaylistDrag {
    playlist_id: PlaylistId,
    from: usize,
    title: String,
}

struct PlaylistDragPreview {
    title: String,
    theme: Theme,
}

impl Render for PlaylistDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(theme.accent_border)
            .bg(theme.panel_strong)
            .text_size(px(12.0))
            .font(theme.ui_font(560.0))
            .text_color(theme.text)
            .child(self.title.clone())
    }
}

/// Route dispatcher for the main content column. The root shell owns vertical
/// scrolling, so pages must return a plain column without another root scroll.
pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let route = app.state.route;
    let page: AnyElement = match route {
        Route::Discover => div()
            .w_full()
            .min_w(px(0.0))
            .child(discover::render(app, window, cx))
            .into_any_element(),
        Route::Search => div()
            .w_full()
            .min_w(px(0.0))
            .child(search_page::render(app, window, cx))
            .into_any_element(),
        Route::Playlist => div()
            .w_full()
            .min_w(px(0.0))
            .child(playlist_page::render(app, window, cx))
            .into_any_element(),
        Route::Library => div()
            .w_full()
            .min_w(px(0.0))
            .child(render_library(app, cx))
            .into_any_element(),
        Route::Playlists => div()
            .w_full()
            .min_w(px(0.0))
            .child(render_playlists(app, cx))
            .into_any_element(),
        Route::Recent => div()
            .w_full()
            .min_w(px(0.0))
            .child(render_collection(
                app,
                cx,
                "recent",
                MessageKey::RecentTitle,
                MessageKey::RecentSubtitle,
                MessageKey::NavRecent,
                icons::CLOCK,
                Collection::Recent,
            ))
            .into_any_element(),
        Route::Favorites => div()
            .w_full()
            .min_w(px(0.0))
            .child(render_collection(
                app,
                cx,
                "favorites",
                MessageKey::FavoritesTitle,
                MessageKey::FavoritesSubtitle,
                MessageKey::NavFavorites,
                icons::HEART_FILLED,
                Collection::Favorites,
            ))
            .into_any_element(),
        Route::Local => div()
            .w_full()
            .min_w(px(0.0))
            .child(render_local(app, cx))
            .into_any_element(),
        Route::Settings => div()
            .w_full()
            .min_w(px(0.0))
            .child(settings::render(app, window, cx))
            .into_any_element(),
    };

    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(page)
}

pub(crate) fn content_width(app: &XMusicApp) -> f32 {
    let metrics = app.metrics();
    (app.width - metrics.sidebar_width - metrics.horizontal_padding * 2.0).max(0.0)
}

pub(crate) fn playlist_cover_ids(app: &XMusicApp, playlist: &Playlist) -> Vec<CoverId> {
    let mut covers = Vec::with_capacity(4);
    for track_id in &playlist.track_ids {
        if !app.state.library.is_track_visible(*track_id) {
            continue;
        }
        if let Some(cover) = app.state.library.track(*track_id).map(|track| track.cover)
            && !covers.contains(&cover)
        {
            covers.push(cover);
            if covers.len() == 4 {
                break;
            }
        }
    }
    covers
}

pub(crate) fn playlist_cover_paths(
    app: &XMusicApp,
    playlist: &Playlist,
) -> Vec<Option<PathBuf>> {
    let mut covers = Vec::with_capacity(4);
    let mut paths = Vec::with_capacity(4);
    for track_id in &playlist.track_ids {
        if !app.state.library.is_track_visible(*track_id) {
            continue;
        }
        if let Some(track) = app.state.library.track(*track_id)
            && !covers.contains(&track.cover)
        {
            covers.push(track.cover);
            paths.push(
                app.track_cover_path(track.id)
                    .map(|path| path.to_path_buf()),
            );
            if covers.len() == 4 {
                break;
            }
        }
    }
    paths
}

pub(crate) fn themed_collage(
    theme: &Theme,
    cover_ids: &[CoverId],
    cover_paths: &[Option<PathBuf>],
    size: f32,
    radius: f32,
    gap: f32,
) -> Div {
    let mut distinct = Vec::with_capacity(4);
    for cover_id in cover_ids {
        if !distinct.contains(cover_id) {
            distinct.push(*cover_id);
            if distinct.len() == 4 {
                break;
            }
        }
    }

    let base = div()
        .relative()
        .flex_shrink_0()
        .w(px(size))
        .h(px(size))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(theme.panel_strong)
        .border_1()
        .border_color(theme.border);

    if distinct.is_empty() {
        let icon_size = (size * 0.26).clamp(22.0, 46.0);
        return base
            .flex()
            .items_center()
            .justify_center()
            .child(icons::icon(icons::DISC, icon_size, theme.text_faint));
    }

    if distinct.len() == 1 {
        return base.child(covers::track_cover(
            distinct[0],
            cover_paths.first().and_then(|path| path.as_deref()),
            size,
            0.0,
        ));
    }

    let cell = ((size - gap) / 2.0).max(1.0);
    let positions = [
        (0.0, 0.0),
        (cell + gap, 0.0),
        (0.0, cell + gap),
        (cell + gap, cell + gap),
    ];
    let mut cells: [Option<CoverId>; 4] = [None; 4];
    let mut paths: [Option<PathBuf>; 4] = std::array::from_fn(|_| None);
    match distinct.len() {
        2 => {
            cells[0] = Some(distinct[0]);
            cells[3] = Some(distinct[1]);
            paths[0] = cover_paths.first().and_then(|path| path.clone());
            paths[3] = cover_paths.get(1).and_then(|path| path.clone());
        }
        3 => {
            cells[0] = Some(distinct[0]);
            cells[1] = Some(distinct[1]);
            cells[2] = Some(distinct[2]);
            paths[0] = cover_paths.first().and_then(|path| path.clone());
            paths[1] = cover_paths.get(1).and_then(|path| path.clone());
            paths[2] = cover_paths.get(2).and_then(|path| path.clone());
        }
        _ => {
            for (index, (slot, cover_id)) in cells.iter_mut().zip(distinct.iter()).enumerate() {
                *slot = Some(*cover_id);
                paths[index] = cover_paths.get(index).and_then(|path| path.clone());
            }
        }
    }

    let mut collage = base;
    for (index, cell_cover) in cells.into_iter().enumerate() {
        let (left, top) = positions[index];
        let tile = if let Some(cover_id) = cell_cover {
            covers::track_cover(cover_id, paths[index].as_deref(), cell, 0.0)
        } else {
            let icon_size = (cell * 0.42).clamp(16.0, 42.0);
            div()
                .relative()
                .w(px(cell))
                .h(px(cell))
                .overflow_hidden()
                .bg(theme.panel_strong)
                .child(
                    div()
                        .absolute()
                        .right(px(-cell * 0.2))
                        .bottom(px(-cell * 0.2))
                        .size(px(cell * 0.72))
                        .rounded_full()
                        .bg(theme.accent_soft),
                )
                .child(
                    div()
                        .absolute()
                        .left(px((cell - icon_size) / 2.0))
                        .top(px((cell - icon_size) / 2.0))
                        .child(icons::icon(icons::DISC, icon_size, theme.text_faint)),
                )
        };
        collage = collage.child(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .child(tile),
        );
    }
    collage
}

pub(crate) fn meta_dot(theme: &Theme) -> Div {
    div()
        .flex_none()
        .size(px(3.0))
        .rounded_full()
        .bg(theme.text_faint)
}

pub(crate) fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_data: Option<&'static [u8]>,
    theme: &Theme,
) -> Stateful<Div> {
    primary_button_with_height(id, label, icon_data, theme, 40.0)
}

pub(crate) fn primary_button_with_height(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_data: Option<&'static [u8]>,
    theme: &Theme,
    height: f32,
) -> Stateful<Div> {
    let compact = height < 38.0;
    let horizontal_padding = if compact { 12.0 } else { 17.0 };
    let icon_size = if compact { 14.0 } else { 15.0 };
    let fill = theme.primary_fill();
    let hover_bg = theme.primary_fill_hover();
    let active_bg = theme.primary_fill_active();
    let ink = theme.accent_ink;
    let border = theme.primary_border_color();
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    let shadow = theme.accent_shadow();
    let mut button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(height))
        .px(px(horizontal_padding))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(fill)
        .shadow(shadow)
        .cursor_pointer()
        .text_size(px(12.5))
        .font(font)
        .text_color(ink)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg));
    if let Some(icon_data) = icon_data {
        button = button.child(icons::icon(icon_data, icon_size, ink));
    }
    button.child(label.into())
}

pub(crate) fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_data: Option<&'static [u8]>,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let color = theme.text;
    let border = theme.border;
    let hover_border = theme.border_strong;
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    let mut button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(40.0))
        .px(px(15.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(theme.panel)
        .cursor_pointer()
        .text_size(px(12.5))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg));
    if let Some(icon_data) = icon_data {
        button = button.child(icons::icon(icon_data, 15.0, color));
    }
    button.child(label.into())
}

pub(crate) fn quiet_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_data: Option<&'static [u8]>,
    trailing_icon: Option<&'static [u8]>,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let muted = theme.text_muted;
    let strong = theme.text;
    let radius = theme.radius_sm;
    let font = theme.ui_font(550.0);
    let mut button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(radius))
        .cursor_pointer()
        .text_size(px(12.0))
        .font(font)
        .text_color(muted)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg).text_color(strong))
        .active(move |style| style.bg(active_bg));
    if let Some(icon_data) = icon_data {
        button = button.child(icons::icon(icon_data, 14.0, muted));
    }
    button = button.child(label.into());
    if let Some(icon_data) = trailing_icon {
        button = button.child(icons::icon(icon_data, 13.0, muted));
    }
    button
}

pub(crate) fn icon_square(
    id: impl Into<ElementId>,
    icon_data: &'static [u8],
    icon_size: f32,
    active: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let bg = if active {
        theme.accent_soft
    } else {
        theme.panel.opacity(0.0)
    };
    let border = if active {
        theme.accent_border
    } else {
        theme.border.opacity(0.0)
    };
    let color = if active { theme.accent } else { theme.text_muted };
    let radius = theme.radius_sm;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(34.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(icons::icon(icon_data, icon_size, color))
}

pub(crate) fn filter_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: Option<String>,
    selected: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = if selected {
        theme.accent_soft
    } else {
        theme.panel_hover
    };
    let active_bg = theme.panel_active;
    let bg = if selected { theme.accent_soft } else { theme.panel };
    let border = if selected {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if selected { theme.accent } else { theme.text_muted };
    let count_color = if selected { theme.accent } else { theme.text_tertiary };
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    let mono = theme.mono_font(500.0);
    let mut pill = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(36.0))
        .px(px(13.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.0))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg));
    if selected {
        pill = pill.child(icons::icon(icons::CHECK, 12.0, color));
    }
    pill = pill.child(label.into());
    if let Some(count) = count {
        pill = pill.child(
            div()
                .text_size(px(11.0))
                .font(mono)
                .text_color(count_color)
                .child(count),
        );
    }
    pill
}

pub(crate) fn pill_badge(
    label: impl Into<SharedString>,
    accent: bool,
    icon_data: Option<&'static [u8]>,
    theme: &Theme,
) -> Div {
    let bg = if accent {
        theme.accent_soft
    } else {
        theme.panel
    };
    let border = if accent {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if accent {
        theme.accent
    } else {
        theme.text_muted
    };
    let font = theme.ui_font(600.0);
    let radius = theme.radius_sm;
    let mut badge = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(9.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(11.0))
        .font(font)
        .text_color(color)
        .whitespace_nowrap();
    if let Some(icon_data) = icon_data {
        badge = badge.child(icons::icon(icon_data, 12.0, color));
    }
    badge.child(label.into())
}

pub(crate) fn page_heading(
    theme: &Theme,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    title_size: f32,
) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w(px(240.0))
        .flex_col()
        .gap(px(7.0))
        .child(
            div()
                .text_size(px(title_size))
                .line_height(px(title_size * 1.12))
                .font(theme.display_font(700.0))
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(640.0))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(theme.text_muted)
                .child(subtitle.into()),
        )
}

pub(crate) fn section_heading(
    theme: &Theme,
    title: impl Into<SharedString>,
    meta: Option<String>,
) -> Div {
    let mut row = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(18.0))
                .line_height(px(24.0))
                .font(if theme.is_vinyl_atelier() {
                    theme.display_font(650.0)
                } else {
                    theme.ui_font(650.0)
                })
                .text_color(theme.text)
                .child(title.into()),
        );
    if let Some(meta) = meta {
        row = row.child(
            div()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_tertiary)
                .child(meta),
        );
    }
    row
}

pub(crate) fn empty_panel(
    theme: &Theme,
    icon_data: &'static [u8],
    title: Option<String>,
    body: String,
) -> Div {
    let mut panel = div()
        .w_full()
        .min_h(px(236.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .px(px(28.0))
        .py(px(34.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_center()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(52.0))
                .rounded(px(theme.radius_lg))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icon_data, 22.0, theme.accent)),
        );
    if let Some(title) = title {
        panel = panel.child(
            div()
                .text_size(px(19.0))
                .line_height(px(25.0))
                .font(theme.display_font(650.0))
                .text_color(theme.text)
                .child(title),
        );
    }
    panel.child(
        div()
            .max_w(px(460.0))
            .text_size(px(12.5))
            .line_height(px(20.0))
            .text_color(theme.text_muted)
            .child(body),
    )
}

pub(crate) fn playlist_grid_columns(content_w: f32) -> usize {
    if content_w >= 800.0 {
        4
    } else if content_w >= 560.0 {
        3
    } else if content_w >= 380.0 {
        2
    } else {
        1
    }
}

pub(crate) fn playlist_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    playlist: &Playlist,
    id_prefix: &'static str,
    card_w: f32,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let locale = app.locale();
    let playlist_id = playlist.id.clone();
    let name = playlist.name.clone();
    let description = playlist.description.trim().to_owned();
    let kind = playlist.kind;
    let curator = playlist.curator.trim().to_owned();
    let track_count = playlist.track_ids.len();
    let duration = app.format_playlist_duration(playlist);
    let updated = app.format_updated(playlist.updated_days_ago);
    let cover_ids = playlist_cover_ids(app, playlist);
    let cover_paths = playlist_cover_paths(app, playlist);
    let card_id = format!("{id_prefix}-{}", playlist.id.0);
    let open_id = format!("{card_id}-open");
    let play_id = format!("{card_id}-play");
    let open_key = FocusKey::scoped(
        "page-playlist-open",
        format!("{id_prefix}:{}", playlist.id.0),
    );
    let play_key = FocusKey::scoped(
        "page-playlist-play",
        format!("{id_prefix}:{}", playlist.id.0),
    );
    let open_label = trf(
        locale,
        MessageKey::A11yOpenPlaylist,
        &[("name", playlist.name.as_str())],
    );
    let play_label = trf(
        locale,
        MessageKey::A11yPlayPlaylist,
        &[("name", playlist.name.as_str())],
    );
    let cover_size = (card_w - 20.0).clamp(96.0, 260.0);
    let is_current = app.state.playback.context_playlist.as_ref() == Some(&playlist.id);
    let hover_bg = theme.panel_hover;
    let hover_border = theme.border_strong;
    let play_hover = theme.accent_2;
    let play_active = theme.accent;
    let ink = theme.accent_ink;
    let border_hover_color = theme.accent_border;
    let accent_shadow = theme.accent_shadow();

    let curator_line = if curator.is_empty() {
        match kind {
            PlaylistKind::User => tr(locale, MessageKey::CommonYou).to_owned(),
            PlaylistKind::Curated => tr(locale, MessageKey::CommonCurated).to_owned(),
        }
    } else {
        match kind {
            PlaylistKind::User => {
                trf(locale, MessageKey::PlaylistCreatedBy, &[("name", &curator)])
            }
            PlaylistKind::Curated => {
                trf(locale, MessageKey::PlaylistCuratedBy, &[("name", &curator)])
            }
        }
    };

    let cover_wrap = div()
        .relative()
        .w_full()
        .flex_none()
        .child(themed_collage(
            &theme,
            &cover_ids,
            &cover_paths,
            cover_size,
            theme.radius_lg,
            2.0,
        ));

    let top_row = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(11.0))
                .font(theme.ui_font(550.0))
                .text_color(theme.text_tertiary)
                .child(curator_line),
        );
    let mut top_info = div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(top_row)
        .child(
            div()
                .line_clamp(2)
                .text_size(px(15.0))
                .line_height(px(20.0))
                .font(theme.ui_font(620.0))
                .text_color(theme.text)
                .child(name),
        );
    if !description.is_empty() {
        top_info = top_info.child(
            div()
                .line_clamp(2)
                .text_size(px(11.5))
                .line_height(px(17.0))
                .text_color(theme.text_muted)
                .child(description),
        );
    }

    let meta = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_muted)
                .child(format_track_count(locale, track_count)),
        )
        .child(meta_dot(&theme))
        .child(
            div()
                .text_size(px(11.0))
                .font(theme.ui_font(500.0))
                .text_color(theme.text_muted)
                .child(duration),
        )
        .child(meta_dot(&theme))
        .child(
            div()
                .text_size(px(11.0))
                .font(theme.ui_font(500.0))
                .text_color(theme.text_tertiary)
                .child(updated),
        );

    let mut footer = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(meta);
    if track_count > 0 {
        let play_playlist_id = playlist.id.clone();
        let play_button = div()
            .id(play_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(32.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(border_hover_color)
            .bg(theme.accent)
            .shadow(accent_shadow)
            .cursor_pointer()
            .hover(move |style| style.bg(play_hover))
            .active(move |style| style.bg(play_active))
            .a11y(app, cx, play_key, Role::Button, play_label, A11yState::None)
            .a11y_activate(cx, move |app, _, cx| {
                app.play_playlist(play_playlist_id.clone(), 0, cx)
            })
            .child(icons::icon(icons::PLAY, 13.0, ink));
        footer = footer.child(play_button);
    }

    let info = div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(10.0))
        .child(top_info)
        .child(footer);

    let pressed_bg = theme.panel_active;
    let current_bg = theme.active_row_bg();
    let current_border = theme.accent_border;
    let surface_border = if is_current {
        current_border
    } else {
        theme.border
    };
    let open_surface = div()
        .id(open_id)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .p(px(10.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(surface_border)
        .bg(theme.panel)
        .when(is_current, |el| el.bg(current_bg))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(pressed_bg))
        .a11y(
            app,
            cx,
            open_key,
            Role::Button,
            open_label,
            A11yState::Selected(is_current),
        )
        .a11y_activate(cx, move |app, window, cx| {
            app.open_playlist(playlist_id.clone(), window, cx)
        })
        .child(cover_wrap)
        .child(info);

    div()
        .id(card_id)
        .flex()
        .flex_none()
        .flex_col()
        .w(px(card_w))
        .child(open_surface)
}

pub(crate) fn playlist_grid(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    playlists: &[Playlist],
    id_prefix: &'static str,
    content_w: f32,
) -> Div {
    if playlists.is_empty() {
        return div().w_full();
    }
    let columns = playlist_grid_columns(content_w);
    let gap = if columns >= 3 { 14.0 } else { 12.0 };
    let card_width = ((content_w - gap * (columns as f32 - 1.0) - 1.0) / columns as f32).max(120.0);
    let mut rows = Vec::new();
    for chunk in playlists.chunks(columns) {
        let mut row = div().w_full().flex().gap(px(gap));
        for playlist in chunk {
            row = row.child(playlist_card(app, cx, playlist, id_prefix, card_width));
        }
        rows.push(row);
    }
    div().w_full().min_w(px(0.0)).flex().flex_col().gap(px(gap)).children(rows)
}

#[derive(Clone)]
pub(crate) enum TrackPlayContext {
    Standalone,
    Playlist(PlaylistId),
}

/// Upper bound for content above a track table (page header, banners, toolbar)
/// inside the shared vertical scroll container.
const TRACK_TABLE_HEADER_ALLOWANCE: f32 = 720.0;
const TRACK_TABLE_OVERSCAN_ROWS: usize = 8;

fn scroll_top_from_offset(offset_y: f32) -> f32 {
    (-offset_y).max(0.0)
}

/// Compute a conservative visible row window for a large track table.
///
/// The root scroll container also scrolls page headers, so the table's exact
/// top offset is unknown here. Subtracting a generous header allowance keeps
/// the start index from skipping visible rows; the overscan covers the rest.
fn virtual_row_range(
    total: usize,
    row_stride: f32,
    scroll_top: f32,
    viewport_height: f32,
) -> (usize, usize) {
    if total == 0 {
        return (0, 0);
    }
    let stride = row_stride.max(1.0);
    let scroll_top = scroll_top.max(0.0);
    let viewport_height = viewport_height.max(0.0);
    let start = (((scroll_top - TRACK_TABLE_HEADER_ALLOWANCE).max(0.0)) / stride).floor() as usize;
    let start = start.saturating_sub(TRACK_TABLE_OVERSCAN_ROWS);
    let end = (((scroll_top + viewport_height) / stride).ceil() as usize)
        .saturating_add(TRACK_TABLE_OVERSCAN_ROWS)
        .max(start.saturating_add(1))
        .min(total);
    let start = start.min(end.saturating_sub(1));
    (start, end)
}

pub(crate) fn track_table(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    list_id: &'static str,
    tracks: &[Track],
    context: TrackPlayContext,
    content_w: f32,
) -> Div {
    if tracks.is_empty() {
        return div().w_full();
    }
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let is_playing = app.is_playing();
    let active_id = app.active_track_id();
    let dense = app.metrics().dense_height;
    let row_height = if dense { 48.0 } else { 56.0 };
    let cover_size = if dense { 36.0 } else { 40.0 };
    let bar_inset = if dense { 10.0 } else { 12.0 };
    let show_album = content_w >= 730.0;
    let show_quality = content_w >= 560.0;
    let album_width = (content_w * 0.17).clamp(112.0, 158.0);
    let row_hover = theme.panel_hover;
    let row_active = theme.panel_active;
    let active_indicator = theme.active_indicator();
    let active_title_color = if theme.is_vinyl_atelier() {
        theme.text
    } else {
        theme.accent
    };
    let title_size = if theme.is_vinyl_atelier() { 14.0 } else { 13.0 };
    let cover_radius = theme.radius_sm;
    let row_text_font = if theme.is_vinyl_atelier() {
        theme.display_font(620.0)
    } else {
        theme.ui_font(580.0)
    };
    let row_active_font = if theme.is_vinyl_atelier() {
        theme.display_font(700.0)
    } else {
        theme.ui_font(620.0)
    };
    let row_subtitle_font = theme.ui_font(450.0);
    let mono_font = theme.mono_font(500.0);
    let chip_font = theme.mono_font(600.0);
    let duration_font = theme.mono_font(500.0);
    let ordered_ids: Vec<TrackId> = tracks.iter().map(|track| track.id).collect();
    let row_stride = row_height + 1.0;
    let viewport_height = (app.height - TITLEBAR_HEIGHT - PLAYER_DOCK_HEIGHT).max(240.0);
    let scroll_top = scroll_top_from_offset(app.content_scroll.offset().y.as_f32());
    let (row_start, row_end) =
        virtual_row_range(tracks.len(), row_stride, scroll_top, viewport_height);

    let mut table = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.card_backdrop())
        .overflow_hidden();

    if row_start > 0 {
        table = table.child(div().h(px(row_start as f32 * row_stride)));
    }

    for (index, track) in tracks.iter().enumerate().take(row_end).skip(row_start) {
        if index > 0 {
            table = table.child(div().h(px(1.0)).mx(px(10.0)).bg(theme.divider));
        }

        let active = active_id == Some(track.id);
        let liked = track.liked;
        let track_id = track.id;
        let selected = app.is_track_selected(track_id);
        let select_id = format!("{list_id}-select-{}", track.id.0);
        let select_key = FocusKey::scoped("page-track-select", format!("{list_id}:{}", track.id.0));
        let select_label = trf(
            locale,
            if selected {
                MessageKey::A11yDeselectTrack
            } else {
                MessageKey::A11ySelectTrack
            },
            &[("title", track.title.as_str())],
        );
        let select_hover = theme.panel_hover;
        let select_accent = theme.accent;
        let select_border = theme.border;
        let select_soft = theme.accent_soft;
        let ordered_for_select = ordered_ids.clone();
        let ordered_for_play = ordered_ids.clone();
        let playlist_for_context = match &context {
            TrackPlayContext::Playlist(id) => Some(id.clone()),
            TrackPlayContext::Standalone => None,
        };
        let missing = app.is_track_missing(track_id);
        let missing_path = app
            .state
            .library
            .source_path(track_id)
            .map(|path| Path::new(path).display().to_string())
            .unwrap_or_default();
        let missing_label = tr(locale, MessageKey::PlayerMissingFile).to_owned();
        let missing_tooltip = trf(
            locale,
            MessageKey::LocalTrackMissingTooltip,
            &[("path", missing_path.as_str())],
        );
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
        let row_id = format!("{list_id}-row-{}", track.id.0);
        let play_id = format!("{row_id}-play");
        let like_id = format!("{row_id}-like");
        let add_id = format!("{row_id}-add");
        let play_key = FocusKey::scoped("page-track-play", format!("{list_id}:{}", track.id.0));
        let play_focus_key = play_key.clone();
        let like_key = FocusKey::scoped("page-track-like", format!("{list_id}:{}", track.id.0));
        let add_key = FocusKey::scoped("page-track-add", format!("{list_id}:{}", track.id.0));
        let play_label = trf(
            locale,
            if active && is_playing {
                MessageKey::A11yPauseTrack
            } else {
                MessageKey::A11yPlayTrack
            },
            &[("title", track.title.as_str())],
        );
        let like_label = trf(
            locale,
            if liked {
                MessageKey::A11yUnlikeTrack
            } else {
                MessageKey::A11yLikeTrack
            },
            &[("title", track.title.as_str())],
        );
        let add_label = trf(
            locale,
            MessageKey::A11yAddTrackToPlaylist,
            &[("title", track.title.as_str())],
        );
        let play_context = context.clone();
        let subtitle = if show_album || track.album.trim().is_empty() {
            track.artist.clone()
        } else {
            trf(
                locale,
                MessageKey::CombinedArtistAlbum,
                &[
                    ("artist", track.artist.as_str()),
                    ("album", track.album.as_str()),
                ],
            )
        };

        let index_marker = if active {
            div()
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(
                    if is_playing { icons::PAUSE } else { icons::PLAY },
                    12.0,
                    theme.accent,
                ))
        } else {
            div()
                .text_size(px(11.0))
                .font(mono_font.clone())
                .text_color(theme.text_tertiary)
                .child(format_number(region, (index + 1) as u64))
        };

        let select_button = div()
            .id(select_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(20.0))
            .rounded(px(theme.radius_sm))
            .border_1()
            .border_color(if selected { select_accent } else { select_border })
            .bg(if selected { select_soft } else { select_border.opacity(0.0) })
            .cursor_pointer()
            .hover(move |style| style.bg(select_hover))
            .a11y(
                app,
                cx,
                select_key,
                Role::CheckBox,
                select_label,
                A11yState::Toggled(selected),
            )
            .a11y_activate_with_modifiers(cx, move |app, _, cx, modifiers| {
                if modifiers.shift {
                    app.select_track_range(&ordered_for_select, track_id, cx);
                } else {
                    app.toggle_track_selection(track_id, cx);
                }
            })
            .when(selected, |el| el.child(icons::icon(icons::CHECK, 12.0, select_accent)));

        let mut play_area = div()
            .id(play_id)
            .flex()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .items_center()
            .gap(px(10.0))
            .rounded(px(theme.radius_sm))
            .cursor_pointer()
            .when(missing, |el| {
                el.tooltip(text_tooltip(missing_tooltip.clone(), &theme))
            })
            .a11y(app, cx, play_key, Role::Button, play_label, A11yState::None)
            .a11y_activate_row(cx, move |app, window, cx, modifiers, click_count| {
                if click_count == Some(1) {
                    let handle = app.focus_handle(play_focus_key.clone(), cx);
                    window.focus(&handle, cx);
                }
                if modifiers.shift {
                    app.select_track_range(&ordered_for_play, track_id, cx);
                    return;
                }
                if modifiers.control || modifiers.platform {
                    app.toggle_track_selection(track_id, cx);
                    return;
                }
                if !row_play_requested(click_count) {
                    return;
                }
                if app.is_track_active(track_id) {
                    if click_count.is_none() || !app.is_playing() {
                        app.toggle_playback(cx);
                    }
                } else {
                    match &play_context {
                        TrackPlayContext::Standalone => app.play_track(track_id, cx),
                        TrackPlayContext::Playlist(playlist_id) => {
                            app.play_playlist_track(playlist_id.clone(), track_id, cx)
                        }
                    }
                }
            })
            .child(
                div()
                    .w(px(26.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(index_marker),
            )
            .child(covers::track_cover(
                track.cover,
                cover_path.as_deref(),
                cover_size,
                cover_radius,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .id(format!("track-title-{}", track_id.0))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .text_size(px(title_size))
                                    .line_height(px(title_size + 5.0))
                                    .font(if active {
                                        row_active_font.clone()
                                    } else {
                                        row_text_font.clone()
                                    })
                                    .text_color(if active {
                                        active_title_color
                                    } else {
                                        theme.text
                                    })
                                    .child(track.title.clone())
                                    .tooltip(text_tooltip(track.title.clone(), &theme)),
                            )
                            .when(missing, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .gap(px(3.0))
                                        .text_size(px(10.5))
                                        .font(theme.ui_font(600.0))
                                        .text_color(theme.danger)
                                        .child(icons::icon(icons::WARN, 11.0, theme.danger))
                                        .child(missing_label.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id(format!("track-subtitle-{}", track_id.0))
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .font(row_subtitle_font.clone())
                            .text_color(theme.text_muted)
                            .child(subtitle.clone())
                            .tooltip(text_tooltip(subtitle, &theme)),
                    ),
            );

        if show_album {
            play_area = play_area.child(
                div()
                    .w(px(album_width))
                    .flex_none()
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(track.album.clone()),
            );
        }

        if show_quality {
            let hi_res = XMusicApp::is_hi_res(track);
            let chip_border = if hi_res {
                theme.accent_border
            } else {
                theme.border
            };
            let chip_bg = if hi_res {
                theme.accent_soft
            } else {
                theme.panel_strong
            };
            let chip_color = if hi_res {
                theme.accent
            } else {
                theme.text_muted
            };
            play_area = play_area.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(px(if dense { 22.0 } else { 24.0 }))
                    .px(px(8.0))
                    .rounded(px(theme.radius_sm))
                    .border_1()
                    .border_color(chip_border)
                    .bg(chip_bg)
                    .text_size(px(11.0))
                    .font(chip_font.clone())
                    .text_color(chip_color)
                    .child(track.format.label()),
            );
        }

        play_area = play_area.child(
            div()
                .w(px(52.0))
                .flex_none()
                .flex()
                .justify_end()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font(duration_font.clone())
                        .font_features(crate::theme::tabular_features())
                        .text_color(theme.text_muted)
                        .child(app.format_time(track.duration_ms)),
                ),
        );

        let like_button = icon_square(
            like_id,
            if liked {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            15.0,
            liked,
            &theme,
        )
        .tooltip(text_tooltip(like_label.clone(), &theme))
        .a11y(
            app,
            cx,
            like_key,
            Role::Button,
            like_label,
            A11yState::Toggled(liked),
        )
        .a11y_activate(cx, move |app, _, cx| app.toggle_like(track_id, cx));

        let add_button = icon_square(add_id, icons::PLUS, 15.0, false, &theme)
            .tooltip(text_tooltip(add_label.clone(), &theme))
            .a11y(app, cx, add_key, Role::Button, add_label, A11yState::None)
            .a11y_activate(cx, move |app, window, cx| {
                app.open_add_to_playlist(track_id, window, cx)
            });

        let selected_bg = select_soft.opacity(0.35);
        let mut row = div()
            .id(row_id)
            .relative()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(row_height))
            .pl(px(7.0))
            .pr(px(7.0))
            .rounded(px(theme.radius_md))
            .hover(move |style| style.bg(row_hover))
            .when(selected, |el| el.bg(selected_bg))
            .when(active, |el| el.bg(theme.active_row_bg()))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, event: &MouseDownEvent, _window, cx| {
                    app.open_track_context_menu(
                        track_id,
                        playlist_for_context.clone(),
                        event.position,
                        cx,
                    );
                }),
            )
            .when(active, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(bar_inset))
                        .bottom(px(bar_inset))
                        .w(px(2.5))
                        .rounded_full()
                        .bg(active_indicator),
                )
            })
            .child(select_button)
            .child(play_area)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.0))
                    .child(like_button)
                    .child(add_button),
            );
        if active {
            row = row.active(move |style| style.bg(row_active));
        }
        if let TrackPlayContext::Playlist(playlist_id) = &context {
            let drag = PlaylistDrag {
                playlist_id: playlist_id.clone(),
                from: index,
                title: track.title.clone(),
            };
            let preview_theme = theme.clone();
            let drop_playlist = playlist_id.clone();
            row = row
                .cursor_move()
                .on_drag(drag, move |value: &PlaylistDrag, _, _, cx| {
                    cx.new(|_| PlaylistDragPreview {
                        title: value.title.clone(),
                        theme: preview_theme.clone(),
                    })
                })
                .can_drop(move |value, _, _| {
                    value
                        .downcast_ref::<PlaylistDrag>()
                        .is_some_and(|drag| {
                            drag.playlist_id == drop_playlist && drag.from != index
                        })
                })
                .on_drop(cx.listener(move |app, drag: &PlaylistDrag, _, cx| {
                    app.move_playlist_track(drag.playlist_id.clone(), drag.from, index, cx);
                }));
        }
        table = table.child(row);
    }

    if row_end < tracks.len() {
        table = table.child(div().h(px((tracks.len() - row_end) as f32 * row_stride)));
    }

    table
}

#[derive(Clone, Copy)]
enum Collection {
    Recent,
    Favorites,
}

fn render_playlists(app: &mut XMusicApp, cx: &mut Context<XMusicApp>) -> Div {
    let theme = app.theme().clone();
    let locale = app.locale();
    let metrics = app.metrics();
    let content_w = content_width(app);
    let playlists: Vec<Playlist> = app.visible_playlists().into_iter().cloned().collect();
    let count_label = format_playlist_count(locale, playlists.len());
    let title = tr(locale, MessageKey::SidebarPlaylists).to_owned();
    let create_label = tr(locale, MessageKey::SidebarCreatePlaylist).to_owned();

    let create_button = primary_button(
        "playlists-new",
        create_label.clone(),
        Some(icons::PLUS),
        &theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("playlists.new"),
        Role::Button,
        create_label.clone(),
        A11yState::None,
    )
    .a11y_activate(cx, |app, window, cx| {
        app.open_create_playlist(window, cx);
    });

    let header = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(18.0))
        .flex_wrap()
        .child(page_heading(
            &theme,
            title.clone(),
            tr(locale, MessageKey::PlaylistsSubtitle).to_owned(),
            if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
                34.0
            } else {
                30.0
            },
        ))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .flex_wrap()
                .child(pill_badge(count_label, false, None, &theme))
                .child(create_button),
        );

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header);

    if playlists.is_empty() {
        let empty_create = primary_button(
            "playlists-empty-create",
            create_label.clone(),
            Some(icons::PLUS),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("playlists.empty_create"),
            Role::Button,
            create_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.open_create_playlist(window, cx);
        });
        root = root.child(
            empty_panel(
                &theme,
                icons::DISC,
                Some(title),
                tr(locale, MessageKey::SidebarCreatePlaylistHint).to_owned(),
            )
            .child(empty_create),
        );
    } else {
        root = root.child(playlist_grid(app, cx, &playlists, "playlists", content_w));
    }
    root
}

#[derive(Clone)]
struct LibraryGroup {
    key: String,
    title: String,
    subtitle: String,
    tracks: Vec<Track>,
}

#[derive(Clone, Copy)]
enum LibraryGroupKind {
    Artist,
    Album,
}

fn library_artist_label(locale: Locale, artist: &str) -> String {
    let trimmed = artist.trim();
    if trimmed.is_empty() {
        tr(locale, MessageKey::LibraryUnknownArtist).to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn library_album_label(locale: Locale, album: &str) -> String {
    let trimmed = album.trim();
    if trimmed.is_empty() {
        tr(locale, MessageKey::LibraryUnknownAlbum).to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(crate) fn display_track(track: &Track) -> Track {
    let mut display = track.clone();
    display.lyrics = Vec::new();
    display
}

fn group_library_artists<'a>(
    tracks: impl IntoIterator<Item = &'a Track>,
    locale: Locale,
) -> Vec<LibraryGroup> {
    let mut indices: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<LibraryGroup> = Vec::new();
    for track in tracks {
        let key = track.artist.trim().to_owned();
        let index = *indices.entry(key.clone()).or_insert_with(|| {
            groups.push(LibraryGroup {
                key,
                title: library_artist_label(locale, &track.artist),
                subtitle: String::new(),
                tracks: Vec::new(),
            });
            groups.len() - 1
        });
        groups[index].tracks.push(display_track(track));
    }
    for group in &mut groups {
        group.subtitle = format_track_count(locale, group.tracks.len());
    }
    groups.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.key.cmp(&b.key))
    });
    groups
}

fn group_library_albums<'a>(
    tracks: impl IntoIterator<Item = &'a Track>,
    locale: Locale,
) -> Vec<LibraryGroup> {
    let mut indices: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<LibraryGroup> = Vec::new();
    for track in tracks {
        let album = track.album.trim();
        let artist = track.artist.trim();
        let key = format!("{album}\u{1f}{artist}");
        let index = *indices.entry(key.clone()).or_insert_with(|| {
            groups.push(LibraryGroup {
                key,
                title: library_album_label(locale, album),
                subtitle: library_artist_label(locale, artist),
                tracks: Vec::new(),
            });
            groups.len() - 1
        });
        groups[index].tracks.push(display_track(track));
    }
    groups.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.subtitle.to_lowercase().cmp(&b.subtitle.to_lowercase()))
            .then_with(|| a.key.cmp(&b.key))
    });
    groups
}

fn library_group_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    id_prefix: &'static str,
    group: &LibraryGroup,
    kind: LibraryGroupKind,
    card_w: f32,
) -> Stateful<Div> {
    let theme = theme.clone();
    let cover_size = (card_w - 20.0).clamp(72.0, 260.0);
    let cover_ids: Vec<CoverId> = group.tracks.iter().take(4).map(|track| track.cover).collect();
    let cover_paths: Vec<Option<PathBuf>> = group
        .tracks
        .iter()
        .take(4)
        .map(|track| app.track_cover_path(track.id).map(|path| path.to_path_buf()))
        .collect();
    let title = group.title.clone();
    let subtitle = group.subtitle.clone();
    let key = group.key.clone();
    let focus_key = FocusKey::scoped("library.group", format!("{id_prefix}:{key}"));
    let hover_bg = theme.panel_hover;
    let hover_border = theme.border_strong;
    let active_bg = theme.panel_active;
    div()
        .id(format!("{id_prefix}-open-{key}"))
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(9.0))
        .w(px(card_w))
        .min_w(px(0.0))
        .p(px(10.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .a11y(app, cx, focus_key, Role::Button, title.clone(), A11yState::None)
        .aria_description(subtitle.clone())
        .a11y_activate(cx, move |app, _window, cx| match kind {
            LibraryGroupKind::Artist => app.open_library_artist(key.clone(), cx),
            LibraryGroupKind::Album => app.open_library_album(key.clone(), cx),
        })
        .child(themed_collage(
            &theme,
            &cover_ids,
            &cover_paths,
            cover_size,
            theme.radius_md,
            2.0,
        ))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .line_clamp(2)
                .text_size(px(13.5))
                .line_height(px(18.0))
                .font(theme.ui_font(620.0))
                .text_color(theme.text)
                .child(title),
        )
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_color(theme.text_tertiary)
                .child(subtitle),
        )
}

fn library_group_grid(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    id_prefix: &'static str,
    groups: &[LibraryGroup],
    kind: LibraryGroupKind,
    content_w: f32,
) -> Div {
    if groups.is_empty() {
        return div().w_full();
    }
    let columns = playlist_grid_columns(content_w);
    let gap = if columns >= 3 { 14.0 } else { 12.0 };
    let card_width = ((content_w - gap * (columns as f32 - 1.0) - 1.0) / columns as f32).max(120.0);
    let mut rows = Vec::new();
    for chunk in groups.chunks(columns) {
        let mut row = div().w_full().flex().gap(px(gap));
        for group in chunk {
            row = row.child(library_group_card(
                app, cx, theme, id_prefix, group, kind, card_width,
            ));
        }
        rows.push(row);
    }
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(gap))
        .children(rows)
}

fn library_detail_heading(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    back_id: &'static str,
    back_label: MessageKey,
    title: String,
    subtitle: String,
    count: String,
) -> Div {
    let back = secondary_button(
        back_id,
        tr(locale, back_label),
        Some(icons::CHEV_LEFT),
        theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named(back_id),
        Role::Button,
        tr(locale, back_label).to_owned(),
        A11yState::None,
    )
    .a11y_activate(cx, |app, _, cx| app.clear_library_detail(cx));
    let title_block = div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .line_clamp(2)
                .text_size(px(20.0))
                .line_height(px(25.0))
                .font(theme.display_font(650.0))
                .text_color(theme.text)
                .child(title),
        )
        .when(!subtitle.is_empty(), |el| {
            el.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(theme.text_muted)
                    .child(subtitle),
            )
        });
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .gap(px(12.0))
                .child(back)
                .child(title_block),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_tertiary)
                .child(count),
        )
}

fn render_library(app: &mut XMusicApp, cx: &mut Context<XMusicApp>) -> Div {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let content_w = content_width(app);
    let has_local_sources = !app.state.library.local_sources.is_empty();
    let active_browse = app.library_browse;
    let visible_tracks = app.state.library.visible_tracks();
    let total_count = visible_tracks.len();
    let artist_count = visible_tracks
        .iter()
        .map(|track| track.artist.trim())
        .collect::<HashSet<_>>()
        .len();
    let album_count = visible_tracks
        .iter()
        .map(|track| (track.album.trim(), track.artist.trim()))
        .collect::<HashSet<_>>()
        .len();
    let songs: Vec<Track> = if active_browse == LibraryBrowse::Songs && total_count > 0 {
        visible_tracks
            .iter()
            .map(|track| display_track(track))
            .collect()
    } else {
        Vec::new()
    };
    let artist_groups = if active_browse == LibraryBrowse::Artists && total_count > 0 {
        group_library_artists(visible_tracks.iter().copied(), locale)
    } else {
        Vec::new()
    };
    let album_groups = if active_browse == LibraryBrowse::Albums && total_count > 0 {
        group_library_albums(visible_tracks.iter().copied(), locale)
    } else {
        Vec::new()
    };
    drop(visible_tracks);

    let scanning_local = app.scanning_local;
    let badge = if has_local_sources {
        pill_badge(
            tr(locale, MessageKey::LocalSyncedBadge),
            true,
            Some(icons::CHECK),
            &theme,
        )
    } else {
        pill_badge(
            tr(locale, MessageKey::LibraryEmptyBadge),
            false,
            None,
            &theme,
        )
    };
    let primary_action = if scanning_local {
        None
    } else {
        Some(secondary_button(
            "library-import-folder",
            tr(locale, MessageKey::LibraryImportFolder),
            Some(icons::FOLDER),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("library-import-folder"),
            Role::Button,
            tr(locale, MessageKey::LibraryImportFolder).to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.choose_local_folder(window, cx)
        }))
    };
    let rescan_action = if has_local_sources && !scanning_local {
        Some(rescan_button(app, cx, "library-rescan"))
    } else {
        None
    };
    let mut header_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .flex_wrap()
        .child(badge);
    if let Some(action) = primary_action {
        header_actions = header_actions.child(action);
    }
    if let Some(action) = rescan_action {
        header_actions = header_actions.child(action);
    }

    let header = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(18.0))
        .flex_wrap()
        .child(page_heading(
            &theme,
            tr(locale, MessageKey::LibraryTitle).to_owned(),
            tr(locale, MessageKey::LibrarySubtitle).to_owned(),
            if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
                34.0
            } else {
                30.0
            },
        ))
        .child(header_actions);

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header);
    for banner in [
        audio_unavailable_banner(app, cx),
        scan_status_banner(app, cx, "library"),
        local_missing_banner(app, cx),
    ]
    .into_iter()
    .flatten()
    {
        root = root.child(banner);
    }

    let mut browse_tabs = div().flex().items_center().flex_wrap().gap(px(8.0));
    for browse in LibraryBrowse::ALL {
        let (tab_id, count) = match browse {
            LibraryBrowse::Songs => ("library-browse-songs", total_count),
            LibraryBrowse::Artists => ("library-browse-artists", artist_count),
            LibraryBrowse::Albums => ("library-browse-albums", album_count),
        };
        let selected = browse == active_browse;
        browse_tabs = browse_tabs.child(
            filter_pill(
                tab_id,
                tr(locale, browse.message_key()),
                Some(format_number(region, count as u64)),
                selected,
                &theme,
            )
            .a11y(
                app,
                cx,
                FocusKey::named(tab_id),
                Role::Tab,
                tr(locale, browse.message_key()).to_owned(),
                A11yState::Selected(selected),
            )
            .a11y_activate(cx, move |app, _, cx| app.set_library_browse(browse, cx)),
        );
    }
    root = root.child(browse_tabs);

    if total_count == 0 {
        let section_key = match active_browse {
            LibraryBrowse::Songs => MessageKey::LibraryAllTracks,
            LibraryBrowse::Artists => MessageKey::LibraryBrowseArtists,
            LibraryBrowse::Albums => MessageKey::LibraryBrowseAlbums,
        };
        let import = secondary_button(
            "library-empty-import",
            tr(locale, MessageKey::LibraryImportFolder),
            Some(icons::FOLDER),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("library-empty-import"),
            Role::Button,
            tr(locale, MessageKey::LibraryImportFolder).to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.choose_local_folder(window, cx)
        });
        root = root
            .child(section_heading(
                &theme,
                tr(locale, section_key),
                Some(format_number(region, 0)),
            ))
            .child(
                empty_panel(
                    &theme,
                    icons::LIBRARY,
                    Some(tr(locale, section_key).to_owned()),
                    tr(locale, MessageKey::LibrarySubtitle).to_owned(),
                )
                .child(import),
            );
        return root;
    }

    match active_browse {
        LibraryBrowse::Songs => {
            root = root
                .child(section_heading(
                    &theme,
                    tr(locale, MessageKey::LibraryAllTracks),
                    Some(format_track_count(locale, songs.len())),
                ))
                .child(track_table(
                    app,
                    cx,
                    "library",
                    &songs,
                    TrackPlayContext::Standalone,
                    content_w,
                ));
        }
        LibraryBrowse::Artists => {
            if let Some(key) = app.library_artist_key.clone() {
                if let Some(group) = artist_groups.iter().find(|group| group.key == key) {
                    root = root
                        .child(library_detail_heading(
                            app,
                            cx,
                            &theme,
                            locale,
                            "library-artists-back",
                            MessageKey::LibraryBackArtists,
                            group.title.clone(),
                            group.subtitle.clone(),
                            format_track_count(locale, group.tracks.len()),
                        ))
                        .child(track_table(
                            app,
                            cx,
                            "library-artist-tracks",
                            &group.tracks,
                            TrackPlayContext::Standalone,
                            content_w,
                        ));
                } else {
                    root = root
                        .child(library_detail_heading(
                            app,
                            cx,
                            &theme,
                            locale,
                            "library-artists-back",
                            MessageKey::LibraryBackArtists,
                            library_artist_label(locale, &key),
                            String::new(),
                            format_track_count(locale, 0),
                        ))
                        .child(empty_panel(
                            &theme,
                            icons::LIBRARY,
                            Some(tr(locale, MessageKey::LibraryBrowseArtists).to_owned()),
                            tr(locale, MessageKey::LibrarySubtitle).to_owned(),
                        ));
                }
            } else {
                root = root
                    .child(section_heading(
                        &theme,
                        tr(locale, MessageKey::LibraryBrowseArtists).to_owned(),
                        Some(format_number(region, artist_groups.len() as u64)),
                    ))
                    .child(library_group_grid(
                        app,
                        cx,
                        &theme,
                        "library-artist",
                        &artist_groups,
                        LibraryGroupKind::Artist,
                        content_w,
                    ));
            }
        }
        LibraryBrowse::Albums => {
            if let Some(key) = app.library_album_key.clone() {
                if let Some(group) = album_groups.iter().find(|group| group.key == key) {
                    root = root
                        .child(library_detail_heading(
                            app,
                            cx,
                            &theme,
                            locale,
                            "library-albums-back",
                            MessageKey::LibraryBackAlbums,
                            group.title.clone(),
                            group.subtitle.clone(),
                            format_track_count(locale, group.tracks.len()),
                        ))
                        .child(track_table(
                            app,
                            cx,
                            "library-album-tracks",
                            &group.tracks,
                            TrackPlayContext::Standalone,
                            content_w,
                        ));
                } else {
                    let title = key
                        .split('\u{1f}')
                        .next()
                        .map(|album| library_album_label(locale, album))
                        .unwrap_or_else(|| tr(locale, MessageKey::LibraryUnknownAlbum).to_owned());
                    root = root
                        .child(library_detail_heading(
                            app,
                            cx,
                            &theme,
                            locale,
                            "library-albums-back",
                            MessageKey::LibraryBackAlbums,
                            title,
                            String::new(),
                            format_track_count(locale, 0),
                        ))
                        .child(empty_panel(
                            &theme,
                            icons::LIBRARY,
                            Some(tr(locale, MessageKey::LibraryBrowseAlbums).to_owned()),
                            tr(locale, MessageKey::LibrarySubtitle).to_owned(),
                        ));
                }
            } else {
                root = root
                    .child(section_heading(
                        &theme,
                        tr(locale, MessageKey::LibraryBrowseAlbums).to_owned(),
                        Some(format_number(region, album_groups.len() as u64)),
                    ))
                    .child(library_group_grid(
                        app,
                        cx,
                        &theme,
                        "library-album",
                        &album_groups,
                        LibraryGroupKind::Album,
                        content_w,
                    ));
            }
        }
    }
    root
}


fn render_collection(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    list_id: &'static str,
    title_key: MessageKey,
    subtitle_key: MessageKey,
    section_key: MessageKey,
    icon_data: &'static [u8],
    collection: Collection,
) -> Div {
    let theme = app.theme().clone();
    let locale = app.locale();
    let metrics = app.metrics();
    let content_w = content_width(app);
    let tracks: Vec<Track> = match collection {
        Collection::Recent => app.recent_page_tracks(),
        Collection::Favorites => app.visible_favorites(),
    }
    .into_iter()
    .cloned()
    .collect();
    let title = tr(locale, title_key).to_owned();
    let subtitle = tr(locale, subtitle_key).to_owned();
    let count_label = format_track_count(locale, tracks.len());

    let icon_tile = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(48.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.accent_border)
        .bg(theme.accent_soft)
        .child(icons::icon(icon_data, 21.0, theme.accent));

    let header = div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.0))
        .flex_wrap()
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(240.0))
                .items_start()
                .gap(px(14.0))
                .child(icon_tile)
                .child(page_heading(
                    &theme,
                    title.clone(),
                    subtitle.clone(),
                    if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
                        34.0
                    } else {
                        30.0
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .pt(px(4.0))
                .child(pill_badge(count_label.clone(), false, None, &theme)),
        );

    let section = section_heading(
        &theme,
        tr(locale, section_key),
        Some(format_number(app.region(), tracks.len() as u64)),
    );

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header)
        .child(section);

    if tracks.is_empty() {
        let discover_cta = primary_button(
            format!("{list_id}-empty-discover"),
            tr(locale, MessageKey::NavDiscover),
            Some(icons::COMPASS),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::scoped("collection-empty-discover", list_id),
            Role::Button,
            tr(locale, MessageKey::NavDiscover).to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| app.navigate(Route::Discover, window, cx));
        root = root.child(
            empty_panel(
                &theme,
                icon_data,
                Some(title),
                subtitle,
            )
            .child(discover_cta),
        );
    } else {
        root = root.child(track_table(
            app,
            cx,
            list_id,
            &tracks,
            TrackPlayContext::Standalone,
            content_w,
        ));
    }
    root
}

fn cancel_scan_button(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let locale = app.locale();
    let cancelling = app.scan_cancelling;
    let label_key = if cancelling {
        MessageKey::LocalScanCancelling
    } else {
        MessageKey::LocalScanCancel
    };
    let label = tr(locale, label_key);
    secondary_button(id, label.to_owned(), Some(icons::CLOSE), &theme)
        .opacity(if cancelling { 0.55 } else { 1.0 })
        .a11y(
            app,
            cx,
            FocusKey::named(id),
            Role::Button,
            label.to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.cancel_local_scan(cx))
}

fn rescan_button(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let locale = app.locale();
    let label = tr(locale, MessageKey::LocalRescan);
    secondary_button(id, label.to_owned(), Some(icons::CHECK), &theme)
        .a11y(
            app,
            cx,
            FocusKey::named(id),
            Role::Button,
            label.to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.rescan_local_library(cx))
}

fn banner_card(theme: &Theme, accent: gpui::Hsla) -> Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .p(px(14.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(accent.opacity(0.45))
        .bg(accent.opacity(0.08))
}

/// Banner shown when the audio output device could not be opened.
pub(crate) fn audio_unavailable_banner(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Option<Div> {
    let error = app.audio_error.clone()?;
    let theme = app.theme().clone();
    let locale = app.locale();
    let title = tr(locale, MessageKey::AudioOutputUnavailable);
    let description = trf(
        locale,
        MessageKey::AudioOutputDescription,
        &[("message", error.as_str())],
    );
    let retry_label = tr(locale, MessageKey::AudioRetry);
    let retry = secondary_button("audio-output-retry", retry_label, None, &theme)
        .a11y(
            app,
            cx,
            FocusKey::named("audio.output.retry"),
            Role::Button,
            retry_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.retry_audio_output(cx));
    Some(
        banner_card(&theme, theme.danger)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(220.0))
                    .items_center()
                    .gap(px(12.0))
                    .child(icons::icon(icons::WARN, 17.0, theme.danger))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font(theme.ui_font(650.0))
                                    .text_color(theme.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(17.0))
                                    .text_color(theme.text_tertiary)
                                    .child(description),
                            ),
                    ),
            )
            .child(retry),
    )
}

/// Indeterminate scan progress with a cancel action.
pub(crate) fn scan_status_banner(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
) -> Option<Div> {
    if !app.scanning_local {
        return None;
    }
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let progress = app.scan_progress.clone().unwrap_or_default();
    let total = progress.scanned_files + progress.skipped_files;
    let detail = trf(
        locale,
        MessageKey::LocalScanProgress,
        &[("count", &format_number(region, total as u64))],
    );
    let cancel_id = match id {
        "local" => "local-scan-cancel",
        _ => "library-scan-cancel",
    };
    let cancel = cancel_scan_button(app, cx, cancel_id);
    Some(
        banner_card(&theme, theme.accent)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(220.0))
                    .items_center()
                    .gap(px(12.0))
                    .child(icons::icon(icons::FOLDER, 16.0, theme.accent))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font(theme.ui_font(650.0))
                                    .text_color(theme.text)
                                    .child(tr(locale, MessageKey::LocalScanning)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font(theme.mono_font(500.0))
                                    .text_color(theme.text_tertiary)
                                    .child(detail),
                            ),
                    ),
            )
            .child(cancel),
    )
}

/// Banner summarizing local files that disappeared from disk.
pub(crate) fn local_missing_banner(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Option<Div> {
    let missing = app.missing_tracks.len();
    if missing == 0 {
        return None;
    }
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let title = trf(
        locale,
        MessageKey::LocalMissingCount,
        &[("count", &format_number(region, missing as u64))],
    );
    let rescan = rescan_button(app, cx, "local-missing-rescan");
    Some(
        banner_card(&theme, theme.warning)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(220.0))
                    .items_center()
                    .gap(px(12.0))
                    .child(icons::icon(icons::WARN, 17.0, theme.warning))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font(theme.ui_font(650.0))
                                    .text_color(theme.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(17.0))
                                    .text_color(theme.text_tertiary)
                                    .child(tr(locale, MessageKey::LocalMissingHint)),
                            ),
                    ),
            )
            .child(rescan),
    )
}

fn render_local(app: &mut XMusicApp, cx: &mut Context<XMusicApp>) -> Div {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let content_w = content_width(app);
    let has_local_sources = !app.state.library.local_sources.is_empty();
    let scanning_local = app.scanning_local;
    let tracks: Vec<Track> = app.local_tracks().into_iter().cloned().collect();
    let total_ms: u32 = tracks.iter().map(|track| track.duration_ms).sum();
    let total_duration = format_total_duration(locale, total_ms);
    let hi_res_count = tracks
        .iter()
        .filter(|track| XMusicApp::is_hi_res(track))
        .count();
    let format_counts = AudioFormat::ALL.map(|format| {
        let count = tracks
            .iter()
            .filter(|track| track.format == format)
            .count();
        (format, count)
    });

    let header = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(18.0))
        .flex_wrap()
        .child(page_heading(
            &theme,
            tr(locale, MessageKey::LocalTitle).to_owned(),
            tr(locale, MessageKey::LocalSubtitle).to_owned(),
            if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
                34.0
            } else {
                30.0
            },
        ))
        .child(
            {
                let mut actions = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(if has_local_sources {
                        pill_badge(
                            tr(locale, MessageKey::LocalSyncedBadge),
                            true,
                            Some(icons::CHECK),
                            &theme,
                        )
                    } else {
                        pill_badge(
                            tr(locale, MessageKey::LibraryEmptyBadge),
                            false,
                            None,
                            &theme,
                        )
                    });
                if !scanning_local {
                    actions = actions.child(
                        secondary_button(
                            "local-scan-folder",
                            tr(locale, MessageKey::LocalScanFolder),
                            Some(icons::FOLDER),
                            &theme,
                        )
                        .a11y(
                            app,
                            cx,
                            FocusKey::named("local-scan-folder"),
                            Role::Button,
                            tr(locale, MessageKey::LocalScanFolder).to_owned(),
                            A11yState::None,
                        )
                        .a11y_activate(cx, |app, window, cx| {
                            app.choose_local_folder(window, cx)
                        }),
                    );
                    if has_local_sources {
                        actions = actions.child(rescan_button(app, cx, "local-rescan"));
                    }
                }
                actions
            },
        );

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header);

    if tracks.is_empty() {
        let scan_cta = primary_button(
            "local-empty-scan",
            tr(locale, MessageKey::LocalScanFolder),
            Some(icons::FOLDER),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("local-empty-scan"),
            Role::Button,
            tr(locale, MessageKey::LocalScanFolder).to_owned(),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.choose_local_folder(window, cx)
        });
        let scan_banner = scan_status_banner(app, cx, "local");
        let audio_banner = audio_unavailable_banner(app, cx);
        let missing_banner = local_missing_banner(app, cx);
        let mut panel = empty_panel(
            &theme,
            icons::FOLDER,
            Some(tr(locale, MessageKey::LocalTitle).to_owned()),
            tr(locale, MessageKey::LocalSubtitle).to_owned(),
        );
        if let Some(banner) = scan_banner {
            panel = panel.child(banner);
        } else {
            panel = panel.child(scan_cta);
        }
        if let Some(banner) = missing_banner {
            panel = panel.child(banner);
        }
        if let Some(banner) = audio_banner {
            panel = panel.child(banner);
        }
        return root.child(panel);
    }

    let storage_header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(210.0))
                .items_center()
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text_muted)
                        .child(tr(locale, MessageKey::LocalStorage)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.0))
                .flex_wrap()
                .child(if scanning_local {
                    pill_badge(
                        tr(locale, MessageKey::LocalScanning),
                        false,
                        None,
                        &theme,
                    )
                } else if has_local_sources {
                    pill_badge(
                        tr(locale, MessageKey::LocalSyncedBadge),
                        true,
                        Some(icons::CHECK),
                        &theme,
                    )
                } else {
                    pill_badge(
                        tr(locale, MessageKey::LibraryEmptyBadge),
                        false,
                        None,
                        &theme,
                    )
                }),
        );

    let meta = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(12.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_muted)
                .child(format_track_count(locale, tracks.len())),
        )
        .child(meta_dot(&theme))
        .child(
            div()
                .text_size(px(12.0))
                .font(theme.ui_font(500.0))
                .text_color(theme.text_muted)
                .child(total_duration.clone()),
        )
        .child(meta_dot(&theme))
        .child(pill_badge(
            {
                let qualities = tr(locale, MessageKey::DiscoverQualities).to_owned();
                let hi_res_tracks = format_track_count(locale, hi_res_count);
                trf(
                    locale,
                    MessageKey::CombinedQualitiesTracks,
                    &[
                        ("qualities", qualities.as_str()),
                        ("tracks", hi_res_tracks.as_str()),
                    ],
                )
            },
            hi_res_count > 0,
            if hi_res_count > 0 {
                Some(icons::STAR)
            } else {
                None
            },
            &theme,
        ));

    let mut format_row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.0));
    for (format, count) in format_counts {
        if count == 0 {
            continue;
        }
        format_row = format_row.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.0))
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.border)
                .bg(theme.panel_strong)
                .child(
                    div()
                        .text_size(px(11.0))
                        .font(theme.mono_font(650.0))
                        .text_color(theme.accent)
                        .child(format.label()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_muted)
                        .child(format_number(region, count as u64)),
                ),
        );
    }

    let storage_card = div()
        .relative()
        .w_full()
        .min_w(px(0.0))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.hero_backdrop())
        .child(
            div()
                .absolute()
                .right(px(-54.0))
                .top(px(-74.0))
                .size(px(210.0))
                .rounded_full()
                .bg(theme.glow_a),
        )
        .child(
            div()
                .absolute()
                .right(px(74.0))
                .bottom(px(-92.0))
                .size(px(170.0))
                .rounded_full()
                .bg(theme.glow_b),
        )
        .child(storage_header)
        .child(div().h(px(1.0)).w_full().bg(theme.divider))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .flex_wrap()
                .child(meta)
                .child(format_row),
        );

    let section = section_heading(
        &theme,
        tr(locale, MessageKey::LibraryAllTracks),
        Some(format_track_count(locale, tracks.len())),
    );

    root = root.child(storage_card).child(section);
    if let Some(banner) = scan_status_banner(app, cx, "local") {
        root = root.child(banner);
    }
    if let Some(banner) = local_missing_banner(app, cx) {
        root = root.child(banner);
    }
    if let Some(banner) = audio_unavailable_banner(app, cx) {
        root = root.child(banner);
    }
    root.child(track_table(
        app,
        cx,
        "local",
        &tracks,
        TrackPlayContext::Standalone,
        content_w,
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        group_library_albums, group_library_artists, playlist_grid_columns, scroll_top_from_offset,
        virtual_row_range,
    };
    use x_music_core::{Track, TrackId};

    #[test]
    fn scroll_top_uses_gpui_negative_offset_convention() {
        assert_eq!(scroll_top_from_offset(0.0), 0.0);
        assert_eq!(scroll_top_from_offset(-420.0), 420.0);
        assert_eq!(scroll_top_from_offset(16.0), 0.0);
        let (start, end) = virtual_row_range(1000, 57.0, scroll_top_from_offset(-30_000.0), 600.0);
        assert!(start > 480);
        assert!(end > start);
        assert!(end - start <= 64);
    }

    #[test]
    fn virtual_row_range_covers_visible_rows_with_overscan() {
        let (start, end) = virtual_row_range(1000, 57.0, 0.0, 600.0);
        assert_eq!(start, 0);
        assert!(end >= 16);
        assert!(end <= 24);

        let (start, end) = virtual_row_range(1000, 57.0, 30_000.0, 600.0);
        assert!(start < 512);
        assert!(end > 532);
        assert!(end - start <= 64);
    }

    #[test]
    fn virtual_row_range_clamps_to_bounds() {
        assert_eq!(virtual_row_range(0, 57.0, 100.0, 600.0), (0, 0));
        let (start, end) = virtual_row_range(5, 57.0, 0.0, 600.0);
        assert_eq!((start, end), (0, 5));
        let (start, end) = virtual_row_range(5, 57.0, 999_999.0, 600.0);
        assert_eq!(start, 4);
        assert_eq!(end, 5);
    }

    #[test]
    fn library_groups_tracks_by_artist_and_album() {
        let tracks = vec![
            Track {
                id: TrackId(1),
                title: "First".to_owned(),
                artist: "Beta".to_owned(),
                album: "Record".to_owned(),
                ..Track::default()
            },
            Track {
                id: TrackId(2),
                title: "Second".to_owned(),
                artist: "Alpha".to_owned(),
                album: "Record".to_owned(),
                ..Track::default()
            },
            Track {
                id: TrackId(3),
                title: "Third".to_owned(),
                artist: "Beta".to_owned(),
                album: "Another".to_owned(),
                ..Track::default()
            },
            Track {
                id: TrackId(4),
                title: "Untitled".to_owned(),
                ..Track::default()
            },
        ];
        let artists = group_library_artists(&tracks, x_music_i18n::Locale::EnUs);
        assert_eq!(artists.len(), 3);
        assert_eq!(artists[0].title, "Alpha");
        assert_eq!(artists[1].title, "Beta");
        assert_eq!(artists[1].tracks.len(), 2);
        assert_eq!(artists[2].title, "Unknown artist");
        let albums = group_library_albums(&tracks, x_music_i18n::Locale::EnUs);
        assert_eq!(albums.len(), 4);
        assert_eq!(albums[0].title, "Another");
        assert_eq!(albums[0].subtitle, "Beta");
        assert!(albums.iter().any(|group| {
            group.title == "Record" && group.subtitle == "Alpha" && group.tracks.len() == 1
        }));
        assert!(albums.iter().any(|group| {
            group.title == "Record" && group.subtitle == "Beta" && group.tracks.len() == 1
        }));
        assert!(albums.iter().any(|group| group.title == "Unknown album"));
    }

    #[test]
    fn playlist_grid_columns_uses_compact_thresholds() {
        assert_eq!(playlist_grid_columns(900.0), 4);
        assert_eq!(playlist_grid_columns(800.0), 4);
        assert_eq!(playlist_grid_columns(799.0), 3);
        assert_eq!(playlist_grid_columns(560.0), 3);
        assert_eq!(playlist_grid_columns(559.0), 2);
        assert_eq!(playlist_grid_columns(380.0), 2);
        assert_eq!(playlist_grid_columns(379.0), 1);
    }
}
