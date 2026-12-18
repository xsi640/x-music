pub const TITLEBAR_HEIGHT: f32 = 54.0;
pub const PLAYER_DOCK_HEIGHT: f32 = 76.0;

pub mod create_playlist;
pub mod discover;
pub mod lyrics_panel;
pub mod overlays;
pub mod pages;
pub mod player_dock;
pub mod playlist_page;
pub mod search_page;
pub mod settings;
pub mod sidebar;
pub mod titlebar;

use gpui::{
    AnyElement, Context, Div, ElementId, SharedString, Stateful, div, prelude::*, px,
};
use x_music_core::{CoverId, Playlist, Track};
use x_music_i18n::{format_number, format_track_count, tr, MessageKey};

use crate::{app::XMusicApp, covers, icons, theme::Theme};

/// Shared square icon button used by dock and overlay controls.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static [u8],
    icon_size: f32,
    box_size: f32,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let color = theme.text_muted;
    let radius = theme.radius_sm;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_size))
        .rounded(px(radius))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(icons::icon(icon, icon_size, color))
}

/// Shared compact filter pill used by search, library, and settings sections.
pub(crate) fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = theme.panel_hover;
    let active_bg = theme.panel_active;
    let bg = if selected { theme.accent_soft } else { theme.panel };
    let border = if selected {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if selected { theme.accent } else { theme.text_muted };
    let radius = theme.radius_sm;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(12.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.0))
        .font(theme.ui_font(500.0))
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(label.into())
}

/// Shared primary or secondary text action button.
pub(crate) fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover_bg = if primary {
        theme.accent_2
    } else {
        theme.panel_hover
    };
    let active_bg = if primary {
        theme.accent
    } else {
        theme.panel_active
    };
    let bg = if primary { theme.accent } else { theme.panel };
    let border = if primary {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if primary {
        theme.accent_ink
    } else {
        theme.text
    };
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(36.0))
        .px(px(15.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.5))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .child(label.into())
}

/// Shared page heading with a display title and muted subtitle.
pub(crate) fn page_header(theme: &Theme, title: impl Into<String>, subtitle: impl Into<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(28.0))
                .font(theme.display_font(700.0))
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(theme.text_muted)
                .child(subtitle.into()),
        )
}

/// Shared section heading with optional right-aligned metadata text.
pub(crate) fn section_title(
    theme: &Theme,
    title: impl Into<String>,
    meta: Option<String>,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(15.0))
                .font(theme.ui_font(650.0))
                .text_color(theme.text)
                .child(title.into()),
        );
    if let Some(meta) = meta {
        row = row.child(
            div()
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .child(meta),
        );
    }
    row
}

/// Data-driven track row shared across search, playlist, and library pages.
pub(crate) fn track_row(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    list_id: &'static str,
    track: &Track,
    index: usize,
    show_album: bool,
) -> AnyElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let compact = app.is_compact();
    let active = app.is_track_active(track.id);
    let is_playing = active && app.is_playing();
    let hi_res = XMusicApp::is_hi_res(track);
    let track_id = track.id;
    let liked = track.liked;
    let duration = app.format_time(track.duration_ms);
    let row_hover = theme.panel_hover;
    let title_color = if active { theme.accent } else { theme.text };
    let index_label = format_number(region, (index + 1) as u64);
    let play_key = format!("{list_id}-play-{}", track_id.0);
    let row_key = format!("{list_id}-row-{}", track_id.0);
    let like_key = format!("{list_id}-like-{}", track_id.0);
    let add_key = format!("{list_id}-add-{}", track_id.0);

    let index_color = if active {
        theme.accent
    } else {
        theme.text_faint
    };
    let mut play_area = div()
        .id(play_key)
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .items_center()
        .gap(px(12.0))
        .cursor_pointer()
        .rounded(px(theme.radius_sm))
        .on_click(cx.listener(move |app, _, _, cx| app.play_track(track_id, cx)))
        .child(
            div()
                .w(px(22.0))
                .flex_none()
                .flex()
                .justify_center()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(index_color)
                .when(is_playing, |el| {
                    el.child(icons::icon(icons::PAUSE, 12.0, theme.accent))
                })
                .when(!is_playing, |el| el.child(index_label)),
        )
        .child(covers::cover(track.cover, 38.0, theme.radius_sm))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .font(theme.ui_font(if active { 600.0 } else { 500.0 }))
                        .text_color(title_color)
                        .child(track.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(track.artist.clone()),
                ),
        );

    if show_album && !compact {
        play_area = play_area.child(
            div()
                .w(px(130.0))
                .flex_none()
                .truncate()
                .text_size(px(11.5))
                .text_color(theme.text_muted)
                .child(track.album.clone()),
        );
    }

    if !compact {
        let format_color = if hi_res { theme.accent } else { theme.text_faint };
        play_area = play_area.child(
            div()
                .w(px(94.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(format_color)
                .child(track.format.label()),
        );
    }

    if !compact {
        let duration_color = if active {
            theme.accent
        } else {
            theme.text_faint
        };
        play_area = play_area.child(
            div()
                .w(px(46.0))
                .flex_none()
                .flex()
                .justify_end()
                .text_size(px(11.5))
                .font(theme.mono_font(500.0))
                .text_color(duration_color)
                .child(duration),
        );
    }

    let like_color = if liked {
        theme.accent
    } else {
        theme.text_faint
    };
    let like_hover = theme.panel_hover;
    let like_active = theme.panel_active;
    let like_button = div()
        .id(like_key)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .hover(move |style| style.bg(like_hover))
        .active(move |style| style.bg(like_active))
        .on_click(cx.listener(move |app, _, _, cx| app.toggle_like(track_id, cx)))
        .child(icons::icon(
            if liked {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            16.0,
            like_color,
        ));

    let add_button = icon_button(add_key, icons::PLUS, 15.0, 32.0, &theme)
        .on_click(cx.listener(move |app, _, _, cx| app.open_add_to_playlist(track_id, cx)));

    let _ = locale;
    div()
        .id(row_key)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(54.0))
        .px(px(10.0))
        .rounded(px(theme.radius_md))
        .hover(move |style| style.bg(row_hover))
        .when(active, |el| el.bg(theme.active_row_bg()))
        .child(play_area)
        .child(like_button)
        .child(add_button)
        .into_any_element()
}

/// Empty-state card used when a list has no rows.
pub(crate) fn empty_state(theme: &Theme, message: impl Into<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .w_full()
        .py(px(42.0))
        .px(px(24.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_center()
        .child(icons::icon(icons::INFO, 24.0, theme.text_faint))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(theme.text_muted)
                .child(message.into()),
        )
}

/// Compact playlist card shared by discover and search results.
pub(crate) fn playlist_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    playlist: &Playlist,
    id_prefix: &'static str,
) -> AnyElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let compact = app.is_compact();
    let playlist_id = playlist.id.clone();
    let name = playlist.name.clone();
    let description = playlist.description.clone();
    let track_count = playlist.track_ids.len();
    let pinned = playlist.pinned;
    let updated = app.format_updated(playlist.updated_days_ago);
    let covers: Vec<CoverId> = playlist
        .track_ids
        .iter()
        .filter_map(|id| app.state.library.track(*id).map(|track| track.cover))
        .take(4)
        .collect();
    let collage_size = if compact { 62.0 } else { 72.0 };
    let card_id = format!("{id_prefix}-{}", playlist.id.0);
    let hover_bg = theme.panel_hover;
    let border_hover = theme.border_strong;

    let mut meta = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(format_track_count(locale, track_count)),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(updated),
        );
    if pinned {
        meta = meta.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(11.0))
                .text_color(theme.accent)
                .child(icons::icon(icons::STAR, 11.0, theme.accent))
                .child(tr(locale, MessageKey::PlaylistPinned)),
        );
    }

    div()
        .id(card_id)
        .flex()
        .items_center()
        .gap(px(12.0))
        .p(px(12.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(border_hover))
        .on_click(cx.listener(move |app, _, _, cx| app.open_playlist(playlist_id.clone(), cx)))
        .child(covers::playlist_collage(
            &covers,
            collage_size,
            theme.radius_md,
            2.0,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text)
                        .child(name),
                )
                .when(!description.trim().is_empty(), |el| {
                    el.child(
                        div()
                            .line_clamp(2)
                            .text_size(px(11.0))
                            .line_height(px(16.5))
                            .text_color(theme.text_muted)
                            .child(description),
                    )
                })
                .child(meta),
        )
        .child(icons::icon(icons::CHEV_RIGHT, 15.0, theme.text_faint))
        .into_any_element()
}
