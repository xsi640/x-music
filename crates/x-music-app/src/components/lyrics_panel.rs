use gpui::{
    Animation, AnimationExt, AnyElement, Context, KeyDownEvent, Modifiers, Role, Window, div,
    ease_out_quint, prelude::*, px,
};
use std::time::Duration;
use x_music_core::Track;
use x_music_i18n::{Locale, MessageKey, Region, format_number, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{
        A11yState, AccessibleControl, empty_state, enter_fade, icon_button, pill_button, scrollbar,
    },
    covers, icons,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LyricFocusMove {
    Previous,
    Next,
    First,
    Last,
}

fn lyric_focus_move_for_key(key: &str, modifiers: &Modifiers) -> Option<LyricFocusMove> {
    if modifiers.modified() {
        return None;
    }
    match key {
        "up" => Some(LyricFocusMove::Previous),
        "down" => Some(LyricFocusMove::Next),
        "home" => Some(LyricFocusMove::First),
        "end" => Some(LyricFocusMove::Last),
        _ => None,
    }
}

fn lyric_focus_target(current: usize, len: usize, movement: LyricFocusMove) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match movement {
        LyricFocusMove::First => 0,
        LyricFocusMove::Last => len - 1,
        LyricFocusMove::Previous => {
            if current < len {
                (current + len - 1) % len
            } else {
                len - 1
            }
        }
        LyricFocusMove::Next => {
            if current < len {
                (current + 1) % len
            } else {
                0
            }
        }
    })
}

fn lyric_quality_spans(track: &Track, locale: Locale, region: Region) -> Vec<String> {
    let mut spans = vec![track.format.label().to_owned()];
    if let Some(depth) = track.bit_depth {
        let depth_label = format_number(region, depth as u64);
        spans.push(trf(
            locale,
            MessageKey::LyricsAudioDepth,
            &[("depth", depth_label.as_str())],
        ));
    }
    if let Some(rate) = track.sample_rate_khz {
        let rate_label = format_number(region, rate as u64);
        spans.push(trf(
            locale,
            MessageKey::UnitKilohertz,
            &[("value", rate_label.as_str())],
        ));
    }
    spans
}

/// Synchronized lyrics panel. Renders as a docked column on medium/wide
/// layouts and as an overlay drawer on compact layouts.
pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().lyrics_palette();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let track = app.current_track().cloned();
    let track_cover_path = track
        .as_ref()
        .and_then(|track| app.track_cover_path(track.id))
        .map(|path| path.to_path_buf());
    let position_ms = app.state.playback.position_ms;
    let show_translation = app.lyrics_translation;
    let lyrics_follow = app.lyrics_follow;
    let lyrics_scroll = app.lyrics_scroll.clone();
    let has_track = track.is_some();

    // Keep the active line in view while the user has not scrolled manually.
    let current_track_id = track.as_ref().map(|track| track.id);
    let track_changed = app.lyrics_last_track != current_track_id;
    if let Some(track) = track.as_ref() {
        let active = track.active_lyric_index(position_ms);
        if app.lyrics_follow && (track_changed || active != app.lyrics_last_active) {
            app.lyrics_last_track = current_track_id;
            app.lyrics_last_active = active;
            app.lyrics_scroll.scroll_to_item(active);
        } else if track_changed {
            app.lyrics_last_track = current_track_id;
            app.lyrics_last_active = active;
        }
    } else if app.lyrics_last_track.is_some() {
        app.lyrics_last_track = None;
        app.lyrics_last_active = 0;
    }

    let header = div()
        .id("lyrics-header")
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(56.0))
        .px(px(16.0))
        .border_b_1()
        .border_color(theme.divider)
        .role(Role::Header)
        .aria_label(tr(locale, MessageKey::PlayerLyrics))
        .accessibility_id("lyrics-header")
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font(theme.ui_font(650.0))
                        .text_color(theme.text)
                        .child(tr(locale, MessageKey::PlayerLyrics)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_tertiary)
                        .child(tr(locale, MessageKey::DiscoverLyricsSource)),
                ),
        )
        .child(
            icon_button("lyrics-close", icons::CLOSE, 15.0, 30.0, &theme)
                .a11y(
                    app,
                    cx,
                    FocusKey::named("lyrics.close"),
                    Role::Button,
                    tr(locale, MessageKey::A11yCloseLyrics),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, window, cx| app.close_lyrics(window, cx)),
        );

    let track_header = if let Some(track) = track.as_ref() {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .px(px(16.0))
            .pt(px(14.0))
            .pb(px(10.0))
            .child(covers::track_cover(
                track.cover,
                track_cover_path.as_deref(),
                42.0,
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
                            .truncate()
                            .text_size(px(12.5))
                            .font(theme.ui_font(600.0))
                            .text_color(theme.text)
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
    } else {
        div()
            .flex_none()
            .px(px(16.0))
            .pt(px(14.0))
            .pb(px(10.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(tr(locale, MessageKey::PlayerNowPlaying)),
            )
    };

    let translation_toggle = pill_button(
        "lyrics-translation-toggle",
        tr(locale, MessageKey::CommonTranslation),
        show_translation,
        &theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("lyrics.translation"),
        Role::Button,
        tr(locale, MessageKey::CommonTranslation),
        A11yState::Toggled(show_translation),
    )
    .a11y_activate(cx, |app, _, cx| app.toggle_lyrics_translation(cx));

    let follow_toggle = pill_button(
        "lyrics-follow-toggle",
        tr(locale, MessageKey::PlayerFollowLyrics),
        app.lyrics_follow,
        &theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("lyrics.follow"),
        Role::Button,
        tr(locale, MessageKey::PlayerFollowLyrics),
        A11yState::Toggled(lyrics_follow),
    )
    .a11y_activate(cx, |app, _, cx| {
        let follow = !app.lyrics_follow;
        app.set_lyrics_follow(follow, cx);
    });

    let toolbar = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .px(px(16.0))
        .pb(px(10.0))
        .child(
            div()
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_tertiary)
                .child(tr(locale, MessageKey::DiscoverLyricsSource)),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .child(follow_toggle)
                .child(translation_toggle),
        );

    let lyrics_lines = match track.as_ref() {
        None => vec![div()
            .px(px(12.0))
            .py(px(16.0))
            .child(empty_state(&theme, tr(locale, MessageKey::LyricsEmptyTitle)))
            .into_any_element()],
        Some(track) if track.lyrics.is_empty() => vec![div()
            .px(px(12.0))
            .py(px(16.0))
            .child(empty_state(&theme, tr(locale, MessageKey::LyricsEmptyBody)))
            .into_any_element()],
        Some(track) => {
            let active = track.active_lyric_index(position_ms);
            let track_id = track.id.0;
            let lyric_count = track.lyrics.len();
            track
                .lyrics
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let is_active = index == active;
                    let at_ms = line.at_ms;
                    let index_label = format_number(region, (index + 1) as u64);
                    let time_label = app.format_time(at_ms);
                    let line_aria = trf(
                        locale,
                        MessageKey::A11yLyricLine,
                        &[
                            ("index", index_label.as_str()),
                            ("text", line.original.as_str()),
                            ("time", time_label.as_str()),
                        ],
                    );
                    let mut row = div()
                        .id(format!("lyrics-line-{track_id}-{index}"))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(theme.radius_md))
                        .cursor_pointer()
                        .when(is_active, |el| el.bg(theme.accent_soft))
                        .hover(move |style| style.bg(theme.panel_hover))
                        .a11y(
                            app,
                            cx,
                            FocusKey::scoped("lyrics.line", format!("{track_id}-{index}")),
                            Role::Button,
                            line_aria,
                            A11yState::Selected(is_active),
                        )
                        .a11y_activate(cx, move |app, _, cx| app.seek_to_ms(at_ms, cx))
                        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                            if app.ime_is_composing(window, cx) {
                                return;
                            }
                            let Some(movement) = lyric_focus_move_for_key(
                                &event.keystroke.key,
                                &event.keystroke.modifiers,
                            ) else {
                                return;
                            };
                            let Some(target) = lyric_focus_target(index, lyric_count, movement)
                            else {
                                return;
                            };
                            window.prevent_default();
                            cx.stop_propagation();
                            app.lyrics_scroll.scroll_to_item(target);
                            let handle = app.focus_handle(
                                FocusKey::scoped("lyrics.line", format!("{track_id}-{target}")),
                                cx,
                            );
                            window.focus(&handle, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(if is_active { 14.5 } else { 13.0 }))
                                .line_height(px(22.0))
                                .font(if theme.is_vinyl_atelier() {
                                    theme.display_font(if is_active { 700.0 } else { 500.0 })
                                } else {
                                    theme.ui_font(if is_active { 600.0 } else { 450.0 })
                                })
                                .text_color(if is_active {
                                    theme.text
                                } else {
                                    theme.text_muted
                                })
                                .child(line.original.clone()),
                        );
                    if show_translation {
                        if let Some(translation) = line.translation.as_ref() {
                            row = row.child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(18.0))
                                    .when(theme.is_vinyl_atelier(), |el| {
                                        el.text_size(px(12.5))
                                            .font(theme.accent_serif_font(500.0))
                                    })
                                    .text_color(if is_active {
                                        theme.accent
                                    } else {
                                        theme.text_tertiary
                                    })
                                    .child(translation.clone()),
                            );
                        }
                    }
                    row.into_any_element()
                })
                .collect()
        }
    };

    let mut body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .overflow_hidden()
        .child(header)
        .child(track_header);
    if has_track {
        body = body.child(toolbar);
    }
    let lyrics_scroll_area = div()
        .id("lyrics-panel-scroll")
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .gap(px(4.0))
        .px(px(8.0))
        .pt(px(4.0))
        .pb(px(24.0))
        .overflow_y_scroll()
        .track_scroll(&lyrics_scroll)
        .on_scroll(cx.listener(|app, _, _, cx| {
            if app.lyrics_follow {
                app.lyrics_follow = false;
                cx.notify();
            }
        }))
        .children(lyrics_lines);
    let body = body.child(
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex_col()
            .child(lyrics_scroll_area)
            .children(scrollbar::vertical(
                app,
                cx,
                "xmusic-lyrics-scrollbar",
                &lyrics_scroll,
                &theme,
                4.0,
                2.0,
            )),
    );

    let quality_meta = if let Some(track) = track.as_ref() {
        let spans = lyric_quality_spans(track, locale, region);
        let mut children: Vec<AnyElement> = Vec::with_capacity(spans.len() * 2);
        for (index, span) in spans.into_iter().enumerate() {
            if index > 0 {
                children.push(
                    div()
                        .flex_none()
                        .size(px(3.0))
                        .rounded_full()
                        .bg(theme.text_faint.opacity(0.8))
                        .into_any_element(),
                );
            }
            children.push(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .child(span)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(5.0))
            .min_w(px(0.0))
            .overflow_hidden()
            .text_size(px(11.0))
            .font(theme.mono_font(500.0))
            .text_color(theme.text_tertiary)
            .children(children)
    } else {
        div()
            .flex()
            .items_center()
            .justify_end()
            .min_w(px(0.0))
            .text_size(px(11.0))
            .font(theme.mono_font(500.0))
            .text_color(theme.text_tertiary)
    };
    let body = body.child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(16.0))
            .py(px(10.0))
            .border_t_1()
            .border_color(theme.divider)
            .child(
                div()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_tertiary)
                    .child(tr(locale, MessageKey::DiscoverLyricsSource)),
            )
            .child(
                quality_meta,
            ),
    );

    if metrics.lyrics_as_drawer {
        let backdrop = div()
            .id("lyrics-drawer-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme.overlay)
            .on_click(cx.listener(|app, _, window, cx| app.close_lyrics(window, cx)));
        let drawer = div()
            .id("lyrics-drawer")
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(metrics.lyrics_width))
            .h_full()
            .bg(theme.panel_solid)
            .border_l_1()
            .border_color(theme.border_strong)
            .shadow(theme.soft_shadow())
            .overflow_hidden()
            .occlude()
            .role(Role::Dialog)
            .aria_label(tr(locale, MessageKey::PlayerLyrics))
            .accessibility_id("lyrics-drawer")
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(body);
        let drawer = drawer.with_animation(
            "lyrics-drawer-enter",
            Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
            move |el, delta| {
                let progress = delta.clamp(0.0, 1.0);
                el.opacity(progress)
                    .left(px(metrics.lyrics_width * (1.0 - progress)))
            },
        );
        div()
            .id("lyrics-drawer-layer")
            .absolute()
            .inset_0()
            .flex()
            .justify_end()
            .child(enter_fade("lyrics-drawer-backdrop-enter", backdrop, 150))
            .child(drawer)
            .into_any_element()
    } else {
        let panel = div()
            .id("lyrics-panel")
            .flex()
            .flex_none()
            .w(px(metrics.lyrics_width))
            .h_full()
            .bg(theme.bg_alt)
            .border_l_1()
            .border_color(theme.border)
            .overflow_hidden()
            .role(Role::Dialog)
            .aria_label(tr(locale, MessageKey::PlayerLyrics))
            .accessibility_id("lyrics-panel")
            .child(body);
        enter_fade("lyrics-panel-enter", panel, 160).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use x_music_core::AudioFormat;

    #[test]
    fn lyric_quality_spans_localize_depth_and_rate() {
        let mut track = Track::default();
        track.format = AudioFormat::Flac;
        track.bit_depth = Some(24);
        track.sample_rate_khz = Some(96);

        assert_eq!(
            lyric_quality_spans(&track, Locale::EnUs, Region::EnUs),
            vec!["FLAC", "24-bit", "96 kHz"]
        );
        assert_eq!(
            lyric_quality_spans(&track, Locale::ZhHansCn, Region::ZhCn),
            vec!["FLAC", "24 位", "96 千赫兹"]
        );
    }

    #[test]
    fn lyric_quality_spans_format_rate_by_region_and_omit_missing_rate() {
        let mut track = Track::default();
        track.format = AudioFormat::Alac;
        track.bit_depth = Some(16);
        track.sample_rate_khz = Some(1024);

        assert_eq!(
            lyric_quality_spans(&track, Locale::EnUs, Region::EnGb),
            vec!["ALAC", "16-bit", "1 024 kHz"]
        );
        assert_eq!(
            lyric_quality_spans(&track, Locale::EnUs, Region::EnUs),
            vec!["ALAC", "16-bit", "1,024 kHz"]
        );

        track.bit_depth = None;
        track.sample_rate_khz = None;
        assert_eq!(
            lyric_quality_spans(&track, Locale::EnUs, Region::EnUs),
            vec!["ALAC".to_owned()]
        );
    }

    #[test]
    fn lyric_focus_navigation_wraps_and_handles_empty_and_single_lines() {
        assert_eq!(lyric_focus_target(0, 0, LyricFocusMove::Next), None);
        assert_eq!(lyric_focus_target(0, 1, LyricFocusMove::Next), Some(0));
        assert_eq!(lyric_focus_target(0, 3, LyricFocusMove::Previous), Some(2));
        assert_eq!(lyric_focus_target(2, 3, LyricFocusMove::Next), Some(0));
        assert_eq!(lyric_focus_target(1, 3, LyricFocusMove::First), Some(0));
        assert_eq!(lyric_focus_target(1, 3, LyricFocusMove::Last), Some(2));
    }
}
