use gpui::{
    Context, Div, ElementId, KeyDownEvent, Role, SharedString, Stateful, Window, div, prelude::*,
    px,
};
use x_music_core::{Route, Track};
use x_music_i18n::{
    Locale, MessageKey, Region, format_number, format_track_count, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::{OnlineSearchStatus, SearchSource, XMusicApp},
    components::{
        A11yState, AccessibleControl, spinner_icon,
        pages::{self, TrackPlayContext},
    },
    icons,
    theme::Theme,
};

fn search_source_name(source: SearchSource) -> &'static str {
    match source {
        SearchSource::Local => "local",
        SearchSource::Online => "online",
    }
}

fn search_source_focus_key(source: SearchSource) -> FocusKey {
    FocusKey::scoped("search.source", search_source_name(source))
}

fn tab_step(current: usize, key: &str, count: usize) -> Option<usize> {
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
                tab_step(index, &event.keystroke.key, sources.len())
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

fn render_online_results_panel(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    content_w: f32,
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
        .a11y_activate(cx, |app, window, cx| app.navigate(Route::Settings, window, cx));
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
            let tracks = app.online_search_tracks();
            let count = format_track_count(locale, tracks.len());
            let section_title = tr(locale, MessageKey::SearchOnlineSection).to_owned();
            if tracks.is_empty() {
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
            let mut panel = div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_header(theme, section_title, Some(count), None, None))
                .child(pages::track_table(
                    app,
                    cx,
                    "search-online",
                    &tracks,
                    TrackPlayContext::Standalone,
                    content_w,
                ));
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
    let content_w = pages::content_width(app);
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(section_header(theme, title, Some(count), None, None))
        .child(pages::track_table(
            app,
            cx,
            "search-local",
            tracks,
            TrackPlayContext::Standalone,
            content_w,
        ))
}

/// Search page: shows local/online results for the active query, with
/// segmented source tabs. An empty query renders a focused search prompt.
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
    let active_source = app.search_source;
    let raw_query = app.query.clone();
    let trimmed = raw_query.trim().to_owned();
    let has_query = !trimmed.is_empty();

    if !has_query {
        let body = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .px(px(metrics.horizontal_padding))
            .pt(px(72.0))
            .pb(px(38.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(760.0))
                            .child(pages::empty_panel(
                                &theme,
                                icons::SEARCH,
                                Some(tr(locale, MessageKey::SearchTitleEmpty).to_owned()),
                                tr(locale, MessageKey::SearchSummaryEmpty).to_owned(),
                            )),
                    ),
            );
        let _ = window;
        return body;
    }

    let matched_tracks: Vec<Track> = app.search_tracks();
    let matched_track_total = matched_tracks.len();
    let title = trf(
        locale,
        MessageKey::SearchTitle,
        &[("query", trimmed.as_str())],
    );
    let online_loaded_count = match app.online_status() {
        OnlineSearchStatus::Loaded => Some(app.online_results().len()),
        _ => None,
    };
    let summary = match active_source {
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
    };
    let title_size = if metrics.breakpoint == crate::responsive::Breakpoint::Wide {
        34.0
    } else {
        30.0
    };
    let header_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .child(clear_search_button(
            "search-header-clear",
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
    let tabs = source_tabs(
        app,
        &theme,
        locale,
        region,
        active_source,
        matched_track_total,
        online_loaded_count,
        cx,
    );
    let panel = if active_source == SearchSource::Local {
        render_local_results_panel(app, cx, &theme, locale, &matched_tracks)
    } else {
        render_online_results_panel(app, cx, &theme, locale, content_w)
    };
    let _ = window;
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .px(px(metrics.horizontal_padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(header)
        .child(tabs)
        .child(panel)
}
