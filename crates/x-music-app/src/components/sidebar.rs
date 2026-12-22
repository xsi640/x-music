use std::rc::Rc;

use gpui::{
    Context, Div, KeyDownEvent, Modifiers, Role, Stateful, Window, div, prelude::*, px,
};
use x_music_core::{Playlist, Route};
use x_music_i18n::{MessageKey, format_number, format_track_count, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{A11yState, AccessibleControl},
    covers, icons,
};

const NAV_FOCUS_KEYS: [&str; 6] = [
    "sidebar.nav.discover",
    "sidebar.nav.search",
    "sidebar.nav.library",
    "sidebar.nav.recent",
    "sidebar.nav.favorites",
    "sidebar.nav.local",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarFocusMove {
    Previous,
    Next,
    First,
    Last,
}

fn sidebar_focus_action_for_key(
    key: &str,
    modifiers: &Modifiers,
) -> Option<SidebarFocusMove> {
    if modifiers.modified() {
        return None;
    }
    match key {
        "up" => Some(SidebarFocusMove::Previous),
        "down" => Some(SidebarFocusMove::Next),
        "home" => Some(SidebarFocusMove::First),
        "end" => Some(SidebarFocusMove::Last),
        _ => None,
    }
}

fn sidebar_focus_target(
    current: Option<usize>,
    len: usize,
    movement: SidebarFocusMove,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match movement {
        SidebarFocusMove::First => 0,
        SidebarFocusMove::Last => len - 1,
        SidebarFocusMove::Previous => match current {
            Some(index) if index < len => (index + len - 1) % len,
            _ => len - 1,
        },
        SidebarFocusMove::Next => match current {
            Some(index) if index < len => (index + 1) % len,
            _ => 0,
        },
    })
}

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
    let faint = theme.text_tertiary;
    let divider = theme.divider;

    let nav_item = |app: &mut XMusicApp,
                    cx: &mut Context<XMusicApp>,
                    id: &'static str,
                    index: usize,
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
            .when(active, |el| el.bg(active_bg))
            .hover(move |style| {
                if active {
                    style.bg(active_bg)
                } else {
                    style.bg(hover_bg)
                }
            })
            .active(move |style| style.bg(active_press_bg))
            .a11y(
                app,
                cx,
                FocusKey::named(NAV_FOCUS_KEYS[index]),
                Role::Button,
                label,
                A11yState::Selected(active),
            )
            .a11y_activate(cx, move |app, _, cx| app.navigate(target_route.clone(), cx))
            .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                if app.ime_is_composing(window, cx) {
                    return;
                }
                let Some(movement) = sidebar_focus_action_for_key(
                    &event.keystroke.key,
                    &event.keystroke.modifiers,
                ) else {
                    return;
                };
                let Some(target) =
                    sidebar_focus_target(Some(index), NAV_FOCUS_KEYS.len(), movement)
                else {
                    return;
                };
                window.prevent_default();
                cx.stop_propagation();
                let handle = app.focus_handle(FocusKey::named(NAV_FOCUS_KEYS[target]), cx);
                window.focus(&handle, cx);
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
            app,
            cx,
            "sidebar-nav-discover",
            0,
            Route::Discover,
            MessageKey::NavDiscover,
            icons::COMPASS,
        ))
        .child(nav_item(
            app,
            cx,
            "sidebar-nav-search",
            1,
            Route::Search,
            MessageKey::NavSearch,
            icons::SEARCH,
        ))
        .child(nav_item(
            app,
            cx,
            "sidebar-nav-library",
            2,
            Route::Library,
            MessageKey::NavLibrary,
            icons::LIBRARY,
        ))
        .child(nav_item(
            app,
            cx,
            "sidebar-nav-recent",
            3,
            Route::Recent,
            MessageKey::NavRecent,
            icons::CLOCK,
        ))
        .child(nav_item(
            app,
            cx,
            "sidebar-nav-favorites",
            4,
            Route::Favorites,
            MessageKey::NavFavorites,
            icons::HEART,
        ))
        .child(nav_item(
            app,
            cx,
            "sidebar-nav-local",
            5,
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
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_press_bg))
        .a11y(
            app,
            cx,
            FocusKey::named("sidebar.new_playlist"),
            Role::Button,
            new_playlist_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, window, cx| {
            app.open_create_playlist(window, cx)
        })
        .child(icons::icon(icons::PLUS, 14.5, muted));

    let view_all_label = tr(locale, MessageKey::SidebarViewAllPlaylists);
    let view_all_active = route == Route::Playlists;
    let view_all_button = div()
        .id("sidebar-view-all-playlists")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(if compact { 34.0 } else { 24.0 }))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .when(view_all_active, |el| el.bg(accent_soft))
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_press_bg))
        .a11y(
            app,
            cx,
            FocusKey::named("sidebar.view_all_playlists"),
            Role::Button,
            view_all_label,
            A11yState::Selected(view_all_active),
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Playlists, cx))
        .child(icons::icon(
            icons::CHEV_RIGHT,
            13.0,
            if view_all_active { accent } else { muted },
        ));

    let playlists: Vec<Playlist> = app.visible_playlists().into_iter().cloned().collect();
    let playlist_count = playlists.len();
    let playlist_ids = Rc::new(
        playlists
            .iter()
            .map(|playlist| playlist.id.0.clone())
            .collect::<Vec<_>>(),
    );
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
        for (index, playlist) in playlists.iter().enumerate() {
            let playlist_id = playlist.id.clone();
            let playlist_name = playlist.name.clone();
            let track_count = app.playlist_tracks(&playlist.id).len();
            let pinned = playlist.pinned;
            let is_selected = route == Route::Playlist
                && selected_playlist.as_ref() == Some(&playlist.id);
            let is_current = context_playlist.as_ref() == Some(&playlist.id);
            let count_label = format_track_count(locale, track_count);
            let title_color = if is_selected { text_color } else { muted };
            let meta_color = if is_selected { muted } else { faint };
            let item_aria = trf(
                locale,
                MessageKey::A11yOpenPlaylist,
                &[("name", playlist_name.as_str())],
            );

            let mut cover_ids = Vec::new();
            let mut cover_paths = Vec::new();
            for track in playlist
                .track_ids
                .iter()
                .filter(|id| app.state.library.is_track_visible(**id))
                .filter_map(|id| app.state.library.track(*id))
                .take(4)
            {
                cover_ids.push(track.cover);
                cover_paths.push(
                    app.track_cover_path(track.id)
                        .map(|path| path.to_path_buf()),
                );
            }
            let collage = covers::playlist_collage(
                &cover_ids,
                &cover_paths,
                if compact { 32.0 } else { 32.0 },
                7.0,
                1.0,
            );

            let item_id = format!("sidebar-playlist-{}", playlist.id.0);
            let item_key = FocusKey::scoped("sidebar.playlist", playlist.id.0.clone());
            let playlist_ids_for_keys = Rc::clone(&playlist_ids);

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
                .when(is_selected, |el| el.bg(active_bg))
                .hover(move |style| {
                    if is_selected {
                        style.bg(active_bg)
                    } else {
                        style.bg(hover_bg)
                    }
                })
                .active(move |style| style.bg(active_press_bg))
                .a11y(
                    app,
                    cx,
                    item_key,
                    Role::Button,
                    item_aria,
                    A11yState::Selected(is_selected),
                )
                .aria_description(count_label.clone())
                .a11y_activate(cx, move |app, _, cx| {
                    app.sidebar_playlists_scroll.scroll_to_item(index);
                    app.open_playlist(playlist_id.clone(), cx);
                })
                .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                    if app.ime_is_composing(window, cx) {
                        return;
                    }
                    let Some(movement) = sidebar_focus_action_for_key(
                        &event.keystroke.key,
                        &event.keystroke.modifiers,
                    ) else {
                        return;
                    };
                    let Some(target) = sidebar_focus_target(
                        Some(index),
                        playlist_ids_for_keys.len(),
                        movement,
                    ) else {
                        return;
                    };
                    window.prevent_default();
                    cx.stop_propagation();
                    app.sidebar_playlists_scroll.scroll_to_item(target);
                    let handle = app.focus_handle(
                        FocusKey::scoped(
                            "sidebar.playlist",
                            playlist_ids_for_keys[target].clone(),
                        ),
                        cx,
                    );
                    window.focus(&handle, cx);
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
        .track_scroll(&app.sidebar_playlists_scroll)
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
            .child(view_all_button)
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
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(2.0))
                            .child(view_all_button)
                            .child(new_playlist_button),
                    )
            )
            .child(playlist_list)
    };

    let total_count = app.state.library.visible_tracks().len();
    let local_count = app
        .state
        .library
        .visible_tracks()
        .into_iter()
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
                    .when(local_active, |el| el.bg(accent_soft))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .a11y(
                        app,
                        cx,
                        FocusKey::named("sidebar.local"),
                        Role::Button,
                        local_label,
                        A11yState::Selected(local_active),
                    )
                    .aria_description(used_of.clone())
                    .a11y_activate(cx, |app, _, cx| app.navigate(Route::Local, cx))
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
                    .when(settings_active, |el| el.bg(accent_soft))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .a11y(
                        app,
                        cx,
                        FocusKey::named("sidebar.settings"),
                        Role::Button,
                        settings_label,
                        A11yState::Selected(settings_active),
                    )
                    .a11y_activate(cx, |app, _, cx| app.navigate(Route::Settings, cx))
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
                    .a11y(
                        app,
                        cx,
                        FocusKey::named("sidebar.local"),
                        Role::Button,
                        local_label,
                        A11yState::Selected(local_active),
                    )
                    .aria_description(used_of.clone())
                    .a11y_activate(cx, |app, _, cx| app.navigate(Route::Local, cx))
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
                    .when(settings_active, |el| el.bg(active_bg))
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_press_bg))
                    .a11y(
                        app,
                        cx,
                        FocusKey::named("sidebar.settings"),
                        Role::Button,
                        settings_label,
                        A11yState::Selected(settings_active),
                    )
                    .a11y_activate(cx, |app, _, cx| app.navigate(Route::Settings, cx))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_focus_target_handles_empty_and_single_lists() {
        assert_eq!(sidebar_focus_target(None, 0, SidebarFocusMove::Next), None);
        assert_eq!(sidebar_focus_target(Some(0), 0, SidebarFocusMove::Previous), None);
        assert_eq!(sidebar_focus_target(None, 1, SidebarFocusMove::Next), Some(0));
        assert_eq!(sidebar_focus_target(Some(0), 1, SidebarFocusMove::Previous), Some(0));
        assert_eq!(sidebar_focus_target(Some(0), 1, SidebarFocusMove::First), Some(0));
        assert_eq!(sidebar_focus_target(Some(0), 1, SidebarFocusMove::Last), Some(0));
    }

    #[test]
    fn sidebar_focus_target_wraps_and_clamps() {
        assert_eq!(sidebar_focus_target(Some(0), 4, SidebarFocusMove::Previous), Some(3));
        assert_eq!(sidebar_focus_target(Some(3), 4, SidebarFocusMove::Next), Some(0));
        assert_eq!(sidebar_focus_target(None, 4, SidebarFocusMove::Previous), Some(3));
        assert_eq!(sidebar_focus_target(None, 4, SidebarFocusMove::Next), Some(0));
        assert_eq!(sidebar_focus_target(Some(9), 4, SidebarFocusMove::Next), Some(0));
        assert_eq!(sidebar_focus_target(Some(9), 4, SidebarFocusMove::Previous), Some(3));
        assert_eq!(sidebar_focus_target(Some(2), 4, SidebarFocusMove::First), Some(0));
        assert_eq!(sidebar_focus_target(Some(2), 4, SidebarFocusMove::Last), Some(3));
    }

    #[test]
    fn sidebar_focus_action_maps_unmodified_arrow_keys_only() {
        let plain = Modifiers::default();
        assert_eq!(
            sidebar_focus_action_for_key("down", &plain),
            Some(SidebarFocusMove::Next)
        );
        assert_eq!(
            sidebar_focus_action_for_key("home", &plain),
            Some(SidebarFocusMove::First)
        );
        assert_eq!(sidebar_focus_action_for_key("tab", &plain), None);
        let mut ctrl = Modifiers::default();
        ctrl.control = true;
        assert_eq!(sidebar_focus_action_for_key("down", &ctrl), None);
    }
}
