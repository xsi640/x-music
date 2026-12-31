use gpui::{Context, Div, MouseButton, MouseDownEvent, Role, Stateful, Window, WindowControlArea, div, prelude::*, px};
use x_music_core::Route;
use x_music_i18n::{MessageKey, tr, trf};

use crate::{
    a11y::FocusKey,
    app::XMusicApp,
    components::{A11yState, AccessibleControl, TITLEBAR_HEIGHT},
    icons,
};

const BRAND: &str = "X-MUSIC";

pub fn render(
    app: &mut XMusicApp,
    _window: &mut Window,
    cx: &mut Context<XMusicApp>,
) -> impl IntoElement {
    let theme = app.theme().clone();
    let locale = app.locale();
    let compact = app.is_compact();
    let can_back = app.can_go_back();
    let can_forward = app.can_go_forward();
    let macos = cfg!(target_os = "macos");
    let has_query = !app.query.trim().is_empty();
    let theme_label = tr(locale, XMusicApp::theme_label_key(theme.id));
    let settings_active = app.state.route == Route::Settings;

    let title_button = |id: &'static str,
                        icon_data: &'static [u8],
                        label: String,
                        enabled: bool|
     -> Stateful<Div> {
        let hover_bg = theme.panel_hover;
        let active_bg = theme.panel_active;
        let icon_color = if enabled {
            theme.text_muted
        } else {
            theme.text_faint
        };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(32.0))
            .rounded(px(theme.radius_sm))
            .aria_label(label)
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_bg))
            })
            .when(!enabled, |el| el.opacity(0.42))
            .child(icons::icon(icon_data, 16.5, icon_color))
    };

    let brand = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .w(px(if compact { 40.0 } else { 132.0 }))
        .when(!compact, |el| {
            el.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(27.0))
                    .when(theme.is_vinyl_atelier(), |el| el.rounded_full())
                    .when(!theme.is_vinyl_atelier(), |el| {
                        el.rounded(px(theme.radius_sm))
                    })
                    .bg(theme.brand_icon_backdrop())
                    .child(icons::icon(icons::DISC, 16.0, theme.accent_ink)),
            )
            .child(
                div()
                    .text_size(px(13.5))
                    .font(theme.display_font(700.0))
                    .text_color(theme.brand_text_color())
                    .whitespace_nowrap()
                    .child(BRAND),
            )
            .child(
                div()
                    .flex_none()
                    .size(px(4.0))
                    .rounded_full()
                    .bg(theme.brand_dot_color())
                    .opacity(0.75),
            )
        })
        .when(compact, |el| {
            el.justify_center().child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(30.0))
                    .when(theme.is_vinyl_atelier(), |el| el.rounded_full())
                    .when(!theme.is_vinyl_atelier(), |el| {
                        el.rounded(px(theme.radius_sm))
                    })
                    .bg(theme.brand_icon_backdrop())
                    .child(icons::icon(icons::DISC, 17.0, theme.accent_ink)),
            )
        });

    let mut back = title_button(
        "title-back",
        icons::CHEV_LEFT,
        tr(locale, MessageKey::TitleBack).to_string(),
        can_back,
    );
    if can_back {
        back = back
            .a11y(
                app,
                cx,
                FocusKey::named("title.back"),
                Role::Button,
                tr(locale, MessageKey::TitleBack),
                A11yState::None,
            )
            .a11y_activate(cx, |app, window, cx| app.back(window, cx));
    }
    let mut forward = title_button(
        "title-forward",
        icons::CHEV_RIGHT,
        tr(locale, MessageKey::TitleForward).to_string(),
        can_forward,
    );
    if can_forward {
        forward = forward
            .a11y(
                app,
                cx,
                FocusKey::named("title.forward"),
                Role::Button,
                tr(locale, MessageKey::TitleForward),
                A11yState::None,
            )
            .a11y_activate(cx, |app, _, cx| app.forward(cx));
    }

    let nav = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .child(back)
        .child(forward);

    let mut search_group = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .min_w(px(0.0))
        .max_w(px(if compact { 340.0 } else { 440.0 }))
        .child(div().flex_none().child(icons::icon(
            icons::SEARCH,
            15.5,
            theme.text_tertiary,
        )))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(app.search_input.clone()),
        );
    if has_query {
        let clear_hover = theme.panel_hover;
        let clear_active = theme.panel_active;
        search_group = search_group.child(
            div()
                .id("title-search-clear")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(26.0))
                .rounded(px(theme.radius_sm))
                .cursor_pointer()
                .hover(move |style| style.bg(clear_hover))
                .active(move |style| style.bg(clear_active))
                .a11y(
                    app,
                    cx,
                    FocusKey::named("title.search_clear"),
                    Role::Button,
                    tr(locale, MessageKey::SearchClearQuery),
                    A11yState::None,
                )
                .a11y_activate(cx, |app, window, cx| app.clear_search(window, cx))
                .child(icons::icon(icons::CLOSE, 13.0, theme.text_tertiary)),
        );
    }

    let search_area = div()
        .flex_1()
        .min_w(px(150.0))
        .flex()
        .justify_center()
        .child(search_group);

    let drag_area = div()
        .id("title-drag-area")
        .window_control_area(WindowControlArea::Drag)
        .flex_1()
        .h_full()
        .min_w(px(24.0))
        .cursor_move()
        .when(macos, |el| {
            el.on_mouse_down(
                MouseButton::Left,
                cx.listener(|_app, event: &MouseDownEvent, window, _cx| {
                    if event.click_count >= 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                }),
            )
        });

    let theme_hover = theme.panel_hover;
    let theme_active = theme.panel_active;
    let theme_a11y_label = trf(
        locale,
        MessageKey::A11yCurrentTheme,
        &[("name", theme_label)],
    );
    let theme_button = div()
        .id("title-theme")
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(if compact { 8.0 } else { 10.0 }))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .hover(move |style| style.bg(theme_hover))
        .active(move |style| style.bg(theme_active))
        .a11y(
            app,
            cx,
            FocusKey::named("title.theme"),
            Role::Button,
            theme_a11y_label,
            A11yState::None,
        )
        .a11y_activate(cx, |app, _, cx| app.cycle_theme(cx))
        .child(icons::icon(icons::PALETTE, 15.5, theme.accent))
        .when(!compact, |el| {
            el.child(
                div()
                    .max_w(px(108.0))
                    .truncate()
                    .text_size(px(if theme.is_vinyl_atelier() { 14.0 } else { 11.5 }))
                    .font(theme.theme_label_font(500.0))
                    .text_color(theme.theme_label_color())
                    .child(theme_label),
            )
        });

    let settings_hover = theme.panel_hover;
    let settings_active_bg = theme.panel_active;
    let settings_button = div()
        .id("title-settings")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(theme.radius_sm))
        .cursor_pointer()
        .when(settings_active, |el| el.bg(theme.accent_soft))
        .hover(move |style| style.bg(settings_hover))
        .active(move |style| style.bg(settings_active_bg))
        .a11y(
            app,
            cx,
            FocusKey::named("title.settings"),
            Role::Button,
            tr(locale, MessageKey::NavSettings),
            A11yState::Selected(settings_active),
        )
        .a11y_activate(cx, |app, window, cx| app.toggle_settings(window, cx))
        .child(icons::icon(
            icons::SETTINGS,
            16.0,
            if settings_active {
                theme.accent
            } else {
                theme.text_muted
            },
        ));

    let right_group = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .child(theme_button)
        .child(settings_button);

    let window_button = |id: &'static str,
                         icon_data: &'static [u8],
                         area: WindowControlArea,
                         is_close: bool|
     -> Stateful<Div> {
        let hover_bg = if is_close {
            theme.danger.opacity(0.24)
        } else {
            theme.panel_hover
        };
        let active_bg = if is_close {
            theme.danger.opacity(0.36)
        } else {
            theme.panel_active
        };
        div()
            .id(id)
            .window_control_area(area)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(44.0))
            .h_full()
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(active_bg))
            .child(icons::icon(icon_data, 14.5, theme.text_muted))
    };

    let minimize = window_button(
        "title-minimize",
        icons::MINIMIZE,
        WindowControlArea::Min,
        false,
    )
    .aria_label(tr(locale, MessageKey::TitleWindowMinimize))
    .when(!cfg!(target_os = "windows"), |el| {
        el.on_click(|_, window, _| window.minimize_window())
    });
    let maximize = window_button(
        "title-maximize",
        icons::MAXIMIZE,
        WindowControlArea::Max,
        false,
    )
    .aria_label(tr(locale, MessageKey::TitleWindowMaximize))
    .when(!cfg!(target_os = "windows"), |el| {
        el.on_click(|_, window, _| window.zoom_window())
    });
    let close = window_button("title-close", icons::CLOSE, WindowControlArea::Close, true)
        .aria_label(tr(locale, MessageKey::TitleWindowClose))
        .when(!cfg!(target_os = "windows"), |el| {
            el.on_click(|_, window, _| window.remove_window())
        });

    let window_controls = div()
        .flex()
        .flex_none()
        .items_center()
        .h_full()
        .child(
            div()
                .flex_none()
                .w(px(1.0))
                .h(px(18.0))
                .mr(px(8.0))
                .bg(theme.divider),
        )
        .child(minimize)
        .child(maximize)
        .child(close);

    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(if compact { 8.0 } else { 12.0 }))
        .w_full()
        .h(px(TITLEBAR_HEIGHT))
        .pl(px(if macos {
            78.0
        } else if compact {
            10.0
        } else {
            14.0
        }))
        .pr(px(0.0))
        .overflow_hidden()
        .bg(theme.titlebar_backdrop())
        .border_b_1()
        .border_color(theme.titlebar_border_color())
        .text_color(theme.text)
        .font(theme.ui_font(500.0))
        .child(brand)
        .child(nav)
        .child(search_area)
        .child(drag_area)
        .child(right_group)
        .when(!macos, |el| el.child(window_controls))
        .child({
            let line = div()
                .absolute()
                .bottom(px(0.0))
                .left(px(0.0))
                .h(px(1.0));
            let line = if theme.is_neon_pulse() {
                line.w_full()
            } else {
                line.w(px(if compact { 72.0 } else { 176.0 }))
            };
            line.bg(theme.titlebar_underline())
        })
}
