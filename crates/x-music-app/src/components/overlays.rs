use std::rc::Rc;

use gpui::{
    Context, Div, Entity, KeyDownEvent, Role, Stateful, Window, div, prelude::*, px,
};
use x_music_core::{CoverId, Playlist, PlaylistId, Track, TrackId};
use x_music_i18n::{Locale, MessageKey, Region, format_number, format_track_count, tr, trf};

use crate::{
    a11y::{FocusKey, is_activation_key},
    app::{
        ModalFocusKey, TOAST_DURATION_MS, XMusicApp, list_focus_move_for_key, list_focus_target,
    },
    components::{
        A11yState, AccessibleControl, PLAYER_DOCK_HEIGHT, TITLEBAR_HEIGHT, icon_button, pages,
    },
    covers, icons,
    text_input::TextInput,
    theme::Theme,
};

struct PickerPlaylist {
    id: PlaylistId,
    name: String,
    count_label: String,
    duration_label: String,
    cover_ids: Vec<CoverId>,
    already_in: bool,
}

fn activate_queue_row(
    app: &mut XMusicApp,
    track_id: TrackId,
    track_index: usize,
    cx: &mut Context<XMusicApp>,
) {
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
}

fn queue_row_focus_key(track_id: TrackId, index: usize) -> FocusKey {
    FocusKey::scoped("queue.row", format!("{}-{}", track_id.0, index))
}

fn toast_active_segments(remaining_ms: u16, segment_count: usize) -> usize {
    if segment_count == 0 {
        return 0;
    }
    let progress = (remaining_ms as f32 / TOAST_DURATION_MS as f32).clamp(0.1, 1.0);
    ((progress * segment_count as f32).ceil() as usize).min(segment_count)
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

fn compact_empty_state(
    theme: &Theme,
    icon_data: &'static [u8],
    title: &'static str,
    body: &'static str,
) -> Div {
    div()
        .w_full()
        .max_w(px(300.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .px(px(16.0))
        .py(px(18.0))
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
                .size(px(36.0))
                .rounded_full()
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icon_data, 16.0, theme.accent)),
        )
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(17.0))
                .font(theme.ui_font(650.0))
                .text_color(theme.text)
                .child(title),
        )
        .child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.5))
                .text_color(theme.text_muted)
                .child(body),
        )
}

fn queue_drawer(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: x_music_i18n::Locale,
    region: Region,
    drawer_width: f32,
    queue_tracks: Vec<Track>,
    active_track_id: Option<TrackId>,
    is_playing: bool,
    queue_scroll: gpui::ScrollHandle,
) -> Stateful<Div> {
    let queue_track_ids = Rc::new(
        queue_tracks
            .iter()
            .map(|track| track.id)
            .collect::<Vec<_>>(),
    );
    let mut rows: Vec<Stateful<Div>> = Vec::with_capacity(queue_tracks.len());
    for (index, track) in queue_tracks.iter().enumerate() {
        let track_id = track.id;
        let track_index = index;
        let queue_track_ids_for_keys = Rc::clone(&queue_track_ids);
        let active = active_track_id == Some(track_id);
        let title = track.title.clone();
        let artist = track.artist.clone();
        let cover = track.cover;
        let duration = app.format_time(track.duration_ms);
        let format_label = track.format.label();
        let hi_res = XMusicApp::is_hi_res(track);
        let order = format_number(region, (index + 1) as u64);
        let row_label = if active && is_playing {
            trf(
                locale,
                MessageKey::PlayerNowPlayingTrack,
                &[("title", title.as_str())],
            )
        } else {
            trf(
                locale,
                MessageKey::A11yPlayTrack,
                &[("title", title.as_str())],
            )
        };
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
                .text_color(theme.text_tertiary)
                .child(order)
        };

        let mut row = div()
            .id(format!("queue-track-{}-{}", track_id.0, index))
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
            .a11y(
                app,
                cx,
                queue_row_focus_key(track_id, index),
                Role::ListBoxOption,
                row_label,
                A11yState::Selected(active),
            )
            .aria_description(artist.clone())
            .hover(move |style| style.bg(row_hover))
            .when(active, |el| el.bg(active_bg))
            .a11y_activate(cx, move |app, _window, cx| {
                activate_queue_row(app, track_id, track_index, cx);
            })
            .on_key_down(cx.listener(
                move |app, event: &KeyDownEvent, window, cx| {
                    if app.modal_open() || app.ime_is_composing(window, cx) {
                        return;
                    }
                    let Some(movement) = list_focus_move_for_key(
                        &event.keystroke.key,
                        &event.keystroke.modifiers,
                    ) else {
                        return;
                    };
                    let Some(target) = list_focus_target(
                        Some(track_index),
                        queue_track_ids_for_keys.len(),
                        movement,
                    ) else {
                        return;
                    };
                    window.prevent_default();
                    cx.stop_propagation();
                    app.queue_scroll.scroll_to_item(target);
                    let target_track_id = queue_track_ids_for_keys[target];
                    let handle = app.focus_handle(
                        queue_row_focus_key(target_track_id, target),
                        cx,
                    );
                    window.focus(&handle, cx);
                },
            ));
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
                                    theme.text_tertiary
                                })
                                .child(format_label),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .font(theme.mono_font(500.0))
                                .text_color(theme.text_tertiary)
                                .child(duration),
                        ),
                ),
        );
    }

    let queue_count = rows.len();
    let body: gpui::AnyElement = if rows.is_empty() {
        div()
            .id("queue-empty-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(12.0))
            .child(compact_empty_state(
                theme,
                icons::QUEUE,
                tr(locale, MessageKey::QueueEmptyTitle),
                tr(locale, MessageKey::QueueEmptyBody),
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
            .role(Role::ListBox)
            .accessibility_id("queue-list")
            .aria_label(tr(locale, MessageKey::PlayerQueue))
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
                        .a11y(
                            app,
                            cx,
                            FocusKey::named("queue.close"),
                            Role::Button,
                            tr(locale, MessageKey::A11yCloseQueue),
                            A11yState::None,
                        )
                        .accessibility_id("queue-close")
                        .a11y_activate(cx, |app, window, cx| app.close_queue(window, cx)),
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
        .role(Role::Complementary)
        .accessibility_id("queue-drawer")
        .aria_label(tr(locale, MessageKey::PlayerQueue))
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
        .on_click(cx.listener(|app, _, window, cx| app.close_queue(window, cx)))
        .child(drawer)
}

fn add_to_playlist_modal(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: x_music_i18n::Locale,
    region: Region,
    modal_width: f32,
    modal_max_height: f32,
    add_target: Option<(Track, String)>,
    picker_playlists: Vec<PickerPlaylist>,
    name_input: Entity<TextInput>,
    name_content: String,
    name_error: Option<MessageKey>,
) -> Stateful<Div> {
    let container_focus = app.modal_focus_handle(ModalFocusKey::AddContainer, cx);
    let close_focus = app.modal_focus_handle(ModalFocusKey::AddClose, cx);
    let submit_focus = app.modal_focus_handle(ModalFocusKey::AddSubmit, cx);
    let focus_bg = theme.accent_soft;
    let focus_border = theme.accent_border;
    let mut playlist_rows: Vec<Stateful<Div>> = Vec::with_capacity(picker_playlists.len());
    let trimmed_name = name_content.trim();
    let name_length = trimmed_name.chars().count();
    let name_over_limit = name_length > 48;
    let show_name_error = name_error.is_some() || name_over_limit;
    let error_key = name_error.unwrap_or(MessageKey::CreateNameTooLong);
    for playlist in picker_playlists {
        let playlist_id = playlist.id.clone();
        let playlist_name = playlist.name.clone();
        let click_playlist_id = playlist_id.clone();
        let key_playlist_id = playlist_id.clone();
        let row_focus = app.modal_focus_handle(ModalFocusKey::AddPlaylist(playlist_id.clone()), cx);
        let row_focus_bg = theme.panel_active;
        let already_in = playlist.already_in;
        let included_label = trf(
            locale,
            MessageKey::AddPlaylistAlreadyIncluded,
            &[("name", playlist_name.as_str())],
        );
        let aria_description = if already_in {
            included_label.clone()
        } else {
            playlist.count_label.clone()
        };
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
            .track_focus(&row_focus)
            .tab_stop(true)
            .role(Role::ListBoxOption)
            .accessibility_id(format!("add-playlist-{}", playlist.id.0))
            .aria_label(playlist_name.clone())
            .aria_description(aria_description)
            .aria_selected(already_in)
            .focus_visible(move |style| {
                style
                    .bg(row_focus_bg)
                    .border_color(focus_border)
            })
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
            .on_click(cx.listener(move |app, _, window, cx| {
                cx.stop_propagation();
                app.add_track_to_playlist(click_playlist_id.clone(), window, cx);
            }))
            .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                app.add_track_to_playlist(key_playlist_id.clone(), window, cx);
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
                            .child(playlist_name),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .line_height(px(15.0))
                            .text_color(theme.text_muted)
                            .child(div().truncate().child(playlist.count_label))
                            .child(pages::meta_dot(theme))
                            .child(div().truncate().child(playlist.duration_label)),
                    ),
            );
        if already_in {
            row = row.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.0))
                    .max_w(px(150.0))
                    .h(px(25.0))
                    .px(px(8.0))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.accent_border)
                    .bg(theme.panel_solid)
                    .child(icons::icon(icons::CHECK, 11.0, theme.accent))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font(theme.ui_font(600.0))
                            .text_color(theme.accent)
                            .whitespace_nowrap()
                            .child(included_label),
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
                .border_1()
                .border_color(theme.border.opacity(0.0))
                .track_focus(&close_focus)
                .tab_stop(true)
                .role(Role::Button)
                .accessibility_id("add-playlist-close")
                .aria_label(tr(locale, MessageKey::A11yCloseAddToPlaylist))
                .focus_visible(move |style| style.bg(focus_bg).border_color(focus_border))
                .on_click(cx.listener(|app, _, window, cx| {
                    cx.stop_propagation();
                    app.close_add_to_playlist(window, cx);
                }))
                .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                    if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                        return;
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    app.close_add_to_playlist(window, cx);
                })),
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
                            .text_color(theme.text_tertiary)
                            .child(duration_label.clone()),
                    ),
            )
    });

    let inline_creator = div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(6.0))
        .px(px(12.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(theme.divider)
        .bg(theme.panel.opacity(0.35))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .items_center()
                        .gap(px(6.0))
                        .child(icons::icon(icons::PLUS, 12.0, theme.accent))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.0))
                                .line_height(px(16.0))
                                .font(theme.ui_font(600.0))
                                .text_color(theme.text)
                                .child(tr(locale, MessageKey::AddPlaylistCreateLabel)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .font(theme.mono_font(500.0))
                        .text_color(if show_name_error {
                            theme.danger
                        } else {
                            theme.text_tertiary
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(format_number(region, name_length as u64))
                                .child(pages::meta_dot(theme))
                                .child(format_number(region, 48)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().min_w(px(0.0)).child(name_input))
                .child(
                    pages::primary_button(
                        "add-playlist-create-submit",
                        tr(locale, MessageKey::AddPlaylistCreateSubmit),
                        Some(icons::PLUS),
                        theme,
                    )
                    .track_focus(&submit_focus)
                    .tab_stop(true)
                    .role(Role::Button)
                    .accessibility_id("add-playlist-create-submit")
                    .aria_label(tr(locale, MessageKey::AddPlaylistCreateSubmit))
                    .focus_visible(move |style| {
                        style
                            .bg(theme.accent_2)
                            .border_color(theme.accent_ink)
                    })
                    .on_click(cx.listener(|app, _, window, cx| {
                        cx.stop_propagation();
                        app.submit_add_playlist(window, cx);
                    }))
                    .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                        if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                            return;
                        }
                        window.prevent_default();
                        cx.stop_propagation();
                        app.submit_add_playlist(window, cx);
                    })),
                ),
        )
        .when(show_name_error, |el| {
            el.child(
                div()
                    .id("add-playlist-error")
                    .flex()
                    .items_start()
                    .gap(px(5.0))
                    .role(Role::Alert)
                    .child(div().flex_none().mt(px(1.5)).child(icons::icon(
                        icons::INFO,
                        11.0,
                        theme.danger,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .line_height(px(15.0))
                            .text_color(theme.danger)
                            .child(tr(locale, error_key)),
                    ),
            )
        });

    let modal_body: gpui::AnyElement = if playlist_rows.is_empty() {
        div()
            .id("add-playlist-empty-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .role(Role::ListBox)
            .accessibility_id("add-playlist-listbox")
            .aria_label(tr(locale, MessageKey::DiscoverAddToPlaylist))
            .flex_col()
            .items_center()
            .p(px(12.0))
            .child(compact_empty_state(
                theme,
                icons::PLUS,
                tr(locale, MessageKey::AddPlaylistEmptyTitle),
                tr(locale, MessageKey::AddPlaylistEmptyBody),
            ))
            .into_any_element()
    } else {
        div()
            .id("add-playlist-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .role(Role::ListBox)
            .accessibility_id("add-playlist-listbox")
            .aria_label(tr(locale, MessageKey::DiscoverAddToPlaylist))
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
        .track_focus(&container_focus)
        .tab_stop(false)
        .tab_group()
        .role(Role::Dialog)
        .accessibility_id("add-playlist-dialog")
        .aria_label(tr(locale, MessageKey::DiscoverAddToPlaylist))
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
    modal = modal.child(inline_creator);
    modal.child(modal_body)
}

fn toast_card(
    app: &mut XMusicApp,
    app_text: String,
    remaining_ms: u16,
    theme: &Theme,
    locale: Locale,
    cx: &mut Context<XMusicApp>,
    right: f32,
) -> Stateful<Div> {
    let segment_count = 32usize;
    let active_segments = toast_active_segments(remaining_ms, segment_count);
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
        .a11y(
            app,
            cx,
            FocusKey::named("toast.card"),
            Role::Status,
            app_text.clone(),
            A11yState::None,
        )
        .accessibility_id("xmusic-toast")
        .aria_description(tr(locale, MessageKey::A11yDismissToast))
        .a11y_activate(cx, |app, _window, cx| app.dismiss_toast(cx))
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
                .a11y(
                    app,
                    cx,
                    FocusKey::named("toast.dismiss"),
                    Role::Button,
                    tr(locale, MessageKey::A11yDismissToast),
                    A11yState::None,
                )
                .accessibility_id("toast-dismiss")
                .a11y_activate(cx, |app, _window, cx| app.dismiss_toast(cx)),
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
                PickerPlaylist {
                    id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    count_label,
                    duration_label,
                    cover_ids,
                    already_in: track_filter
                        .map(|track_id| playlist.track_ids.contains(&track_id))
                        .unwrap_or(false),
                }
            })
            .collect();

        let name_input = app.add_playlist_name_input.clone();
        let name_content = app.add_playlist_name_input.read(cx).content().to_string();
        let name_error = app.add_playlist_error;
        let modal = add_to_playlist_modal(
            app,
            cx,
            &theme,
            locale,
            region,
            modal_width,
            modal_max_height,
            add_target,
            picker_playlists,
            name_input,
            name_content,
            name_error,
        )
        .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "enter"
                && !event.keystroke.modifiers.modified()
                && !event.is_held
                && app.add_playlist_name_input.read(cx).is_focused(window)
                && !app.ime_is_composing(window, cx)
            {
                app.submit_add_playlist(window, cx);
                cx.stop_propagation();
            }
        }));
        layer = layer
            .child(
                div()
                    .id("add-playlist-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(theme.overlay)
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.close_add_to_playlist(window, cx);
                    })),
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
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.close_add_to_playlist(window, cx);
                    }))
                    .child(modal),
            );
    }

    if let Some((text, remaining_ms)) = toast {
        let queue_offset = if show_queue {
            (drawer_width + 24.0).min((app.width - 300.0).max(18.0))
        } else {
            18.0
        };
        layer = layer.child(toast_card(
            app,
            text,
            remaining_ms,
            &theme,
            locale,
            cx,
            queue_offset,
        ));
    }

    layer.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ListFocusMove;

    #[test]
    fn toast_active_segments_scales_and_clamps() {
        assert_eq!(toast_active_segments(0, 0), 0);
        assert_eq!(toast_active_segments(TOAST_DURATION_MS, 0), 0);
        assert_eq!(toast_active_segments(TOAST_DURATION_MS, 32), 32);
        assert_eq!(toast_active_segments(TOAST_DURATION_MS / 2, 32), 16);
        assert_eq!(toast_active_segments(TOAST_DURATION_MS / 3, 32), 11);
        assert_eq!(toast_active_segments(0, 32), 4);
        assert_eq!(toast_active_segments(u16::MAX, 32), 32);
    }

    #[test]
    fn queue_row_focus_keys_distinguish_duplicate_tracks_by_position() {
        let first = queue_row_focus_key(TrackId(7), 0);
        let second = queue_row_focus_key(TrackId(7), 1);
        let other = queue_row_focus_key(TrackId(8), 0);
        assert_eq!(first, FocusKey::scoped("queue.row", "7-0"));
        assert_ne!(first, second);
        assert_ne!(first, other);
        assert_ne!(second, other);
    }

    #[test]
    fn queue_navigation_keeps_duplicate_tracks_distinct_by_index() {
        let queue = [TrackId(7), TrackId(7), TrackId(8)];
        let next = list_focus_target(Some(0), queue.len(), ListFocusMove::Next)
            .expect("queue should have a next row");
        assert_eq!(next, 1);
        let first_key = queue_row_focus_key(queue[0], 0);
        let next_key = queue_row_focus_key(queue[next], next);
        assert_ne!(first_key, next_key);

        let step = list_focus_move_for_key("down", &gpui::Modifiers::default())
            .expect("down should navigate");
        assert_eq!(list_focus_target(Some(next), queue.len(), step), Some(2));
        let wrapped = list_focus_target(Some(2), queue.len(), step).unwrap();
        assert_eq!(wrapped, 0);
        assert_eq!(queue_row_focus_key(queue[wrapped], wrapped), first_key);
    }
}
