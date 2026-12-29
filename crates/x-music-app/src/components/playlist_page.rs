use gpui::{
    Context, Div, ElementId, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use x_music_core::{PlaylistKind, Route, Track};
use x_music_i18n::{MessageKey, format_track_count, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{AccessibleControl, A11yState, pages},
    icons,
    responsive::Breakpoint,
    theme::Theme,
};

fn state_chip(
    label: impl Into<SharedString>,
    icon_data: &'static [u8],
    dense: bool,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .h(px(if dense { 22.0 } else { 24.0 }))
        .px(px(if dense { 7.0 } else { 8.0 }))
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_size(px(11.0))
        .font(theme.ui_font(600.0))
        .text_color(theme.text_muted)
        .whitespace_nowrap()
        .child(icons::icon(icon_data, 11.0, theme.accent))
        .child(label.into())
}

fn toggle_action(
    id: impl Into<ElementId>,
    key: FocusKey,
    label: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    icon_data: &'static [u8],
    active: bool,
    dense: bool,
    theme: &Theme,
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let aria_label: SharedString = aria_label.into();
    let bg = if active {
        theme.accent_soft
    } else {
        theme.panel
    };
    let border = if active {
        theme.accent_border
    } else {
        theme.border
    };
    let hover_bg = if active {
        theme.accent_soft
    } else {
        theme.panel_hover
    };
    let hover_border = if active {
        theme.accent_border
    } else {
        theme.border_strong
    };
    let active_bg = theme.panel_active;
    let color = if active { theme.accent } else { theme.text };
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(if dense { 6.0 } else { 8.0 }))
        .h(px(if dense { 34.0 } else { 40.0 }))
        .px(px(if dense { 12.0 } else { 15.0 }))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(if dense { 12.0 } else { 12.5 }))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .child(icons::icon(icon_data, if dense { 14.0 } else { 15.0 }, color))
        .child(label.clone())
        .a11y(app, cx, key, Role::Button, aria_label, A11yState::Toggled(active))
}

fn cover_size_for(
    breakpoint: Breakpoint,
    inline_lyrics: bool,
    content_w: f32,
    dense: bool,
) -> f32 {
    let scale = if dense { 0.82 } else { 1.0 };
    let base: f32 = if content_w < 460.0 {
        156.0
    } else {
        match breakpoint {
            Breakpoint::Wide => {
                if inline_lyrics {
                    188.0
                } else {
                    216.0
                }
            }
            Breakpoint::Medium => {
                if inline_lyrics {
                    156.0
                } else {
                    184.0
                }
            }
            Breakpoint::Compact => 176.0,
        }
    };
    (base * scale).max(if dense { 128.0 } else { 156.0 })
}

/// Playlist detail page for the selected curated or user-created playlist.
pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let metrics = app.metrics();
    let dense = metrics.dense_height;
    let content_w = pages::content_width(app);
    let playlist = app
        .state
        .selected_playlist
        .as_ref()
        .and_then(|id| app.state.playlist(id))
        .cloned();

    let Some(playlist) = playlist else {
        let can_back = app.can_go_back();
        let discover_cta = pages::primary_button_with_height(
            "playlist-missing-discover",
            tr(locale, MessageKey::NavDiscover),
            Some(icons::COMPASS),
            &theme,
            if dense { 34.0 } else { 40.0 },
        )
        .a11y(
            app,
            cx,
            FocusKey::named("playlist.missing.discover"),
            Role::Button,
            tr(locale, MessageKey::NavDiscover),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Discover, cx));
        let mut actions = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(discover_cta);
        if can_back {
            actions = actions.child(
                pages::secondary_button(
                    "playlist-missing-back",
                    tr(locale, MessageKey::TitleBack),
                    Some(icons::CHEV_LEFT),
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::named("playlist.missing.back"),
                    Role::Button,
                    tr(locale, MessageKey::TitleBack),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| app.back(cx)),
            );
        }
        return div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(if dense { 14.0 } else { 18.0 }))
            .px(px(metrics.horizontal_padding))
            .pt(px(if dense { 18.0 } else { 24.0 }))
            .pb(px(if dense { 28.0 } else { 38.0 }))
            .child(
                pages::empty_panel(
                    &theme,
                    icons::DISC,
                    Some(tr(locale, MessageKey::PlaylistMissingTitle).to_owned()),
                    tr(locale, MessageKey::PlaylistMissingBody).to_owned(),
                )
                .child(actions),
            );
    };

    let playlist_id = playlist.id.clone();
    let tracks: Vec<Track> = app
        .playlist_tracks(&playlist_id)
        .into_iter()
        .cloned()
        .collect();
    let cover_ids = pages::playlist_cover_ids(app, &playlist);
    let cover_paths = pages::playlist_cover_paths(app, &playlist);
    let tags = playlist.tags.clone();
    let has_tracks = !tracks.is_empty();
    let is_user = matches!(playlist.kind, PlaylistKind::User);
    let liked = playlist.liked;
    let pinned = playlist.pinned;
    let can_back = app.can_go_back();
    let inline_lyrics = !metrics.lyrics_as_drawer && app.lyrics_open;
    let is_active_playlist = app.state.playback.context_playlist.as_ref() == Some(&playlist_id);
    let playing_this = is_active_playlist && app.is_playing();

    let count_text = format_track_count(locale, tracks.len());
    let duration_text = app.format_playlist_duration(&playlist);
    let updated_text = app.format_updated(playlist.updated_days_ago);
    let description = if playlist.description.trim().is_empty() {
        tr(locale, MessageKey::PlaylistDescriptionFallback).to_owned()
    } else {
        playlist.description.clone()
    };
    let eyebrow = if is_user {
        tr(locale, MessageKey::PlaylistMyPlaylist)
    } else {
        tr(locale, MessageKey::PlaylistEditorialPick)
    };
    let curator_line = if is_user {
        if playlist.curator.trim().is_empty() {
            tr(locale, MessageKey::CommonYou).to_owned()
        } else {
            trf(
                locale,
                MessageKey::PlaylistCreatedBy,
                &[("name", playlist.curator.as_str())],
            )
        }
    } else if playlist.curator.trim().is_empty() {
        tr(locale, MessageKey::CommonCurated).to_owned()
    } else {
        trf(
            locale,
            MessageKey::PlaylistCuratedBy,
            &[("name", playlist.curator.as_str())],
        )
    };

    let cover_size = cover_size_for(metrics.breakpoint, inline_lyrics, content_w, dense);
    let stacked = content_w < 460.0;
    let title_size = if stacked {
        metrics.hero_title.min(if dense { 28.0 } else { 32.0 })
    } else if content_w < 680.0 {
        metrics.hero_title.min(if dense { 32.0 } else { 36.0 })
    } else if app.is_wide() && inline_lyrics {
        metrics.hero_title.min(if dense { 38.0 } else { 44.0 })
    } else if dense {
        metrics.hero_title.min(42.0)
    } else {
        metrics.hero_title
    };
    let hero_padding = if stacked {
        if dense { 14.0 } else { 18.0 }
    } else if content_w < 680.0 {
        if dense { 16.0 } else { 20.0 }
    } else if app.is_wide() {
        if dense { 18.0 } else { 26.0 }
    } else if dense {
        16.0
    } else {
        22.0
    };

    let mut eyebrow_row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.0))
        .child(
            div()
                .w(px(18.0))
                .h(px(2.0))
                .rounded_full()
                .bg(theme.accent),
        )
        .child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.0))
                .font(theme.ui_font(650.0))
                .text_color(theme.accent)
                .child(eyebrow),
        );
    if pinned {
        eyebrow_row = eyebrow_row.child(state_chip(
            tr(locale, MessageKey::PlaylistPinned),
            icons::STAR,
            dense,
            &theme,
        ));
    }
    if liked {
        eyebrow_row = eyebrow_row.child(state_chip(
            tr(locale, MessageKey::PlaylistSaved),
            icons::HEART_FILLED,
            dense,
            &theme,
        ));
    }

    let mut info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(if dense { 8.0 } else { 11.0 }))
        .child(eyebrow_row)
        .child(
            div()
                .line_clamp(2)
                .text_size(px(title_size))
                .line_height(px(title_size * 1.1))
                .font(theme.display_font(700.0))
                .text_color(theme.text)
                .child(playlist.name.clone()),
        )
        .child(
            div()
                .max_w(px(620.0))
                .line_clamp(if dense { 2 } else { 3 })
                .text_size(px(13.0))
                .line_height(px(if dense { 18.0 } else { 20.0 }))
                .text_color(theme.text_muted)
                .child(description),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text)
                        .child(curator_line),
                )
                .child(pages::meta_dot(&theme))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font(theme.ui_font(500.0))
                        .text_color(theme.text_muted)
                        .child(count_text),
                )
                .child(pages::meta_dot(&theme))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_muted)
                        .child(duration_text),
                )
                .child(pages::meta_dot(&theme))
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(theme.text_muted)
                        .child(updated_text),
                ),
        );

    if !tags.is_empty() {
        let tag_chips = tags.into_iter().map(|tag| {
            div()
                .flex_none()
                .max_w(px(240.0))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.border)
                .bg(theme.panel_strong)
                .px(px(9.0))
                .py(px(4.0))
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_color(theme.text_muted)
                .child(tag)
        });
        info = info.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(6.0))
                .children(tag_chips),
        );
    }

    let mut actions = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.0))
        .pt(px(2.0));
    if has_tracks {
        let play_label = if playing_this {
            tr(locale, MessageKey::DiscoverPause)
        } else if is_active_playlist {
            tr(locale, MessageKey::PlayerPlay)
        } else {
            tr(locale, MessageKey::PlaylistPlay)
        };
        let play_icon = if playing_this { icons::PAUSE } else { icons::PLAY };
        let play_aria_label = if playing_this {
            trf(
                locale,
                MessageKey::A11yPauseTrack,
                &[("title", playlist.name.as_str())],
            )
        } else {
            trf(
                locale,
                MessageKey::A11yPlayPlaylist,
                &[("name", playlist.name.as_str())],
            )
        };
        let play_id = playlist_id.clone();
        actions = actions
            .child(
                pages::primary_button_with_height(
                    "playlist-primary-play",
                    play_label,
                    Some(play_icon),
                    &theme,
                    if dense { 34.0 } else { 40.0 },
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.play", playlist_id.0.clone()),
                    Role::Button,
                    play_aria_label,
                    A11yState::Toggled(playing_this),
                )
                .a11y_activate(cx, move |app, _, cx| {
                    if app.state.playback.context_playlist.as_ref() == Some(&play_id) {
                        app.toggle_playback(cx);
                    } else {
                        app.play_playlist(play_id.clone(), 0, cx);
                    }
                }),
            );
    }
    let like_id = playlist_id.clone();
    let like_aria_label = if liked {
        tr(locale, MessageKey::DiscoverUnlike)
    } else {
        tr(locale, MessageKey::DiscoverLike)
    };
    actions = actions.child(
        toggle_action(
            "playlist-toggle-like",
            FocusKey::scoped("playlist.like", playlist_id.0.clone()),
            if liked {
                tr(locale, MessageKey::PlaylistSaved)
            } else {
                tr(locale, MessageKey::DiscoverLike)
            },
            like_aria_label,
            if liked {
                icons::HEART_FILLED
            } else {
                icons::HEART
            },
            liked,
            dense,
            &theme,
            app,
            cx,
        )
        .a11y_activate(cx, move |app, _, cx| {
            app.toggle_playlist_like(like_id.clone(), cx);
        }),
    );
    if is_user {
        let delete_armed = app.pending_delete_playlist.as_ref() == Some(&playlist_id);
        if delete_armed {
            let confirm_id = playlist_id.clone();
            actions = actions.child(
                pages::secondary_button(
                    "playlist-delete-confirm",
                    tr(locale, MessageKey::PlaylistDeleteConfirm),
                    Some(icons::CLOSE),
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.delete.confirm", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::PlaylistDeleteConfirm),
                    A11yState::None,
                )
                .a11y_activate(cx, move |app, _, cx| {
                    app.delete_playlist(confirm_id.clone(), cx);
                }),
            );
            actions = actions.child(
                pages::secondary_button(
                    "playlist-delete-cancel",
                    tr(locale, MessageKey::CommonCancel),
                    None,
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.delete.cancel", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::CommonCancel),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| {
                    app.pending_delete_playlist = None;
                    cx.notify();
                }),
            );
            info = info.child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(theme.danger)
                    .child(tr(locale, MessageKey::PlaylistDeleteHint)),
            );
        } else {
            let delete_id = playlist_id.clone();
            actions = actions.child(
                pages::secondary_button(
                    "playlist-delete",
                    tr(locale, MessageKey::PlaylistDelete),
                    Some(icons::CLOSE),
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.delete", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::PlaylistDelete),
                    A11yState::None,
                )
                .a11y_activate(cx, move |app, _, cx| {
                    app.pending_delete_playlist = Some(delete_id.clone());
                    cx.notify();
                }),
            );
        }
    }
    info = info.child(actions);

    let cover_wrap = div()
        .relative()
        .flex_none()
        .rounded(px(theme.radius_lg))
        .shadow(theme.soft_shadow())
        .child(pages::themed_collage(
            &theme,
            &cover_ids,
            &cover_paths,
            cover_size,
            theme.radius_lg,
            2.0,
        ));

    let hero = div()
        .relative()
        .w_full()
        .min_w(px(0.0))
        .rounded(px(theme.radius_xl))
        .border_1()
        .border_color(theme.border)
        .bg(theme.hero_backdrop())
        .shadow(theme.soft_shadow())
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .right(px(-90.0))
                .top(px(-130.0))
                .size(px(300.0))
                .rounded_full()
                .bg(theme.glow_a),
        )
        .child(
            div()
                .absolute()
                .left(px(100.0))
                .bottom(px(-190.0))
                .size(px(340.0))
                .rounded_full()
                .bg(theme.glow_b),
        )
        .child(
            div()
                .relative()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .when(stacked, |el| el.flex_col().items_start())
                .when(!stacked, |el| el.flex_row().items_start())
                .gap(px(if stacked {
                    if dense { 14.0 } else { 18.0 }
                } else if dense {
                    18.0
                } else {
                    22.0
                }))
                .p(px(hero_padding))
                .child(cover_wrap)
                .child(info),
        );

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(if dense { 14.0 } else { 18.0 }))
        .px(px(metrics.horizontal_padding))
        .pt(px(if dense { 18.0 } else { 22.0 }))
        .pb(px(if dense { 28.0 } else { 38.0 }));
    if can_back {
        root = root.child(
            div().flex().items_center().child(
                pages::quiet_button(
                    "playlist-back",
                    tr(locale, MessageKey::TitleBack),
                    Some(icons::CHEV_LEFT),
                    None,
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.back", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::TitleBack),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| app.back(cx)),
            ),
        );
    }

    root = root
        .child(hero)
        .child(
            pages::section_heading(
                &theme,
                tr(locale, MessageKey::SearchMatchedTracks),
                Some(format_track_count(locale, tracks.len())),
            ),
        );

    if tracks.is_empty() {
        let empty_actions = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                pages::primary_button(
                    "playlist-empty-discover",
                    tr(locale, MessageKey::NavDiscover),
                    Some(icons::COMPASS),
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.empty.discover", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::NavDiscover),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| app.navigate(Route::Discover, cx)),
            )
            .child(
                pages::secondary_button(
                    "playlist-empty-create",
                    tr(locale, MessageKey::SearchCreatePlaylist),
                    Some(icons::PLUS),
                    &theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("playlist.empty.create", playlist_id.0.clone()),
                    Role::Button,
                    tr(locale, MessageKey::SearchCreatePlaylist),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, window, cx| {
                    app.open_create_playlist(window, cx);
                }),
            );
        root = root.child(
            pages::empty_panel(
                &theme,
                icons::PLUS,
                Some(tr(locale, MessageKey::PlaylistEmptyTitle).to_owned()),
                tr(locale, MessageKey::PlaylistEmptyBody).to_owned(),
            )
            .child(empty_actions),
        );
    } else {
        root = root.child(pages::track_table(
            app,
            cx,
            "playlist-tracks",
            &tracks,
            pages::TrackPlayContext::Playlist(playlist_id.clone()),
            content_w,
        ));
    }

    let _ = window;
    root
}

#[cfg(test)]
mod tests {
    use super::cover_size_for;
    use crate::responsive::Breakpoint;

    #[test]
    fn cover_size_scales_with_breakpoint_and_density() {
        assert!(
            cover_size_for(Breakpoint::Compact, false, 900.0, false)
                < cover_size_for(Breakpoint::Medium, false, 900.0, false)
        );
        assert!(
            cover_size_for(Breakpoint::Medium, true, 900.0, false)
                <= cover_size_for(Breakpoint::Medium, false, 900.0, false)
        );
        assert!(
            cover_size_for(Breakpoint::Wide, false, 900.0, false)
                >= cover_size_for(Breakpoint::Medium, false, 900.0, false)
        );
        assert!(
            cover_size_for(Breakpoint::Wide, false, 900.0, true)
                <= cover_size_for(Breakpoint::Wide, false, 900.0, false)
        );
        assert!(
            cover_size_for(Breakpoint::Wide, false, 400.0, false)
                < cover_size_for(Breakpoint::Wide, false, 900.0, false)
        );
    }
}
