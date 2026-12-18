use gpui::{Context, Div, Stateful, Window, div, prelude::*, px};
use x_music_core::Route;
use x_music_i18n::{MessageKey, format_number, format_track_count, tr, trf};

use crate::{app::XMusicApp, covers, icons};

pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let compact = app.is_compact();
    let metrics = app.metrics();
    let sidebar_width = if compact { 64.0 } else { metrics.sidebar_width };
    let route = app.state.route;
    let selected_playlist = app.state.selected_playlist.clone();
    let context_playlist = app.state.playback.context_playlist.clone();
    let is_playing = app.is_playing();

    let active_bg = theme.active_row_bg();
    let hover_bg = theme.panel_hover;
    let active_press_bg = theme.panel_active;
    let accent = theme.accent;
    let accent_ink = theme.accent_ink;
    let accent_soft = theme.accent_soft;
    let text_color = theme.text;
    let muted = theme.text_muted;
    let faint = theme.text_faint;
    let divider = theme.divider;

    let nav_item = |id: &'static str,
                    target_route: Route,
                    label_key: MessageKey,
                    icon_data: &'static [u8]|
     -> Stateful<Div> {
        let active = route == target_route;
        let label = tr(locale, label_key);
        let icon_color = if active { accent } else { muted };
        let label_color = if active { text_color } else { muted };
        let mut item = div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(if compact { 0.0 } else { 10.0 }))
            .w_full()
            .h(px(36.0))
            .px(px(if compact { 0.0 } else { 10.0 }))
            .when(compact, |el| el.justify_center())
            .rounded(px(theme.radius_md))
            .cursor_pointer()
            .aria_label(label.clone())
            .when(active, |el| el.bg(active_bg))
            .hover(move |style| {
                if active {
                    style.bg(active_bg)
                } else {
                    style.bg(hover_bg)
                }
            })
            .active(move |style| style.bg(active_press_bg))
            .on_click(cx.listener(move |app, _, _, cx| {
                app.navigate(target_route.clone(), cx)
            }))
            .child(icons::icon(icon_data, 17.0, icon_color));

        if active {
            item = item.child(
                div()
                    .absolute()
                    .left(px(if compact { -10.0 } else { -10.0 }))
                    .top(px(9.0))
                    .w(px(2.5))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(accent),
            );
        }

        if !compact {
            item = item
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(12.0))
                        .font(theme.ui_font(if active { 600.0 } else { 500.0 }))
                        .text_color(label_color)
                        .child(label),
                )
                .when(active, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .size(px(5.0))
                            .rounded_full()
                            .bg(accent),
                    )
                });
        }

        item
    };

    let nav = div()
        .flex()
        .flex_none()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .px(px(if compact { 12.0 } else { 10.0 }))
        .child(nav_item(
            "sidebar-nav-discover",
            Route::Discover,
            MessageKey::NavDiscover,
            icons::COMPASS,
        ))
        .child(nav_item(
            "sidebar-nav-search",
            Route::Search,
            MessageKey::NavSearch,
            icons::SEARCH,
        ))
        .child(nav_item(
            "sidebar-nav-library",
            Route::Library,
            MessageKey::NavLibrary,
            icons::LIBRARY,
        ))
        .child(nav_item(
            "sidebar-nav-recent",
            Route::Recent,
            MessageKey::NavRecent,
            icons::CLOCK,
        ))
        .child(nav_item(
            "sidebar-nav-favorites",
            Route::Favorites,
            MessageKey::NavFavorites,
            icons::HEART,
        ))
        .child(nav_item(
            "sidebar-nav-local",
            Route::Local,
            MessageKey::NavLocal,
            icons::FOLDER,
        ));

    let new_playlist_label = tr(locale, MessageKey::SidebarCreatePlaylist);
    let new_playlist_button = div()
        .id("sidebar-new-playlist")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(if compact { 34.0 } else { 26.0 }))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .aria_label(new_playlist_label)
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_press_bg))
        .on_click(cx.listener(|app, _, window, cx| app.open_create_playlist(window, cx)))
        .child(icons::icon(icons::PLUS, 14.5, muted));

    let playlist_count = app.state.library.playlists.len();
    let playlists_scroll_id = "sidebar-playlists-scroll";

    let mut playlist_children: Vec<Stateful<Div>> = Vec::new();
    if playlist_count == 0 {
        let hint = tr(locale, MessageKey::SidebarCreatePlaylistHint);
        let empty = div()
            .id("sidebar-playlist-empty")
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .px(px(if compact { 2.0 } else { 10.0 }))
            .py(px(16.0))
            .text_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(34.0))
                    .rounded(px(theme.radius_md))
                    .bg(accent_soft)
                    .child(icons::icon(icons::DISC, 17.0, accent)),
            )
            .child(
                div()
                    .text_size(px(if compact { 10.0 } else { 11.0 }))
                    .text_color(faint)
                    .when(!compact, |el| el.w_full())
                    .child(hint),
            );
        playlist_children.push(empty);
    } else {
        for (index, playlist) in app.state.library.playlists.iter().enumerate() {
            let playlist_id = playlist.id.clone();
            let playlist_name = playlist.name.clone();
            let track_count = playlist.track_ids.len();
            let pinned = playlist.pinned;
            let is_selected = route == Route::Playlist
                && selected_playlist.as_ref() == Some(&playlist.id);
            let is_current = context_playlist.as_ref() == Some(&playlist.id);
            let count_label = format_track_count(locale, track_count);
            let pinned_label = tr(locale, MessageKey::PlaylistPinned);
            let playing_label = tr(locale, MessageKey::SidebarPlaylistPlaying);
            let title_color = if is_selected { text_color } else { muted };
            let meta_color = if is_selected { muted } else { faint };
            let mut aria_parts = vec![playlist_name.clone(), count_label.clone()];
            if pinned {
                aria_parts.push(pinned_label.to_string());
            }
            if is_current && is_playing {
                aria_parts.push(playing_label.to_string());
            }
            let item_aria = aria_parts.join(" / ");

            let cover_ids: Vec<_> = playlist
                .track_ids
                .iter()
                .filter_map(|id| app.state.library.track(*id).map(|track| track.cover))
                .take(4)
                .collect();
            let collage = covers::playlist_collage(
                &cover_ids,
                if compact { 32.0 } else { 32.0 },
                7.0,
                1.0,
            );

            let item_id: &'static str = match index {
                0 => "sidebar-playlist-0",
                1 => "sidebar-playlist-1",
                2 => "sidebar-playlist-2",
                3 => "sidebar-playlist-3",
                4 => "sidebar-playlist-4",
                5 => "sidebar-playlist-5",
                6 => "sidebar-playlist-6",
                7 => "sidebar-playlist-7",
                8 => "sidebar-playlist-8",
                9 => "sidebar-playlist-9",
                _ => "sidebar-playlist-more",
            };

            let mut item = div()
                .id(item_id)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(if compact { 0.0 } else { 9.0 }))
                .w_full()
                .h(px(if compact { 38.0 } else { 44.0 }))
                .px(px(if compact { 0.0 } else { 6.0 }))
                .when(compact, |el| el.justify_center())
                .rounded(px(theme.radius_md))
                .cursor_pointer()
                .aria_label(item_aria)
                .when(is_selected, |el| el.bg(active_bg))
                .hover(move |style| {
                    if is_selected {
                        style.bg(active_bg)
                    } else {
                        style.bg(hover_bg)
                    }
                })
                .active(move |style| style.bg(active_press_bg))
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.open_playlist(playlist_id.clone(), cx)
                }));

            if is_selected {
                item = item.child(
                    div()
                        .absolute()
                        .left(px(if compact { -12.0 } else { -10.0 }))
                        .top(px(if compact { 11.0 } else { 13.0 }))
                        .w(px(2.5))
                        .h(px(if compact { 16.0 } else { 18.0 }))
                        .rounded_full()
                        .bg(accent),
                );
            }

            item = item.child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(32.0))
                    .rounded(px(7.0))
                    .overflow_hidden()
                    .child(collage)
                    .when(is_current && is_playing, |el| {
                        el.child(
                            div()
                                .absolute()
                                .bottom(px(2.0))
                                .right(px(2.0))
                                .size(px(8.0))
                                .rounded_full()
                                .border_1()
                                .border_color(theme.sidebar_bg)
                                .bg(accent),
                        )
                    }),
            );

            if !compact {
                let mut meta = div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .font(theme.ui_font(500.0))
                            .text_color(meta_color)
                            .child(count_label),
                    );
                if pinned {
                    meta = meta.child(icons::icon(icons::STAR, 9.5, faint));
                }
                if is_current && is_playing {
                    meta = meta.child(
                        div()
                            .flex_none()
                            .size(px(4.5))
                            .rounded_full()
                            .bg(accent),
                    );
                }

                item = item.child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .font(theme.ui_font(if is_selected { 600.0 } else { 500.0 }))
                                .text_color(title_color)
                                .child(playlist_name),
                        )
                        .child(meta),
                );
            }

            playlist_children.push(item);
        }
    }

    let mut playlist_list = div()
        .id(playlists_scroll_id)
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .px(px(if compact { 12.0 } else { 10.0 }))
        .pb(px(8.0));
    for child in playlist_children {
        playlist_list = playlist_list.child(child);
    }

    let playlist_section = if compact {
        div()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .flex_col()
            .items_center()
            .w_full()
            .border_t_1()
            .border_color(divider)
            .mt(px(8.0))
            .pt(px(8.0))
            .gap(px(4.0))
            .child(new_playlist_button)
            .child(playlist_list)
    } else {
        div()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .flex_col()
            .w_full()
            .border_t_1()
            .border_color(divider)
            .mt(px(8.0))
            .pt(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .pl(px(14.0))
                    .pr(px(10.0))
                    .pb(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font(theme.ui_font(650.0))
                            .text_color(faint)
                            .child(tr(locale, MessageKey::SidebarPlaylists)),
                    )
                    .child(new_playlist_button),
            )
            .child(playlist_list)
    };

    let total_count = app.state.library.tracks.len();
    let local_count = app
        .state
        .library
        .tracks
        .iter()
        .filter(|track| track.local)
        .count();
    let used_label = format_number(region, local_count as u64);
    let total_label = format_number(region, total_count as u64);
    let used_of = trf(
        locale,
        MessageKey::SidebarUsedOf,
        &[("used", &used_label), ("total", &total_label)],
    );
    let local_label = tr(locale, MessageKey::NavLocal);
    let local_card_aria = format!("{} {}", local_label, used_of);
    let local_active = route == Route::Local;

    let footer = if compact {
        let settings_label = tr(locale, MessageKey::NavSettings);
        let settings_active = route == Route::Settings;
        let local_badge = format_number(region, local_count as u64);
        div()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .w_full()
            .pt(px(8.0))
            .pb(px(8.0))
            .border_t_1()
            .border_color(divider)
            .child(
                div()
                    .id("sidebar-compact-local")
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(36.0))
                    .rounded(px(theme.radius_md))
                    .cursor_pointer()
                    .aria_label(local_card_aria)
                    .when(local_active, |el| el.bg(accent_soft))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .on_click(cx.listener(|app, _, _, cx| app.navigate(Route::Local, cx)))
                    .child(icons::icon(
                        icons::FOLDER,
                        17.0,
                        if local_active { accent } else { muted },
                    ))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .right(px(1.0))
                            .min_w(px(16.0))
                            .h(px(16.0))
                            .px(px(3.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(accent)
                            .text_size(px(11.0))
                            .font(theme.mono_font(700.0))
                            .text_color(accent_ink)
                            .child(local_badge),
                    ),
            )
            .child(
                div()
                    .id("sidebar-compact-settings")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(36.0))
                    .rounded(px(theme.radius_md))
                    .cursor_pointer()
                    .aria_label(settings_label)
                    .when(settings_active, |el| el.bg(accent_soft))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .on_click(cx.listener(|app, _, _, cx| app.navigate(Route::Settings, cx)))
                    .child(icons::icon(
                        icons::SETTINGS,
                        17.0,
                        if settings_active { accent } else { muted },
                    )),
            )
    } else {
        let settings_label = tr(locale, MessageKey::NavSettings);
        let settings_active = route == Route::Settings;
        let synced_label = tr(locale, MessageKey::SidebarSynced);
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(5.0))
            .w_full()
            .px(px(10.0))
            .pt(px(8.0))
            .pb(px(10.0))
            .border_t_1()
            .border_color(divider)
            .child(
                div()
                    .id("sidebar-local-card")
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(theme.radius_md))
                    .border_1()
                    .border_color(if local_active {
                        accent.opacity(0.42)
                    } else {
                        divider
                    })
                    .when(local_active, |el| el.bg(active_bg))
                    .hover(move |style| style.bg(hover_bg))
                    .cursor_pointer()
                    .aria_label(local_card_aria)
                    .on_click(cx.listener(|app, _, _, cx| app.navigate(Route::Local, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(30.0))
                            .rounded(px(theme.radius_sm))
                            .bg(accent_soft)
                            .child(icons::icon(icons::FOLDER, 15.5, accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(1.5))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .font(theme.ui_font(600.0))
                                    .text_color(text_color)
                                    .child(tr(locale, MessageKey::SidebarLocalLibrary)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .font(theme.ui_font(500.0))
                                    .text_color(faint)
                                    .child(used_of),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .size(px(5.5))
                            .rounded_full()
                            .bg(accent)
                            .opacity(if local_active { 1.0 } else { 0.45 }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .h(px(22.0))
                    .child(
                        div()
                            .flex_none()
                            .size(px(4.0))
                            .rounded_full()
                            .bg(accent.opacity(0.7)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .font(theme.ui_font(500.0))
                            .text_color(faint)
                            .child(synced_label),
                    ),
            )
            .child(
                div()
                    .id("sidebar-settings")
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .w_full()
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(theme.radius_md))
                    .cursor_pointer()
                    .aria_label(settings_label)
                    .when(settings_active, |el| el.bg(active_bg))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .on_click(cx.listener(|app, _, _, cx| app.navigate(Route::Settings, cx)))
                    .child(icons::icon(
                        icons::SETTINGS,
                        16.0,
                        if settings_active { accent } else { muted },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(11.5))
                            .font(theme.ui_font(if settings_active { 600.0 } else { 500.0 }))
                            .text_color(if settings_active { accent } else { muted })
                            .child(settings_label),
                    ),
            )
    };

    div()
        .flex()
        .flex_none()
        .flex_col()
        .w(px(sidebar_width))
        .h_full()
        .min_h(px(0.0))
        .overflow_hidden()
        .bg(theme.sidebar_bg)
        .border_r_1()
        .border_color(divider)
        .text_color(text_color)
        .font(theme.ui_font(500.0))
        .pt(px(if compact { 8.0 } else { 10.0 }))
        .child(nav)
        .child(playlist_section)
        .child(footer)
}
