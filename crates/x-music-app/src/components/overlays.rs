use gpui::{Context, Div, Stateful, Window, div, prelude::*, px};
use x_music_core::{CoverId, Playlist, PlaylistId, Track, TrackId};
use x_music_i18n::{MessageKey, format_number, format_track_count, tr};

use crate::{
    app::{TOAST_DURATION_MS, XMusicApp},
    components::{PLAYER_DOCK_HEIGHT, TITLEBAR_HEIGHT, empty_state, icon_button, pages},
    covers, icons,
    theme::Theme,
};

struct PickerPlaylist {
    id: PlaylistId,
    name: String,
    meta: String,
    cover_ids: Vec<CoverId>,
    already_in: bool,
}

fn spinner_el(theme: &Theme, icon_data: &'static [u8], size: f32, active: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(if active {
            theme.accent_border
        } else {
            theme.border
        })
        .bg(if active {
            theme.accent_soft
        } else {
            theme.panel
        })
        .child(icons::icon(
            icon_data,
            size * 0.46,
            if active {
                theme.accent
            } else {
                theme.text_muted
            },
        ))
}

fn queue_drawer(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: x_music_i18n::Locale,
    region: x_music_i18n::Region,
    drawer_width: f32,
    queue_tracks: Vec<Track>,
    active_track_id: Option<TrackId>,
    is_playing: bool,
    queue_scroll: gpui::ScrollHandle,
) -> Stateful<Div> {
    let mut rows: Vec<Stateful<Div>> = Vec::with_capacity(queue_tracks.len());
    for (index, track) in queue_tracks.iter().enumerate() {
        let track_id = track.id;
        let track_index = index;
        let active = active_track_id == Some(track_id);
        let title = track.title.clone();
        let artist = track.artist.clone();
        let cover = track.cover;
        let duration = app.format_time(track.duration_ms);
        let format_label = track.format.label();
        let hi_res = XMusicApp::is_hi_res(track);
        let order = format_number(region, (index + 1) as u64);
        let row_hover = theme.panel_hover;
        let active_bg = theme.active_row_bg();
        let indicator = if active {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded_full()
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(
                    if is_playing {
                        icons::PAUSE
                    } else {
                        icons::PLAY
                    },
                    11.0,
                    theme.accent,
                ))
        } else {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .text_size(px(11.0))
                .font(theme.mono_font(550.0))
                .text_color(theme.text_faint)
                .child(order)
        };

        let mut row = div()
            .id(format!("queue-track-{}", track_id.0))
            .relative()
            .flex()
            .items_center()
            .gap(px(9.0))
            .min_h(px(56.0))
            .px(px(8.0))
            .py(px(7.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(if active {
                theme.accent_border
            } else {
                theme.panel_solid
            })
            .cursor_pointer()
            .hover(move |style| style.bg(row_hover))
            .when(active, |el| el.bg(active_bg))
            .on_click(cx.listener(move |app, _, _, cx| {
                let queue = app.state.playback.queue.clone();
                let context = app.state.playback.context_playlist.clone();
                if track_index < queue.len() {
                    if app.state.playback.current_id() == Some(track_id) {
                        app.state.playback.is_playing = true;
                    } else {
                        app.state.playback.set_queue(queue, track_index, context);
                    }
                    cx.notify();
                }
            }));
        if active {
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(13.0))
                    .bottom(px(13.0))
                    .w(px(3.0))
                    .rounded_full()
                    .bg(theme.accent),
            );
        }
        rows.push(
            row.child(indicator)
                .child(covers::cover(cover, 36.0, theme.radius_sm))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .font(theme.ui_font(if active { 650.0 } else { 550.0 }))
                                .text_color(if active { theme.accent } else { theme.text })
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.0))
                                .line_height(px(15.0))
                                .text_color(theme.text_muted)
                                .child(artist),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .items_center()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .font(theme.mono_font(550.0))
                                .text_color(if hi_res {
                                    theme.accent
                                } else {
                                    theme.text_faint
                                })
                                .child(format_label),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .font(theme.mono_font(500.0))
                                .text_color(theme.text_faint)
                                .child(duration),
                        ),
                ),
        );
    }

    let queue_count = rows.len();
    let body: gpui::AnyElement = if rows.is_empty() {
        div()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .p(px(12.0))
            .child(empty_state(
                theme,
                tr(locale, MessageKey::SearchNoResultsTitle),
            ))
            .into_any_element()
    } else {
        div()
            .id("queue-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&queue_scroll)
            .flex_col()
            .gap(px(3.0))
            .p(px(8.0))
            .children(rows)
            .into_any_element()
    };

    let header = div()
        .flex()
        .flex_none()
        .flex_col()
        .child(div().w_full().h(px(2.0)).bg(theme.accent_gradient()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .min_h(px(58.0))
                .px(px(14.0))
                .border_b_1()
                .border_color(theme.divider)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .items_center()
                        .gap(px(10.0))
                        .child(spinner_el(theme, icons::QUEUE, 32.0, true))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(14.5))
                                        .line_height(px(19.0))
                                        .font(theme.ui_font(650.0))
                                        .text_color(theme.text)
                                        .child(tr(locale, MessageKey::PlayerQueue)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(px(15.0))
                                        .font(theme.mono_font(500.0))
                                        .text_color(theme.text_muted)
                                        .child(format_track_count(locale, queue_count)),
                                ),
                        ),
                )
                .child(
                    icon_button("queue-close", icons::CLOSE, 15.0, 30.0, theme)
                        .on_click(cx.listener(|app, _, _, cx| app.close_queue(cx))),
                ),
        );

    let drawer = div()
        .id("queue-drawer")
        .absolute()
        .top(px(TITLEBAR_HEIGHT + 10.0))
        .right(px(12.0))
        .bottom(px(PLAYER_DOCK_HEIGHT + 10.0))
        .w(px(drawer_width))
        .occlude()
        .on_click(|_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .child(header)
        .child(body);

    div()
        .id("queue-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme.overlay)
        .on_click(cx.listener(|app, _, _, cx| app.close_queue(cx)))
        .child(drawer)
}

fn add_to_playlist_modal(
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: x_music_i18n::Locale,
    modal_width: f32,
    modal_max_height: f32,
    add_target: Option<(Track, String)>,
    picker_playlists: Vec<PickerPlaylist>,
) -> Stateful<Div> {
    let mut playlist_rows: Vec<Stateful<Div>> = Vec::with_capacity(picker_playlists.len());
    let selected_label = tr(locale, MessageKey::CommonSelected).to_owned();
    for playlist in picker_playlists {
        let playlist_id = playlist.id.clone();
        let already_in = playlist.already_in;
        let row_hover = theme.panel_hover;
        let active_bg = theme.panel_active;
        let already_bg = theme.accent_soft;
        let hover_border = if already_in {
            theme.accent_border
        } else {
            theme.border_strong
        };
        let mut row = div()
            .id(format!("add-playlist-{}", playlist.id.0))
            .flex()
            .items_center()
            .gap(px(11.0))
            .min_h(px(58.0))
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(theme.radius_md))
            .border_1()
            .border_color(if already_in {
                theme.accent_border
            } else {
                theme.border
            })
            .bg(if already_in {
                theme.accent_soft
            } else {
                theme.panel
            })
            .cursor_pointer()
            .hover(move |style| {
                style
                    .bg(if already_in {
                        already_bg
                    } else {
                        row_hover
                    })
                    .border_color(hover_border)
            })
            .active(move |style| style.bg(active_bg))
            .on_click(cx.listener(move |app, _, _, cx| {
                app.add_track_to_playlist(playlist_id.clone(), cx);
            }))
            .child(pages::themed_collage(
                theme,
                &playlist.cover_ids,
                40.0,
                theme.radius_sm,
                1.5,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .line_height(px(17.0))
                            .font(theme.ui_font(if already_in { 650.0 } else { 560.0 }))
                            .text_color(if already_in { theme.accent } else { theme.text })
                            .child(playlist.name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .line_height(px(15.0))
                            .text_color(theme.text_muted)
                            .child(playlist.meta),
                    ),
            );
        if already_in {
            row = row.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(25.0))
                    .px(px(8.0))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.accent_border)
                    .bg(theme.panel_solid)
                    .child(icons::icon(icons::CHECK, 11.0, theme.accent))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font(theme.ui_font(600.0))
                            .text_color(theme.accent)
                            .whitespace_nowrap()
                            .child(selected_label.clone()),
                    ),
            );
        } else {
            row = row.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(27.0))
                    .rounded(px(theme.radius_sm))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.panel_strong)
                    .child(icons::icon(icons::PLUS, 13.0, theme.text_muted)),
            );
        }
        playlist_rows.push(row);
    }

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .min_h(px(56.0))
        .px(px(16.0))
        .border_b_1()
        .border_color(theme.divider)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .gap(px(10.0))
                .child(spinner_el(theme, icons::PLUS, 32.0, true))
                .child(
                    div()
                        .text_size(px(14.5))
                        .line_height(px(19.0))
                        .font(theme.ui_font(650.0))
                        .text_color(theme.text)
                        .child(tr(locale, MessageKey::DiscoverAddToPlaylist)),
                ),
        )
        .child(
            icon_button("add-playlist-close", icons::CLOSE, 15.0, 30.0, theme)
                .on_click(cx.listener(|app, _, _, cx| app.close_add_to_playlist(cx))),
        );

    let target_summary = add_target.as_ref().map(|(track, duration_label)| {
        let hi_res = XMusicApp::is_hi_res(track);
        let format_label = track.format.label();
        div()
            .w_full()
            .min_w(px(0.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(16.0))
            .py(px(12.0))
            .border_b_1()
            .border_color(theme.divider)
            .bg(theme.panel)
            .child(covers::cover(track.cover, 48.0, theme.radius_md))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font(theme.ui_font(650.0))
                            .text_color(theme.accent)
                            .child(tr(locale, MessageKey::PlayerNowPlaying)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.5))
                            .line_height(px(18.0))
                            .font(theme.ui_font(650.0))
                            .text_color(theme.text)
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text_muted)
                            .child(track.artist.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(22.0))
                            .px(px(7.0))
                            .rounded(px(theme.radius_sm))
                            .border_1()
                            .border_color(if hi_res {
                                theme.accent_border
                            } else {
                                theme.border
                            })
                            .bg(if hi_res {
                                theme.accent_soft
                            } else {
                                theme.panel_strong
                            })
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .line_height(px(14.0))
                                    .font(theme.mono_font(600.0))
                                    .text_color(if hi_res {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    })
                                    .child(format_label),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font(theme.mono_font(500.0))
                            .text_color(theme.text_faint)
                            .child(duration_label.clone()),
                    ),
            )
    });

    let modal_body: gpui::AnyElement = if playlist_rows.is_empty() {
        div()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .p(px(12.0))
            .child(empty_state(
                theme,
                tr(locale, MessageKey::SearchNoResultsTitle),
            ))
            .into_any_element()
    } else {
        div()
            .id("add-playlist-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex_col()
            .gap(px(5.0))
            .p(px(10.0))
            .children(playlist_rows)
            .into_any_element()
    };

    let mut modal = div()
        .id("add-playlist-modal")
        .relative()
        .occlude()
        .on_click(|_, _, cx| cx.stop_propagation())
        .w(px(modal_width))
        .max_h(px(modal_max_height))
        .flex()
        .flex_col()
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .child(header);
    if let Some(summary) = target_summary {
        modal = modal.child(summary);
    }
    modal.child(modal_body)
}

fn toast_card(
    app_text: String,
    remaining_ms: u16,
    theme: &Theme,
    cx: &mut Context<XMusicApp>,
    right: f32,
) -> Stateful<Div> {
    let progress = (remaining_ms as f32 / TOAST_DURATION_MS as f32).clamp(0.1, 1.0);
    let segment_count = 32usize;
    let active_segments = (progress * segment_count as f32).ceil() as usize;
    let mut segments = Vec::with_capacity(segment_count);
    for index in 0..segment_count {
        segments.push(
            div()
                .flex_1()
                .h(px(2.0))
                .rounded_full()
                .bg(if index < active_segments {
                    theme.accent
                } else {
                    theme.divider
                }),
        );
    }

    div()
        .id("xmusic-toast")
        .absolute()
        .right(px(right))
        .bottom(px(PLAYER_DOCK_HEIGHT + 14.0))
        .occlude()
        .flex()
        .items_center()
        .gap(px(10.0))
        .max_w(px(360.0))
        .min_w(px(248.0))
        .min_h(px(48.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .pt(px(9.0))
        .pb(px(13.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.accent_border)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .cursor_pointer()
        .on_click(cx.listener(|app, _, _, cx| app.dismiss_toast(cx)))
        .child(
            div()
                .absolute()
                .left(px(11.0))
                .right(px(9.0))
                .bottom(px(4.0))
                .flex()
                .gap(px(2.0))
                .children(segments),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icons::CHECK, 15.0, theme.accent)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(12.5))
                .line_height(px(18.0))
                .font(theme.ui_font(550.0))
                .text_color(theme.text)
                .child(app_text),
        )
        .child(
            icon_button("toast-dismiss", icons::CLOSE, 12.0, 28.0, theme)
                .on_click(cx.listener(|app, _, _, cx| app.dismiss_toast(cx))),
        )
}

/// Root-level overlay layer for the queue drawer, add-to-playlist dialog, and toast.
pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let queue_open = app.queue_open;
    let add_open = app.add_to_playlist_for.is_some();
    let create_open = app.create_open;
    let show_queue = queue_open && !create_open;
    let show_add = add_open && !create_open;
    let toast = if !create_open && !add_open {
        app.toast
            .as_ref()
            .map(|toast| (toast.text.clone(), toast.remaining_ms))
    } else {
        None
    };

    if !show_queue && !show_add && toast.is_none() {
        return div().into_any_element();
    }

    let drawer_width = (app.width - 24.0).clamp(260.0, 340.0);
    let viewport_height = f32::from(window.viewport_size().height);
    let modal_width = (app.width - 48.0).clamp(320.0, 420.0);
    let modal_max_height = (viewport_height - 48.0).clamp(320.0, 480.0);

    let mut layer = div().absolute().inset_0();

    if show_queue {
        let queue_tracks: Vec<Track> = app.queue_tracks().into_iter().cloned().collect();
        let active_track_id = app.active_track_id();
        let is_playing = app.is_playing();
        let queue_scroll = app.queue_scroll.clone();
        let drawer = queue_drawer(
            app,
            cx,
            &theme,
            locale,
            region,
            drawer_width,
            queue_tracks,
            active_track_id,
            is_playing,
            queue_scroll,
        );
        layer = layer.child(drawer);
    }

    if show_add {
        let add_target = app.add_to_playlist_for.and_then(|track_id| {
            app.state.library.track(track_id).cloned().map(|track| {
                let duration_label = app.format_time(track.duration_ms);
                (track, duration_label)
            })
        });
        let raw_playlists: Vec<Playlist> = app.playlists().to_vec();
        let track_filter = app.add_to_playlist_for;
        let picker_playlists: Vec<PickerPlaylist> = raw_playlists
            .iter()
            .map(|playlist| {
                let duration_label = app.format_playlist_duration(playlist);
                let cover_ids = pages::playlist_cover_ids(app, playlist);
                let count_label = format_track_count(locale, playlist.track_ids.len());
                let meta = format!("{count_label}  ·  {duration_label}");
                PickerPlaylist {
                    id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    meta,
                    cover_ids,
                    already_in: track_filter
                        .map(|track_id| playlist.track_ids.contains(&track_id))
                        .unwrap_or(false),
                }
            })
            .collect();

        let modal = add_to_playlist_modal(
            cx,
            &theme,
            locale,
            modal_width,
            modal_max_height,
            add_target,
            picker_playlists,
        );
        layer = layer
            .child(
                div()
                    .id("add-playlist-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(theme.overlay)
                    .on_click(cx.listener(|app, _, _, cx| app.close_add_to_playlist(cx))),
            )
            .child(
                div()
                    .id("add-playlist-layer")
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(24.0))
                    .occlude()
                    .on_click(cx.listener(|app, _, _, cx| app.close_add_to_playlist(cx)))
                    .child(modal),
            );
    }

    if let Some((text, remaining_ms)) = toast {
        let queue_offset = if show_queue {
            (drawer_width + 24.0).min((app.width - 300.0).max(18.0))
        } else {
            18.0
        };
        layer = layer.child(toast_card(text, remaining_ms, &theme, cx, queue_offset));
    }

    layer.into_any_element()
}
