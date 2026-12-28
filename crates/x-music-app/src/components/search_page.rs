use gpui::{
    Context, Div, ElementId, KeyDownEvent, Role, SharedString, Stateful, Window, div, prelude::*,
    px,
};
use x_music_core::{Playlist, Route, SearchFilter, Track};
use x_music_i18n::{
    Locale, MessageKey, Region, format_media_duration, format_number, format_playlist_count,
    format_result_count, format_track_count, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::{OnlineSearchStatus, XMusicApp},
    components::{
        A11yState, AccessibleControl, row_play_requested,
        pages::{self, TrackPlayContext},
    },
    icons,
    theme::Theme,
};

fn search_filter_name(filter: SearchFilter) -> &'static str {
    match filter {
        SearchFilter::All => "all",
        SearchFilter::Playlists => "playlists",
        SearchFilter::Tracks => "tracks",
    }
}

fn search_filter_focus_key(filter: SearchFilter) -> FocusKey {
    FocusKey::scoped("search.filter", search_filter_name(filter))
}

fn search_filter_step(current: usize, key: &str, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let current = current.min(count - 1);
    match key {
        "right" | "down" => Some((current + 1) % count),
        "left" | "up" => Some((current + count - 1) % count),
        "home" => Some(0),
        "end" => Some(count - 1),
        _ => None,
    }
}

fn segmented_pill(
    id: impl Into<ElementId>,
    key: FocusKey,
    label: impl Into<SharedString>,
    count: Option<String>,
    selected: bool,
    theme: &Theme,
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let bg = if selected { theme.accent_soft } else { theme.panel };
    let border = if selected {
        theme.accent_border
    } else {
        theme.border
    };
    let color = if selected {
        theme.accent
    } else {
        theme.text_muted
    };
    let dot_color = if selected {
        theme.accent
    } else {
        theme.text_faint
    };
    let count_color = if selected {
        theme.accent
    } else {
        theme.text_tertiary
    };
    let hover_bg = if selected {
        theme.accent_soft
    } else {
        theme.panel_hover
    };
    let hover_border = if selected {
        theme.accent_border
    } else {
        theme.border_strong
    };
    let active_bg = theme.panel_active;
    let radius = theme.radius_md;
    let font = theme.ui_font(600.0);
    let mono = theme.mono_font(500.0);
    let mut pill = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(34.0))
        .px(px(12.0))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.0))
        .font(font)
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .child(
            div()
                .flex_none()
                .size(px(5.0))
                .rounded_full()
                .bg(dot_color),
        )
        .child(label.clone());
    if let Some(count) = count {
        pill = pill.child(
            div()
                .text_size(px(11.0))
                .font(mono)
                .text_color(count_color)
                .child(count),
        );
    }
    pill.a11y(app, cx, key, Role::Tab, label, A11yState::Selected(selected))
}

fn heading_block(theme: &Theme, title: String, summary: String, title_size: f32) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w(px(250.0))
        .items_start()
        .gap(px(14.0))
        .child(
            div()
                .flex_none()
                .w(px(3.0))
                .h(px((title_size * 1.1).max(34.0)))
                .mt(px(4.0))
                .rounded_full()
                .bg(theme.accent_gradient()),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.0))
                        .line_clamp(2)
                        .text_size(px(title_size))
                        .line_height(px(title_size * 1.14))
                        .font(theme.display_font(700.0))
                        .text_color(theme.text)
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(680.0))
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(theme.text_muted)
                        .child(summary),
                ),
        )
}

fn section_header(
    theme: &Theme,
    title: String,
    meta: Option<String>,
    hint: Option<String>,
    action: Option<Stateful<Div>>,
) -> Div {
    let mut left = div()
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
    if let Some(hint) = hint {
        left = left.child(
            div()
                .pl(px(12.0))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.text_muted)
                .child(hint),
        );
    }

    let mut right: Option<Div> = None;
    if let Some(meta) = meta {
        right = Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_tertiary)
                        .child(meta),
                ),
        );
    }
    if let Some(action) = action {
        right = Some(match right {
            Some(row) => row.child(action),
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(10.0))
                .child(action),
        });
    }

    let mut row = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_end()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .child(left);
    if let Some(right) = right {
        row = row.child(right);
    }
    row
}

fn filter_tray(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    region: Region,
    active: SearchFilter,
    counts: [usize; 3],
    result_badge: Option<String>,
    cx: &mut Context<XMusicApp>,
) -> Div {
    let filters = [
        SearchFilter::All,
        SearchFilter::Playlists,
        SearchFilter::Tracks,
    ];
    let ids = [
        "search-filter-all",
        "search-filter-playlists",
        "search-filter-tracks",
    ];
    let mut pills = div()
        .id("search-filter-tabs")
        .role(Role::TabList)
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(6.0));
    for (index, filter) in filters.into_iter().enumerate() {
        let pill = segmented_pill(
            ids[index],
            search_filter_focus_key(filter),
            tr(locale, XMusicApp::search_filter_label(filter)),
            Some(format_number(region, counts[index] as u64)),
            filter == active,
            theme,
            app,
            cx,
        )
        .a11y_activate(cx, move |app, _, cx| app.set_search_filter(filter, cx))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx)
                || event.keystroke.modifiers.control
                || event.keystroke.modifiers.alt
                || event.keystroke.modifiers.platform
                || event.keystroke.modifiers.function
            {
                return;
            }
            let Some(next_index) = search_filter_step(index, &event.keystroke.key, filters.len())
            else {
                return;
            };
            let next_filter = filters[next_index];
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(search_filter_focus_key(next_filter), cx);
            window.focus(&next_handle, cx);
            app.set_search_filter(next_filter, cx);
        }));
        pills = pills.child(pill);
    }

    let mut trailing = div().flex().flex_none().items_center().gap(px(10.0));
    trailing = trailing.child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .px(px(4.0))
            .text_size(px(11.0))
            .font(theme.ui_font(520.0))
            .text_color(theme.text_tertiary)
            .whitespace_nowrap()
            .child(icons::icon(icons::SLIDERS, 12.0, theme.text_tertiary))
            .child(tr(locale, MessageKey::SearchSortRelevance)),
    );
    if let Some(label) = result_badge {
        trailing = trailing.child(pages::pill_badge(
            label,
            true,
            Some(icons::SEARCH),
            theme,
        ));
    }

    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(px(10.0))
        .p(px(8.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.card_backdrop())
        .child(pills)
        .child(trailing)
}

fn new_playlist_button(
    id: &'static str,
    theme: &Theme,
    locale: Locale,
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    pages::primary_button(
        id,
        tr(locale, MessageKey::SearchCreatePlaylist),
        Some(icons::PLUS),
        theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::scoped("search.create-playlist", id),
        Role::Button,
        tr(locale, MessageKey::SearchCreatePlaylist),
        A11yState::None,
    )
    .a11y_activate(cx, |app, window, cx| {
        app.open_create_playlist(window, cx);
    })
}

fn clear_search_button(
    id: &'static str,
    theme: &Theme,
    locale: Locale,
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    pages::secondary_button(
        id,
        tr(locale, MessageKey::SearchClearQuery),
        Some(icons::CLOSE),
        theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::scoped("search.clear", id),
        Role::Button,
        tr(locale, MessageKey::SearchClearQuery),
        A11yState::None,
    )
    .a11y_activate(cx, |app, window, cx| {
        app.clear_search(window, cx);
    })
}

fn render_queryless_all(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    content_w: f32,
    playlists: &[Playlist],
    library_tracks: &[Track],
    recent: &[Track],
    favorites: &[Track],
) -> Div {
    if playlists.is_empty() && library_tracks.is_empty() && recent.is_empty() && favorites.is_empty()
    {
        let create = new_playlist_button("search-empty-library-create", theme, locale, app, cx);
        return pages::empty_panel(
            theme,
            icons::SEARCH,
            Some(tr(locale, MessageKey::SearchTitleEmpty).to_owned()),
            tr(locale, MessageKey::SidebarCreatePlaylistHint).to_owned(),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_wrap()
                .gap(px(8.0))
                .mt(px(6.0))
                .child(create),
        );
    }

    let mut column = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(24.0));

    if !playlists.is_empty() {
        let view_all = pages::quiet_button(
            "search-empty-all-playlists",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("search.empty_all.playlists.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| {
            app.set_search_filter(SearchFilter::Playlists, cx);
        });
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    theme,
                    tr(locale, MessageKey::SidebarPlaylists).to_owned(),
                    Some(format_playlist_count(locale, playlists.len())),
                    None,
                    Some(view_all),
                ))
                .child(pages::playlist_grid(
                    app,
                    cx,
                    playlists,
                    "search-empty",
                    content_w,
                )),
        );
    }

    if !recent.is_empty() {
        let view_all = pages::quiet_button(
            "search-empty-all-recent",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("search.empty_all.recent.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Recent, cx));
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_header(
                    theme,
                    tr(locale, MessageKey::RecentTitle).to_owned(),
                    Some(format_track_count(locale, recent.len())),
                    None,
                    Some(view_all),
                ))
                .child(pages::track_table(
                    app,
                    cx,
                    "search-empty-recent",
                    recent,
                    TrackPlayContext::Standalone,
                    content_w,
                )),
        );
    }

    if !favorites.is_empty() {
        let view_all = pages::quiet_button(
            "search-empty-all-favorites",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("search.empty_all.favorites.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Favorites, cx));
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_header(
                    theme,
                    tr(locale, MessageKey::FavoritesTitle).to_owned(),
                    Some(format_track_count(locale, favorites.len())),
                    None,
                    Some(view_all),
                ))
                .child(pages::track_table(
                    app,
                    cx,
                    "search-empty-favorites",
                    favorites,
                    TrackPlayContext::Standalone,
                    content_w,
                )),
        );
    }

    if recent.is_empty() && favorites.is_empty() && !library_tracks.is_empty() {
        let preview: Vec<Track> = library_tracks.iter().take(6).cloned().collect();
        let view_all = pages::quiet_button(
            "search-empty-all-tracks",
            tr(locale, MessageKey::CommonViewAll),
            None,
            Some(icons::CHEV_RIGHT),
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("search.empty_all.tracks.view_all"),
            Role::Button,
            tr(locale, MessageKey::CommonViewAll),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| {
            app.set_search_filter(SearchFilter::Tracks, cx);
        });
        column = column.child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_header(
                    theme,
                    tr(locale, MessageKey::LibraryAllTracks).to_owned(),
                    Some(format_track_count(locale, library_tracks.len())),
                    None,
                    Some(view_all),
                ))
                .child(pages::track_table(
                    app,
                    cx,
                    "search-empty-library",
                    &preview,
                    TrackPlayContext::Standalone,
                    content_w,
                )),
        );
    }

    column
}

fn render_queryless_playlists(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    content_w: f32,
    playlists: &[Playlist],
) -> Div {
    if playlists.is_empty() {
        let create = new_playlist_button("search-empty-playlists-create", theme, locale, app, cx);
        return pages::empty_panel(
            theme,
            icons::DISC,
            Some(tr(locale, MessageKey::SidebarPlaylists).to_owned()),
            tr(locale, MessageKey::SidebarCreatePlaylistHint).to_owned(),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_wrap()
                .gap(px(8.0))
                .mt(px(6.0))
                .child(create),
        );
    }
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_header(
            theme,
            tr(locale, MessageKey::SidebarPlaylists).to_owned(),
            Some(format_playlist_count(locale, playlists.len())),
            None,
            None,
        ))
        .child(pages::playlist_grid(
            app,
            cx,
            playlists,
            "search-browse-playlists",
            content_w,
        ))
}

fn render_queryless_tracks(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    content_w: f32,
    library_tracks: &[Track],
) -> Div {
    if library_tracks.is_empty() {
        return pages::empty_panel(
            theme,
            icons::LIBRARY,
            Some(tr(locale, MessageKey::LibraryAllTracks).to_owned()),
            tr(locale, MessageKey::LibrarySubtitle).to_owned(),
        );
    }
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(section_header(
            theme,
            tr(locale, MessageKey::LibraryAllTracks).to_owned(),
            Some(format_track_count(locale, library_tracks.len())),
            None,
            None,
        ))
        .child(pages::track_table(
            app,
            cx,
            "search-browse-tracks",
            library_tracks,
            TrackPlayContext::Standalone,
            content_w,
        ))
}

fn no_results_panel(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    cx: &mut Context<XMusicApp>,
) -> Div {
    let create = new_playlist_button("search-no-results-create", theme, locale, app, cx);
    let discover = pages::secondary_button(
        "search-no-results-discover",
        tr(locale, MessageKey::NavDiscover),
        Some(icons::COMPASS),
        theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("search.no_results.discover"),
        Role::Button,
        tr(locale, MessageKey::NavDiscover),
        A11yState::None,
    )
    .a11y_activate(cx, |app, _, cx| app.navigate(Route::Discover, cx));
    let clear = clear_search_button("search-no-results-clear", theme, locale, app, cx);
    pages::empty_panel(
        theme,
        icons::SEARCH,
        Some(tr(locale, MessageKey::SearchNoResultsTitle).to_owned()),
        tr(locale, MessageKey::SearchNoResultsBody).to_owned(),
    )
    .child(
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_wrap()
            .gap(px(8.0))
            .mt(px(6.0))
            .child(create)
            .child(discover)
            .child(clear),
    )
}

fn filtered_empty_panel(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    icon_data: &'static [u8],
    total_matches: usize,
    cx: &mut Context<XMusicApp>,
) -> Div {
    let mut actions = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_wrap()
        .gap(px(8.0))
        .mt(px(6.0));
    if total_matches > 0 {
        actions = actions.child(
            pages::secondary_button(
                "search-filter-empty-show-all",
                tr(locale, MessageKey::SearchFilterAll),
                None,
                theme,
            )
            .a11y(
                app,
                cx,
                FocusKey::named("search.filtered_empty.show_all"),
                Role::Button,
                tr(locale, MessageKey::SearchFilterAll),
                A11yState::None,
            )
            .a11y_activate(cx, |app, _, cx| {
                app.set_search_filter(SearchFilter::All, cx);
            }),
        );
    }
    actions = actions.child(clear_search_button(
        "search-filter-empty-clear",
        theme,
        locale,
        app,
        cx,
    ));
    pages::empty_panel(
        theme,
        icon_data,
        Some(tr(locale, MessageKey::SearchNoResultsTitle).to_owned()),
        tr(locale, MessageKey::SearchNoResultsBody).to_owned(),
    )
    .child(actions)
}

fn online_status_panel(theme: &Theme, text: String) -> Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .child(icons::icon(icons::DISC, 16.0, theme.accent))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(12.5))
                .line_height(px(18.0))
                .text_color(theme.text_muted)
                .child(text),
        )
}

fn render_online_results_section(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
) -> Option<Div> {
    if !app.has_enabled_online_provider() {
        return None;
    }
    let status = app.online_status().clone();
    match status {
        OnlineSearchStatus::Idle => None,
        OnlineSearchStatus::Loading => Some(online_status_panel(
            theme,
            tr(locale, MessageKey::SearchOnlineLoading).to_owned(),
        )),
        OnlineSearchStatus::Failed(message) => {
            let text = trf(
                locale,
                MessageKey::SearchOnlineFailed,
                &[("message", message.as_str())],
            );
            let retry = pages::secondary_button(
                "search-online-retry",
                tr(locale, MessageKey::SearchOnlineRetry),
                None,
                theme,
            )
            .a11y(
                app,
                cx,
                FocusKey::named("search.online.retry"),
                Role::Button,
                tr(locale, MessageKey::SearchOnlineRetry),
                A11yState::None,
            )
            .a11y_activate(cx, |app, _, cx| app.retry_online_search(cx));
            Some(online_status_panel(theme, text).child(retry))
        }
        OnlineSearchStatus::Loaded => {
            let results: Vec<_> = app.online_results().to_vec();
            let count = format_track_count(locale, results.len());
            let section_title = tr(locale, MessageKey::SearchOnlineSection).to_owned();
            if results.is_empty() {
                return Some(
                    div()
                        .w_full()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(section_header(theme, section_title, Some(count), None, None))
                        .child(online_status_panel(
                            theme,
                            tr(locale, MessageKey::SearchOnlineEmpty).to_owned(),
                        )),
                );
            }
            let mut list = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(6.0));
            for (index, item) in results.iter().enumerate() {
                let title = item.track.title.trim().to_owned();
                let artist = item.track.artist.trim().to_owned();
                let album = item.track.album.trim().to_owned();
                let meta_text = match (artist.is_empty(), album.is_empty()) {
                    (false, false) => trf(
                        locale,
                        MessageKey::CombinedArtistAlbum,
                        &[("artist", artist.as_str()), ("album", album.as_str())],
                    ),
                    (false, true) => artist,
                    (true, false) => album,
                    (true, true) => String::new(),
                };
                let duration = format_media_duration(
                    u32::try_from(item.track.duration_ms).unwrap_or(u32::MAX),
                );
                let loading = app.online_result_loading(index);
                let active = app.online_result_active(index);
                let row_border = if active || loading {
                    theme.accent_border
                } else {
                    theme.border
                };
                let row_bg = if active {
                    theme.accent_soft
                } else {
                    theme.panel
                };
                let hover_bg = if active {
                    theme.accent_soft
                } else {
                    theme.panel_hover
                };
                let hover_border = theme.accent_border;
                let active_bg = theme.panel_active;
                let icon_data = if loading {
                    icons::DISC
                } else if active {
                    icons::PAUSE
                } else {
                    icons::PLAY
                };
                let icon_color = if active || loading {
                    theme.accent
                } else {
                    theme.text_muted
                };
                let play_label = trf(
                    locale,
                    MessageKey::SearchOnlinePlay,
                    &[("title", title.as_str())],
                );
                let trailing = if loading {
                    Some(tr(locale, MessageKey::PlayerOnlinePreparing).to_owned())
                } else if item.track.duration_ms > 0 {
                    Some(duration)
                } else {
                    None
                };
                let focus_key = FocusKey::scoped("search.online.result", index.to_string());
                let focus_key_for_click = focus_key.clone();
                let element_id = format!("search-online-row-{index}");
                let mut row = div()
                    .id(element_id)
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .p(px(10.0))
                    .rounded(px(theme.radius_md))
                    .border_1()
                    .border_color(row_border)
                    .bg(row_bg)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover_bg).border_color(hover_border))
                    .active(move |style| style.bg(active_bg))
                    .a11y(
                        app,
                        cx,
                        focus_key,
                        Role::Button,
                        play_label,
                        A11yState::None,
                    )
                    .a11y_activate_row(cx, move |app, window, cx, _modifiers, click_count| {
                        if click_count == Some(1) {
                            let handle = app.focus_handle(focus_key_for_click.clone(), cx);
                            window.focus(&handle, cx);
                            return;
                        }
                        if !row_play_requested(click_count) {
                            return;
                        }
                        if click_count.is_some()
                            && app.online_result_active(index)
                            && app.is_playing()
                        {
                            return;
                        }
                        app.play_online_result(index, cx);
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(34.0))
                            .rounded(px(theme.radius_sm))
                            .border_1()
                            .border_color(row_border)
                            .bg(theme.panel)
                            .child(icons::icon(icon_data, 14.0, icon_color)),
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
                                    .truncate()
                                    .text_size(px(12.5))
                                    .line_height(px(17.0))
                                    .font(theme.ui_font(600.0))
                                    .text_color(theme.text)
                                    .child(title),
                            )
                            .when(!meta_text.is_empty(), |column| {
                                column.child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.5))
                                        .line_height(px(16.0))
                                        .text_color(theme.text_muted)
                                        .child(meta_text),
                                )
                            }),
                    );
                if let Some(text) = trailing {
                    let color = if loading {
                        theme.accent
                    } else {
                        theme.text_tertiary
                    };
                    let font = if loading {
                        theme.ui_font(500.0)
                    } else {
                        theme.mono_font(500.0)
                    };
                    row = row.child(
                        div()
                            .flex_none()
                            .max_w(px(160.0))
                            .truncate()
                            .text_size(px(11.0))
                            .font(font)
                            .text_color(color)
                            .child(text),
                    );
                }
                list = list.child(row);
            }
            Some(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(section_header(theme, section_title, Some(count), None, None))
                    .child(list),
            )
        }
    }
}

fn render_results_body(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    content_w: f32,
    active_filter: SearchFilter,
    matched_playlists: &[Playlist],
    matched_tracks: &[Track],
    total_matches: usize,
) -> Div {
    if total_matches == 0 {
        return no_results_panel(app, theme, locale, cx);
    }

    match active_filter {
        SearchFilter::All => {
            let mut column = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(24.0));
            if !matched_playlists.is_empty() {
                let preview: Vec<Playlist> = matched_playlists.iter().take(4).cloned().collect();
                let view_all = pages::quiet_button(
                    "search-all-playlists-view",
                    tr(locale, MessageKey::CommonViewAll),
                    None,
                    Some(icons::CHEV_RIGHT),
                    theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::named("search.results.playlists.view_all"),
                    Role::Button,
                    tr(locale, MessageKey::CommonViewAll),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| {
                    app.set_search_filter(SearchFilter::Playlists, cx);
                });
                column = column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(section_header(
                            theme,
                            tr(locale, MessageKey::SearchMatchedPlaylists).to_owned(),
                            Some(format_playlist_count(locale, matched_playlists.len())),
                            Some(tr(locale, MessageKey::SearchMatchedPlaylistsHint).to_owned()),
                            Some(view_all),
                        ))
                        .child(pages::playlist_grid(
                            app,
                            cx,
                            &preview,
                            "search-all-playlists",
                            content_w,
                        )),
                );
            }
            if !matched_tracks.is_empty() {
                let preview: Vec<Track> = matched_tracks.iter().take(5).cloned().collect();
                let view_all = pages::quiet_button(
                    "search-all-tracks-view",
                    tr(locale, MessageKey::CommonViewAll),
                    None,
                    Some(icons::CHEV_RIGHT),
                    theme,
                )
                .a11y(
                    app,
                    cx,
                    FocusKey::named("search.results.tracks.view_all"),
                    Role::Button,
                    tr(locale, MessageKey::CommonViewAll),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| {
                    app.set_search_filter(SearchFilter::Tracks, cx);
                });
                column = column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(section_header(
                            theme,
                            tr(locale, MessageKey::SearchMatchedTracks).to_owned(),
                            Some(format_track_count(locale, matched_tracks.len())),
                            None,
                            Some(view_all),
                        ))
                        .child(pages::track_table(
                            app,
                            cx,
                            "search-all-tracks",
                            &preview,
                            TrackPlayContext::Standalone,
                            content_w,
                        )),
                );
            }
            column
        }
        SearchFilter::Playlists => {
            if matched_playlists.is_empty() {
                filtered_empty_panel(app, theme, locale, icons::DISC, total_matches, cx)
            } else {
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(section_header(
                        theme,
                        tr(locale, MessageKey::SearchMatchedPlaylists).to_owned(),
                        Some(format_playlist_count(locale, matched_playlists.len())),
                        Some(tr(locale, MessageKey::SearchMatchedPlaylistsHint).to_owned()),
                        None,
                    ))
                    .child(pages::playlist_grid(
                        app,
                        cx,
                        matched_playlists,
                        "search-playlists",
                        content_w,
                    ))
            }
        }
        SearchFilter::Tracks => {
            if matched_tracks.is_empty() {
                filtered_empty_panel(app, theme, locale, icons::LIBRARY, total_matches, cx)
            } else {
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(section_header(
                        theme,
                        tr(locale, MessageKey::SearchMatchedTracks).to_owned(),
                        Some(format_track_count(locale, matched_tracks.len())),
                        None,
                        None,
                    ))
                    .child(pages::track_table(
                        app,
                        cx,
                        "search-tracks",
                        matched_tracks,
                        TrackPlayContext::Standalone,
                        content_w,
                    ))
            }
        }
    }
}

/// Search page: query-aware results across playlists and tracks, with
/// segmented filters and an honest library overview when the query is empty.
pub fn render(
    app: &mut XMusicApp,
    window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let region = app.region();
    let metrics = app.metrics();
    let content_w = pages::content_width(app);
    let active_filter = app.search_filter;
    let raw_query = app.query.clone();
    let trimmed = raw_query.trim().to_owned();
    let has_query = !trimmed.is_empty();

    let all_playlists: Vec<Playlist> = app
        .visible_playlists()
        .into_iter()
        .cloned()
        .collect();
    let library_tracks: Vec<Track> = app
        .state
        .library
        .visible_tracks()
        .into_iter()
        .cloned()
        .collect();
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

    let (matched_playlists, matched_tracks, matched_playlist_total, matched_track_total) =
        if has_query {
            let base = app.search_results();
            let playlists: Vec<Playlist> = base
                .playlist_ids
                .iter()
                .filter_map(|id| app.state.playlist(id).cloned())
                .collect();
            let tracks: Vec<Track> = base
                .track_ids
                .iter()
                .filter_map(|id| app.state.library.track(*id).cloned())
                .collect();
            let playlist_total = playlists.len();
            let track_total = tracks.len();
            let (visible_playlists, visible_tracks) = match active_filter {
                SearchFilter::All => (playlists, tracks),
                SearchFilter::Playlists => (playlists, Vec::new()),
                SearchFilter::Tracks => (Vec::new(), tracks),
            };
            (visible_playlists, visible_tracks, playlist_total, track_total)
        } else {
            (Vec::new(), Vec::new(), 0, 0)
        };

    let total_matches = matched_playlist_total + matched_track_total;
    let title = if has_query {
        trf(
            locale,
            MessageKey::SearchTitle,
            &[("query", trimmed.as_str())],
        )
    } else {
        tr(locale, MessageKey::SearchTitleEmpty).to_owned()
    };
    let summary = if has_query {
        trf(
            locale,
            MessageKey::SearchSummary,
            &[
                (
                    "tracks",
                    &format_number(region, matched_track_total as u64),
                ),
                (
                    "playlists",
                    &format_number(region, matched_playlist_total as u64),
                ),
            ],
        )
    } else {
        trf(
            locale,
            MessageKey::SearchSummaryEmpty,
            &[
                ("tracks", &format_number(region, library_tracks.len() as u64)),
                (
                    "playlists",
                    &format_number(region, all_playlists.len() as u64),
                ),
            ],
        )
    };
    let title_size = if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
        34.0
    } else {
        30.0
    };

    let mut header_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .flex_wrap();
    if !raw_query.is_empty() {
        header_actions = header_actions.child(clear_search_button(
            "search-header-clear",
            &theme,
            locale,
            app,
            cx,
        ));
    }
    header_actions = header_actions.child(new_playlist_button(
        "search-header-create",
        &theme,
        locale,
        app,
        cx,
    ));
    let header = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_end()
        .justify_between()
        .gap(px(18.0))
        .flex_wrap()
        .child(heading_block(&theme, title, summary, title_size))
        .child(header_actions);

    let counts = if has_query {
        [
            total_matches,
            matched_playlist_total,
            matched_track_total,
        ]
    } else {
        [
            all_playlists.len() + library_tracks.len(),
            all_playlists.len(),
            library_tracks.len(),
        ]
    };
    let result_badge = if has_query {
        Some(format_result_count(locale, total_matches))
    } else {
        None
    };
    let tray = filter_tray(
        app,
        &theme,
        locale,
        region,
        active_filter,
        counts,
        result_badge,
        cx,
    );

    let online_section = if has_query && active_filter != SearchFilter::Playlists {
        render_online_results_section(app, cx, &theme, locale)
    } else {
        None
    };
    let body = if has_query {
        if total_matches == 0 && online_section.is_some() {
            None
        } else {
            Some(render_results_body(
                app,
                cx,
                &theme,
                locale,
                content_w,
                active_filter,
                &matched_playlists,
                &matched_tracks,
                total_matches,
            ))
        }
    } else {
        Some(match active_filter {
            SearchFilter::All => render_queryless_all(
                app,
                cx,
                &theme,
                locale,
                content_w,
                &all_playlists,
                &library_tracks,
                &recent,
                &favorites,
            ),
            SearchFilter::Playlists => render_queryless_playlists(
                app,
                cx,
                &theme,
                locale,
                content_w,
                &all_playlists,
            ),
            SearchFilter::Tracks => render_queryless_tracks(
                app,
                cx,
                &theme,
                locale,
                content_w,
                &library_tracks,
            ),
        })
    };

    let mut root = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header)
        .child(tray);
    if let Some(body) = body {
        root = root.child(body);
    }
    if let Some(online_section) = online_section {
        root = root.child(online_section);
    }

    if has_query && total_matches == 0 && !all_playlists.is_empty() {
        let suggestions: Vec<Playlist> = all_playlists.iter().take(4).cloned().collect();
        root = root.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    &theme,
                    tr(locale, MessageKey::SidebarPlaylists).to_owned(),
                    Some(format_playlist_count(locale, suggestions.len())),
                    None,
                    None,
                ))
                .child(pages::playlist_grid(
                    app,
                    cx,
                    &suggestions,
                    "search-recommended",
                    content_w,
                )),
        );
    }

    let _ = window;
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filter_step_moves_in_both_axes_and_wraps() {
        assert_eq!(search_filter_step(0, "right", 3), Some(1));
        assert_eq!(search_filter_step(1, "right", 3), Some(2));
        assert_eq!(search_filter_step(2, "right", 3), Some(0));
        assert_eq!(search_filter_step(0, "left", 3), Some(2));
        assert_eq!(search_filter_step(0, "down", 3), Some(1));
        assert_eq!(search_filter_step(1, "up", 3), Some(0));
        assert_eq!(search_filter_step(0, "up", 3), Some(2));
    }

    #[test]
    fn search_filter_step_handles_home_end_and_invalid_input() {
        assert_eq!(search_filter_step(2, "home", 3), Some(0));
        assert_eq!(search_filter_step(0, "end", 3), Some(2));
        assert_eq!(search_filter_step(1, "tab", 3), None);
        assert_eq!(search_filter_step(0, "right", 0), None);
        assert_eq!(search_filter_step(9, "left", 3), Some(1));
        assert_eq!(search_filter_step(0, "right", 1), Some(0));
    }

    #[test]
    fn search_filter_focus_keys_are_stable_and_distinct() {
        let all = search_filter_focus_key(SearchFilter::All);
        let playlists = search_filter_focus_key(SearchFilter::Playlists);
        let tracks = search_filter_focus_key(SearchFilter::Tracks);

        assert_eq!(all, FocusKey::scoped("search.filter", "all"));
        assert_eq!(
            playlists,
            FocusKey::scoped("search.filter", "playlists")
        );
        assert_eq!(tracks, FocusKey::scoped("search.filter", "tracks"));
        assert_ne!(all, playlists);
        assert_ne!(playlists, tracks);
        assert_ne!(all, tracks);
    }
}
