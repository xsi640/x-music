use gpui::{Context, Window, div, prelude::*, px};
use x_music_i18n::{MessageKey, tr};

use crate::{
    app::XMusicApp,
    components::{empty_state, icon_button, pill_button},
    covers, icons,
};

/// Synchronized lyrics panel. Renders as a docked column on medium/wide
/// layouts and as an overlay drawer on compact layouts.
pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let metrics = app.metrics();
    let track = app.current_track().cloned();
    let position_ms = app.state.playback.position_ms;
    let show_translation = app.lyrics_translation;
    let lyrics_scroll = app.lyrics_scroll.clone();
    let has_track = track.is_some();

    // Keep the active line in view while the user has not scrolled manually.
    if let Some(track) = track.as_ref() {
        let active = track.active_lyric_index(position_ms);
        if app.lyrics_follow && active != app.lyrics_last_active {
            app.lyrics_last_active = active;
            app.lyrics_scroll.scroll_to_item(active);
        }
    }

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(56.0))
        .px(px(16.0))
        .border_b_1()
        .border_color(theme.divider)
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
                        .text_color(theme.text_faint)
                        .child(tr(locale, MessageKey::DiscoverLyricsSource)),
                ),
        )
        .child(
            icon_button("lyrics-close", icons::CLOSE, 15.0, 30.0, &theme).on_click(
                cx.listener(|app, _, _, cx| app.set_lyrics_open(false, cx)),
            ),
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
            .child(covers::cover(track.cover, 42.0, theme.radius_md))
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
    .on_click(cx.listener(|app, _, _, cx| app.toggle_lyrics_translation(cx)));

    let follow_toggle = pill_button(
        "lyrics-follow-toggle",
        tr(locale, MessageKey::PlayerFollowLyrics),
        app.lyrics_follow,
        &theme,
    )
    .on_click(cx.listener(|app, _, _, cx| {
        let follow = !app.lyrics_follow;
        app.set_lyrics_follow(follow, cx);
    }));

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
                .text_color(theme.text_faint)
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
            .child(empty_state(&theme, tr(locale, MessageKey::CommonDemoMode)))
            .into_any_element()],
        Some(track) if track.lyrics.is_empty() => vec![div()
            .px(px(12.0))
            .py(px(16.0))
            .child(empty_state(
                &theme,
                tr(locale, MessageKey::DiscoverLyricsSource),
            ))
            .into_any_element()],
        Some(track) => {
            let active = track.active_lyric_index(position_ms);
            track
                .lyrics
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let is_active = index == active;
                    let at_ms = line.at_ms;
                    let mut row = div()
                        .id(format!("lyrics-line-{index}"))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(theme.radius_md))
                        .cursor_pointer()
                        .when(is_active, |el| el.bg(theme.accent_soft))
                        .hover(move |style| style.bg(theme.panel_hover))
                        .on_click(cx.listener(move |app, _, _, cx| app.seek_to_ms(at_ms, cx)))
                        .child(
                            div()
                                .text_size(px(if is_active { 14.5 } else { 13.0 }))
                                .line_height(px(22.0))
                                .font(theme.ui_font(if is_active { 600.0 } else { 450.0 }))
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
                                    .text_color(if is_active {
                                        theme.accent
                                    } else {
                                        theme.text_faint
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
    let body = body.child(
        div()
            .id("lyrics-panel-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&lyrics_scroll)
            .on_scroll(cx.listener(|app, _, _, cx| {
                if app.lyrics_follow {
                    app.lyrics_follow = false;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .px(px(8.0))
                    .pt(px(4.0))
                    .pb(px(24.0))
                    .children(lyrics_lines),
            ),
    );

    let quality_label = track
        .as_ref()
        .map(|track| {
            let bits = track
                .bit_depth
                .map(|depth| format!(" · {depth}-bit"))
                .unwrap_or_default();
            let rate = track
                .sample_rate_khz
                .map(|rate| format!("{rate} kHz"))
                .unwrap_or_else(|| tr(locale, MessageKey::CommonDemoMode).to_owned());
            format!("{}{} · {rate}", track.format.label(), bits)
        })
        .unwrap_or_default();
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
                    .text_color(theme.text_faint)
                    .child(tr(locale, MessageKey::DiscoverLyricsSource)),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.0))
                    .font(theme.mono_font(500.0))
                    .text_color(theme.text_faint)
                    .child(quality_label),
            ),
    );

    if metrics.lyrics_as_drawer {
        div()
            .id("lyrics-drawer-layer")
            .absolute()
            .inset_0()
            .flex()
            .justify_end()
            .child(
                div()
                    .id("lyrics-drawer-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(theme.overlay)
                    .on_click(cx.listener(|app, _, _, cx| app.set_lyrics_open(false, cx))),
            )
            .child(
                div()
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
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(body),
            )
            .into_any_element()
    } else {
        div()
            .id("lyrics-panel")
            .flex()
            .flex_none()
            .w(px(metrics.lyrics_width))
            .h_full()
            .bg(theme.bg_alt)
            .border_l_1()
            .border_color(theme.border)
            .overflow_hidden()
            .child(body)
            .into_any_element()
    }
}
