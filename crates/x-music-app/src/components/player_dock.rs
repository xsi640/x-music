use gpui::{
    Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Stateful, Window, div, prelude::*,
    px, relative,
};
use x_music_i18n::{MessageKey, format_number, tr};

use crate::{
    app::XMusicApp,
    components::{PLAYER_DOCK_HEIGHT, icon_button},
    covers, icons,
};

/// Map a window-space x coordinate to a seek fraction.
///
/// GPUI 0.3 does not expose an element's hitbox bounds to mouse listeners, so
/// this mirrors the dock's deterministic geometry: fixed side widths plus the
/// progress row's 40px time labels and gaps.
fn seek_fraction_from_window_x(app: &XMusicApp, x: f32) -> f32 {
    let compact = app.is_compact();
    let pad = if compact { 12.0 } else { 18.0 };
    let left_width = if compact { 210.0 } else { 270.0 };
    let center_pad = if compact { 10.0 } else { 24.0 };
    let right_width = if compact { 180.0 } else { 198.0 };
    let start = pad + left_width + center_pad + 49.0;
    let end = app.width - pad - right_width - center_pad - 49.0;
    if end <= start {
        return 0.0;
    }
    ((x - start) / (end - start)).clamp(0.0, 1.0)
}

/// Bottom playback dock with transport, seek bar, volume, and panel toggles.
pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let compact = app.is_compact();
    let track = app.current_track().cloned();
    let is_playing = app.is_playing();
    let progress = app.progress_fraction();
    let position_ms = app.state.playback.position_ms;
    let volume = app.state.playback.volume.clamp(0.0, 1.0);
    let shuffle = app.state.playback.shuffle;
    let repeat_label = tr(locale, app.repeat_label_key()).to_owned();
    let lyrics_open = app.lyrics_open;
    let queue_open = app.queue_open;
    let has_track = track.is_some();

    let elapsed = track
        .as_ref()
        .map(|track| app.format_time(position_ms.min(track.duration_ms)))
        .unwrap_or_else(|| app.format_time(0));
    let total = track
        .as_ref()
        .map(|track| app.format_time(track.duration_ms))
        .unwrap_or_else(|| app.format_time(0));

    let control_button = |id: &'static str,
                          data: &'static [u8],
                          active: bool,
                          box_size: f32|
     -> Stateful<Div> {
        let hover_bg = theme.panel_hover;
        let active_bg = theme.panel_active;
        let color = if active { theme.accent } else { theme.text_muted };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(box_size))
            .rounded(px(theme.radius_sm))
            .when(active, |el| el.bg(theme.accent_soft))
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(active_bg))
            .child(icons::icon(data, 16.0, color))
    };

    let track_info = if let Some(track) = track.as_ref() {
        let track_id = track.id;
        let liked = track.liked;
        let title_color = if is_playing { theme.text } else { theme.text_muted };
        let like_color = if liked { theme.accent } else { theme.text_faint };
        div()
            .flex()
            .items_center()
            .gap(px(11.0))
            .min_w(px(0.0))
            .flex_1()
            .child(covers::cover(track.cover, 46.0, theme.radius_md))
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
                            .text_size(px(12.5))
                            .font(theme.ui_font(600.0))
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
            )
            .when(!compact, |el| {
                el.child(
                    div()
                        .id("dock-like")
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(32.0))
                        .rounded(px(theme.radius_sm))
                        .cursor_pointer()
                        .hover(move |style| style.bg(theme.panel_hover))
                        .on_click(cx.listener(move |app, _, _, cx| app.toggle_like(track_id, cx)))
                        .child(icons::icon(
                            if liked {
                                icons::HEART_FILLED
                            } else {
                                icons::HEART
                            },
                            16.0,
                            like_color,
                        )),
                )
            })
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(11.0))
            .min_w(px(0.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(46.0))
                    .rounded(px(theme.radius_md))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.panel)
                    .child(icons::icon(icons::DISC, 20.0, theme.text_faint)),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(tr(locale, MessageKey::PlayerNowPlaying)),
            )
    };

    let left = div()
        .flex()
        .flex_none()
        .items_center()
        .w(px(if compact { 210.0 } else { 270.0 }))
        .min_w(px(0.0))
        .child(track_info);

    let shuffle_button = control_button("dock-shuffle", icons::SHUFFLE, shuffle, 32.0)
        .on_click(cx.listener(|app, _, _, cx| app.toggle_shuffle(cx)));
    let previous_button = control_button("dock-previous", icons::PREV, false, 32.0)
        .on_click(cx.listener(|app, _, _, cx| app.previous_track(cx)));
    let play_button = div()
        .id("dock-play")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(38.0))
        .rounded_full()
        .bg(theme.accent_gradient())
        .cursor_pointer()
        .opacity(if has_track { 1.0 } else { 0.45 })
        .hover(|style| style.opacity(0.9))
        .on_click(cx.listener(|app, _, _, cx| app.toggle_playback(cx)))
        .child(icons::icon(
            if is_playing {
                icons::PAUSE
            } else {
                icons::PLAY
            },
            16.0,
            theme.accent_ink,
        ));
    let next_button = control_button("dock-next", icons::NEXT, false, 32.0)
        .on_click(cx.listener(|app, _, _, cx| app.next_track(cx)));
    let mut repeat_button = control_button(
        "dock-repeat",
        icons::REPEAT,
        app.state.playback.repeat != x_music_core::RepeatMode::Off,
        32.0,
    )
    .on_click(cx.listener(|app, _, _, cx| app.cycle_repeat(cx)));
    if !compact {
        repeat_button = repeat_button
            .w(px(84.0))
            .px(px(8.0))
            .gap(px(6.0))
            .child(
                div()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(repeat_label),
            );
    }

    let playback_controls = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(shuffle_button)
        .child(previous_button)
        .child(play_button)
        .child(next_button)
        .child(repeat_button);

    let mut seek_track = div()
        .id("dock-seek-track")
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .h(px(6.0))
        .rounded_full()
        .bg(theme.border_strong)
        .cursor_pointer()
        .child(
            div()
                .h_full()
                .w(relative(progress))
                .rounded_full()
                .bg(theme.accent),
        )
        .child(
            div()
                .absolute()
                .left(relative(progress))
                .ml(px(-5.0))
                .top(px(-2.0))
                .size(px(10.0))
                .rounded_full()
                .bg(theme.accent)
                .border_1()
                .border_color(theme.panel_solid),
        );
    if has_track {
        seek_track = seek_track
            .on_mouse_down(MouseButton::Left, cx.listener(|app, event: &MouseDownEvent, _, cx| {
                app.seek_dragging = true;
                let fraction = seek_fraction_from_window_x(app, f32::from(event.position.x));
                app.seek_fraction(fraction, cx);
            }))
            .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
                if app.seek_dragging && event.pressed_button == Some(MouseButton::Left) {
                    let fraction = seek_fraction_from_window_x(app, f32::from(event.position.x));
                    app.seek_fraction(fraction, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|app, _, _, cx| {
                app.seek_dragging = false;
                cx.notify();
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|app, _, _, cx| {
                app.seek_dragging = false;
                cx.notify();
            }));
    }

    let progress_row = div()
        .flex()
        .items_center()
        .gap(px(9.0))
        .w_full()
        .pt(px(4.0))
        .child(
            div()
                .flex_none()
                .w(px(40.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_faint)
                .child(elapsed),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(seek_track),
        )
        .child(
            div()
                .flex_none()
                .w(px(40.0))
                .flex()
                .justify_end()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_faint)
                .child(total),
        );

    let center = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px(px(if compact { 10.0 } else { 24.0 }))
        .child(playback_controls)
        .child(progress_row);

    let volume_text = format!(
        "{}%",
        format_number(region, (volume * 100.0).round() as u64)
    );
    let volume_group = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .child(
            icon_button("dock-volume-down", icons::MINUS, 13.0, 28.0, &theme)
                .on_click(cx.listener(|app, _, _, cx| app.adjust_volume(-0.1, cx))),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .w(px(if compact { 44.0 } else { 54.0 }))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_muted)
                .child(icons::icon(icons::VOLUME, 14.0, theme.text_faint))
                .child(volume_text),
        )
        .child(
            icon_button("dock-volume-up", icons::PLUS, 13.0, 28.0, &theme)
                .on_click(cx.listener(|app, _, _, cx| app.adjust_volume(0.1, cx))),
        );

    let lyrics_button = {
        let mut button = control_button("dock-lyrics", icons::MIC, lyrics_open, 32.0);
        button = button.on_click(
            cx.listener(|app, _, _, cx| {
                let next = !app.lyrics_open;
                app.set_lyrics_open(next, cx);
            }),
        );
        button
    };
    let queue_button = control_button("dock-queue", icons::QUEUE, queue_open, 32.0)
        .on_click(cx.listener(|app, _, _, cx| app.toggle_queue(cx)));

    let right = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(if compact { 6.0 } else { 10.0 }))
        .child(volume_group)
        .child(lyrics_button)
        .child(queue_button);

    div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(PLAYER_DOCK_HEIGHT))
        .px(px(if compact { 12.0 } else { 18.0 }))
        .bg(theme.dock_bg)
        .border_t_1()
        .border_color(theme.divider)
        .child(left)
        .child(center)
        .child(right)
}
