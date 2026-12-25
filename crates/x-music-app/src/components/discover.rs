use gpui::{
    Context, Div, ElementId, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use x_music_core::{Playlist, Route, Track};
use x_music_i18n::{
    MessageKey, format_number, format_playlist_count, format_track_count, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{AccessibleControl, A11yState, pages},
    covers, icons,
    theme::Theme,
};

fn hero_action(
    id: impl Into<ElementId>,
    key: FocusKey,
    label: impl Into<SharedString>,
    icon_data: &'static [u8],
    active: bool,
    dense: bool,
    state: A11yState,
    theme: &Theme,
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let bg = if active { theme.accent_soft } else { theme.panel };
    let border = if active { theme.accent_border } else { theme.border };
    let color = if active { theme.accent } else { theme.text };
    let hover_bg = if active { theme.accent_soft } else { theme.panel_hover };
    let hover_border = if active { theme.accent_border } else { theme.border_strong };
    let active_bg = theme.panel_active;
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
        .px(px(if dense { 12.0 } else { 14.0 }))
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
        .a11y(app, cx, key, Role::Button, label, state)
}

fn meta_chip(label: impl Into<SharedString>, mono: bool, dense: bool, theme: &Theme) -> Div {
    let font = if mono {
        theme.mono_font(500.0)
    } else {
        theme.ui_font(560.0)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(if dense { 22.0 } else { 25.0 }))
        .px(px(if dense { 7.0 } else { 9.0 }))
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_size(px(11.0))
        .font(font)
        .text_color(theme.text_muted)
        .whitespace_nowrap()
        .child(label.into())
}

fn section_bar(
    theme: &Theme,
    title: String,
    meta: Option<String>,
    action: Option<Stateful<Div>>,
) -> Div {
    let mut heading = div()
        .flex()
        .flex_1()
        .min_w(px(180.0))
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.0))
                .min_w(px(0.0))
                .child(
                    div()
                        .flex_none()
                        .w(px(3.0))
                        .h(px(16.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(19.0))
                        .line_height(px(25.0))
                        .font(theme.display_font(650.0))
                        .text_color(theme.text)
                        .child(title),
                ),
        );
    if let Some(meta) = meta {
        heading = heading.child(
            div()
                .pl(px(12.0))
                .text_size(px(11.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_tertiary)
                .child(meta),
        );
    }
    let mut row = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_end()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .child(heading);
    if let Some(action) = action {
        row = row.child(action);
    }
    row
}

/// Discover landing page with the now-playing hero, playlist library, and
/// listening shortcuts drawn from real library state.
pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let dense = metrics.dense_height;
    let content_w = pages::content_width(app);
    let is_playing = app.is_playing();
    let lyrics_open = app.lyrics_open;
    let inline_lyrics = !metrics.lyrics_as_drawer && lyrics_open;
    let current_track = app.current_track().cloned();
    let context_playlist = app
        .state
        .playback
        .context_playlist
        .as_ref()
        .and_then(|id| app.state.playlist(id))
        .cloned();
    let playlists: Vec<Playlist> = app.visible_playlists().into_iter().cloned().collect();
    let total_tracks = app.state.library.visible_tracks().len();
    let recent: Vec<Track> = app
        .visible_recent_tracks()
        .into_iter()
        .take(5)
        .cloned()
        .collect();
    let favorites: Vec<Track> = app
        .visible_favorites()
        .into_iter()
        .take(5)
        .cloned()
        .collect();

    let hero: Option<Div> = current_track.as_ref().map(|track| {
        let track_id = track.id;
        let cover_path = app.track_cover_path(track_id).map(|path| path.to_path_buf());
        let stacked = content_w < 560.0;
        let dense_scale = if dense { 0.82 } else { 1.0 };
        let cover_size = if stacked {
            content_w.min(236.0 * dense_scale).max(132.0 * dense_scale)
        } else if app.is_wide() {
            if inline_lyrics {
                (188.0 * dense_scale).max(148.0)
            } else {
                (metrics.hero_cover.max(196.0) * dense_scale).max(168.0)
            }
        } else if app.is_medium() {
            if inline_lyrics {
                (148.0 * dense_scale).max(120.0)
            } else {
                (metrics.hero_cover.max(168.0) * dense_scale).max(148.0)
            }
        } else {
            (metrics.hero_cover.max(164.0) * dense_scale).max(140.0)
        };
        let title_size = if stacked {
            if dense { 28.0 } else { 30.0 }
        } else if content_w < 680.0 {
            if dense { 32.0 } else { 34.0 }
        } else if content_w < 760.0 {
            metrics.hero_title.min(if dense { 36.0 } else { 40.0 })
        } else {
            metrics.hero_title.min(if dense { 38.0 } else { 46.0 })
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
        let hero_gap = if stacked {
            if dense { 14.0 } else { 18.0 }
        } else if content_w < 680.0 {
            if dense { 14.0 } else { 20.0 }
        } else if dense {
            16.0
        } else {
            26.0
        };
        let available_text_w = if stacked {
            content_w - hero_padding * 2.0
        } else {
            content_w - hero_padding * 2.0 - cover_size - 12.0 - hero_gap
        };
        let source_chip_max = (available_text_w * 0.72).clamp(120.0, 300.0);

        let mut eyebrow = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                div()
                    .flex_none()
                    .w(px(18.0))
                    .h(px(2.0))
                    .rounded_full()
                    .bg(theme.accent),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .line_height(px(16.0))
                    .font(theme.ui_font(680.0))
                    .text_color(theme.accent)
                    .child(tr(locale, MessageKey::DiscoverNowPlaying)),
            );
        if let Some(playlist) = context_playlist.as_ref() {
            let source_id = playlist.id.clone();
            let source_label = trf(
                locale,
                MessageKey::DiscoverFromPlaylist,
                &[("name", playlist.name.as_str())],
            );
            let source_aria_label = trf(
                locale,
                MessageKey::A11yOpenPlaylist,
                &[("name", playlist.name.as_str())],
            );
            let hover_bg = theme.panel_hover;
            let hover_border = theme.border_strong;
            let hover_text = theme.text;
            let chip_icon = theme.text_tertiary;
            let radius_sm = theme.radius_sm;
            eyebrow = eyebrow.child(
                div()
                    .id("discover-hero-source")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(5.0))
                    .h(px(if dense { 22.0 } else { 25.0 }))
                    .max_w(px(source_chip_max))
                    .px(px(if dense { 7.0 } else { 8.0 }))
                    .rounded(px(radius_sm))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.panel)
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font(theme.ui_font(560.0))
                    .text_color(theme.text_muted)
                    .hover(move |style| {
                        style
                            .bg(hover_bg)
                            .border_color(hover_border)
                            .text_color(hover_text)
                    })
                    .child(icons::icon(icons::DISC, 11.0, chip_icon))
                    .child(div().min_w(px(0.0)).truncate().child(source_label.clone()))
                    .a11y(
                        app,
                        cx,
                        FocusKey::scoped("discover.hero.source", source_id.0.clone()),
                        Role::Button,
                        source_aria_label,
                        A11yState::None,
                    )
                    .a11y_activate(cx, move |app, _, cx| {
                        app.open_playlist(source_id.clone(), cx)
                    }),
            );
        }

        let mut credit = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font(theme.ui_font(620.0))
                    .text_color(theme.text)
                    .child(track.artist.clone()),
            );
        if !track.album.trim().is_empty() {
            credit = credit
                .child(
                    div()
                        .flex_none()
                        .size(px(3.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(theme.text_muted)
                        .child(track.album.clone()),
                );
        }

        let mut meta = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(6.0))
            .child(meta_chip(track.format.label(), true, dense, &theme))
            .child(meta_chip(
                app.format_time(track.duration_ms),
                true,
                dense,
                &theme,
            ))
            .child(meta_chip(
                format_number(region, u64::from(track.year)),
                true,
                dense,
                &theme,
            ));
        if !track.genre.trim().is_empty() {
            meta = meta.child(meta_chip(track.genre.clone(), false, dense, &theme));
        }
        if XMusicApp::is_hi_res(track) {
            let mut hi_res = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .h(px(if dense { 22.0 } else { 25.0 }))
                .px(px(if dense { 7.0 } else { 9.0 }))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .text_size(px(11.0))
                .font(theme.ui_font(620.0))
                .text_color(theme.accent)
                .whitespace_nowrap()
                .child(icons::icon(icons::STAR, 11.5, theme.accent))
                .child(tr(locale, MessageKey::DiscoverQualities));
            if let (Some(bit_depth), Some(sample_rate)) =
                (track.bit_depth, track.sample_rate_khz)
            {
                let depth = bit_depth.to_string();
                let rate = sample_rate.to_string();
                hi_res = hi_res.child(
                    div()
                        .text_size(px(11.0))
                        .font(theme.mono_font(600.0))
                        .text_color(theme.accent)
                        .child(trf(
                            locale,
                            MessageKey::AudioQualityRate,
                            &[("depth", depth.as_str()), ("rate", rate.as_str())],
                        )),
                );
            }
            meta = meta.child(hi_res);
        }

        let track_id = track.id;
        let liked = track.liked;
        let play_label = if is_playing {
            tr(locale, MessageKey::DiscoverPause)
        } else {
            tr(locale, MessageKey::DiscoverPlay)
        };
        let play_icon = if is_playing {
            icons::PAUSE
        } else {
            icons::PLAY
        };
        let like_label = if liked {
            tr(locale, MessageKey::DiscoverUnlike)
        } else {
            tr(locale, MessageKey::DiscoverLike)
        };
        let like_icon = if liked {
            icons::HEART_FILLED
        } else {
            icons::HEART
        };

        let actions = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                pages::primary_button_with_height(
                    "discover-hero-play",
                    play_label,
                    Some(play_icon),
                    &theme,
                    if dense { 34.0 } else { 40.0 },
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::scoped("discover.hero.play", track_id.0.to_string()),
                    Role::Button,
                    play_label,
                    A11yState::Toggled(is_playing),
                )
                .a11y_activate(cx, |app, _, cx| app.toggle_playback(cx)),
            )
            .child(
                hero_action(
                    "discover-hero-like",
                    FocusKey::scoped("discover.hero.like", track_id.0.to_string()),
                    like_label,
                    like_icon,
                    liked,
                    dense,
                    A11yState::Toggled(liked),
                    &theme,
                    app,
                    cx,
                )
                .a11y_activate(cx, move |app, _, cx| app.toggle_like(track_id, cx)),
            )
            .child(
                hero_action(
                    "discover-hero-add",
                    FocusKey::scoped("discover.hero.add", track_id.0.to_string()),
                    tr(locale, MessageKey::DiscoverAddToPlaylist),
                    icons::PLUS,
                    false,
                    dense,
                    A11yState::None,
                    &theme,
                    app,
                    cx,
                )
                .a11y_activate(cx, move |app, window, cx| {
                    app.open_add_to_playlist(track_id, window, cx);
                }),
            )
            .child(
                hero_action(
                    "discover-hero-lyrics",
                    FocusKey::scoped("discover.hero.lyrics", track_id.0.to_string()),
                    tr(locale, MessageKey::DiscoverLyrics),
                    icons::MIC,
                    lyrics_open,
                    dense,
                    A11yState::Toggled(lyrics_open),
                    &theme,
                    app,
                    cx,
                )
                .a11y_activate(cx, move |app, _, cx| {
                    let next = !app.lyrics_open;
                    app.set_lyrics_open(next, cx);
                }),
            );

        let info = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(if dense { 8.0 } else { 10.0 }))
            .child(eyebrow)
            .child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .line_clamp(2)
                    .text_size(px(title_size))
                    .line_height(px(title_size * 1.13))
                    .font(theme.display_font(700.0))
                    .text_color(theme.text)
                    .child(track.title.clone()),
            )
            .child(credit)
            .child(meta)
            .child(div().h(px(if dense { 0.0 } else { 2.0 })))
            .child(actions);

        let cover_frame = div()
            .relative()
            .flex_none()
            .rounded(px(theme.radius_lg + 4.0))
            .border_1()
            .border_color(theme.border)
            .bg(theme.panel_solid.opacity(0.55))
            .p(px(5.0))
            .shadow(theme.soft_shadow())
            .child(covers::track_cover(
                track.cover,
                cover_path.as_deref(),
                cover_size,
                theme.radius_lg,
            ));

        let glow_size = if stacked {
            240.0
        } else {
            (cover_size * 1.7).clamp(260.0, 380.0)
        };

        div()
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
                    .right(px(-glow_size * 0.26))
                    .top(px(-glow_size * 0.34))
                    .size(px(glow_size))
                    .rounded_full()
                    .bg(theme.glow_a),
            )
            .child(
                div()
                    .absolute()
                    .left(px(-glow_size * 0.24))
                    .bottom(px(-glow_size * 0.46))
                    .size(px(glow_size * 0.92))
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
                    .when(!stacked, |el| el.flex_row().items_center())
                    .gap(px(hero_gap))
                    .p(px(hero_padding))
                    .child(cover_frame)
                    .child(info),
            )
    });

    let playlist_meta = {
        let playlists_label = format_playlist_count(locale, playlists.len());
        let tracks_label = format_track_count(locale, total_tracks);
        Some(trf(
            locale,
            MessageKey::CombinedPlaylistsTracks,
            &[
                ("playlists", playlists_label.as_str()),
                ("tracks", tracks_label.as_str()),
            ],
        ))
    };
    let playlist_action = pages::quiet_button(
        "discover-new-playlist",
        tr(locale, MessageKey::SidebarCreatePlaylist),
        Some(icons::PLUS),
        None,
        &theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("discover.playlists.create"),
        Role::Button,
        tr(locale, MessageKey::SidebarCreatePlaylist),
        A11yState::None,
    )
    .a11y_activate(cx, |app, window, cx| {
        app.open_create_playlist(window, cx);
    });
    let onboarding: Option<Div> = if total_tracks == 0 {
        let import_cta = pages::primary_button(
            "discover-empty-import",
            tr(locale, MessageKey::LocalScanFolder),
            Some(icons::FOLDER),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("discover.empty.import"),
            Role::Button,
            tr(locale, MessageKey::LocalScanFolder),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.choose_local_folder(window, cx);
        });
        let search_cta = pages::secondary_button(
            "discover-empty-search",
            tr(locale, MessageKey::NavSearch),
            Some(icons::SEARCH),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("discover.empty.search"),
            Role::Button,
            tr(locale, MessageKey::NavSearch),
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.focus_search(window, cx);
        });
        let actions = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_wrap()
            .gap(px(8.0))
            .child(import_cta)
            .child(search_cta);
        Some(
            pages::empty_panel(
                &theme,
                icons::DISC,
                Some(tr(locale, MessageKey::DiscoverEmptyTitle).to_owned()),
                tr(locale, MessageKey::DiscoverEmptyBody).to_owned(),
            )
            .child(actions),
        )
    } else {
        None
    };
    let playlists_section = {
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(if dense { 10.0 } else { 12.0 }))
            .child(section_bar(
                &theme,
                tr(locale, MessageKey::SidebarPlaylists).to_owned(),
                playlist_meta,
                Some(playlist_action),
            ));
        if playlists.is_empty() {
            let create_cta = pages::primary_button(
                "discover-empty-create",
                tr(locale, MessageKey::SidebarCreatePlaylist),
                Some(icons::PLUS),
                &theme,
            )
            .a11y(
                app,
                cx,
                FocusKey::named("discover.playlists.empty_create"),
                Role::Button,
                tr(locale, MessageKey::SidebarCreatePlaylist),
                A11yState::None,
            )
            .a11y_activate(cx, |app, window, cx| {
                app.open_create_playlist(window, cx);
            });
            section = section.child(
                pages::empty_panel(
                    &theme,
                    icons::DISC,
                    Some(tr(locale, MessageKey::SidebarPlaylists).to_owned()),
                    tr(locale, MessageKey::SidebarCreatePlaylistHint).to_owned(),
                )
                .child(create_cta),
            );
        } else {
            section = section.child(pages::playlist_grid(
                app,
                cx,
                &playlists,
                "discover",
                content_w,
            ));
        }
        section
    };

    let recent_section: Option<Div> = if recent.is_empty() {
        None
    } else {
        let view_all = pages::quiet_button(
            "discover-recent-all",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("discover.recent.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Recent, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_bar(
                    &theme,
                    tr(locale, MessageKey::RecentTitle).to_owned(),
                    Some(format_track_count(locale, recent.len())),
                    Some(view_all),
                ))
                .child(pages::track_table(
                    app,
                    cx,
                    "discover-recent",
                    &recent,
                    pages::TrackPlayContext::Standalone,
                    content_w,
                )),
        )
    };

    let favorites_section: Option<Div> = if favorites.is_empty() {
        None
    } else {
        let view_all = pages::quiet_button(
            "discover-favorites-all",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            &theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("discover.favorites.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Favorites, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_bar(
                    &theme,
                    tr(locale, MessageKey::FavoritesTitle).to_owned(),
                    Some(format_track_count(locale, favorites.len())),
                    Some(view_all),
                ))
                .child(pages::track_table(
                    app,
                    cx,
                    "discover-favorites",
                    &favorites,
                    pages::TrackPlayContext::Standalone,
                    content_w,
                )),
        )
    };

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(if dense { 16.0 } else { 24.0 }))
        .px(px(metrics.horizontal_padding))
        .pt(px(if dense { 18.0 } else { 24.0 }))
        .pb(px(if dense { 28.0 } else { 38.0 }));
    if let Some(onboarding) = onboarding {
        root = root.child(onboarding);
    }
    if let Some(hero) = hero {
        root = root.child(hero);
    }
    if !playlists.is_empty() || total_tracks > 0 {
        root = root.child(playlists_section);
    }
    if let Some(section) = recent_section {
        root = root.child(section);
    }
    if let Some(section) = favorites_section {
        root = root.child(section);
    }
    root
}
