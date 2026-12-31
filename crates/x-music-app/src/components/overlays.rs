use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt, Context, Div, Entity, KeyDownEvent, MouseButton, Role, Stateful,
    Window, anchored, deferred, div, ease_out_quint, prelude::*, px,
};
use x_music_core::{CoverId, Playlist, PlaylistId, Route, Track, TrackId};
use x_music_i18n::{
    Locale, MessageKey, Region, format_number, format_storage_size, format_track_count, tr, trf,
};

use crate::{
    a11y::{FocusKey, is_activation_key},
    app::{
        ConfirmAction, ModalFocusKey, ToastKind, XMusicApp, list_focus_move_for_key,
        list_focus_target,
    },
    components::{
        A11yState, AccessibleControl, PLAYER_DOCK_HEIGHT, TITLEBAR_HEIGHT, enter_fade, enter_rise,
        icon_button, pages, row_play_requested, scrollbar, spinner_icon, text_tooltip,
    },
    covers, icons,
    operations::{OperationActivity, OperationKind, operation_segments},
    text_input::TextInput,
    theme::Theme,
    updater::StagedUpdate,
};

struct PickerPlaylist {
    id: PlaylistId,
    name: String,
    count_label: String,
    duration_label: String,
    cover_ids: Vec<CoverId>,
    cover_paths: Vec<Option<std::path::PathBuf>>,
    already_in: bool,
}

fn activate_queue_row(
    app: &mut XMusicApp,
    track_id: TrackId,
    track_index: usize,
    cx: &mut Context<XMusicApp>,
) {
    app.activate_queue_index(track_id, track_index, cx);
}

fn queue_row_focus_key(track_id: TrackId, index: usize) -> FocusKey {
    FocusKey::scoped("queue.row", format!("{}-{}", track_id.0, index))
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

fn operation_label_key(kind: OperationKind, scanning_cancelling: bool) -> MessageKey {
    match kind {
        OperationKind::Scan if scanning_cancelling => MessageKey::LocalScanCancelling,
        OperationKind::Scan => MessageKey::LocalScanning,
        OperationKind::OnlineSearch => MessageKey::SearchOnlineLoading,
        OperationKind::OnlineAudio(_) => MessageKey::PlayerOnlinePreparing,
        OperationKind::Favorite => MessageKey::OperationFavorite,
        OperationKind::Playlist => MessageKey::OperationPlaylistUpdate,
    }
}

fn operations_card(
    theme: &Theme,
    locale: Locale,
    region: Region,
    activities: &[OperationActivity],
    clock_ms: u64,
    right: f32,
    raised: bool,
    toast_offset: f32,
    scanning_cancelling: bool,
) -> impl IntoElement + use<> {
    let mut rows = Vec::with_capacity(activities.len().min(4));
    for (index, activity) in activities.iter().take(4).enumerate() {
        let label = tr(locale, operation_label_key(activity.kind, scanning_cancelling));
        let detail = if activity.kind == OperationKind::Scan {
            activity.processed.map(|count| {
                let count = format_number(region, count as u64);
                trf(locale, MessageKey::LocalScanProgress, &[("count", &count)])
            })
        } else {
            None
        };
        let elapsed = u64::from(activity.elapsed_ms(clock_ms));
        let segment_count = 18;
        let segment_states = operation_segments(activity.progress, elapsed, segment_count);
        let segments = segment_states.into_iter().map(|active| {
            div()
                .flex_1()
                .h(px(2.0))
                .rounded_full()
                .bg(if active { theme.accent } else { theme.divider })
        });
        let row = div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .when(index > 0, |el| {
                el.pt(px(9.0)).border_t_1().border_color(theme.divider)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(28.0))
                            .rounded(px(theme.radius_md))
                            .border_1()
                            .border_color(theme.accent_border)
                            .bg(theme.accent_soft)
                            .child(spinner_icon(14.0, theme.accent)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .line_height(px(17.0))
                                    .font(theme.ui_font(600.0))
                                    .text_color(theme.text)
                                    .child(label),
                            )
                            .when_some(detail, |el, detail| {
                                el.child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.0))
                                        .line_height(px(15.0))
                                        .font(theme.mono_font(500.0))
                                        .text_color(theme.text_tertiary)
                                        .child(detail),
                                )
                            }),
                    ),
            )
            .child(div().w_full().flex().gap(px(2.0)).children(segments));
        rows.push(row);
    }
    let first_label = activities
        .first()
        .map(|activity| tr(locale, operation_label_key(activity.kind, scanning_cancelling)))
        .unwrap_or_default();
    let bottom = PLAYER_DOCK_HEIGHT
        + 14.0
        + toast_offset
        + if raised { 112.0 } else { 0.0 };
    let card = div()
        .id("xmusic-operation-progress")
        .absolute()
        .right(px(right))
        .bottom(px(bottom))
        .occlude()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .min_w(px(256.0))
        .max_w(px(360.0))
        .p(px(12.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.accent_border)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .role(Role::Status)
        .accessibility_id("xmusic-operation-progress")
        .aria_label(first_label)
        .children(rows);
    card.with_animation(
        "xmusic-operations-enter",
        Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
        move |el, delta| {
            let progress = delta.clamp(0.0, 1.0);
            el.opacity(progress)
                .bottom(px(bottom - 6.0 * (1.0 - progress)))
        },
    )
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
) -> impl IntoElement + use<> {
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
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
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
        let row_focus_key = queue_row_focus_key(track_id, index);
        let row_focus_key_for_click = row_focus_key.clone();
        let remove_focus_key = FocusKey::scoped("queue.remove", format!("{}-{index}", track_id.0));
        let remove_label = tr(locale, MessageKey::QueueRemove).to_owned();
        let remove_aria = trf(
            locale,
            MessageKey::A11yRemoveFromQueue,
            &[("title", title.as_str())],
        );
        let row_hover = theme.panel_hover;
        let remove_hover = theme.danger.opacity(0.16);
        let remove_icon = theme.text_muted;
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
                row_focus_key,
                Role::ListBoxOption,
                row_label,
                A11yState::Selected(active),
            )
            .aria_description(artist.clone())
            .hover(move |style| style.bg(row_hover))
            .when(active, |el| el.bg(active_bg))
            .a11y_activate_row(cx, move |app, window, cx, _modifiers, click_count| {
                if click_count == Some(1) {
                    let handle = app.focus_handle(row_focus_key_for_click.clone(), cx);
                    window.focus(&handle, cx);
                    return;
                }
                if !row_play_requested(click_count) {
                    return;
                }
                if click_count.is_some() && active && is_playing {
                    return;
                }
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
                .child(covers::track_cover(
                    cover,
                    cover_path.as_deref(),
                    36.0,
                    theme.radius_sm,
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
                )
                .child(
                    div()
                        .id(format!("queue-remove-{}-{index}", track_id.0))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(24.0))
                        .rounded(px(theme.radius_sm))
                        .cursor_pointer()
                        .hover(move |style| style.bg(remove_hover))
                        .child(icons::icon(icons::CLOSE, 12.0, remove_icon))
                        .a11y(
                            app,
                            cx,
                            remove_focus_key,
                            Role::Button,
                            remove_aria,
                            A11yState::None,
                        )
                        .aria_description(remove_label.clone())
                        .tooltip(text_tooltip(remove_label, theme))
                        .a11y_activate(cx, move |app, _, cx| {
                            app.remove_queue_track(track_id, track_index, cx);
                        }),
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
        let queue_scroll_area = div()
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
            .children(rows);
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex_col()
            .child(queue_scroll_area)
            .children(scrollbar::vertical(
                app,
                cx,
                "xmusic-queue-scrollbar",
                &queue_scroll,
                theme,
                4.0,
                3.0,
            ))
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
                .child({
                    let mut header_actions = div().flex().items_center().gap(px(4.0));
                    if queue_count > 0 {
                        header_actions = header_actions.child(
                            pages::quiet_button(
                                "queue-clear",
                                tr(locale, MessageKey::QueueClear),
                                None,
                                None,
                                theme,
                            )
                            .a11y(
                                app,
                                cx,
                                FocusKey::named("queue.clear"),
                                Role::Button,
                                tr(locale, MessageKey::QueueClear),
                                A11yState::None,
                            )
                            .a11y_activate(cx, |app, _, cx| app.clear_playback_queue(cx)),
                        );
                    }
                    header_actions.child(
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
                    )
                }),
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

    let drawer = drawer.with_animation(
        "queue-drawer-enter",
        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
        move |el, delta| {
            let progress = delta.clamp(0.0, 1.0);
            el.right(px(12.0 - 22.0 * (1.0 - progress)))
        },
    );

    let backdrop = div()
        .id("queue-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme.overlay)
        .on_click(cx.listener(|app, _, window, cx| app.close_queue(window, cx)))
        .child(drawer);
    enter_fade("queue-backdrop-enter", backdrop, 150)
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
    batch_count: usize,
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
                &playlist.cover_paths,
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
        let cover_path = app.track_cover_path(track.id).map(|path| path.to_path_buf());
        let heading = if batch_count > 1 {
            trf(
                locale,
                MessageKey::SelectionCount,
                &[("count", &batch_count.to_string())],
            )
        } else {
            tr(locale, MessageKey::PlayerNowPlaying).to_owned()
        };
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
            .child(covers::track_cover(
                track.cover,
                cover_path.as_deref(),
                48.0,
                theme.radius_md,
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
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font(theme.ui_font(650.0))
                            .text_color(theme.accent)
                            .child(heading),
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
        let add_scroll = app.add_to_playlist_scroll.clone();
        let scroll_area = div()
            .id("add-playlist-scroll")
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&add_scroll)
            .role(Role::ListBox)
            .accessibility_id("add-playlist-listbox")
            .aria_label(tr(locale, MessageKey::DiscoverAddToPlaylist))
            .flex_col()
            .gap(px(5.0))
            .p(px(10.0))
            .children(playlist_rows);
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex_col()
            .child(scroll_area)
            .children(scrollbar::vertical(
                app,
                cx,
                "xmusic-add-playlist-scrollbar",
                &add_scroll,
                theme,
                4.0,
                2.0,
            ))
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
    kind: ToastKind,
    theme: &Theme,
    locale: Locale,
    cx: &mut Context<XMusicApp>,
    right: f32,
    raised: bool,
    stack_offset: f32,
) -> impl IntoElement + use<> {
    let (icon, tone, tone_soft, tone_border) = match kind {
        ToastKind::Info => (
            icons::INFO,
            theme.accent,
            theme.accent_soft,
            theme.accent_border,
        ),
        ToastKind::Success => (
            icons::CHECK,
            theme.success,
            theme.success.opacity(0.12),
            theme.success.opacity(0.38),
        ),
        ToastKind::Error => (
            icons::WARN,
            theme.danger,
            theme.danger.opacity(0.14),
            theme.danger.opacity(0.45),
        ),
    };
    let bottom = PLAYER_DOCK_HEIGHT
        + 14.0
        + if raised { 112.0 } else { 0.0 }
        + stack_offset;
    let card = div()
        .id("xmusic-toast")
        .absolute()
        .right(px(right))
        .bottom(px(bottom))
        .occlude()
        .flex()
        .items_center()
        .gap(px(10.0))
        .max_w(px(360.0))
        .min_w(px(248.0))
        .min_h(px(48.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .py(px(9.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(tone_border)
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
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(tone_border)
                .bg(tone_soft)
                .child(icons::icon(icon, 15.0, tone)),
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
        );
    card.with_animation(
        "xmusic-toast-enter",
        Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint()),
        move |el, delta| {
            let progress = delta.clamp(0.0, 1.0);
            el.opacity(progress)
                .bottom(px(bottom - 8.0 * (1.0 - progress)))
        },
    )
}

fn update_prompt_button(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
    focus_key: FocusKey,
    label: String,
    primary: bool,
    action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>) + 'static,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let bg = if primary {
        theme.accent_soft
    } else {
        theme.panel_strong
    };
    let border = if primary {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if primary { theme.accent } else { theme.text };
    let hover = if primary {
        theme.accent_soft.opacity(0.75)
    } else {
        theme.panel_hover
    };
    let aria_label = label.clone();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font(theme.ui_font(560.0))
                .text_color(color)
                .child(label),
        )
        .a11y(app, cx, focus_key, Role::Button, aria_label, A11yState::None)
        .a11y_activate(cx, action)
}

fn update_prompt_card(
    app: &mut XMusicApp,
    update: StagedUpdate,
    theme: &Theme,
    locale: Locale,
    cx: &mut Context<XMusicApp>,
    right: f32,
    raised: bool,
) -> impl IntoElement + use<> {
    let tag = update.tag.clone();
    let title = trf(
        locale,
        MessageKey::UpdateReadyTitle,
        &[("version", tag.as_str())],
    )
    .to_owned();
    let body = tr(locale, MessageKey::UpdateReadyBody).to_owned();
    let skip_label = tr(locale, MessageKey::UpdateSkipVersion).to_owned();
    let restart_label = tr(locale, MessageKey::UpdateRestartNow).to_owned();
    let bottom = PLAYER_DOCK_HEIGHT + 14.0 + if raised { 112.0 } else { 0.0 };
    let skip_button = update_prompt_button(
        app,
        cx,
        "update-skip",
        FocusKey::named("update.skip"),
        skip_label,
        false,
        |app, _, cx| app.skip_update_version(cx),
    );
    let restart_button = update_prompt_button(
        app,
        cx,
        "update-restart",
        FocusKey::named("update.restart"),
        restart_label,
        true,
        |app, _, cx| app.restart_for_update(cx),
    );
    let card = div()
        .id("xmusic-update-prompt")
        .absolute()
        .right(px(right))
        .bottom(px(bottom))
        .occlude()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w(px(340.0))
        .max_w(px(360.0))
        .min_w(px(280.0))
        .p(px(14.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.accent_border)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .role(Role::Status)
        .accessibility_id("xmusic-update-prompt")
        .aria_label(title.clone())
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(10.0))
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
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .font(theme.ui_font(620.0))
                                .text_color(theme.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.0))
                                .text_color(theme.text_muted)
                                .child(body),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .child(skip_button)
                .child(restart_button),
        );
    card.with_animation(
        "xmusic-update-prompt-enter",
        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
        move |el, delta| {
            let progress = delta.clamp(0.0, 1.0);
            el.opacity(progress)
                .bottom(px(bottom - 8.0 * (1.0 - progress)))
        },
    )
}

fn selection_action_button(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
    focus_key: FocusKey,
    icon: &'static [u8],
    label: String,
    primary: bool,
    action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>) + 'static,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let bg = if primary {
        theme.accent_soft
    } else {
        theme.panel_strong
    };
    let border = if primary {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if primary { theme.accent } else { theme.text };
    let hover = if primary {
        theme.accent_soft.opacity(0.75)
    } else {
        theme.panel_hover
    };
    let aria_label = label.clone();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icons::icon(icon, 13.0, color))
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font(theme.ui_font(560.0))
                .text_color(color)
                .child(label),
        )
        .a11y(app, cx, focus_key, Role::Button, aria_label, A11yState::None)
        .a11y_activate(cx, action)
}

fn context_menu_button(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    id: &'static str,
    focus_key: FocusKey,
    icon: &'static [u8],
    label: String,
    danger: bool,
    action: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>) + 'static,
) -> Stateful<Div> {
    let theme = app.theme().clone();
    let color = if danger { theme.danger } else { theme.text };
    let hover = theme.panel_hover;
    let aria_label = label.clone();
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(34.0))
        .px(px(10.0))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icons::icon(icon, 14.0, color))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(17.0))
                .font(theme.ui_font(540.0))
                .text_color(color)
                .child(label),
        )
        .a11y(app, cx, focus_key, Role::Button, aria_label, A11yState::None)
        .a11y_activate(cx, action)
}

fn confirmation_dialog(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    region: Region,
    width: f32,
    action: ConfirmAction,
) -> impl IntoElement + use<> {
    let cancel_label = tr(locale, MessageKey::CommonCancel).to_owned();
    let (title, message, confirm_label) = match &action {
        ConfirmAction::DeleteLocalTracks(ids) => {
            let mut cue_ids: Vec<TrackId> = Vec::new();
            let mut paths: Vec<String> = Vec::new();
            let mut names: Vec<String> = Vec::new();
            for id in ids {
                if app.is_cue_image_track(*id) {
                    cue_ids.push(*id);
                    continue;
                }
                if let Some(source) = app
                    .state
                    .library
                    .local_sources
                    .iter()
                    .find(|source| source.track_id == *id)
                    && !paths
                        .iter()
                        .any(|path| path.eq_ignore_ascii_case(&source.path))
                {
                    paths.push(source.path.clone());
                    let title = app
                        .state
                        .library
                        .track(*id)
                        .map(|track| track.title.trim().to_owned())
                        .filter(|title| !title.is_empty())
                        .unwrap_or_else(|| {
                            std::path::Path::new(&source.path)
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        });
                    names.push(title);
                }
            }
            if cue_ids.is_empty() {
                let message = if paths.len() <= 1 {
                    let name = names.first().map(String::as_str).unwrap_or_default();
                    trf(
                        locale,
                        MessageKey::ConfirmDeleteLocalSingle,
                        &[("name", name)],
                    )
                } else {
                    let count = format_number(region, paths.len() as u64);
                    trf(
                        locale,
                        MessageKey::ConfirmDeleteLocalMultiple,
                        &[("count", &count)],
                    )
                };
                (
                    tr(locale, MessageKey::ConfirmDeleteLocalTitle).to_owned(),
                    message,
                    tr(locale, MessageKey::CommonDelete).to_owned(),
                )
            } else if paths.is_empty() {
                let message = if cue_ids.len() == 1 {
                    let name = app
                        .state
                        .library
                        .track(cue_ids[0])
                        .map(|track| track.title.clone())
                        .unwrap_or_default();
                    trf(
                        locale,
                        MessageKey::ConfirmRemoveCueSingle,
                        &[("name", &name)],
                    )
                } else {
                    let count = format_number(region, cue_ids.len() as u64);
                    trf(
                        locale,
                        MessageKey::ConfirmRemoveCueMultiple,
                        &[("count", &count)],
                    )
                };
                (
                    tr(locale, MessageKey::ConfirmRemoveCueTitle).to_owned(),
                    message,
                    tr(locale, MessageKey::CommonRemove).to_owned(),
                )
            } else {
                let files = format_number(region, paths.len() as u64);
                let cue = format_number(region, cue_ids.len() as u64);
                let message = trf(
                    locale,
                    MessageKey::ConfirmDeleteMixedBody,
                    &[("files", &files), ("cue", &cue)],
                );
                (
                    tr(locale, MessageKey::ConfirmDeleteLocalTitle).to_owned(),
                    message,
                    tr(locale, MessageKey::CommonDelete).to_owned(),
                )
            }
        }
        ConfirmAction::DeletePlaylist(id) => {
            let name = app
                .state
                .playlist(id)
                .map(|playlist| playlist.name.clone())
                .unwrap_or_default();
            let message = trf(
                locale,
                MessageKey::ConfirmDeletePlaylistBody,
                &[("name", &name)],
            );
            (
                tr(locale, MessageKey::ConfirmDeletePlaylistTitle).to_owned(),
                message,
                tr(locale, MessageKey::CommonDelete).to_owned(),
            )
        }
        ConfirmAction::ClearOnlineCache => {
            let size = format_storage_size(locale, region, app.online_cache_bytes);
            let message = trf(
                locale,
                MessageKey::ConfirmClearCacheBody,
                &[("size", &size)],
            );
            (
                tr(locale, MessageKey::ConfirmClearCacheTitle).to_owned(),
                message,
                tr(locale, MessageKey::SettingsCacheClear).to_owned(),
            )
        }
    };
    let container_focus = app.modal_focus_handle(ModalFocusKey::ConfirmContainer, cx);
    let cancel_focus = app.modal_focus_handle(ModalFocusKey::ConfirmCancel, cx);
    let accept_focus = app.modal_focus_handle(ModalFocusKey::ConfirmAccept, cx);
    let accent = theme.accent;
    let danger = theme.danger;
    let cancel = pages::secondary_button(
        "confirm-cancel",
        cancel_label.clone(),
        None,
        theme,
    )
    .track_focus(&cancel_focus)
    .tab_stop(true)
    .role(Role::Button)
    .accessibility_id("confirm-cancel")
    .aria_label(cancel_label.clone())
    .focus_visible(move |style| {
        style.border_color(accent).shadow(vec![
            gpui::BoxShadow::new(px(0.0), px(0.0), accent.opacity(0.55))
                .blur_radius(px(0.0))
                .spread_radius(px(2.0)),
        ])
    })
    .on_click(cx.listener(|app, _, window, cx| {
        cx.stop_propagation();
        app.cancel_pending_action(window, cx);
    }))
    .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
        if !is_activation_key(event) || app.ime_is_composing(window, cx) {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        app.cancel_pending_action(window, cx);
    }));
    let accept_label = confirm_label.clone();
    let accept = div()
        .id("confirm-accept")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(40.0))
        .px(px(16.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(danger)
        .bg(danger.opacity(0.14))
        .cursor_pointer()
        .text_size(px(12.5))
        .font(theme.ui_font(600.0))
        .text_color(danger)
        .whitespace_nowrap()
        .hover(move |style| style.bg(danger.opacity(0.24)))
        .active(move |style| style.bg(danger.opacity(0.30)))
        .track_focus(&accept_focus)
        .tab_stop(true)
        .role(Role::Button)
        .accessibility_id("confirm-accept")
        .aria_label(accept_label.clone())
        .focus_visible(move |style| {
            style.shadow(vec![
                gpui::BoxShadow::new(px(0.0), px(0.0), danger.opacity(0.65))
                    .blur_radius(px(0.0))
                    .spread_radius(px(2.0)),
            ])
        })
        .child(icons::icon(icons::WARN, 15.0, danger))
        .child(confirm_label)
        .on_click(cx.listener(|app, _, window, cx| {
            cx.stop_propagation();
            app.confirm_pending_action(window, cx);
        }))
        .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
            if !is_activation_key(event) || app.ime_is_composing(window, cx) {
                return;
            }
            window.prevent_default();
            cx.stop_propagation();
            app.confirm_pending_action(window, cx);
        }));

    let dialog = div()
        .id("confirm-dialog")
        .track_focus(&container_focus)
        .tab_stop(false)
        .tab_group()
        .role(Role::Dialog)
        .accessibility_id("confirm-dialog")
        .aria_label(title.clone())
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(18.0))
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.panel_solid)
        .shadow(theme.soft_shadow())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(11.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(34.0))
                        .rounded(px(theme.radius_md))
                        .border_1()
                        .border_color(theme.danger.opacity(0.45))
                        .bg(theme.danger.opacity(0.12))
                        .child(icons::icon(icons::WARN, 16.0, danger)),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(15.0))
                        .line_height(px(21.0))
                        .font(theme.ui_font(650.0))
                        .text_color(theme.text)
                        .child(title),
                ),
        )
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(theme.text_muted)
                .child(message),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(cancel)
                .child(accept),
        );
    enter_rise("confirm-dialog-enter", dialog, 6.0, 180)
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
    let selected_count = app
        .selected_track_ids
        .iter()
        .filter(|id| app.state.library.track(**id).is_some())
        .count();
    let show_selection = selected_count > 0 && !create_open && !add_open && !queue_open;
    let confirm_action = app.confirm_action.clone();
    let show_context_menu = app.context_menu.is_some()
        && !create_open
        && !add_open
        && confirm_action.is_none();
    let context_menu = app.context_menu.clone();
    let playlist_context = if app.state.route == Route::Playlist {
        app.state.selected_playlist.clone()
    } else {
        None
    };
    let toast = if !create_open && !add_open {
        app.toast
            .as_ref()
            .map(|toast| (toast.text.clone(), toast.kind))
    } else {
        None
    };
    let pending_update = if !create_open && !add_open {
        app.pending_update.clone()
    } else {
        None
    };
    let show_operations = !create_open && !add_open && app.operations.has_visible();
    let visible_operations: Vec<OperationActivity> = if show_operations {
        app.operations.visible_activities().cloned().collect()
    } else {
        Vec::new()
    };

    if !show_queue
        && !show_add
        && !show_selection
        && !show_context_menu
        && confirm_action.is_none()
        && toast.is_none()
        && visible_operations.is_empty()
        && pending_update.is_none()
    {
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
        let raw_playlists: Vec<Playlist> = app.visible_playlists().into_iter().cloned().collect();
        let picker_targets = app.add_to_playlist_target_ids();
        let picker_playlists: Vec<PickerPlaylist> = raw_playlists
            .iter()
            .map(|playlist| {
                let duration_label = app.format_playlist_duration(playlist);
                let cover_ids = pages::playlist_cover_ids(app, playlist);
                let cover_paths = pages::playlist_cover_paths(app, playlist);
                let count_label = format_track_count(locale, playlist.track_ids.len());
                PickerPlaylist {
                    id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    count_label,
                    duration_label,
                    cover_ids,
                    cover_paths,
                    already_in: !picker_targets.is_empty()
                        && picker_targets
                            .iter()
                            .all(|track_id| playlist.track_ids.contains(track_id)),
                }
            })
            .collect();

        let name_input = app.add_playlist_name_input.clone();
        let name_content = app.add_playlist_name_input.read(cx).content().to_string();
        let name_error = app.add_playlist_error;
        let batch_count = app.add_to_playlist_targets.len().max(1);
        let modal = add_to_playlist_modal(
            app,
            cx,
            &theme,
            locale,
            region,
            modal_width,
            modal_max_height,
            add_target,
            batch_count,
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
        let modal = enter_rise("add-playlist-modal-enter", modal, 8.0, 180);
        let backdrop = div()
            .id("add-playlist-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme.overlay)
            .on_click(cx.listener(|app, _, window, cx| {
                app.close_add_to_playlist(window, cx);
            }));
        layer = layer
            .child(enter_fade("add-playlist-backdrop-enter", backdrop, 150))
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

    if show_selection {
        let count_text = selected_count.to_string();
        let count_label = trf(
            locale,
            MessageKey::SelectionCount,
            &[("count", &count_text)],
        );
        let mut toolbar = div()
            .id("selection-toolbar")
            .flex()
            .items_center()
            .flex_wrap()
            .justify_center()
            .gap(px(6.0))
            .max_w(px((app.width - 40.0).max(320.0)))
            .p(px(8.0))
            .rounded(px(theme.radius_lg))
            .border_1()
            .border_color(theme.border)
            .bg(theme.panel_strong)
            .shadow(theme.soft_shadow())
            .occlude()
            .child(
                div()
                    .px(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .font(theme.ui_font(600.0))
                    .text_color(theme.text_muted)
                    .child(count_label),
            )
            .child(selection_action_button(
                app,
                cx,
                "selection-play",
                FocusKey::named("selection.play"),
                icons::PLAY,
                tr(locale, MessageKey::SelectionPlay).to_owned(),
                true,
                |app, _, cx| app.batch_play_selected(cx),
            ))
            .child(selection_action_button(
                app,
                cx,
                "selection-like",
                FocusKey::named("selection.like"),
                icons::HEART,
                tr(locale, MessageKey::SelectionLike).to_owned(),
                false,
                |app, _, cx| app.batch_toggle_like_selected(cx),
            ))
            .child(selection_action_button(
                app,
                cx,
                "selection-add",
                FocusKey::named("selection.add"),
                icons::PLUS,
                tr(locale, MessageKey::SelectionAddToPlaylist).to_owned(),
                false,
                |app, window, cx| app.open_add_to_playlist_for_selection(window, cx),
            ));
        if let Some(playlist_id) = playlist_context.clone() {
            toolbar = toolbar.child(selection_action_button(
                app,
                cx,
                "selection-remove",
                FocusKey::named("selection.remove"),
                icons::MINUS,
                tr(locale, MessageKey::SelectionRemoveFromPlaylist).to_owned(),
                false,
                move |app, _, cx| app.remove_selected_from_playlist(playlist_id.clone(), cx),
            ));
        }
        let selected_local_ids = app.selected_local_track_ids();
        if !selected_local_ids.is_empty() {
            toolbar = toolbar.child(selection_action_button(
                app,
                cx,
                "selection-delete",
                FocusKey::named("selection.delete"),
                icons::CLOSE,
                tr(locale, MessageKey::SelectionDelete).to_owned(),
                true,
                move |app, window, cx| {
                    app.request_delete_local_tracks(selected_local_ids.clone(), window, cx);
                },
            ));
        }
        toolbar = toolbar.child(selection_action_button(
            app,
            cx,
            "selection-clear",
            FocusKey::named("selection.clear"),
            icons::CLOSE,
            tr(locale, MessageKey::SelectionClear).to_owned(),
            false,
            |app, _, cx| app.clear_track_selection(cx),
        ));
        layer = layer.child(
            div()
                .id("selection-toolbar-layer")
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(PLAYER_DOCK_HEIGHT + 14.0))
                .flex()
                .justify_center()
                .px(px(20.0))
                .occlude()
                .child(enter_rise("selection-toolbar-enter", toolbar, 6.0, 170)),
        );
    }

    if show_context_menu {
        if let Some(menu) = context_menu {
            if let Some(track) = app.state.library.track(menu.track_id).cloned() {
                let track_id = menu.track_id;
                let menu_playlist_id = menu.playlist_id.clone();
                let like_label = if track.liked {
                    tr(locale, MessageKey::ContextUnlike).to_owned()
                } else {
                    tr(locale, MessageKey::ContextLike).to_owned()
                };
                let like_icon = if track.liked {
                    icons::HEART_FILLED
                } else {
                    icons::HEART
                };
                let batch_mode = selected_count > 1;
                let is_local_file = app
                    .state
                    .library
                    .local_sources
                    .iter()
                    .any(|source| source.track_id == track_id);
                let delete_ids: Vec<TrackId> = if batch_mode {
                    app.selected_local_track_ids()
                } else if is_local_file {
                    vec![track_id]
                } else {
                    Vec::new()
                };
                let remove_library_ids: Vec<TrackId> = if batch_mode {
                    app.selected_track_ids
                        .iter()
                        .copied()
                        .filter(|id| {
                            app.state
                                .library
                                .track(*id)
                                .is_some_and(|selected| !selected.local)
                        })
                        .collect()
                } else if !track.local {
                    vec![track_id]
                } else {
                    Vec::new()
                };
                let remove_playlist_id = menu.playlist_id.clone();
                let mut panel = div()
                    .id("track-context-menu")
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .w(px(214.0))
                    .p(px(6.0))
                    .rounded(px(theme.radius_lg))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.panel_strong)
                    .shadow(theme.soft_shadow());

                panel = panel.child(context_menu_button(
                    app,
                    cx,
                    "context-play",
                    FocusKey::named("context.play"),
                    icons::PLAY,
                    tr(locale, MessageKey::ContextPlay).to_owned(),
                    false,
                    move |app, _, cx| {
                        app.context_menu = None;
                        if app.is_track_active(track_id) {
                            app.toggle_playback(cx);
                        } else if let Some(playlist_id) = menu_playlist_id.clone() {
                            app.play_playlist_track(playlist_id, track_id, cx);
                        } else {
                            app.play_track(track_id, cx);
                        }
                    },
                ));
                panel = panel.child(context_menu_button(
                    app,
                    cx,
                    "context-like",
                    FocusKey::named("context.like"),
                    like_icon,
                    like_label,
                    false,
                    move |app, _, cx| {
                        app.context_menu = None;
                        if batch_mode {
                            app.batch_toggle_like_selected(cx);
                        } else {
                            app.toggle_like(track_id, cx);
                        }
                    },
                ));
                panel = panel.child(context_menu_button(
                    app,
                    cx,
                    "context-add",
                    FocusKey::named("context.add"),
                    icons::PLUS,
                    tr(locale, MessageKey::ContextAddToPlaylist).to_owned(),
                    false,
                    move |app, window, cx| {
                        if batch_mode {
                            app.open_add_to_playlist_for_selection(window, cx);
                        } else {
                            app.open_add_to_playlist(track_id, window, cx);
                        }
                    },
                ));
                if let Some(playlist_id) = remove_playlist_id {
                    panel = panel.child(context_menu_button(
                        app,
                        cx,
                        "context-remove",
                        FocusKey::named("context.remove"),
                        icons::MINUS,
                        tr(locale, MessageKey::ContextRemoveFromPlaylist).to_owned(),
                        true,
                        move |app, _, cx| {
                            app.remove_selected_from_playlist(playlist_id.clone(), cx)
                        },
                    ));
                }
                if !delete_ids.is_empty() {
                    let delete_label = if delete_ids.len() > 1 {
                        tr(locale, MessageKey::SelectionDelete).to_owned()
                    } else {
                        tr(locale, MessageKey::ContextDeleteLocalFile).to_owned()
                    };
                    let ids = delete_ids.clone();
                    panel = panel.child(context_menu_button(
                        app,
                        cx,
                        "context-delete-local",
                        FocusKey::named("context.delete"),
                        icons::CLOSE,
                        delete_label,
                        true,
                        move |app, window, cx| {
                            app.request_delete_local_tracks(ids.clone(), window, cx);
                        },
                    ));
                }
                if !remove_library_ids.is_empty() {
                    let ids = remove_library_ids.clone();
                    panel = panel.child(context_menu_button(
                        app,
                        cx,
                        "context-remove-library",
                        FocusKey::named("context.remove_library"),
                        icons::MINUS,
                        tr(locale, MessageKey::ContextRemoveFromLibrary).to_owned(),
                        true,
                        move |app, _, cx| {
                            app.remove_tracks_from_library(ids.clone(), cx);
                        },
                    ));
                }
                panel = panel.child(context_menu_button(
                    app,
                    cx,
                    "context-clear-selection",
                    FocusKey::named("context.clear"),
                    icons::CLOSE,
                    tr(locale, MessageKey::ContextClearSelection).to_owned(),
                    false,
                    move |app, _, cx| {
                        app.context_menu = None;
                        app.clear_track_selection(cx);
                    },
                ));

                panel = panel.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|app, _, _, cx| {
                        cx.stop_propagation();
                        app.close_track_context_menu(cx);
                    }),
                );

                let backdrop = div()
                    .id("context-menu-backdrop")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|app, _, _, cx| {
                            cx.stop_propagation();
                            app.close_track_context_menu(cx);
                        }),
                    )
                    .on_mouse_down(MouseButton::Right, cx.listener(|app, _, _, cx| {
                        app.close_track_context_menu(cx);
                    }));
                let panel = enter_rise("context-menu-enter", panel, 4.0, 140);
                let anchored_menu = deferred(anchored().position(menu.position).child(panel));
                layer = layer.child(backdrop).child(anchored_menu);
            }
        }
    }

    let queue_offset = if show_queue {
        (drawer_width + 24.0).min((app.width - 300.0).max(18.0))
    } else {
        18.0
    };
    let has_toast = toast.is_some();
    let update_stack_offset = if pending_update.is_some() { 124.0 } else { 0.0 };
    if let Some(update) = pending_update {
        layer = layer.child(update_prompt_card(
            app,
            update,
            &theme,
            locale,
            cx,
            queue_offset,
            show_selection,
        ));
    }
    if let Some((text, kind)) = toast {
        layer = layer.child(toast_card(
            app,
            text,
            kind,
            &theme,
            locale,
            cx,
            queue_offset,
            show_selection,
            update_stack_offset,
        ));
    }
    if !visible_operations.is_empty() {
        let toast_offset = if has_toast { 68.0 } else { 0.0 } + update_stack_offset;
        layer = layer.child(operations_card(
            &theme,
            locale,
            region,
            &visible_operations,
            app.operations.clock_ms(),
            queue_offset,
            show_selection,
            toast_offset,
            app.scan_cancelling,
        ));
    }

    if let Some(action) = confirm_action {
        let dialog = confirmation_dialog(
            app,
            cx,
            &theme,
            locale,
            region,
            modal_width,
            action,
        );
        let backdrop = div()
            .id("confirm-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme.overlay)
            .on_click(cx.listener(|app, _, window, cx| {
                app.cancel_pending_action(window, cx);
            }));
        layer = layer
            .child(enter_fade("confirm-backdrop-enter", backdrop, 150))
            .child(
                div()
                    .id("confirm-layer")
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(24.0))
                    .occlude()
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.cancel_pending_action(window, cx);
                    }))
                    .child(dialog),
            );
    }

    layer.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ListFocusMove;

    #[test]
    fn operation_labels_track_kind_and_scan_cancellation() {
        assert_eq!(
            operation_label_key(OperationKind::Scan, false),
            MessageKey::LocalScanning
        );
        assert_eq!(
            operation_label_key(OperationKind::Scan, true),
            MessageKey::LocalScanCancelling
        );
        assert_eq!(
            operation_label_key(OperationKind::Favorite, false),
            MessageKey::OperationFavorite
        );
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
