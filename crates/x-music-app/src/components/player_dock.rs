use gpui::{
    AccessibleAction, Context, Div, KeyDownEvent, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, Orientation, Role, ScrollDelta, ScrollEvent, Stateful, Window, div,
    prelude::*, px, relative,
};
use x_music_i18n::{MessageKey, format_number, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{A11yState, AccessibleControl, PLAYER_DOCK_HEIGHT, icon_button, text_tooltip},
    covers, icons,
};

const SEEK_SMALL_STEP: f32 = 0.02;
const SEEK_LARGE_STEP: f32 = 0.10;
const VOLUME_SMALL_STEP: f32 = 0.05;
const VOLUME_LARGE_STEP: f32 = 0.10;
const SLIDER_HIT_BORDER: f32 = 1.0;
const SLIDER_HIT_HEIGHT: f32 = 16.0;

/// Deterministic dock metrics shared by rendering and pointer hit-testing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DockGeometry {
    outer_pad: f32,
    left_width: f32,
    center_pad: f32,
    time_width: f32,
    progress_gap: f32,
    right_gap: f32,
    volume_gap: f32,
    mute_size: f32,
    volume_slider_width: f32,
    volume_percent_width: f32,
    dock_button_size: f32,
}

impl DockGeometry {
    fn new(compact: bool) -> Self {
        if compact {
            Self {
                outer_pad: 12.0,
                left_width: 210.0,
                center_pad: 10.0,
                time_width: 40.0,
                progress_gap: 9.0,
                right_gap: 6.0,
                volume_gap: 4.0,
                mute_size: 28.0,
                volume_slider_width: 64.0,
                volume_percent_width: 42.0,
                dock_button_size: 32.0,
            }
        } else {
            Self {
                outer_pad: 18.0,
                left_width: 270.0,
                center_pad: 24.0,
                time_width: 40.0,
                progress_gap: 9.0,
                right_gap: 10.0,
                volume_gap: 6.0,
                mute_size: 28.0,
                volume_slider_width: 92.0,
                volume_percent_width: 48.0,
                dock_button_size: 32.0,
            }
        }
    }

    fn volume_group_width(&self) -> f32 {
        self.mute_size
            + self.volume_slider_width
            + self.volume_percent_width
            + self.volume_gap * 2.0
    }

    fn right_width(&self) -> f32 {
        self.volume_group_width() + (self.right_gap + self.dock_button_size) * 2.0
    }

    fn seek_hit_bounds(&self, window_width: f32) -> (f32, f32) {
        let start = self.outer_pad
            + self.left_width
            + self.center_pad
            + self.time_width
            + self.progress_gap;
        let end = window_width
            - self.outer_pad
            - self.right_width()
            - self.center_pad
            - self.time_width
            - self.progress_gap;
        (start, end)
    }

    fn seek_rail_bounds(&self, window_width: f32) -> (f32, f32) {
        let (start, end) = self.seek_hit_bounds(window_width);
        (start + SLIDER_HIT_BORDER, end - SLIDER_HIT_BORDER)
    }

    fn volume_slider_hit_bounds(&self, window_width: f32) -> (f32, f32) {
        let right_start = window_width - self.outer_pad - self.right_width();
        let start = right_start + self.mute_size + self.volume_gap;
        (start, start + self.volume_slider_width)
    }

    fn volume_rail_bounds(&self, window_width: f32) -> (f32, f32) {
        let (start, end) = self.volume_slider_hit_bounds(window_width);
        (start + SLIDER_HIT_BORDER, end - SLIDER_HIT_BORDER)
    }
}

fn clamp_slider_value(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn slider_value_with_delta(current: f32, delta: f32) -> f32 {
    clamp_slider_value(current + delta)
}

fn volume_wheel_delta(delta: ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines(delta) => {
            if delta.y > 0.0 {
                VOLUME_SMALL_STEP
            } else if delta.y < 0.0 {
                -VOLUME_SMALL_STEP
            } else {
                0.0
            }
        }
        ScrollDelta::Pixels(delta) => {
            let lines = f32::from(delta.y) / 40.0;
            (lines * VOLUME_SMALL_STEP).clamp(-VOLUME_LARGE_STEP, VOLUME_LARGE_STEP)
        }
    }
}

fn slider_fraction_from_x(x: f32, start: f32, end: f32) -> f32 {
    if !x.is_finite() || end <= start {
        return 0.0;
    }
    clamp_slider_value((x - start) / (end - start))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SliderAction {
    DecreaseSmall,
    IncreaseSmall,
    DecreaseLarge,
    IncreaseLarge,
    Minimum,
    Maximum,
}

fn slider_action_for_key(key: &str, modifiers: &Modifiers) -> Option<SliderAction> {
    if modifiers.modified() {
        return None;
    }
    match key {
        "left" | "down" => Some(SliderAction::DecreaseSmall),
        "right" | "up" => Some(SliderAction::IncreaseSmall),
        "pageup" | "page_up" => Some(SliderAction::IncreaseLarge),
        "pagedown" | "page_down" => Some(SliderAction::DecreaseLarge),
        "home" => Some(SliderAction::Minimum),
        "end" => Some(SliderAction::Maximum),
        _ => None,
    }
}

fn slider_value_after_key(
    key: &str,
    modifiers: &Modifiers,
    current: f32,
    small_step: f32,
    large_step: f32,
) -> Option<f32> {
    let action = slider_action_for_key(key, modifiers)?;
    let current = clamp_slider_value(current);
    Some(match action {
        SliderAction::DecreaseSmall => clamp_slider_value(current - small_step),
        SliderAction::IncreaseSmall => clamp_slider_value(current + small_step),
        SliderAction::DecreaseLarge => clamp_slider_value(current - large_step),
        SliderAction::IncreaseLarge => clamp_slider_value(current + large_step),
        SliderAction::Minimum => 0.0,
        SliderAction::Maximum => 1.0,
    })
}

fn seek_fraction_from_window_x(app: &XMusicApp, x: f32) -> f32 {
    let geometry = DockGeometry::new(app.is_compact());
    let (start, end) = geometry.seek_rail_bounds(app.width);
    slider_fraction_from_x(x, start, end)
}

fn volume_fraction_from_window_x(app: &XMusicApp, x: f32) -> f32 {
    let geometry = DockGeometry::new(app.is_compact());
    let (start, end) = geometry.volume_rail_bounds(app.width);
    slider_fraction_from_x(x, start, end)
}

fn volume_drag_active(dragging: bool, pressed_left: bool) -> bool {
    dragging && pressed_left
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
    let geometry = DockGeometry::new(compact);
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
    let progress_bar_height = match theme.id {
        x_music_core::ThemeId::VinylAtelier => 2.0,
        x_music_core::ThemeId::NeonPulse => 3.0,
        _ => 6.0,
    };
    let progress_knob_size = if theme.is_vinyl_atelier() {
        8.0
    } else if theme.is_neon_pulse() {
        9.0
    } else {
        10.0
    };
    let progress_knob_top = (progress_bar_height - progress_knob_size) / 2.0;
    let volume_bar_height = if theme.is_vinyl_atelier() {
        2.0
    } else if theme.is_neon_pulse() {
        3.0
    } else {
        4.0
    };
    let volume_knob_size = if theme.is_neon_pulse() { 9.0 } else { 8.0 };
    let volume_knob_top = (volume_bar_height - volume_knob_size) / 2.0;
    let audio_error = app.audio_error.clone();
    let current_is_local = track
        .as_ref()
        .is_some_and(|track| app.state.library.source_path(track.id).is_some());
    let play_tooltip_label = if audio_error.is_some() && current_is_local {
        tr(locale, MessageKey::AudioUnavailableTooltip).to_owned()
    } else {
        tr(
            locale,
            if is_playing {
                MessageKey::PlayerPause
            } else {
                MessageKey::PlayerPlay
            },
        )
        .to_owned()
    };
    let slider_focus_bg = theme.accent_soft;
    let slider_focus_border = theme.accent;
    let slider_hover_bg = theme.panel_hover;
    let slider_active_bg = theme.panel_active;
    let slider_base_border = theme.dock_bg;
    let seek_increment_entity = cx.entity().downgrade();
    let seek_decrement_entity = cx.entity().downgrade();
    let volume_increment_entity = cx.entity().downgrade();
    let volume_decrement_entity = cx.entity().downgrade();

    let elapsed = track
        .as_ref()
        .map(|track| app.format_time(position_ms.min(track.duration_ms)))
        .unwrap_or_else(|| app.format_time(0));
    let total = track
        .as_ref()
        .map(|track| app.format_time(track.duration_ms))
        .unwrap_or_else(|| app.format_time(0));
    let seek_description = track.as_ref().map(|track| {
        let elapsed = app.format_time(position_ms.min(track.duration_ms));
        let duration = app.format_time(track.duration_ms);
        trf(
            locale,
            MessageKey::A11ySeekPosition,
            &[("elapsed", elapsed.as_str()), ("duration", duration.as_str())],
        )
    });

    let control_button = |id: &'static str,
                          data: &'static [u8],
                          active: bool,
                          box_size: f32,
                          enabled: bool|
     -> Stateful<Div> {
        let hover_bg = theme.panel_hover;
        let active_bg = theme.panel_active;
        let color = if !enabled {
            theme.text_faint
        } else if active {
            theme.accent
        } else {
            theme.text_muted
        };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(box_size))
            .rounded(px(theme.radius_sm))
            .when(active && enabled, |el| el.bg(theme.accent_soft))
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_bg))
            })
            .when(!enabled, |el| el.opacity(0.42))
            .child(icons::icon(data, 16.0, color))
    };

    let track_info = if let Some(track) = track.as_ref() {
        let track_id = track.id;
        let track_title = track.title.clone();
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
        let liked = track.liked;
        let title_color = if is_playing { theme.text } else { theme.text_muted };
        let title_font = if theme.is_vinyl_atelier() {
            theme.display_font(650.0)
        } else {
            theme.ui_font(600.0)
        };
        let title_size = if theme.is_vinyl_atelier() { 13.5 } else { 12.5 };
        let artist_font = if theme.is_vinyl_atelier() {
            theme.accent_serif_font(550.0)
        } else {
            theme.ui_font(450.0)
        };
        let artist_color = if theme.is_vinyl_atelier() {
            theme.accent
        } else {
            theme.text_muted
        };
        let like_color = if liked { theme.accent } else { theme.text_tertiary };
        let like_aria = if liked {
            trf(
                locale,
                MessageKey::A11yUnlikeTrack,
                &[("title", track_title.as_str())],
            )
        } else {
            trf(
                locale,
                MessageKey::A11yLikeTrack,
                &[("title", track_title.as_str())],
            )
        };
        let open_view_label = tr(locale, MessageKey::NowPlayingEyebrow).to_owned();
        let now_playing_button = div()
            .id("dock-open-now-playing")
            .flex()
            .items_center()
            .gap(px(11.0))
            .min_w(px(0.0))
            .flex_1()
            .rounded(px(theme.radius_md))
            .cursor_pointer()
            .hover(move |style| style.bg(theme.panel_hover))
            .a11y(
                app,
                cx,
                FocusKey::named("player.open_now_playing"),
                Role::Button,
                open_view_label.clone(),
                A11yState::Toggled(app.lyrics_open),
            )
            .tooltip(text_tooltip(open_view_label, &theme))
            .a11y_activate(cx, |app, _, cx| {
                let open = !app.lyrics_open;
                app.set_lyrics_open(open, cx);
            })
            .child(covers::track_cover(
                track.cover,
                cover_path.as_deref(),
                46.0,
                theme.radius_md,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id("dock-track-title")
                            .truncate()
                            .text_size(px(title_size))
                            .font(title_font)
                            .text_color(title_color)
                            .child(track.title.clone())
                            .tooltip(text_tooltip(track.title.clone(), &theme)),
                    )
                    .child(
                        div()
                            .id("dock-track-artist")
                            .truncate()
                            .text_size(px(11.5))
                            .font(artist_font)
                            .text_color(artist_color)
                            .child(track.artist.clone())
                            .tooltip(text_tooltip(track.artist.clone(), &theme)),
                    ),
            );
        div()
            .flex()
            .items_center()
            .gap(px(11.0))
            .min_w(px(0.0))
            .flex_1()
            .child(now_playing_button)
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
                        .a11y(
                            app,
                            cx,
                            FocusKey::named("player.like"),
                            Role::Button,
                            like_aria.clone(),
                            A11yState::Toggled(liked),
                        )
                        .tooltip(text_tooltip(like_aria.clone(), &theme))
                        .a11y_activate(cx, move |app, _, cx| app.toggle_like(track_id, cx))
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
        .w(px(geometry.left_width))
        .min_w(px(0.0))
        .child(track_info);

    let previous_button = control_button("dock-previous", icons::PREV, false, 32.0, has_track)
        .tooltip(text_tooltip(tr(locale, MessageKey::PlayerPrevious), &theme));
    let previous_button = if has_track {
        previous_button
            .a11y(
            app,
            cx,
            FocusKey::named("player.previous"),
            Role::Button,
            tr(locale, MessageKey::PlayerPrevious),
            A11yState::None,
            )
            .a11y_activate(cx, |app, _, cx| app.previous_track(cx))
    } else {
        previous_button
    };
    let play_radius = if theme.is_neon_pulse() {
        theme.radius_md
    } else {
        19.0
    };
    let play_base = div()
        .id("dock-play")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(38.0))
        .rounded(px(play_radius))
        .bg(theme.accent_gradient())
        .when(theme.is_neon_pulse() || theme.is_vinyl_atelier(), |el| {
            el.shadow(theme.accent_shadow())
        })
        .opacity(if has_track { 1.0 } else { 0.45 })
        .when(has_track, |el| {
            el.cursor_pointer()
                .hover(move |style| style.opacity(0.9))
                .active(move |style| style.opacity(0.8))
        })
        .tooltip(text_tooltip(play_tooltip_label, &theme))
        .child(icons::icon(
            if is_playing {
                icons::PAUSE
            } else {
                icons::PLAY
            },
            16.0,
            theme.accent_ink,
        ));
    let play_button = if has_track {
        play_base
            .a11y(
            app,
            cx,
            FocusKey::named("player.play"),
            Role::Button,
            tr(
                locale,
                if is_playing {
                    MessageKey::PlayerPause
                } else {
                    MessageKey::PlayerPlay
                },
            ),
            A11yState::Toggled(is_playing),
            )
            .a11y_activate(cx, |app, _, cx| app.toggle_playback(cx))
    } else {
        play_base
    };
    let next_button = control_button("dock-next", icons::NEXT, false, 32.0, has_track)
        .tooltip(text_tooltip(tr(locale, MessageKey::PlayerNext), &theme));
    let next_button = if has_track {
        next_button
            .a11y(
            app,
            cx,
            FocusKey::named("player.next"),
            Role::Button,
            tr(locale, MessageKey::PlayerNext),
            A11yState::None,
            )
            .a11y_activate(cx, |app, _, cx| app.next_track(cx))
    } else {
        next_button
    };
    let repeat_enabled =
        app.state.playback.repeat != x_music_core::RepeatMode::Off || shuffle;
    let repeat_aria = tr(locale, app.repeat_label_key());
    let mut repeat_button = control_button(
        "dock-repeat",
        if shuffle { icons::SHUFFLE } else { icons::REPEAT },
        repeat_enabled,
        32.0,
        true,
    )
    .tooltip(text_tooltip(repeat_aria, &theme))
    .a11y(
        app,
        cx,
        FocusKey::named("player.repeat"),
        Role::Button,
        repeat_aria,
        A11yState::Toggled(repeat_enabled),
    )
    .a11y_activate(cx, |app, _, cx| app.cycle_repeat(cx));
    if !compact {
        repeat_button = repeat_button
            .w(px(84.0))
            .px(px(8.0))
            .gap(px(6.0))
            .child(
                div()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_tertiary)
                    .child(repeat_label),
            );
    }

    let playback_controls = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(previous_button)
        .child(play_button)
        .child(next_button)
        .child(repeat_button);

    let seek_slider = div()
        .id("dock-seek-slider")
        .relative()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .h(px(SLIDER_HIT_HEIGHT))
        .items_center()
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(slider_base_border)
        .cursor_pointer()
        .track_focus(&app.dock_seek_focus)
        .tab_stop(true)
        .role(Role::Slider)
        .accessibility_id("dock-seek-slider")
        .aria_label(tr(locale, MessageKey::PlayerSeek))
        .aria_orientation(Orientation::Horizontal)
        .when(has_track, move |el| {
            el.aria_numeric_value(progress as f64)
                .aria_numeric_value_step(SEEK_SMALL_STEP as f64)
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(1.0)
                .aria_description(seek_description.unwrap_or_default())
        })
        .hover(move |style| style.bg(slider_hover_bg))
        .active(move |style| style.bg(slider_active_bg))
        .focus_visible(move |style| style.bg(slider_focus_bg).border_color(slider_focus_border))
        .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) {
                return;
            }
            if app.current_track().is_none() {
                return;
            }
            let Some(next) = slider_value_after_key(
                &event.keystroke.key,
                &event.keystroke.modifiers,
                app.progress_fraction(),
                SEEK_SMALL_STEP,
                SEEK_LARGE_STEP,
            ) else {
                return;
            };
            app.seek_fraction(next, cx);
            window.prevent_default();
            cx.stop_propagation();
        }))
        .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| {
            seek_increment_entity
                .update(cx, |app, cx| {
                    if app.current_track().is_some() {
                        let next =
                            slider_value_with_delta(app.progress_fraction(), SEEK_SMALL_STEP);
                        app.seek_fraction(next, cx);
                    }
                })
                .ok();
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| {
            seek_decrement_entity
                .update(cx, |app, cx| {
                    if app.current_track().is_some() {
                        let next =
                            slider_value_with_delta(app.progress_fraction(), -SEEK_SMALL_STEP);
                        app.seek_fraction(next, cx);
                    }
                })
                .ok();
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|app, event: &MouseDownEvent, window, cx| {
                window.focus(&app.dock_seek_focus, cx);
                window.prevent_default();
                if app.current_track().is_some() {
                    app.seek_dragging = true;
                    let fraction = seek_fraction_from_window_x(app, f32::from(event.position.x));
                    app.seek_fraction(fraction, cx);
                }
            }),
        )
        .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
            if app.seek_dragging
                && app.current_track().is_some()
                && event.pressed_button == Some(MouseButton::Left)
            {
                let fraction = seek_fraction_from_window_x(app, f32::from(event.position.x));
                app.seek_fraction(fraction, cx);
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|app, _, _, cx| {
                if app.seek_dragging {
                    app.seek_dragging = false;
                    cx.notify();
                }
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|app, _, _, cx| {
                if app.seek_dragging {
                    app.seek_dragging = false;
                    cx.notify();
                }
            }),
        )
        .child(
            div()
                .relative()
                .w_full()
                .h(px(progress_bar_height))
                .rounded_full()
                .bg(theme.slider_track_color())
                .child(
                    div()
                        .h_full()
                        .w(relative(progress))
                        .rounded_full()
                        .bg(theme.progress_fill()),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(progress))
                        .ml(px(-progress_knob_size / 2.0))
                        .top(px(progress_knob_top))
                        .size(px(progress_knob_size))
                        .rounded_full()
                        .bg(theme.progress_knob_color())
                        .border_1()
                        .border_color(theme.panel_solid),
                ),
        );

    let progress_row = div()
        .flex()
        .items_center()
        .gap(px(geometry.progress_gap))
        .w_full()
        .pt(px(if theme.is_neon_pulse() || theme.is_vinyl_atelier() {
            2.0
        } else {
            4.0
        }))
        .child(
            div()
                .flex_none()
                .w(px(geometry.time_width))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .font_features(crate::theme::tabular_features())
                .text_color(theme.text_tertiary)
                .child(elapsed),
        )
        .child(seek_slider)
        .child(
            div()
                .flex_none()
                .w(px(geometry.time_width))
                .flex()
                .justify_end()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .font_features(crate::theme::tabular_features())
                .text_color(theme.text_tertiary)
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
        .px(px(geometry.center_pad))
        .child(playback_controls)
        .child(progress_row);

    let volume_text = format!(
        "{}%",
        format_number(region, (volume * 100.0).round() as u64)
    );
    let mute_button = icon_button(
        "dock-volume-mute",
        icons::VOLUME,
        14.0,
        geometry.mute_size,
        &theme,
    )
    .tooltip(text_tooltip(tr(locale, MessageKey::PlayerMute), &theme))
    .a11y(
        app,
        cx,
        FocusKey::named("player.mute"),
        Role::Button,
        tr(locale, MessageKey::PlayerMute),
        A11yState::Toggled(volume <= 0.0),
    )
    .a11y_activate(cx, |app, _, cx| app.toggle_mute(cx));
    let volume_slider = div()
        .id("dock-volume-slider")
        .relative()
        .flex()
        .flex_none()
        .w(px(geometry.volume_slider_width))
        .h(px(SLIDER_HIT_HEIGHT))
        .items_center()
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(slider_base_border)
        .cursor_pointer()
        .track_focus(&app.dock_volume_focus)
        .tab_stop(true)
        .role(Role::Slider)
        .accessibility_id("dock-volume-slider")
        .aria_label(tr(locale, MessageKey::PlayerVolume))
        .aria_numeric_value(volume as f64)
        .aria_numeric_value_step(VOLUME_SMALL_STEP as f64)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(1.0)
        .aria_orientation(Orientation::Horizontal)
        .aria_description(volume_text.clone())
        .hover(move |style| style.bg(slider_hover_bg))
        .active(move |style| style.bg(slider_active_bg))
        .focus_visible(move |style| style.bg(slider_focus_bg).border_color(slider_focus_border))
        .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) {
                return;
            }
            let Some(next) = slider_value_after_key(
                &event.keystroke.key,
                &event.keystroke.modifiers,
                app.state.playback.volume,
                VOLUME_SMALL_STEP,
                VOLUME_LARGE_STEP,
            ) else {
                return;
            };
            app.set_volume(next, cx);
            window.prevent_default();
            cx.stop_propagation();
        }))
        .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| {
            volume_increment_entity
                .update(cx, |app, cx| {
                    let next = slider_value_with_delta(
                        app.state.playback.volume,
                        VOLUME_SMALL_STEP,
                    );
                    app.set_volume(next, cx);
                })
                .ok();
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| {
            volume_decrement_entity
                .update(cx, |app, cx| {
                    let next = slider_value_with_delta(
                        app.state.playback.volume,
                        -VOLUME_SMALL_STEP,
                    );
                    app.set_volume(next, cx);
                })
                .ok();
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|app, event: &MouseDownEvent, window, cx| {
                window.focus(&app.dock_volume_focus, cx);
                window.prevent_default();
                let fraction = volume_fraction_from_window_x(app, f32::from(event.position.x));
                app.set_volume(fraction, cx);
                app.volume_dragging = true;
            }),
        )
        .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
            if volume_drag_active(
                app.volume_dragging,
                event.pressed_button == Some(MouseButton::Left),
            ) {
                let fraction = volume_fraction_from_window_x(app, f32::from(event.position.x));
                app.set_volume(fraction, cx);
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|app, _, _, cx| {
                if app.volume_dragging {
                    app.volume_dragging = false;
                    cx.notify();
                }
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|app, _, _, cx| {
                if app.volume_dragging {
                    app.volume_dragging = false;
                    cx.notify();
                }
            }),
        )
        .on_scroll(cx.listener(|app, event: &ScrollEvent, _window, cx| {
            let delta = volume_wheel_delta(event.delta);
            if delta.abs() <= f32::EPSILON {
                return;
            }
            let next = slider_value_with_delta(app.state.playback.volume, delta);
            if (next - app.state.playback.volume).abs() > f32::EPSILON {
                app.set_volume(next, cx);
            }
            cx.stop_propagation();
        }))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(volume_bar_height))
                .rounded_full()
                .bg(theme.slider_track_color())
                .child(
                    div()
                        .h_full()
                        .w(relative(volume))
                        .rounded_full()
                        .bg(theme.progress_fill()),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(volume))
                        .ml(px(-volume_knob_size / 2.0))
                        .top(px(volume_knob_top))
                        .size(px(volume_knob_size))
                        .rounded_full()
                        .bg(theme.progress_knob_color())
                        .border_1()
                        .border_color(theme.panel_solid),
                ),
        );
    let volume_group = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(geometry.volume_gap))
        .child(mute_button)
        .child(volume_slider)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .w(px(geometry.volume_percent_width))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .font_features(crate::theme::tabular_features())
                .text_color(theme.text_muted)
                .child(volume_text),
        );

    let lyrics_button = {
        let button = control_button(
            "dock-lyrics",
            icons::MIC,
            lyrics_open,
            geometry.dock_button_size,
            true,
        )
        .tooltip(text_tooltip(tr(locale, MessageKey::PlayerLyrics), &theme))
        .a11y(
            app,
            cx,
            FocusKey::named("player.lyrics"),
            Role::Button,
            tr(locale, MessageKey::PlayerLyrics),
            A11yState::Toggled(lyrics_open),
        )
        .a11y_activate(cx, |app, _, cx| {
            let next = !app.lyrics_open;
            app.set_lyrics_open(next, cx);
        });
        button
    };
    let queue_button = control_button(
        "dock-queue",
        icons::QUEUE,
        queue_open,
        geometry.dock_button_size,
        true,
    )
    .tooltip(text_tooltip(tr(locale, MessageKey::PlayerQueue), &theme))
    .a11y(
        app,
        cx,
        FocusKey::named("player.queue"),
        Role::Button,
        tr(locale, MessageKey::PlayerQueue),
        A11yState::Toggled(queue_open),
    )
    .a11y_activate(cx, |app, _, cx| app.toggle_queue(cx));

    let right = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(geometry.right_gap))
        .child(volume_group)
        .child(lyrics_button)
        .child(queue_button);

    div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(PLAYER_DOCK_HEIGHT))
        .px(px(geometry.outer_pad))
        .bg(theme.dock_bg)
        .border_t_1()
        .border_color(theme.dock_border_color())
        .child(left)
        .child(center)
        .child(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn volume_drag_only_follows_held_left_button() {
        assert!(!volume_drag_active(false, false));
        assert!(!volume_drag_active(false, true));
        assert!(volume_drag_active(true, true));
        assert!(!volume_drag_active(true, false));
    }

    #[test]
    fn slider_values_are_clamped_to_unit_range() {
        assert_eq!(clamp_slider_value(-0.25), 0.0);
        assert_eq!(clamp_slider_value(0.0), 0.0);
        assert_eq!(clamp_slider_value(0.45), 0.45);
        assert_eq!(clamp_slider_value(1.0), 1.0);
        assert_eq!(clamp_slider_value(1.75), 1.0);
        assert_eq!(clamp_slider_value(f32::NAN), 0.0);
        assert_eq!(slider_value_with_delta(0.98, 0.05), 1.0);
        assert_eq!(slider_value_with_delta(0.02, -0.05), 0.0);
    }

    #[test]
    fn slider_fraction_maps_geometry_boundaries() {
        assert_eq!(slider_fraction_from_x(99.0, 100.0, 200.0), 0.0);
        assert_eq!(slider_fraction_from_x(100.0, 100.0, 200.0), 0.0);
        assert_eq!(slider_fraction_from_x(150.0, 100.0, 200.0), 0.5);
        assert_eq!(slider_fraction_from_x(200.0, 100.0, 200.0), 1.0);
        assert_eq!(slider_fraction_from_x(240.0, 100.0, 200.0), 1.0);
        assert_eq!(slider_fraction_from_x(150.0, 200.0, 200.0), 0.0);
        assert_eq!(slider_fraction_from_x(f32::NAN, 100.0, 200.0), 0.0);
    }

    #[test]
    fn compact_dock_geometry_matches_rendered_bounds() {
        let geometry = DockGeometry::new(true);
        assert_eq!(geometry.volume_group_width(), 142.0);
        assert_eq!(geometry.right_width(), 218.0);

        let (seek_start, seek_end) = geometry.seek_rail_bounds(960.0);
        assert_eq!(seek_start, 282.0);
        assert_eq!(seek_end, 670.0);
        assert_close(seek_end - seek_start, 388.0);
        assert_eq!(slider_fraction_from_x(seek_start, seek_start, seek_end), 0.0);
        assert_eq!(slider_fraction_from_x(seek_end, seek_start, seek_end), 1.0);
        assert_close(
            slider_fraction_from_x((seek_start + seek_end) / 2.0, seek_start, seek_end),
            0.5,
        );

        let (volume_start, volume_end) = geometry.volume_rail_bounds(960.0);
        assert_eq!(volume_start, 763.0);
        assert_eq!(volume_end, 825.0);
        assert_close(volume_end - volume_start, 62.0);
        assert_eq!(slider_fraction_from_x(volume_start, volume_start, volume_end), 0.0);
        assert_eq!(slider_fraction_from_x(volume_end, volume_start, volume_end), 1.0);
    }

    #[test]
    fn regular_dock_geometry_matches_rendered_bounds() {
        let geometry = DockGeometry::new(false);
        assert_eq!(geometry.volume_group_width(), 180.0);
        assert_eq!(geometry.right_width(), 264.0);

        let (seek_start, seek_end) = geometry.seek_rail_bounds(1120.0);
        assert_eq!(seek_start, 362.0);
        assert_eq!(seek_end, 764.0);
        assert_close(seek_end - seek_start, 402.0);
        assert_eq!(slider_fraction_from_x(seek_start, seek_start, seek_end), 0.0);
        assert_eq!(slider_fraction_from_x(seek_end, seek_start, seek_end), 1.0);

        let (volume_start, volume_end) = geometry.volume_rail_bounds(1120.0);
        assert_eq!(volume_start, 873.0);
        assert_eq!(volume_end, 963.0);
        assert_close(volume_end - volume_start, 90.0);

        let (wide_seek_start, wide_seek_end) = geometry.seek_rail_bounds(1360.0);
        assert_close(wide_seek_start - seek_start, 0.0);
        assert_close(wide_seek_end - seek_end, 240.0);
        let (wide_volume_start, wide_volume_end) = geometry.volume_rail_bounds(1360.0);
        assert_close(wide_volume_start - volume_start, 240.0);
        assert_close(wide_volume_end - volume_end, 240.0);
    }

    #[test]
    fn seek_keyboard_steps_use_two_and_ten_percent() {
        let none = Modifiers::none();
        assert_close(
            slider_value_after_key("right", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP)
                .unwrap(),
            0.52,
        );
        assert_close(
            slider_value_after_key("up", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP).unwrap(),
            0.52,
        );
        assert_close(
            slider_value_after_key("left", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP)
                .unwrap(),
            0.48,
        );
        assert_close(
            slider_value_after_key("down", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP)
                .unwrap(),
            0.48,
        );
        assert_close(
            slider_value_after_key("pageup", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP)
                .unwrap(),
            0.60,
        );
        assert_close(
            slider_value_after_key("pagedown", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP)
                .unwrap(),
            0.40,
        );
        assert_eq!(
            slider_value_after_key("home", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP),
            Some(0.0)
        );
        assert_eq!(
            slider_value_after_key("end", &none, 0.50, SEEK_SMALL_STEP, SEEK_LARGE_STEP),
            Some(1.0)
        );
        assert_eq!(
            slider_value_after_key("right", &none, 0.99, SEEK_SMALL_STEP, SEEK_LARGE_STEP),
            Some(1.0)
        );
        assert_eq!(
            slider_value_after_key("left", &none, 0.01, SEEK_SMALL_STEP, SEEK_LARGE_STEP),
            Some(0.0)
        );
    }

    #[test]
    fn volume_keyboard_steps_use_five_and_ten_percent() {
        let none = Modifiers::none();
        assert_close(
            slider_value_after_key("right", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP)
                .unwrap(),
            0.55,
        );
        assert_close(
            slider_value_after_key("left", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP)
                .unwrap(),
            0.45,
        );
        assert_close(
            slider_value_after_key("pageup", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP)
                .unwrap(),
            0.60,
        );
        assert_close(
            slider_value_after_key("pagedown", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP)
                .unwrap(),
            0.40,
        );
        assert_eq!(
            slider_value_after_key("home", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP),
            Some(0.0)
        );
        assert_eq!(
            slider_value_after_key("end", &none, 0.50, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP),
            Some(1.0)
        );
        assert_eq!(
            slider_value_after_key("pageup", &none, 0.95, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP),
            Some(1.0)
        );
        assert_eq!(
            slider_value_after_key("pagedown", &none, 0.05, VOLUME_SMALL_STEP, VOLUME_LARGE_STEP),
            Some(0.0)
        );
    }

    #[test]
    fn volume_wheel_delta_steps_in_wheel_direction() {
        assert_eq!(volume_wheel_delta(ScrollDelta::Lines(gpui::point(0.0, 1.0))), VOLUME_SMALL_STEP);
        assert_eq!(volume_wheel_delta(ScrollDelta::Lines(gpui::point(0.0, -1.0))), -VOLUME_SMALL_STEP);
        assert_eq!(volume_wheel_delta(ScrollDelta::Lines(gpui::point(0.0, 0.0))), 0.0);
        let pixels_up = volume_wheel_delta(ScrollDelta::Pixels(gpui::point(px(0.0), px(40.0))));
        let pixels_down = volume_wheel_delta(ScrollDelta::Pixels(gpui::point(px(0.0), px(-40.0))));
        assert!(pixels_up > 0.0);
        assert!(pixels_down < 0.0);
        assert!(volume_wheel_delta(ScrollDelta::Pixels(gpui::point(px(0.0), px(1000.0)))) <= VOLUME_LARGE_STEP);
    }

    #[test]
    fn keyboard_ignores_modifiers_and_unknown_keys() {
        let control = Modifiers {
            control: true,
            ..Default::default()
        };
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        let meta = Modifiers {
            platform: true,
            ..Default::default()
        };
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        for modifiers in [control, alt, meta, shift] {
            assert_eq!(slider_action_for_key("right", &modifiers), None);
            assert_eq!(slider_action_for_key("left", &modifiers), None);
            assert_eq!(slider_action_for_key("home", &modifiers), None);
            assert_eq!(slider_action_for_key("end", &modifiers), None);
        }
        assert_eq!(slider_action_for_key("space", &Modifiers::none()), None);
        assert_eq!(slider_action_for_key("tab", &Modifiers::none()), None);
        assert_eq!(
            slider_action_for_key("page_up", &Modifiers::none()),
            Some(SliderAction::IncreaseLarge)
        );
        assert_eq!(
            slider_action_for_key("page_down", &Modifiers::none()),
            Some(SliderAction::DecreaseLarge)
        );
    }
}
