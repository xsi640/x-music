use gpui::{Context, Div, KeyDownEvent, Role, Stateful, Window, div, prelude::*, px};
use x_music_core::ThemeId;
use x_music_engine::ProviderCapabilities;
use x_music_i18n::{
    Locale, MessageKey, Region, format_clock_12h, format_clock_24h, format_number,
    format_storage_size, tr, trf,
};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{AccessibleControl, A11yState, pages, text_tooltip},
    icons,
    theme::Theme,
};

const CROSSFADE_PRESETS: [u16; 5] = [0, 500, 1000, 2000, 3000];

fn radio_option_step(current: usize, key: &str, count: usize) -> Option<usize> {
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

fn navigation_modifiers_clear(event: &KeyDownEvent) -> bool {
    let modifiers = &event.keystroke.modifiers;
    !modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.function
}

fn theme_focus_key(id: ThemeId) -> FocusKey {
    FocusKey::scoped("settings.theme", theme_slug(id))
}

fn locale_focus_key(candidate: Locale) -> FocusKey {
    FocusKey::scoped("settings.locale", candidate.tag())
}

fn region_focus_key(candidate: Region) -> FocusKey {
    FocusKey::scoped("settings.region", candidate.tag())
}

fn time_focus_key(is_24_hour: bool) -> FocusKey {
    FocusKey::named(if is_24_hour {
        "settings.time.24"
    } else {
        "settings.time.12"
    })
}

fn crossfade_focus_key(preset: u16) -> FocusKey {
    FocusKey::scoped("settings.crossfade", preset.to_string())
}

fn settings_card(theme: &Theme, width: f32) -> Div {
    div()
        .w(px(width))
        .min_w(px(0.0))
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(14.0))
        .p(px(18.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
}

fn section_header(
    theme: &Theme,
    icon_data: &'static [u8],
    title: String,
    subtitle: Option<String>,
    badge: Option<String>,
) -> Div {
    let mut text_col = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .text_size(px(15.0))
                .line_height(px(21.0))
                .font(theme.ui_font(650.0))
                .text_color(theme.text)
                .child(title),
        );
    if let Some(subtitle) = subtitle {
        text_col = text_col.child(
            div()
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(theme.text_muted)
                .child(subtitle),
        );
    }
    let mut row = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_start()
        .gap(px(11.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(34.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icon_data, 16.0, theme.accent)),
        )
        .child(text_col);
    if let Some(badge) = badge {
        row = row.child(pages::pill_badge(badge, true, None, theme));
    }
    row
}

fn sub_label(theme: &Theme, label: String) -> Div {
    div()
        .text_size(px(12.0))
        .line_height(px(17.0))
        .font(theme.ui_font(600.0))
        .text_color(theme.text_muted)
        .child(label)
}

fn theme_slug(id: ThemeId) -> &'static str {
    match id {
        ThemeId::AuroraGlass => "aurora",
        ThemeId::NeonPulse => "neon",
        ThemeId::VinylAtelier => "vinyl",
        ThemeId::EditorialMono => "editorial",
    }
}

fn theme_preview(theme: &Theme) -> Div {
    let radius = theme.radius_md;
    let small = theme.radius_sm;
    let mut main_rows = div().flex_1().min_w(px(0.0)).flex().flex_col().gap(px(5.0));
    main_rows = main_rows
        .child(
            div()
                .w(px(54.0))
                .h(px(5.0))
                .rounded_full()
                .bg(theme.text.opacity(0.82)),
        )
        .child(
            div()
                .w(px(36.0))
                .h(px(3.0))
                .rounded_full()
                .bg(theme.text_muted),
        )
        .child(
            div()
                .mt(px(2.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    div()
                        .w(px(30.0))
                        .h(px(9.0))
                        .rounded(px(small))
                        .bg(theme.accent)
                        .border_1()
                        .border_color(theme.accent_border),
                )
                .child(
                    div()
                        .w(px(18.0))
                        .h(px(4.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .flex_1()
                        .h(px(17.0))
                        .rounded(px(small))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.panel_strong),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(17.0))
                        .rounded(px(small))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.panel),
                ),
        );

    div()
        .relative()
        .w_full()
        .h(px(104.0))
        .rounded(px(radius))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg)
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .right(px(-16.0))
                .top(px(-18.0))
                .size(px(68.0))
                .rounded_full()
                .bg(theme.glow_a),
        )
        .child(
            div()
                .absolute()
                .left(px(26.0))
                .bottom(px(-18.0))
                .size(px(54.0))
                .rounded_full()
                .bg(theme.glow_b),
        )
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .w(px(24.0))
                .bg(theme.sidebar_bg)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.0))
                .pt(px(6.0))
                .child(
                    div()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(24.0))
                .w(px(1.0))
                .bg(theme.divider),
        )
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(25.0))
                .right(px(0.0))
                .h(px(16.0))
                .px(px(5.0))
                .flex()
                .items_center()
                .justify_between()
                .bg(theme.titlebar_bg)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .child(div().size(px(3.0)).rounded_full().bg(theme.accent))
                        .child(
                            div()
                                .size(px(3.0))
                                .rounded_full()
                                .bg(theme.text_faint),
                        )
                        .child(
                            div()
                                .size(px(3.0))
                                .rounded_full()
                                .bg(theme.text_faint),
                        ),
                )
                .child(
                    div()
                        .w(px(14.0))
                        .h(px(3.0))
                        .rounded_full()
                        .bg(theme.border_strong),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(22.0))
                .left(px(31.0))
                .right(px(10.0))
                .bottom(px(22.0))
                .flex()
                .items_start()
                .gap(px(7.0))
                .child(
                    div()
                        .flex_none()
                        .size(px(38.0))
                        .rounded(px(small))
                        .border_1()
                        .border_color(theme.border_strong.opacity(0.55))
                        .bg(theme.accent_gradient()),
                )
                .child(main_rows),
        )
        .child(
            div()
                .absolute()
                .bottom(px(0.0))
                .left(px(25.0))
                .right(px(0.0))
                .h(px(18.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .bg(theme.dock_bg)
                .border_t_1()
                .border_color(theme.divider)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(10.0))
                        .rounded_full()
                        .bg(theme.accent)
                        .child(icons::icon(icons::PLAY, 6.0, theme.accent_ink)),
                )
                .child(
                    div()
                        .w(px(24.0))
                        .h(px(3.0))
                        .rounded_full()
                        .bg(theme.text_muted),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(3.0))
                        .rounded_full()
                        .bg(theme.text_faint),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .child(div().size(px(4.0)).rounded_full().bg(theme.accent))
                        .child(div().size(px(4.0)).rounded_full().bg(theme.accent_2))
                        .child(div().size(px(4.0)).rounded_full().bg(theme.accent_3)),
                ),
        )
}

fn theme_option(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    id: ThemeId,
    selected: bool,
    width: f32,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let swatch = Theme::from_id(id);
    let current_index = ThemeId::ALL
        .iter()
        .position(|candidate| *candidate == id)
        .unwrap_or(0);
    let border = if selected {
        theme.accent
    } else {
        theme.border
    };
    let bg = if selected {
        theme.accent_soft
    } else {
        theme.panel
    };
    let hover_bg = if selected {
        theme.accent_soft
    } else {
        theme.panel_hover
    };
    let hover_border = if selected {
        theme.accent
    } else {
        theme.border_strong
    };
    let active_bg = theme.panel_active;
    let title = tr(locale, XMusicApp::theme_label_key(id)).to_owned();
    let selected_label = tr(locale, MessageKey::CommonSelected).to_owned();
    let mut status = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(3.0));
    if selected {
        status = status
            .child(icons::icon(icons::CHECK, 11.0, theme.accent))
            .child(
                div()
                    .text_size(px(11.0))
                    .font(theme.ui_font(600.0))
                    .text_color(theme.accent)
                    .whitespace_nowrap()
                    .child(selected_label),
            );
    } else {
        status = status.child(
            div()
                .size(px(14.0))
                .rounded_full()
                .border_1()
                .border_color(theme.border_strong),
        );
    }
    div()
        .id(format!("settings-theme-{}", theme_slug(id)))
        .w(px(width))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .p(px(9.0))
        .rounded(px(theme.radius_lg))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .a11y(
            app,
            cx,
            theme_focus_key(id),
            Role::RadioButton,
            title.clone(),
            A11yState::Selected(selected),
        )
        .accessibility_id(format!("settings-theme-{}", theme_slug(id)))
        .a11y_activate(cx, move |app, _window, cx| app.set_theme(id, cx))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) || !navigation_modifiers_clear(event) {
                return;
            }
            let Some(next_index) =
                radio_option_step(current_index, &event.keystroke.key, ThemeId::ALL.len())
            else {
                return;
            };
            let next_id = ThemeId::ALL[next_index];
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(theme_focus_key(next_id), cx);
            window.focus(&next_handle, cx);
            app.set_theme(next_id, cx);
        }))
        .child(theme_preview(&swatch))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .line_clamp(2)
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .font(swatch.display_font(650.0))
                        .text_color(theme.text)
                        .child(title),
                )
                .child(status),
        )
}

fn toggle_switch(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    on: bool,
) -> Stateful<Div> {
    let hover_bg = if on {
        theme.accent
    } else {
        theme.panel_hover
    };
    let mut knob = div()
        .absolute()
        .top(px(2.0))
        .left(px(if on { 20.0 } else { 3.0 }))
        .size(px(18.0))
        .rounded_full()
        .bg(if on { theme.accent_ink } else { theme.text_muted })
        .flex()
        .items_center()
        .justify_center();
    if on {
        knob = knob.child(icons::icon(icons::CHECK, 11.0, theme.accent));
    } else {
        knob = knob.child(
            div()
                .size(px(5.0))
                .rounded_full()
                .bg(theme.panel_solid),
        );
    }
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .w(px(42.0))
        .h(px(24.0))
        .rounded_full()
        .border_1()
        .border_color(if on { theme.accent } else { theme.border_strong })
        .bg(if on { theme.accent } else { theme.panel_strong })
        .cursor_pointer()
        .hover(move |style| {
            style
                .bg(hover_bg)
                .border_color(if on { theme.accent } else { theme.border_strong })
        })
        .child(knob)
}

pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let metrics = app.metrics();
    let padding = metrics.horizontal_padding;
    let content_width = pages::content_width(app);
    let inner_width = content_width.clamp(280.0, 1040.0);
    let active_theme = app.state.library.settings.theme;
    let theme_name = tr(locale, XMusicApp::theme_label_key(active_theme)).to_owned();
    let title = tr(locale, MessageKey::SettingsTitle).to_owned();
    let subtitle = tr(locale, MessageKey::SettingsSubtitle).to_owned();
    let heading_size = if metrics.hero_title >= 46.0 { 34.0 } else { 30.0 };

    let header = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(14.0))
        .child(
            div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(54.0))
                .rounded(px(theme.radius_lg))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icons::SETTINGS, 23.0, theme.accent)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(260.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(heading_size))
                        .line_height(px(heading_size * 1.14))
                        .font(theme.display_font(700.0))
                        .text_color(theme.text)
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(650.0))
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(theme.text_muted)
                        .child(subtitle),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .h(px(34.0))
                .px(px(12.0))
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .bg(theme.panel)
                .child(icons::icon(icons::PALETTE, 14.0, theme.accent))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .child(theme_name),
                ),
        );

    let appearance = appearance_card(app, cx, &theme, locale, inner_width);
    let language = language_card(app, cx, &theme, locale, inner_width);
    let playback = playback_card(app, cx, &theme, locale, inner_width);
    let data = data_card(app, cx, &theme, locale, inner_width);
    let bottom_gap = 14.0;
    let bottom = if inner_width >= 760.0 {
        let card_w = (inner_width - bottom_gap) / 2.0;
        div()
            .w_full()
            .flex()
            .items_start()
            .gap(px(bottom_gap))
            .child(playback_card_with_width(playback, card_w))
            .child(data_card_with_width(data, card_w))
    } else {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(bottom_gap))
            .child(playback)
            .child(data)
    };

    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_center()
        .px(px(padding))
        .pt(px(26.0))
        .pb(px(38.0))
        .child(
            div()
                .w(px(inner_width))
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(header)
                .child(appearance)
                .child(language)
                .child(bottom),
        )
}

fn playback_card_with_width(card: Div, width: f32) -> Div {
    card.w(px(width))
}

fn data_card_with_width(card: Div, width: f32) -> Div {
    card.w(px(width))
}

fn appearance_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    inner_width: f32,
) -> Div {
    let active_theme = app.state.library.settings.theme;
    let available = (inner_width - 36.0).max(200.0);
    let columns = if available >= 780.0 {
        4
    } else if available >= 420.0 {
        2
    } else {
        1
    };
    let gap = 12.0;
    let card_width = ((available - gap * (columns as f32 - 1.0)) / columns as f32).max(118.0);
    let mut rows = Vec::new();
    for chunk in ThemeId::ALL.chunks(columns) {
        let mut row = div().w_full().min_w(px(0.0)).flex().gap(px(gap));
        for id in chunk {
            row = row.child(theme_option(
                app,
                theme,
                locale,
                *id,
                active_theme == *id,
                card_width,
                cx,
            ));
        }
        rows.push(row);
    }
    settings_card(theme, inner_width)
        .child(section_header(
            theme,
            icons::PALETTE,
            tr(locale, MessageKey::SettingsAppearance).to_owned(),
            Some(tr(locale, MessageKey::SettingsTheme).to_owned()),
            None,
        ))
        .child(
            div()
                .id("settings-theme-group")
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(gap))
                .role(Role::RadioGroup)
                .aria_label(tr(locale, MessageKey::SettingsTheme))
                .children(rows),
        )
}

fn language_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    inner_width: f32,
) -> Div {
    let active_locale = app.locale;
    let active_region = app.region();
    let use_24_hour = app.state.library.settings.use_24_hour_clock;
    let follow_system = app.state.library.settings.follow_system_locale;
    let available = (inner_width - 36.0).max(200.0);
    let locale_columns = if available >= 560.0 { 2 } else { 1 };
    let locale_gap = 10.0;
    let locale_width = ((available - locale_gap * (locale_columns as f32 - 1.0))
        / locale_columns as f32)
        .max(160.0);
    let mut locale_rows = Vec::new();
    for chunk in Locale::ALL.chunks(locale_columns) {
        let mut row = div().w_full().min_w(px(0.0)).flex().gap(px(locale_gap));
        for candidate in chunk {
            row = row.child(locale_option(
                app,
                theme,
                locale,
                *candidate,
                active_locale == *candidate,
                locale_width,
                cx,
            ));
        }
        locale_rows.push(row);
    }

    let detected = Locale::detect_system();
    let follow_row = div()
        .id("settings-follow-system-row")
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if follow_system {
            theme.accent_border
        } else {
            theme.border
        })
        .bg(if follow_system {
            theme.accent_soft
        } else {
            theme.panel
        })
        .cursor_pointer()
        .a11y(
            app,
            cx,
            FocusKey::named("settings.follow_system"),
            Role::Switch,
            tr(locale, MessageKey::SettingsFollowSystem),
            A11yState::Toggled(follow_system),
        )
        .aria_description(detected.native_name().to_owned())
        .a11y_activate(cx, |app, _window, cx| {
            let enable = !app.state.library.settings.follow_system_locale;
            app.state.library.settings.follow_system_locale = enable;
            if enable {
                app.state.library.settings.interface_locale = None;
                app.locale = Locale::detect_system();
            } else {
                app.state.library.settings.interface_locale = Some(app.locale.tag().to_owned());
            }
            app.sync_text_inputs(cx);
            cx.notify();
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded(px(theme.radius_sm))
                        .border_1()
                        .border_color(if follow_system {
                            theme.accent_border
                        } else {
                            theme.border
                        })
                        .bg(theme.panel)
                        .child(icons::icon(
                            icons::TRANSLATE,
                            14.0,
                            if follow_system {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .font(theme.ui_font(600.0))
                                .text_color(theme.text)
                                .child(tr(locale, MessageKey::SettingsFollowSystem)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .min_w(px(0.0))
                                .truncate()
                                .text_size(px(11.0))
                                .font(theme.mono_font(500.0))
                                .text_color(theme.text_muted)
                                .child(detected.native_name())
                                .child(pages::meta_dot(theme))
                                .child(detected.tag()),
                        ),
                ),
        )
        .child(toggle_switch(
            theme,
            "settings-follow-system",
            follow_system,
        ));

    let region_columns = if available >= 520.0 { 3 } else { 1 };
    let region_gap = 10.0;
    let region_width = ((available - region_gap * (region_columns as f32 - 1.0))
        / region_columns as f32)
        .max(140.0);
    let mut region_rows = Vec::new();
    for chunk in Region::ALL.chunks(region_columns) {
        let mut row = div().w_full().min_w(px(0.0)).flex().gap(px(region_gap));
        for candidate in chunk {
            row = row.child(region_option(
                app,
                theme,
                active_region == *candidate,
                *candidate,
                region_width,
                cx,
            ));
        }
        region_rows.push(row);
    }

    let time_gap = 10.0;
    let time_width = ((available - time_gap) / 2.0).max(100.0);
    let time_row = div()
        .id("settings-time-group")
        .w_full()
        .flex()
        .gap(px(time_gap))
        .role(Role::RadioGroup)
        .aria_label(tr(locale, MessageKey::SettingsTimeFormat))
        .child(time_option(
            app,
            theme,
            locale,
            true,
            use_24_hour,
            time_width,
            cx,
        ))
        .child(time_option(
            app,
            theme,
            locale,
            false,
            !use_24_hour,
            time_width,
            cx,
        ));

    let notes = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(note_row(
            theme,
            tr(locale, MessageKey::SettingsInstantLanguageNote).to_owned(),
        ))
        .child(note_row(
            theme,
            tr(locale, MessageKey::SettingsContentIndependentNote).to_owned(),
        ));

    settings_card(theme, inner_width)
        .child(section_header(
            theme,
            icons::TRANSLATE,
            tr(locale, MessageKey::SettingsLanguage).to_owned(),
            None,
            None,
        ))
        .child(sub_label(
            theme,
            tr(locale, MessageKey::SettingsInterfaceLanguage).to_owned(),
        ))
        .child(
            div()
                .id("settings-locale-group")
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(locale_gap))
                .role(Role::RadioGroup)
                .aria_label(tr(locale, MessageKey::SettingsInterfaceLanguage))
                .children(locale_rows),
        )
        .child(follow_row)
        .child(div().w_full().h(px(1.0)).bg(theme.divider))
        .child(sub_label(
            theme,
            tr(locale, MessageKey::SettingsRegionFormat).to_owned(),
        ))
        .child(
            div()
                .id("settings-region-group")
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(region_gap))
                .role(Role::RadioGroup)
                .aria_label(tr(locale, MessageKey::SettingsRegionFormat))
                .children(region_rows),
        )
        .child(div().w_full().h(px(1.0)).bg(theme.divider))
        .child(sub_label(
            theme,
            tr(locale, MessageKey::SettingsTimeFormat).to_owned(),
        ))
        .child(time_row)
        .child(notes)
}

fn note_row(theme: &Theme, text: String) -> Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_start()
        .gap(px(8.0))
        .p(px(10.0))
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(theme.divider)
        .bg(theme.panel)
        .child(
            div()
                .flex_none()
                .mt(px(1.0))
                .child(icons::icon(icons::INFO, 14.0, theme.accent)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(11.5))
                .line_height(px(17.5))
                .text_color(theme.text_muted)
                .child(text),
        )
}

fn locale_option(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    candidate: Locale,
    selected: bool,
    width: f32,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let current_index = Locale::ALL
        .iter()
        .position(|entry| *entry == candidate)
        .unwrap_or(0);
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
    let selected_label = tr(locale, MessageKey::CommonSelected).to_owned();
    let mut right = div().flex().flex_none().items_center().gap(px(4.0));
    if selected {
        right = right
            .child(icons::icon(icons::CHECK, 13.0, theme.accent))
            .child(
                div()
                    .text_size(px(11.0))
                    .font(theme.ui_font(600.0))
                    .text_color(theme.accent)
                    .whitespace_nowrap()
                    .child(selected_label),
            );
    }
    div()
        .id(format!("settings-locale-{}", candidate.tag()))
        .w(px(width))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .min_h(px(54.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if selected {
            theme.accent_border
        } else {
            theme.border
        })
        .bg(if selected {
            theme.accent_soft
        } else {
            theme.panel
        })
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .a11y(
            app,
            cx,
            locale_focus_key(candidate),
            Role::RadioButton,
            candidate.native_name(),
            A11yState::Selected(selected),
        )
        .accessibility_id(format!("settings-locale-{}", candidate.tag()))
        .a11y_activate(cx, move |app, _window, cx| app.set_locale(candidate, cx))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) || !navigation_modifiers_clear(event) {
                return;
            }
            let Some(next_index) =
                radio_option_step(current_index, &event.keystroke.key, Locale::ALL.len())
            else {
                return;
            };
            let next_locale = Locale::ALL[next_index];
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(locale_focus_key(next_locale), cx);
            window.focus(&next_handle, cx);
            app.set_locale(next_locale, cx);
        }))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.0))
                .rounded_full()
                .border_1()
                .border_color(if selected {
                    theme.accent
                } else {
                    theme.border_strong
                })
                .bg(theme.panel_solid)
                .when(selected, |el| {
                    el.child(div().size(px(8.0)).rounded_full().bg(theme.accent))
                }),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .font(theme.ui_font(if selected { 650.0 } else { 550.0 }))
                        .text_color(if selected { theme.accent } else { theme.text })
                        .child(candidate.native_name()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_tertiary)
                        .child(candidate.tag()),
                ),
        )
        .child(right)
}

fn region_option(
    app: &mut XMusicApp,
    theme: &Theme,
    selected: bool,
    candidate: Region,
    width: f32,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    let current_index = Region::ALL
        .iter()
        .position(|entry| *entry == candidate)
        .unwrap_or(0);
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
    div()
        .id(format!("settings-region-{}", candidate.tag()))
        .w(px(width))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .min_h(px(52.0))
        .px(px(12.0))
        .py(px(7.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if selected {
            theme.accent_border
        } else {
            theme.border
        })
        .bg(if selected {
            theme.accent_soft
        } else {
            theme.panel
        })
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .a11y(
            app,
            cx,
            region_focus_key(candidate),
            Role::RadioButton,
            candidate.native_name(),
            A11yState::Selected(selected),
        )
        .accessibility_id(format!("settings-region-{}", candidate.tag()))
        .a11y_activate(cx, move |app, _window, cx| app.set_region(candidate, cx))
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) || !navigation_modifiers_clear(event) {
                return;
            }
            let Some(next_index) =
                radio_option_step(current_index, &event.keystroke.key, Region::ALL.len())
            else {
                return;
            };
            let next_region = Region::ALL[next_index];
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(region_focus_key(next_region), cx);
            window.focus(&next_handle, cx);
            app.set_region(next_region, cx);
        }))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .line_height(px(17.0))
                        .font(theme.ui_font(if selected { 650.0 } else { 550.0 }))
                        .text_color(if selected { theme.accent } else { theme.text })
                        .child(candidate.native_name()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.0))
                        .font(theme.mono_font(500.0))
                        .text_color(theme.text_tertiary)
                        .child(candidate.tag()),
                ),
        )
        .child(if selected {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.0))
                .rounded_full()
                .bg(theme.accent)
                .child(icons::icon(icons::CHECK, 12.0, theme.accent_ink))
        } else {
            div()
                .flex_none()
                .size(px(20.0))
                .rounded_full()
                .border_1()
                .border_color(theme.border_strong)
        })
}

fn time_option(
    app: &mut XMusicApp,
    theme: &Theme,
    locale: Locale,
    is_24_hour: bool,
    selected: bool,
    width: f32,
    cx: &mut Context<XMusicApp>,
) -> Stateful<Div> {
    const SAMPLE_MS: u32 = 13 * 3_600_000 + 45 * 60_000;
    let current_index = if is_24_hour { 0 } else { 1 };
    let preview = if is_24_hour {
        format_clock_24h(SAMPLE_MS)
    } else {
        format_clock_12h(locale, SAMPLE_MS)
    };
    let label = tr(
        locale,
        if is_24_hour {
            MessageKey::Settings24Hour
        } else {
            MessageKey::Settings12Hour
        },
    )
    .to_owned();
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
    div()
        .id(if is_24_hour {
            "settings-clock-24"
        } else {
            "settings-clock-12"
        })
        .w(px(width))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if selected {
            theme.accent_border
        } else {
            theme.border
        })
        .bg(if selected {
            theme.accent_soft
        } else {
            theme.panel
        })
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg))
        .a11y(
            app,
            cx,
            time_focus_key(is_24_hour),
            Role::RadioButton,
            label.clone(),
            A11yState::Selected(selected),
        )
        .accessibility_id(if is_24_hour {
            "settings-time-24"
        } else {
            "settings-time-12"
        })
        .aria_description(preview.clone())
        .a11y_activate(cx, move |app, _window, cx| {
            app.state.library.settings.use_24_hour_clock = is_24_hour;
            cx.notify();
        })
        .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
            if app.ime_is_composing(window, cx) || !navigation_modifiers_clear(event) {
                return;
            }
            let Some(next_index) = radio_option_step(current_index, &event.keystroke.key, 2) else {
                return;
            };
            let next_is_24 = next_index == 0;
            window.prevent_default();
            cx.stop_propagation();
            let next_handle = app.focus_handle(time_focus_key(next_is_24), cx);
            window.focus(&next_handle, cx);
            app.state.library.settings.use_24_hour_clock = next_is_24;
            cx.notify();
        }))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .font(theme.ui_font(if selected { 650.0 } else { 550.0 }))
                        .text_color(if selected { theme.accent } else { theme.text })
                        .child(label),
                )
                .when(selected, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(18.0))
                            .rounded_full()
                            .bg(theme.accent)
                            .child(icons::icon(icons::CHECK, 11.0, theme.accent_ink)),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .text_size(px(17.0))
                .line_height(px(22.0))
                .font(theme.mono_font(650.0))
                .text_color(if selected { theme.accent } else { theme.text_muted })
                .child(preview),
        )
}

fn provider_capability_labels(capabilities: &ProviderCapabilities, locale: Locale) -> Vec<String> {
    let mut labels = Vec::new();
    if capabilities.supports_search() {
        labels.push(tr(locale, MessageKey::ProviderCapabilitySearch).to_owned());
    }
    if capabilities.stream {
        labels.push(tr(locale, MessageKey::ProviderCapabilityStream).to_owned());
    }
    if capabilities.download {
        labels.push(tr(locale, MessageKey::ProviderCapabilityDownload).to_owned());
    }
    if capabilities.lyrics {
        labels.push(tr(locale, MessageKey::ProviderCapabilityLyrics).to_owned());
    }
    if capabilities.recommendations {
        labels.push(tr(locale, MessageKey::ProviderCapabilityRecommendations).to_owned());
    }
    if capabilities.library_sync {
        labels.push(tr(locale, MessageKey::ProviderCapabilityLibrarySync).to_owned());
    }
    if capabilities.collaboration {
        labels.push(tr(locale, MessageKey::ProviderCapabilityCollaboration).to_owned());
    }
    if capabilities.drm {
        labels.push(tr(locale, MessageKey::ProviderCapabilityDrm).to_owned());
    }
    if capabilities.offline_license {
        labels.push(tr(locale, MessageKey::ProviderCapabilityOfflineLicense).to_owned());
    }
    labels
}

fn provider_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    inner_width: f32,
) -> Div {
    let title = tr(locale, MessageKey::SettingsProviders).to_owned();
    let subtitle = tr(locale, MessageKey::SettingsProvidersDescription).to_owned();
    let privacy = tr(locale, MessageKey::SettingsProvidersPrivacy).to_owned();
    let empty_title = tr(locale, MessageKey::SettingsProvidersEmpty).to_owned();
    let empty_body = tr(locale, MessageKey::SettingsProvidersEmptyBody).to_owned();
    let entries: Vec<_> = app
        .providers()
        .providers()
        .iter()
        .map(|provider| {
            let id = provider.id().to_owned();
            let name = provider.display_name().to_owned();
            let labels = provider_capability_labels(&provider.capabilities(), locale);
            let enabled = app.provider_enabled(&id);
            (id, name, labels.join(" · "), enabled)
        })
        .collect();

    let mut body = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.0))
                .text_color(theme.text_tertiary)
                .child(privacy),
        );

    if entries.is_empty() {
        body = body.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_start()
                .gap(px(11.0))
                .p(px(13.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(theme.border)
                .bg(theme.panel_strong)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(32.0))
                        .rounded(px(theme.radius_sm))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.panel)
                        .child(icons::icon(icons::DOWNLOAD, 15.0, theme.text_muted)),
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
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .font(theme.ui_font(600.0))
                                .text_color(theme.text)
                                .child(empty_title),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(16.0))
                                .text_color(theme.text_muted)
                                .child(empty_body),
                        ),
                ),
        );
    } else {
        for (provider_id, name, capability_text, enabled) in entries {
            let focus_key = FocusKey::scoped("settings.provider", provider_id.clone());
            let row_hover = theme.panel_hover;
            let row_active = theme.panel_active;
            let row_border = if enabled {
                theme.accent_border
            } else {
                theme.border
            };
            let row_bg = if enabled {
                theme.accent_soft
            } else {
                theme.panel
            };
            let row_accent_border = theme.accent_border;
            let row_accent_bg = theme.accent_soft;
            let toggle_id = format!("settings-provider-toggle-{provider_id}");
            let element_id = format!("settings-provider-{provider_id}");
            let description = if capability_text.is_empty() {
                name.clone()
            } else {
                capability_text
            };
            let toggle_provider_id = provider_id.clone();
            body = body.child(
                div()
                    .id(element_id.clone())
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .p(px(12.0))
                    .rounded(px(theme.radius_md))
                    .border_1()
                    .border_color(row_border)
                    .bg(row_bg)
                    .cursor_pointer()
                    .hover(move |style| {
                        style.bg(if enabled {
                            row_accent_bg
                        } else {
                            row_hover
                        })
                    })
                    .active(move |style| style.bg(row_active))
                    .a11y(
                        app,
                        cx,
                        focus_key,
                        Role::Switch,
                        name.clone(),
                        A11yState::Toggled(enabled),
                    )
                    .accessibility_id(element_id)
                    .aria_description(description.clone())
                    .a11y_activate(cx, move |app, _window, cx| {
                        app.toggle_provider_enabled(&toggle_provider_id, cx);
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
                            .border_color(if enabled {
                                row_accent_border
                            } else {
                                theme.border
                            })
                            .bg(theme.panel)
                            .child(icons::icon(
                                icons::DISC,
                                15.0,
                                if enabled {
                                    theme.accent
                                } else {
                                    theme.text_muted
                                },
                            )),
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
                                    .text_size(px(12.5))
                                    .line_height(px(17.0))
                                    .font(theme.ui_font(600.0))
                                    .text_color(theme.text)
                                    .child(name),
                            )
                            .when(!description.is_empty(), |column| {
                                column.child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(15.0))
                                        .text_color(theme.text_muted)
                                        .child(description.clone()),
                                )
                            }),
                    )
                    .child(toggle_switch(theme, toggle_id, enabled)),
            );
        }
    }

    settings_card(theme, inner_width)
        .child(section_header(
            theme,
            icons::DOWNLOAD,
            title,
            Some(subtitle),
            None,
        ))
        .child(body)
}

fn playback_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    inner_width: f32,
) -> Div {
    let region = app.region();
    let reduce_motion = app.state.library.settings.reduce_motion;
    let crossfade_ms = app.state.library.settings.crossfade_ms;
    let crossfade_label = tr(locale, MessageKey::SettingsCrossfade).to_owned();
    let crossfade_description = tr(locale, MessageKey::SettingsCrossfadeDescription).to_owned();
    let reduce_label = tr(locale, MessageKey::SettingsReduceMotion).to_owned();
    let reduce_description = tr(locale, MessageKey::SettingsReduceMotionDescription).to_owned();
    let crossfade_value = if crossfade_ms == 0 {
        tr(locale, MessageKey::SettingsCrossfadeOff).to_owned()
    } else {
        let value = format_number(region, crossfade_ms as u64);
        trf(
            locale,
            MessageKey::UnitMilliseconds,
            &[("value", &value)],
        )
    };

    let reduce_hover = theme.panel_hover;
    let reduce_active = theme.panel_active;
    let reduce_border = theme.border;
    let reduce_accent_border = theme.accent_border;
    let reduce_row = div()
        .id("settings-reduce-motion-row")
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(if reduce_motion {
            reduce_accent_border
        } else {
            reduce_border
        })
        .bg(if reduce_motion {
            theme.accent_soft
        } else {
            theme.panel
        })
        .cursor_pointer()
        .hover(move |style| {
            style.bg(if reduce_motion {
                theme.accent_soft
            } else {
                reduce_hover
            })
        })
        .active(move |style| style.bg(reduce_active))
        .a11y(
            app,
            cx,
            FocusKey::named("settings.reduce_motion"),
            Role::Switch,
            reduce_label.clone(),
            A11yState::Toggled(reduce_motion),
        )
        .aria_description(reduce_description.clone())
        .a11y_activate(cx, |app, _window, cx| app.toggle_reduce_motion(cx))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded(px(theme.radius_sm))
                        .border_1()
                        .border_color(if reduce_motion {
                            theme.accent_border
                        } else {
                            theme.border
                        })
                        .bg(theme.panel)
                        .child(icons::icon(
                            icons::SETTINGS,
                            14.0,
                            if reduce_motion {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(17.0))
                                .font(theme.ui_font(600.0))
                                .text_color(theme.text)
                                .child(reduce_label),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(15.0))
                                .text_color(theme.text_muted)
                                .child(reduce_description.clone()),
                        ),
                ),
        )
        .child(toggle_switch(theme, "settings-reduce-motion", reduce_motion));

    let mut crossfade_chips = Vec::new();
    for preset in CROSSFADE_PRESETS {
        let selected = crossfade_ms == preset;
        let chip_label = if preset == 0 {
            tr(locale, MessageKey::SettingsCrossfadeOff).to_owned()
        } else {
            format_number(region, preset as u64)
        };
        let accessible_label = if preset == 0 {
            tr(locale, MessageKey::SettingsCrossfadeOff).to_owned()
        } else {
            let value = format_number(region, preset as u64);
            trf(locale, MessageKey::A11yCrossfadePreset, &[("value", &value)])
        };
        let chip_hover_bg = if selected {
            theme.accent_soft
        } else {
            theme.panel_hover
        };
        let chip_hover_border = if selected {
            theme.accent_border
        } else {
            theme.border_strong
        };
        let chip_active = theme.panel_active;
        crossfade_chips.push(
            div()
                .id(format!("settings-crossfade-{preset}"))
                .h(px(30.0))
                .flex_1()
                .min_w(px(44.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(if selected {
                    theme.accent_border
                } else {
                    theme.border
                })
                .bg(if selected {
                    theme.accent_soft
                } else {
                    theme.panel
                })
                .cursor_pointer()
                .hover(move |style| {
                    style
                        .bg(chip_hover_bg)
                        .border_color(chip_hover_border)
                })
                .active(move |style| style.bg(chip_active))
                .a11y(
                    app,
                    cx,
                    crossfade_focus_key(preset),
                    Role::RadioButton,
                    accessible_label,
                    A11yState::Selected(selected),
                )
                .accessibility_id(format!("settings-crossfade-{preset}"))
                .a11y_activate(cx, move |app, _window, cx| {
                    app.set_crossfade_ms(preset, cx);
                })
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(px(15.0))
                        .font(theme.mono_font(if selected { 650.0 } else { 500.0 }))
                        .text_color(if selected {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .child(chip_label),
                ),
        );
    }

    let crossfade_block = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(9.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(30.0))
                                .rounded(px(theme.radius_sm))
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.panel)
                                .child(icons::icon(
                                    icons::VOLUME,
                                    14.0,
                                    theme.text_muted,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .line_height(px(17.0))
                                        .font(theme.ui_font(600.0))
                                        .text_color(theme.text)
                                        .child(crossfade_label.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(15.0))
                                        .text_color(theme.text_muted)
                                        .child(crossfade_description.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(15.0))
                                        .font(theme.mono_font(550.0))
                                        .text_color(theme.accent)
                                        .child(crossfade_value),
                                ),
                        ),
                )
        )
        .child(
            div()
                .id("settings-crossfade-group")
                .w_full()
                .min_w(px(0.0))
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .role(Role::RadioGroup)
                .aria_label(crossfade_label.clone())
                .children(crossfade_chips),
        );

    settings_card(theme, inner_width)
        .child(section_header(
            theme,
            icons::SLIDERS,
            tr(locale, MessageKey::SettingsPlayback).to_owned(),
            None,
            None,
        ))
        .child(reduce_row)
        .child(crossfade_block)
}

fn cache_action_button(
    id: &'static str,
    label: String,
    icon_data: Option<&'static [u8]>,
    danger: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let color = if danger { theme.danger } else { theme.text };
    let border = if danger {
        theme.danger.opacity(0.55)
    } else {
        theme.border
    };
    let bg = if danger {
        theme.danger.opacity(0.10)
    } else {
        theme.panel
    };
    let hover_bg = if danger {
        theme.danger.opacity(0.18)
    } else {
        theme.panel_hover
    };
    let hover_border = if danger {
        theme.danger
    } else {
        theme.border_strong
    };
    let active_bg = theme.panel_active;
    let mut button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(11.0))
        .rounded(px(theme.radius_sm))
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .text_size(px(12.0))
        .font(theme.ui_font(600.0))
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg).border_color(hover_border))
        .active(move |style| style.bg(active_bg));
    if let Some(icon_data) = icon_data {
        button = button.child(icons::icon(icon_data, 14.0, color));
    }
    button.child(label)
}

fn data_card(
    app: &mut XMusicApp,
    cx: &mut Context<XMusicApp>,
    theme: &Theme,
    locale: Locale,
    inner_width: f32,
) -> Div {
    let brand = "X-MUSIC";
    let version = env!("CARGO_PKG_VERSION");
    let empty_label = tr(locale, MessageKey::LibraryEmptyBadge).to_owned();
    let synced_label = tr(locale, MessageKey::LocalSyncedBadge).to_owned();
    let audio_unavailable_label = tr(locale, MessageKey::AudioOutputUnavailable).to_owned();
    let has_local_sources = !app.state.library.local_sources.is_empty();
    let mut status_pills = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_wrap()
        .gap(px(7.0))
        .child(pages::pill_badge(
            if has_local_sources {
                synced_label
            } else {
                empty_label
            },
            has_local_sources,
            None,
            theme,
        ));
    if app.audio_error.is_some() {
        status_pills =
            status_pills.child(pages::pill_badge(audio_unavailable_label, false, None, theme));
    }

    let cache_dir = app.online_cache_dir();
    let cache_dir_label = cache_dir.to_string_lossy().into_owned();
    let using_default = app.state.library.settings.online_cache_dir.is_none();
    let cache_size_label = format_storage_size(locale, app.region(), app.online_cache_bytes);
    let cache_clear_armed = app.online_cache_clear_armed;
    let cache_title = tr(locale, MessageKey::SettingsOnlineCache).to_owned();
    let cache_description = tr(locale, MessageKey::SettingsOnlineCacheDescription).to_owned();
    let cache_usage_label = tr(locale, MessageKey::SettingsCacheUsage).to_owned();
    let cache_path_label = tr(locale, MessageKey::SettingsCachePath).to_owned();
    let cache_default_label = tr(locale, MessageKey::SettingsCacheDefault).to_owned();
    let cache_change_label = tr(locale, MessageKey::SettingsCacheChange).to_owned();
    let cache_reset_label = tr(locale, MessageKey::SettingsCacheReset).to_owned();
    let cache_clear_label = tr(locale, MessageKey::SettingsCacheClear).to_owned();
    let cache_confirm_label = tr(locale, MessageKey::SettingsCacheClearConfirm).to_owned();
    let cache_cancel_label = tr(locale, MessageKey::SettingsCacheClearCancel).to_owned();
    let cache_clear_hint = tr(locale, MessageKey::SettingsCacheClearHint).to_owned();

    let change_button = cache_action_button(
        "settings-cache-change",
        cache_change_label.clone(),
        Some(icons::FOLDER),
        false,
        theme,
    )
    .a11y(
        app,
        cx,
        FocusKey::named("settings.cache.change"),
        Role::Button,
        cache_change_label,
        A11yState::None,
    )
    .a11y_activate(cx, |app, window, cx| {
        app.choose_online_cache_folder(window, cx);
    });
    let reset_button = (!using_default).then(|| {
        cache_action_button(
            "settings-cache-reset",
            cache_reset_label.clone(),
            Some(icons::CLOSE),
            false,
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("settings.cache.reset"),
            Role::Button,
            cache_reset_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _window, cx| {
            app.set_online_cache_dir(None, cx);
        })
    });
    let armed_controls = cache_clear_armed.then(|| {
        let confirm = cache_action_button(
            "settings-cache-clear-confirm",
            cache_confirm_label.clone(),
            Some(icons::CHECK),
            true,
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("settings.cache.clear-confirm"),
            Role::Button,
            cache_confirm_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _window, cx| app.clear_online_cache(cx));
        let cancel = cache_action_button(
            "settings-cache-clear-cancel",
            cache_cancel_label.clone(),
            Some(icons::CLOSE),
            false,
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("settings.cache.clear-cancel"),
            Role::Button,
            cache_cancel_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _window, cx| {
            app.online_cache_clear_armed = false;
            cx.notify();
        });
        div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                div()
                    .w_full()
                    .text_size(px(11.0))
                    .line_height(px(15.0))
                    .text_color(theme.danger)
                    .child(cache_clear_hint),
            )
            .child(div().flex().flex_wrap().gap(px(8.0)).child(confirm).child(cancel))
    });
    let clear_button = (!cache_clear_armed).then(|| {
        cache_action_button(
            "settings-cache-clear",
            cache_clear_label.clone(),
            Some(icons::DOWNLOAD),
            false,
            theme,
        )
        .a11y(
            app,
            cx,
            FocusKey::named("settings.cache.clear"),
            Role::Button,
            cache_clear_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _window, cx| {
            app.online_cache_clear_armed = true;
            cx.notify();
        })
    });

    let mut cache_path_header = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(sub_label(theme, cache_path_label));
    if using_default {
        cache_path_header =
            cache_path_header.child(pages::pill_badge(cache_default_label, true, None, theme));
    }
    let cache_path_row = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(cache_path_header)
        .child(
            div()
                .id("settings-cache-path")
                .w_full()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(11.5))
                .line_height(px(16.0))
                .font(theme.mono_font(500.0))
                .text_color(theme.text_muted)
                .child(cache_dir_label.clone())
                .tooltip(text_tooltip(cache_dir_label, theme)),
        );
    let cache_usage_row = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(sub_label(theme, cache_usage_label))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(17.0))
                .font(theme.mono_font(600.0))
                .text_color(theme.accent)
                .child(cache_size_label),
        );
    let cache_header = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .rounded(px(theme.radius_sm))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.accent_soft)
                .child(icons::icon(icons::DOWNLOAD, 14.0, theme.accent)),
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
                        .text_size(px(12.5))
                        .line_height(px(17.0))
                        .font(theme.ui_font(600.0))
                        .text_color(theme.text)
                        .child(cache_title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .text_color(theme.text_muted)
                        .child(cache_description),
                ),
        );
    let mut cache_actions = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(change_button);
    if let Some(reset_button) = reset_button {
        cache_actions = cache_actions.child(reset_button);
    }
    if let Some(clear_button) = clear_button {
        cache_actions = cache_actions.child(clear_button);
    }
    let mut cache_block = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .child(cache_header)
        .child(cache_path_row)
        .child(cache_usage_row)
        .child(cache_actions);
    if let Some(armed_controls) = armed_controls {
        cache_block = cache_block.child(armed_controls);
    }

    let identity = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .p(px(12.0))
        .rounded(px(theme.radius_md))
        .border_1()
        .border_color(theme.accent_border)
        .bg(theme.accent_soft)
        .child(
            div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(42.0))
                .rounded(px(theme.radius_md))
                .border_1()
                .border_color(theme.accent_border)
                .bg(theme.panel_solid)
                .child(icons::icon(icons::DISC, 20.0, theme.accent))
                .child(
                    div()
                        .absolute()
                        .right(px(4.0))
                        .bottom(px(4.0))
                        .size(px(7.0))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.panel_solid)
                        .bg(theme.accent_2),
                ),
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
                        .text_size(px(15.0))
                        .line_height(px(19.0))
                        .font(theme.display_font(700.0))
                        .text_color(theme.text)
                        .child(brand),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(px(15.0))
                        .font(theme.mono_font(550.0))
                        .text_color(theme.text_muted)
                        .child(format!("v{version}")),
                ),
        );

    settings_card(theme, inner_width)
        .child(section_header(
            theme,
            icons::FOLDER,
            tr(locale, MessageKey::SettingsData).to_owned(),
            Some(tr(locale, MessageKey::SettingsDataDescription).to_owned()),
            None,
        ))
        .child(identity)
        .child(status_pills)
        .child(cache_block)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn radio_option_step_wraps_and_honors_home_end() {
        assert_eq!(radio_option_step(3, "right", 4), Some(0));
        assert_eq!(radio_option_step(0, "left", 4), Some(3));
        assert_eq!(radio_option_step(2, "down", 4), Some(3));
        assert_eq!(radio_option_step(1, "up", 4), Some(0));
        assert_eq!(radio_option_step(2, "home", 4), Some(0));
        assert_eq!(radio_option_step(0, "end", 4), Some(3));
        assert_eq!(radio_option_step(9, "left", 4), Some(2));
        assert_eq!(radio_option_step(1, "enter", 4), None);
        assert_eq!(radio_option_step(0, "right", 0), None);
    }

    #[test]
    fn settings_option_keys_are_stable_and_distinct() {
        let theme_keys: Vec<_> = ThemeId::ALL.iter().map(|id| theme_focus_key(*id)).collect();
        let locale_keys: Vec<_> = Locale::ALL
            .iter()
            .map(|locale| locale_focus_key(*locale))
            .collect();
        let region_keys: Vec<_> = Region::ALL
            .iter()
            .map(|region| region_focus_key(*region))
            .collect();
        let unique: HashSet<_> = theme_keys
            .iter()
            .chain(locale_keys.iter())
            .chain(region_keys.iter())
            .cloned()
            .collect();
        let expected = theme_keys.len() + locale_keys.len() + region_keys.len();
        assert_eq!(theme_keys.len(), 4);
        assert_eq!(locale_keys.len(), 2);
        assert_eq!(region_keys.len(), 3);
        assert_eq!(unique.len(), expected);
        assert_eq!(
            theme_focus_key(ThemeId::AuroraGlass),
            FocusKey::scoped("settings.theme", "aurora")
        );
        assert_eq!(time_focus_key(true), FocusKey::named("settings.time.24"));
        assert_ne!(time_focus_key(true), time_focus_key(false));
        assert_eq!(
            crossfade_focus_key(500),
            FocusKey::scoped("settings.crossfade", "500")
        );
        assert_ne!(crossfade_focus_key(0), crossfade_focus_key(500));
        assert!(CROSSFADE_PRESETS.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
