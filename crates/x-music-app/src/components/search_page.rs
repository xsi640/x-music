use gpui::{
    Context, Div, ElementId, KeyDownEvent, MouseButton, MouseDownEvent, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use x_music_core::{Playlist, Route, SearchFilter, Track};
use x_music_i18n::{
    Locale, MessageKey, Region, format_media_duration, format_number, format_playlist_count,
    format_track_count, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::{OnlineSearchStatus, SearchSource, XMusicApp},
    components::{
        A11yState, AccessibleControl, row_play_requested, spinner_icon, text_tooltip,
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

fn search_source_name(source: SearchSource) -> &'static str {
    match source {
        SearchSource::Local => "local",
        SearchSource::Online => "online",
    }
}

fn search_source_focus_key(source: SearchSource) -> FocusKey {
    FocusKey::scoped("search.source", search_source_name(source))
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

fn source_tabs(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    region: Region,
    active: SearchSource,
    local_count: usize,
    online_count: Option<usize>,
    cx: &mut Context<XMusicApp>,
) -> Div {
    let sources = SearchSource::ALL;
    let ids = ["search-source-online", "search-source-local"];
    let mut pills = div()
        .id("search-source-tabs")
        .role(Role::TabList)
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(6.0));
    for (index, source) in sources.into_iter().enumerate() {
        let label = match source {
            SearchSource::Local => tr(locale, MessageKey::SearchSourceLocal),
            SearchSource::Online => tr(locale, MessageKey::SearchSourceOnline),
        };
        let count = match source {
            SearchSource::Local => Some(format_number(region, local_count as u64)),
            SearchSource::Online => {
                online_count.map(|count| format_number(region, count as u64))
            }
        };
        let pill = segmented_pill(
            ids[index],
            search_source_focus_key(source),
            label,
            count,
            source == active,
            theme,
            app,
            cx,
        )
        .a11y_activate(cx, move |app, _, cx| app.set_search_source(source, cx))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx)
                || event.keystroke.modifiers.control
                || event.keystroke.modifiers.alt
                || event.keystroke.modifiers.platform
                || event.keystroke.modifiers.function
            {
                return;
            }
            let Some(next_index) =
                search_filter_step(index, &event.keystroke.key, sources.len())
            else {
                return;
            };
            let next_source = sources[next_index];
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(search_source_focus_key(next_source), cx);
            window.focus(&next_handle, cx);
            app.set_search_source(next_source, cx);
        }));
        pills = pills.child(pill);
    }

    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .flex_wrap()
        .child(pills)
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

fn status_panel(theme: &Theme, text: String, loading: bool) -> Div {
    let icon: gpui::AnyElement = if loading {
        spinner_icon(16.0, theme.accent).into_any_element()
    } else {
        icons::icon(icons::DISC, 16.0, theme.accent).into_any_element()
    };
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
        .child(icon)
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

fn online_status_panel(theme: &Theme, text: String) -> Div {
    status_panel(theme, text, false)
}

fn online_loading_panel(theme: &Theme, text: String) -> Div {
    status_panel(theme, text, true)
}

fn track_meta_text(locale: Locale, artist: &str, album: &str) -> String {
    match (artist.is_empty(), album.is_empty()) {
        (false, false) => trf(
            locale,
            MessageKey::CombinedArtistAlbum,
            &[("artist", artist), ("album", album)],
        ),
        (false, true) => artist.to_owned(),
        (true, false) => album.to_owned(),
        (true, true) => String::new(),
    }
}

struct SearchRowSpec {
    element_id: String,
    focus_key: FocusKey,
    title: String,
    meta: String,
    trailing: Option<String>,
    a11y_label: String,
    loading: bool,
    active: bool,
    online_add_index: Option<usize>,
}

fn search_track_row(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    spec: SearchRowSpec,
    on_activate: impl Fn(&mut XMusicApp, &mut Window, &mut Context<XMusicApp>, Option<usize>) + 'static,
) -> Stateful<Div> {
    let SearchRowSpec {
        element_id,
        focus_key,
        title,
        meta,
        trailing,
        a11y_label,
        loading,
        active,
        online_add_index,
    } = spec;
    let locale = app.locale();
    let title_for_add = title.clone();
    let add_element_id = format!("{element_id}-add");
    let playing = active && app.is_playing();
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
    } else if playing {
        icons::PAUSE
    } else {
        icons::PLAY
    };
    let icon_color = if active || loading {
        theme.accent
    } else {
        theme.text_muted
    };
    let focus_key_for_click = focus_key.clone();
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
            a11y_label,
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
            on_activate(app, window, cx, click_count);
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
                .child(if loading {
                    spinner_icon(14.0, icon_color).into_any_element()
                } else {
                    icons::icon(icon_data, 14.0, icon_color).into_any_element()
                }),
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
                .when(!meta.is_empty(), |column| {
                    column.child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(theme.text_muted)
                            .child(meta),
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
    if let Some(index) = online_add_index {
        let label = tr(locale, MessageKey::DiscoverAddToPlaylist).to_owned();
        let aria_label = trf(
            locale,
            MessageKey::AddOnlineToPlaylistAria,
            &[("title", title_for_add.as_str())],
        );
        let hover_bg = theme.panel_hover;
        let icon_color = theme.text_muted;
        let add_button = div()
            .id(add_element_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .rounded(px(theme.radius_sm))
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .tooltip(text_tooltip(label, theme))
            .a11y(
                app,
                cx,
                FocusKey::scoped("search.online.add", index.to_string()),
                Role::Button,
                aria_label,
                A11yState::None,
            )
            .a11y_activate(cx, move |app, window, cx| {
                app.open_add_to_playlist_for_online_result(index, window, cx);
            })
            .child(icons::icon(icons::PLUS, 14.0, icon_color));
        row = row.child(add_button);
    }
    row
}

fn local_track_list(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    list_id: &'static str,
    tracks: &[Track],
) -> Div {
    let mut list = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(6.0));
    for track in tracks {
        let track_id = track.id;
        let title = track.title.trim().to_owned();
        let meta = track_meta_text(locale, track.artist.trim(), track.album.trim());
        let active = app.is_track_active(track_id);
        let playing = active && app.is_playing();
        let a11y_label = trf(
            locale,
            if playing {
                MessageKey::A11yPauseTrack
            } else {
                MessageKey::A11yPlayTrack
            },
            &[("title", title.as_str())],
        );
        let trailing = (track.duration_ms > 0).then(|| app.format_time(track.duration_ms));
        let focus_key = FocusKey::scoped(
            "search.local.result",
            format!("{list_id}:{}", track_id.0),
        );
        let element_id = format!("{list_id}-row-{}", track_id.0);
        let row = search_track_row(
            app,
            cx,
            theme,
            SearchRowSpec {
                element_id,
                focus_key,
                title,
                meta,
                trailing,
                a11y_label,
                loading: false,
                active,
                online_add_index: None,
            },
            move |app, _window, cx, click_count| {
                if click_count.is_some() && app.is_track_active(track_id) && app.is_playing() {
                    return;
                }
                if app.is_track_active(track_id) {
                    app.toggle_playback(cx);
                } else {
                    app.play_track(track_id, cx);
                }
            },
        );
        let row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |app, event: &MouseDownEvent, _window, cx| {
                app.open_track_context_menu(track_id, None, event.position, cx);
            }),
        );
        list = list.child(row);
    }
    list
}

fn render_online_results_panel(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
) -> Div {
    if !app.has_enabled_online_provider() {
        let settings = pages::secondary_button(
            "search-online-settings",
            tr(locale, MessageKey::NavSettings),
            None,
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("search.online.settings"),
            Role::Button,
            tr(locale, MessageKey::NavSettings),
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.navigate(Route::Settings, cx));
        return online_status_panel(
            theme,
            tr(locale, MessageKey::SearchOnlineDisabled).to_owned(),
        )
        .child(settings);
    }
    let status = app.online_status().clone();
    match status {
        OnlineSearchStatus::Idle | OnlineSearchStatus::Loading => online_loading_panel(
            theme,
            tr(locale, MessageKey::SearchOnlineLoading).to_owned(),
        ),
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
            online_status_panel(theme, text).child(retry)
        }
        OnlineSearchStatus::Loaded => {
            let results: Vec<_> = app.online_results().to_vec();
            let count = format_track_count(locale, results.len());
            let section_title = tr(locale, MessageKey::SearchOnlineSection).to_owned();
            if results.is_empty() {
                return div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(section_header(theme, section_title, Some(count), None, None))
                    .child(online_status_panel(
                        theme,
                        tr(locale, MessageKey::SearchOnlineEmpty).to_owned(),
                    ));
            }
            let mut list = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(6.0));
            for (index, item) in results.iter().enumerate() {
                let title = item.track.title.trim().to_owned();
                let meta = track_meta_text(
                    locale,
                    item.track.artist.trim(),
                    item.track.album.trim(),
                );
                let loading = app.online_result_loading(index);
                let active = app.online_result_active(index);
                let a11y_label = trf(
                    locale,
                    MessageKey::SearchOnlinePlay,
                    &[("title", title.as_str())],
                );
                let trailing = if loading {
                    Some(tr(locale, MessageKey::PlayerOnlinePreparing).to_owned())
                } else if item.track.duration_ms > 0 {
                    Some(format_media_duration(
                        u32::try_from(item.track.duration_ms).unwrap_or(u32::MAX),
                    ))
                } else {
                    None
                };
                let focus_key = FocusKey::scoped("search.online.result", index.to_string());
                let element_id = format!("search-online-row-{index}");
                let row = search_track_row(
                    app,
                    cx,
                    theme,
                    SearchRowSpec {
                        element_id,
                        focus_key,
                        title,
                        meta,
                        trailing,
                        a11y_label,
                        loading,
                        active,
                        online_add_index: Some(index),
                    },
                    move |app, _window, cx, click_count| {
                        if click_count.is_some()
                            && app.online_result_active(index)
                            && app.is_playing()
                        {
                            return;
                        }
                        app.play_online_result(index, cx);
                    },
                );
                list = list.child(row);
            }
            let mut panel = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_header(theme, section_title, Some(count), None, None))
                .child(list);
            if app.online_has_more() {
                let loading_more = app.online_loading_more();
                let label = tr(
                    locale,
                    if loading_more {
                        MessageKey::SearchOnlineLoadingMore
                    } else {
                        MessageKey::SearchOnlineLoadMore
                    },
                )
                .to_owned();
                let load_more = pages::secondary_button(
                    "search-online-load-more",
                    label,
                    None,
                    theme,
                )
                .when(loading_more, |el| el.opacity(0.65))
                .a11y(
                    app,
                    cx,
                    FocusKey::named("search.online.load_more"),
                    Role::Button,
                    tr(locale, MessageKey::SearchOnlineLoadMore),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, _, cx| app.load_more_online_results(cx));
                panel = panel.child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .pt(px(4.0))
                        .child(load_more),
                );
            }
            panel
        }
    }
}

fn render_local_results_panel(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    tracks: &[Track],
) -> Div {
    let title = tr(locale, MessageKey::SearchLocalSection).to_owned();
    let count = format_track_count(locale, tracks.len());
    if tracks.is_empty() {
        return div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(section_header(theme, title, Some(count), None, None))
            .child(online_status_panel(
                theme,
                tr(locale, MessageKey::SearchLocalEmpty).to_owned(),
            ));
    }
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(section_header(theme, title, Some(count), None, None))
        .child(local_track_list(
            app,
            cx,
            theme,
            locale,
            "search-local",
            tracks,
        ))
}

/// Search page: query-aware local/online song results, with segmented source
/// tabs and an honest library overview when the query is empty.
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
    let active_source = app.search_source;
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

    let matched_tracks: Vec<Track> = if has_query {
        app.search_tracks()
    } else {
        Vec::new()
    };
    let matched_track_total = matched_tracks.len();

    let title = if has_query {
        trf(
            locale,
            MessageKey::SearchTitle,
            &[("query", trimmed.as_str())],
        )
    } else {
        tr(locale, MessageKey::SearchTitleEmpty).to_owned()
    };
    let online_loaded_count = match app.online_status() {
        OnlineSearchStatus::Loaded => Some(app.online_results().len()),
        _ => None,
    };
    let summary = if has_query {
        match active_source {
            SearchSource::Local => trf(
                locale,
                MessageKey::SearchLocalSummary,
                &[(
                    "tracks",
                    &format_number(region, matched_track_total as u64),
                )],
            ),
            SearchSource::Online => {
                if !app.has_enabled_online_provider() {
                    tr(locale, MessageKey::SearchOnlineDisabled).to_owned()
                } else {
                    match app.online_status() {
                        OnlineSearchStatus::Loaded => trf(
                            locale,
                            MessageKey::SearchOnlineSummary,
                            &[(
                                "tracks",
                                &format_number(region, app.online_results().len() as u64),
                            )],
                        ),
                        OnlineSearchStatus::Loading => {
                            tr(locale, MessageKey::SearchOnlineLoading).to_owned()
                        }
                        OnlineSearchStatus::Failed(_) | OnlineSearchStatus::Idle => {
                            tr(locale, MessageKey::SearchOnlineSection).to_owned()
                        }
                    }
                }
            }
        }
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

    let counts = [
        all_playlists.len() + library_tracks.len(),
        all_playlists.len(),
        library_tracks.len(),
    ];
    let source_tabs_row = if has_query {
        Some(source_tabs(
            app,
            &theme,
            locale,
            region,
            active_source,
            matched_track_total,
            online_loaded_count,
            cx,
        ))
    } else {
        None
    };
    let tray = if !has_query {
        Some(filter_tray(
            app,
            &theme,
            locale,
            region,
            active_filter,
            counts,
            None,
            cx,
        ))
    } else {
        None
    };

    let body = if !has_query {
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
    } else {
        None
    };
    let local_panel = if has_query && active_source == SearchSource::Local {
        Some(render_local_results_panel(
            app,
            cx,
            &theme,
            locale,
            &matched_tracks,
        ))
    } else {
        None
    };
    let online_panel = if has_query && active_source == SearchSource::Online {
        Some(render_online_results_panel(app, cx, &theme, locale))
    } else {
        None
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
        .child(header);
    if let Some(source_tabs) = source_tabs_row {
        root = root.child(source_tabs);
    }
    if let Some(tray) = tray {
        root = root.child(tray);
    }
    if let Some(body) = body {
        root = root.child(body);
    }
    if let Some(local_panel) = local_panel {
        root = root.child(local_panel);
    }
    if let Some(online_panel) = online_panel {
        root = root.child(online_panel);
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
