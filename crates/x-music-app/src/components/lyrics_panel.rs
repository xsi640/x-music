use gpui::{
    AnyElement, BoxShadow, Context, KeyDownEvent, Modifiers, Role, ScrollHandle, Window, div, point,
    prelude::*, px,
};
use x_music_core::Track;
use x_music_i18n::{Locale, MessageKey, Region, format_number, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{
        A11yState, AccessibleControl, PLAYER_DOCK_HEIGHT, TITLEBAR_HEIGHT, empty_state, enter_fade,
        pill_button, scrollbar,
    },
    covers, icons,
    responsive::Breakpoint,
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
fn now_playing_cover_size(inner_h: f32, dense: bool, left_width: f32) -> f32 {
    (inner_h - if dense { 205.0 } else { 230.0 })
        .clamp(160.0, 336.0)
        .min(left_width)
}

fn center_lyrics_line(scroll: &ScrollHandle, index: usize) -> bool {
    let Some(item) = scroll.bounds_for_item(index) else {
        return false;
    };
    let viewport = scroll.bounds();
    if viewport.size.height <= px(0.0) || item.size.height <= px(0.0) {
        return false;
    }
    let target_y = viewport.center().y - item.center().y;
    let current_y = scroll.offset().y;
    if (current_y - target_y).abs() <= px(0.5) {
        return false;
    }
    scroll.set_offset(point(px(0.0), target_y));
    true
}

pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let dense = metrics.dense_height;
    let compact = metrics.breakpoint == Breakpoint::Compact;
    let track = app.current_track().cloned();
    let track_cover_path = track
        .as_ref()
        .and_then(|track| app.track_cover_path(track.id))
        .map(|path| path.to_path_buf());
    let position_ms = app.state.playback.position_ms;
    let show_translation = app.lyrics_translation;
    let lyrics_follow = app.lyrics_follow;
    let lyrics_scroll = app.lyrics_scroll.clone();
    let context_playlist_name = app
        .state
        .playback
        .context_playlist
        .as_ref()
        .and_then(|id| app.state.playlist(id))
        .map(|playlist| playlist.name.clone());

    // Keep the active line vertically centered while the user has not
    // scrolled manually. The visible item bounds are refreshed after the
    // frame's layout pass, so centering is finalized on the next frame.
    let current_track_id = track.as_ref().map(|track| track.id);
    let track_changed = app.lyrics_last_track != current_track_id;
    let mut center_line: Option<usize> = None;
    if let Some(track) = track.as_ref() {
        let active = track.active_lyric_index(position_ms);
        let has_lyrics = !track.lyrics.is_empty();
        if app.lyrics_follow && has_lyrics && (track_changed || active != app.lyrics_last_active) {
            app.lyrics_last_track = current_track_id;
            app.lyrics_last_active = active;
            app.lyrics_scroll.scroll_to_item(active);
            center_line = Some(active);
        } else if track_changed {
            app.lyrics_last_track = current_track_id;
            app.lyrics_last_active = active;
        }
    } else if app.lyrics_last_track.is_some() {
        app.lyrics_last_track = None;
        app.lyrics_last_active = 0;
    }

    let pad_x = metrics.horizontal_padding;
    let pad_top = if dense { 14.0 } else { 24.0 };
    let pad_bottom = if dense { 12.0 } else { 20.0 };
    let header_gap = if dense { 12.0 } else { 16.0 };
    let main_width = (app.width - metrics.sidebar_width).max(320.0);
    let inner_w = (main_width - pad_x * 2.0).max(280.0);
    let inner_h = (app.height
        - TITLEBAR_HEIGHT
        - PLAYER_DOCK_HEIGHT
        - pad_top
        - pad_bottom
        - 18.0
        - header_gap)
        .max(220.0);
    let column_gap = if compact || inner_w < 780.0 {
        20.0
    } else {
        28.0
    };
    let viewport_changed = (app.lyrics_last_viewport_height - inner_h).abs() > 1.0;
    if viewport_changed {
        app.lyrics_last_viewport_height = inner_h;
        if app.lyrics_follow {
            if let Some(track) = track.as_ref().filter(|track| !track.lyrics.is_empty()) {
                center_line.get_or_insert_with(|| track.active_lyric_index(position_ms));
            }
        }
    }
    let left_width = if compact {
        250.0
    } else {
        (inner_w * 0.34).clamp(280.0, 338.0)
    };
    let cover_size = now_playing_cover_size(inner_h, dense, left_width);
    let title_size = if dense {
        30.0
    } else if compact {
        32.0
    } else {
        38.0
    };
    let active_line_size = if dense || compact { 22.0 } else { 25.0 };
    let normal_line_size = if dense || compact { 14.0 } else { 15.0 };
    let lyrics_header_height = if dense { 46.0 } else { 52.0 };
    let lyrics_footer_height = if dense { 30.0 } else { 34.0 };
    let lyrics_viewport_height =
        (inner_h - lyrics_header_height - lyrics_footer_height).max(120.0);
    let lyrics_scroll_padding = (lyrics_viewport_height * 0.5
        - if dense { 21.0 } else { 26.0 })
    .max(20.0);

    let mut header = div()
        .w_full()
        .min_w(px(0.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(20.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.accent)
                        .child(tr(locale, MessageKey::NowPlayingEyebrow)),
                ),
        );
    if let Some(name) = context_playlist_name {
        header = header.child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(10.5))
                .line_height(px(14.0))
                .text_color(theme.text_tertiary)
                .child(trf(
                    locale,
                    MessageKey::DiscoverFromPlaylist,
                    &[("name", name.as_str())],
                )),
        );
    }

    let Some(track) = track else {
        let empty = div()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(24.0))
            .child(empty_state(
                &theme,
                tr(locale, MessageKey::LyricsEmptyTitle),
            ));
        let page = div()
            .w_full()
            .h_full()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .px(px(pad_x))
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .gap(px(header_gap))
            .child(header)
            .child(empty);
        return enter_fade("lyrics-page-enter", page, 150);
    };

    let quality = {
        let spans = lyric_quality_spans(&track, locale, region);
        if spans.is_empty() {
            "—".to_owned()
        } else {
            spans.join(" · ")
        }
    };
    let artist = if track.artist.trim().is_empty() {
        "—".to_owned()
    } else {
        track.artist.trim().to_owned()
    };
    let album = if track.album.trim().is_empty() {
        "—".to_owned()
    } else {
        track.album.trim().to_owned()
    };
    let release = if track.year > 0 {
        track.year.to_string()
    } else {
        "—".to_owned()
    };
    let duration = app.format_time(track.duration_ms);
    let info_rows = [
        (MessageKey::TrackInfoArtist, artist, false),
        (MessageKey::TrackInfoAlbum, album, false),
        (MessageKey::TrackInfoRelease, release, false),
        (MessageKey::PlayerQuality, quality, true),
        (MessageKey::TrackInfoDuration, duration, false),
    ];
    let mut info_card = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(if dense { 6.0 } else { 8.0 }))
        .mt(px(if dense { 10.0 } else { 16.0 }))
        .p(px(if dense { 10.0 } else { 12.0 }))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .mb(px(1.0))
                .child(icons::icon(icons::INFO, 12.0, theme.text_tertiary))
                .child(
                    div()
                        .text_size(px(10.0))
                        .line_height(px(13.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text_tertiary)
                        .child(tr(locale, MessageKey::DiscoverTrackInfo)),
                ),
        );
    for (label_key, value, emphasized) in info_rows {
        info_card = info_card.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_baseline()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(38.0))
                        .flex_none()
                        .text_size(px(10.0))
                        .line_height(px(14.0))
                        .font(theme.ui_font(500.0))
                        .text_color(theme.text_tertiary)
                        .child(tr(locale, label_key)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .font(theme.ui_font(if emphasized { 550.0 } else { 500.0 }))
                        .text_color(if emphasized {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .child(value),
                ),
        );
    }

    let mut cover_shadow = theme.soft_shadow();
    cover_shadow.push(
        BoxShadow::new(px(0.0), px(16.0), theme.accent_2.opacity(0.16))
            .blur_radius(px(42.0)),
    );
    let left_column = div()
        .w(px(left_width))
        .flex_none()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .mb(px(if dense { 14.0 } else { 20.0 }))
                .rounded(px(theme.radius_xl))
                .border_1()
                .border_color(theme.border_strong)
                .shadow(cover_shadow)
                .child(covers::track_cover(
                    track.cover,
                    track_cover_path.as_deref(),
                    cover_size,
                    theme.radius_xl,
                )),
        )
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .line_clamp(2)
                .text_size(px(title_size))
                .line_height(px(title_size * 1.1))
                .font(theme.display_font(740.0))
                .text_color(theme.text)
                .child(track.title.clone()),
        )
        .child(info_card);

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

    let lyrics_header = div()
        .w_full()
        .min_w(px(0.0))
        .flex_none()
        .h(px(lyrics_header_height))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .px(px(if compact { 14.0 } else { 18.0 }))
        .border_b_1()
        .border_color(theme.divider)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .text_size(px(11.5))
                .font(theme.ui_font(600.0))
                .text_color(theme.accent)
                .child(tr(locale, MessageKey::LyricsTitle)),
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

    let lyrics_lines: Vec<AnyElement> = if track.lyrics.is_empty() {
        vec![div()
            .w_full()
            .min_w(px(0.0))
            .py(px(24.0))
            .child(empty_state(
                &theme,
                tr(locale, MessageKey::LyricsEmptyBody),
            ))
            .into_any_element()]
    } else {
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
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(if is_active { 5.0 } else { 3.0 }))
                    .px(px(if is_active { 14.0 } else { 12.0 }))
                    .py(px(if is_active { 10.0 } else { 7.0 }))
                    .rounded(px(theme.radius_md))
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.panel_hover))
                    .when(is_active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(0.0))
                                .top(px(8.0))
                                .bottom(px(8.0))
                                .w(px(3.0))
                                .rounded_full()
                                .bg(theme.accent_gradient()),
                        )
                    })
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
                            .text_size(px(if is_active {
                                active_line_size
                            } else {
                                normal_line_size
                            }))
                            .line_height(px(if is_active {
                                active_line_size * 1.3
                            } else {
                                normal_line_size * 1.55
                            }))
                            .font(if is_active {
                                theme.ui_font(680.0)
                            } else {
                                theme.ui_font(450.0)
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
                                .text_size(px(if is_active { 12.5 } else { 11.0 }))
                                .line_height(px(if is_active { 18.0 } else { 16.0 }))
                                .when(theme.is_vinyl_atelier(), |el| {
                                    el.text_size(px(if is_active { 13.5 } else { 12.0 }))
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
    };

    let lyrics_scroll_area = div()
        .id("lyrics-panel-scroll")
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .flex_col()
        .gap(px(if dense { 12.0 } else { 16.0 }))
        .px(px(if compact { 14.0 } else { 24.0 }))
        .pt(px(lyrics_scroll_padding))
        .pb(px(lyrics_scroll_padding))
        .overflow_y_scroll()
        .track_scroll(&lyrics_scroll)
        .on_scroll(cx.listener(|app, _, _, cx| {
            if app.lyrics_follow {
                app.lyrics_follow = false;
                cx.notify();
            }
        }))
        .children(lyrics_lines);
    let lyrics_body = div()
        .relative()
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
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
        ));
    let lyrics_footer = div()
        .w_full()
        .min_w(px(0.0))
        .flex_none()
        .h(px(lyrics_footer_height))
        .flex()
        .items_center()
        .px(px(if compact { 14.0 } else { 18.0 }))
        .border_t_1()
        .border_color(theme.divider)
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(10.0))
                .line_height(px(13.0))
                .text_color(theme.text_tertiary)
                .child(tr(locale, MessageKey::LyricsFooterHint)),
        );
    let lyrics_panel = div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex_col()
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .child(lyrics_header)
        .child(lyrics_body)
        .child(lyrics_footer);

    let grid = div()
        .w_full()
        .min_w(px(0.0))
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .gap(px(column_gap))
        .child(left_column)
        .child(lyrics_panel);
    let page = div()
        .w_full()
        .h_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .px(px(pad_x))
        .pt(px(pad_top))
        .pb(px(pad_bottom))
        .gap(px(header_gap))
        .child(header)
        .child(grid);
    if let Some(active) = center_line {
        cx.on_next_frame(window, move |app, _window, cx| {
            if !app.lyrics_open || !app.lyrics_follow {
                return;
            }
            if center_lyrics_line(&app.lyrics_scroll, active) {
                cx.notify();
            }
        });
    }
    enter_fade("lyrics-page-enter", page, 150)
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
    fn now_playing_cover_size_scales_with_available_height() {
        let tall = now_playing_cover_size(512.0, false, 338.0);
        let short = now_playing_cover_size(300.0, false, 338.0);
        assert!(tall > short);
        assert!(tall <= 336.0);
        assert!(short >= 160.0);
        assert_eq!(now_playing_cover_size(512.0, false, 200.0), 200.0);
        assert!(now_playing_cover_size(300.0, true, 338.0) >= short);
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
